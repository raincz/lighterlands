//! The automated pipeline: the player's copies in `gamedata/` → `assets/baked/<game>/`,
//! rebaked whenever the copies in use or the importer change.
//!
//! **The copies** stay in `gamedata/` exactly as the player has them: disk images, the DOS
//! game's folder, GOG's installer (never unpacked), under any names. The `uni_assets_extractor`
//! crate tells which known copy each one is, by the manifest of every copy we have read
//! (`media.toml`, written by `tools/media_manifest.py`) and, for copies the player accepted
//! at their own risk, `gamedata/local-media.toml` (`ll-import accept`). A copy is used only
//! when known; the manifest's verdict notes are passed on as warnings.
//!
//! **The pieces** come from one set per game and platform (`<game>-amiga-program`,
//! `-amiga-data`, `-atari-data`, `-dos`): the crate opens what fills each, and our own readers
//! (`media`) decode it: the games' own disk formats from the raw disk images, the DOS files
//! from a folder or from the CD inside GOG's installer.

use crate::audio::Tracker;
use crate::games::{self, Sources};
use crate::media::{self, Kind, Medium};
use anyhow::{Context, Result, bail};
use common_game_settings::paths::{Kind as Dir, Paths};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use uni_assets_extractor::{Found, Manifest, MatchedBy, Report, Store, View};

/// The games, by id (`ll_sim::Game`), with their titles.
pub const GAMES: [(&str, &str); 2] = [
    ("shadowlands", "Shadowlands"),
    ("shadoworlds", "Shadoworlds"),
];

/// A hash of the importer's and the format crate's source code, made at build time, so that
/// any change to the importer rebakes.
const IMPORTER_HASH: &str = env!("LL_IMPORTER_HASH");

/// The manifest of every copy we know.
const SHIPPED_MANIFEST: &str = include_str!("../media.toml");

/// The player's own additions to it, in `gamedata/` (`ll-import accept`).
pub const LOCAL_MANIFEST: &str = "local-media.toml";

/// Files of ours in `gamedata/` that are not copies of a game.
const NOT_COPIES: [&str; 2] = ["README.md", LOCAL_MANIFEST];

fn title(game: &str) -> &str {
    GAMES
        .iter()
        .find(|(g, _)| *g == game)
        .map_or(game, |(_, t)| t)
}

/// The id prefix of a game's known media (`sl-amiga-data`, `sw-gog`).
pub fn prefix(game: &str) -> &'static str {
    if game == "shadoworlds" { "sw-" } else { "sl-" }
}

/// The set a game's role is filled from.
pub fn set_id(game: &str, role: &str) -> String {
    format!("{game}-{role}")
}

/// The roles, in the order the pieces are preferred (`Sources`).
pub const ROLES: [&str; 4] = ["amiga-program", "amiga-data", "atari-data", "dos"];

/// The shipped manifest with the player's local additions merged in: their media added, and
/// each of their sets' roles adding its media to the shipped set's role of the same name.
pub fn manifest(gamedata_root: &Path) -> Result<Manifest> {
    let mut m = Manifest::from_toml(SHIPPED_MANIFEST).context("the built-in media.toml")?;
    let local = gamedata_root.join(LOCAL_MANIFEST);
    if local.is_file() {
        let text = fs::read_to_string(&local).with_context(|| local.display().to_string())?;
        let l = Manifest::from_toml(&text).with_context(|| local.display().to_string())?;
        m.media.extend(l.media);
        for ls in l.sets {
            let Some(s) = m.sets.iter_mut().find(|s| s.id == ls.id) else {
                m.sets.push(ls);
                continue;
            };
            s.mounts.extend(ls.mounts);
            for (alt, lalt) in s.alternatives.iter_mut().zip(ls.alternatives) {
                for lr in lalt.roles {
                    if let Some(r) = alt.roles.iter_mut().find(|r| r.role == lr.role) {
                        r.media.extend(lr.media);
                    }
                }
            }
        }
    }
    m.validate().context("the media manifest")?;
    Ok(m)
}

/// What `gamedata/` holds, against the manifest: the store's status (quick, from its index
/// when nothing changed).
pub struct Survey {
    manifest: Manifest,
    report: Report,
}

impl Survey {
    pub fn new(gamedata_root: &Path) -> Result<Survey> {
        let manifest = manifest(gamedata_root)?;
        let mut store = Store::open(gamedata_root, &manifest)
            .with_context(|| gamedata_root.display().to_string())?;
        let report = store.status().context("checking gamedata/")?;
        Ok(Survey { manifest, report })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    /// The known medium filling `game`'s `role`, if its set is satisfied.
    pub fn filled(&self, game: &str, role: &str) -> Option<&Found> {
        let set = self
            .report
            .sets
            .iter()
            .find(|s| s.id == set_id(game, role))?;
        let alt = &set.alternatives[set.chosen?];
        let i = alt.roles.first()?.filled?;
        self.report.found.get(i)
    }

    /// Whether anything in `gamedata/` is a copy of `game`, known or not usable.
    pub fn has_any(&self, game: &str) -> bool {
        self.report
            .found
            .iter()
            .any(|f| f.id.starts_with(prefix(game)))
    }

    /// What the copies in use are: the bake is current while this is unchanged (a known copy
    /// is known by its hashes, so it can't change and stay the same copy).
    pub fn fingerprint(&self, game: &str, tracker: Tracker) -> String {
        let mut h = Sha256::new();
        h.update(ll_formats::BAKE_FORMAT.to_le_bytes());
        h.update(IMPORTER_HASH.as_bytes());
        // what the impure library makes of the same models and pictures (models.rs)
        h.update(impure::export::REVISION.to_le_bytes());
        // the models as this run reads them (from disk in a debug build: models.rs)
        h.update(crate::models::digest(game));
        h.update(format!("{tracker:?}").as_bytes());
        for role in ROLES {
            h.update(role.as_bytes());
            if let Some(f) = self.filled(game, role) {
                h.update(f.id.as_bytes());
                h.update(how(f).as_bytes());
            }
        }
        format!("{:x}", h.finalize())
    }

    /// Worth telling the player about `game`'s copies: flawed or unusable known copies,
    /// damage found, and (for both games) files that are no known copy.
    pub fn warnings(&self, game: &str) -> Vec<String> {
        let mut out = Vec::new();
        for f in self
            .report
            .found
            .iter()
            .filter(|f| f.id.starts_with(prefix(game)))
        {
            let at = f.location();
            match &f.verdict {
                uni_assets_extractor::manifest::Verdict::Good => {}
                uni_assets_extractor::manifest::Verdict::Flawed(why) => {
                    out.push(format!("{at} ({}): {why}", f.title))
                }
                uni_assets_extractor::manifest::Verdict::Unusable(why) => {
                    out.push(format!("{at} ({}): not used: {why}", f.title))
                }
            }
            out.extend(f.problems.iter().map(|p| format!("{at}: {p}")));
        }
        for u in &self.report.unrecognised {
            let name = u.at.first().map(String::as_str).unwrap_or("");
            let base = Path::new(name)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(name);
            if u.at.len() == 1 && !NOT_COPIES.contains(&base) {
                out.push(format!(
                    "{name}: not a known copy of either game, not used (to try it at your own \
                     risk: ll-import accept \"{name}\")"
                ));
            }
        }
        out
    }

    /// Decode `game`'s pieces: each role's copy opened and read by our own readers.
    pub fn gather(&self, game: &str) -> Result<(Sources, Vec<String>)> {
        let mut s = Sources::default();
        let mut used = Vec::new();
        for role in ROLES {
            let Some(f) = self.filled(game, role) else {
                continue;
            };
            used.push(format!(
                "{role}: {} ({}, {})",
                f.title,
                f.location(),
                how(f)
            ));
            let what = || format!("{} ({})", f.title, f.location());
            let m = match role {
                "dos" => self.dos(game, &what())?,
                _ => {
                    let disk = f.open().with_context(what)?;
                    let img = disk
                        .disk_image()
                        .with_context(|| format!("{}: not a disk image", what()))?;
                    if role.starts_with("atari") {
                        media::atari_disk(img).with_context(what)?
                    } else {
                        media::amiga_disk(img).with_context(what)?
                    }
                }
            };
            let kind = match role {
                "amiga-program" => Kind::Program,
                "dos" => Kind::Install,
                _ => Kind::Data,
            };
            if m.game != game || m.kind != kind {
                bail!(
                    "{}: reads as {} {:?}, not {role}",
                    what(),
                    title(m.game),
                    m.kind
                );
            }
            match role {
                "amiga-program" => s.amiga_program = Some(m),
                "amiga-data" => s.amiga_data = Some(m),
                "atari-data" => s.atari_data = Some(m),
                _ => s.dos = Some(m),
            }
        }
        Ok((s, used))
    }

    /// A DOS copy through its set's view: Shadowlands' files as they are, Shadoworlds' from
    /// its CD (or the CD's files in a folder).
    fn dos(&self, game: &str, what: &str) -> Result<Medium> {
        let view = View::open(&self.manifest, &self.report, &set_id(game, "dos"))
            .with_context(|| what.to_owned())?;
        if game == "shadoworlds" {
            return media::shadoworlds(|n| view.read(n).ok());
        }
        let mut raw = Vec::new();
        for (path, _) in view.list() {
            let d = view
                .read(&path)
                .with_context(|| format!("{what}: {path}"))?;
            raw.push((path.to_ascii_uppercase(), d));
        }
        media::dos_files(raw)
    }
}

/// The source checkout's `gamedata/` (for tests: they run from the repository).
pub fn checkout_gamedata() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../gamedata")
}

/// For tests: the raw image of the disk filling `game`'s `role` (`amiga-program` …) in the
/// checkout's `gamedata/`, found through the manifest like the bake finds it. None when
/// there is none (the test is skipped).
pub fn checkout_disk(game: &str, role: &str) -> Option<Vec<u8>> {
    let s = Survey::new(&checkout_gamedata()).ok()?;
    let disk = s.filled(game, role)?.open().ok()?;
    disk.disk_image().map(<[u8]>::to_vec)
}

/// For tests: a file of `game`'s DOS copy in the checkout's `gamedata/` (Shadoworlds' from
/// its CD), through the set's view. None when there is no DOS copy.
pub fn checkout_dos_file(game: &str, path: &str) -> Option<Vec<u8>> {
    let s = Survey::new(&checkout_gamedata()).ok()?;
    s.filled(game, "dos")?;
    let view = View::open(&s.manifest, &s.report, &set_id(game, "dos")).ok()?;
    view.read(path).ok()
}

/// How a copy was recognised, for the log and the fingerprint.
fn how(f: &Found) -> String {
    match f.by {
        MatchedBy::Container { variant } => format!("known copy, variant {}", variant + 1),
        MatchedBy::Content => "known by its files".into(),
        MatchedBy::Resembles => "resembles a known copy".into(),
    }
}

/// What happened to a game's bake.
pub enum Outcome {
    /// No copy of the game in `gamedata/`.
    NoData,
    UpToDate(PathBuf),
    Baked(PathBuf),
}

/// Makes sure `baked_root/<game>/` is a current bake of the game's copies in `gamedata_root`,
/// baking it if it's missing, stale (other copies, another importer), or `force` is set. The new bake is written next to the old one and
/// swapped in only when complete, so no stale file survives and a failed bake leaves the old.
pub fn ensure_baked(
    gamedata_root: &Path,
    baked_root: &Path,
    game: &str,
    tracker: Tracker,
    force: bool,
) -> Result<Outcome> {
    if !gamedata_root.is_dir() {
        return Ok(Outcome::NoData);
    }
    let survey = Survey::new(gamedata_root)?;
    if !survey.has_any(game) {
        return Ok(Outcome::NoData);
    }
    let out = baked_root.join(game);
    let fp = survey.fingerprint(game, tracker);
    let current = fs::read_to_string(out.join("bake.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("fingerprint")?.as_str().map(str::to_owned));
    // (a debug build also wants the models' pictures beside them: models.rs)
    if !force && current.as_deref() == Some(fp.as_str()) && crate::models::art_present(game) {
        return Ok(Outcome::UpToDate(out));
    }
    eprintln!(
        "{}: {} bake from {} …",
        title(game),
        if current.is_some() {
            "updating the"
        } else {
            "making the"
        },
        gamedata_root.display()
    );
    for w in survey.warnings(game) {
        eprintln!("  warning: {w}");
    }
    let (sources, used) = survey.gather(game)?;
    for u in &used {
        eprintln!("  {u}");
    }
    if sources.is_empty() {
        bail!(
            "{}: no usable copy in {}; see gamedata/README.md",
            title(game),
            gamedata_root.display()
        );
    }
    let pieces = games::load(game, &sources)?;
    for (piece, id) in &pieces.provenance {
        eprintln!("  {piece}: {id}");
    }
    let tmp = baked_root.join(format!("{game}.new"));
    if tmp.exists() {
        fs::remove_dir_all(&tmp)?;
    }
    fs::create_dir_all(&tmp)?;
    crate::bake::bake(&pieces, &tmp, tracker, &fp)?;
    if out.exists() {
        fs::remove_dir_all(&out).with_context(|| format!("removing the old {}", out.display()))?;
    }
    fs::rename(&tmp, &out)?;
    eprintln!("{}: baked into {}", title(game), out.display());
    Ok(Outcome::Baked(out))
}

/// Where Lighterlands keeps its files (the `common_game_settings` crate's `Paths`): the game
/// folder is `LL_ROOT`, else the working directory when it holds `gamedata/`,
/// `assets/baked/` or `lighterlands.json` (a source checkout, a launcher), else the
/// executable's folder (a release started from anywhere). Under it: `lighterlands.json`
/// (`LL_CONFIG_DIR`), `saves/` (`LL_SAVES_DIR`), `gamedata/` (`LL_GAMEDATA`) and
/// `assets/baked/` (`LL_BAKED_DIR`).
pub const PATHS: Paths = Paths::new("LL", "lighterlands.json").with_dir(Dir::Baked, "assets/baked");

/// The game folder (`PATHS`).
pub fn data_root() -> PathBuf {
    PATHS.root()
}

/// The player's copies (`gamedata/` in the game folder, or `LL_GAMEDATA`).
pub fn gamedata_dir() -> PathBuf {
    PATHS.dir(Dir::Gamedata)
}

/// The bakes (`assets/baked/` in the game folder, or `LL_BAKED_DIR`).
pub fn baked_dir() -> PathBuf {
    PATHS.dir(Dir::Baked)
}

/// The bake a front end opens for `game`: `assets/baked/<game>/`, baked or updated from the
/// copies in `gamedata/` first when needed (both under `data_root`).
pub fn bake_for_launch(game: &str) -> Result<PathBuf> {
    let (gamedata, baked) = (gamedata_dir(), baked_dir());
    let (gamedata, baked) = (gamedata.as_path(), baked.as_path());
    match ensure_baked(gamedata, baked, game, Tracker::Builtin, false)? {
        Outcome::NoData => bail!(
            "{}: no copy of the game in {}; see gamedata/README.md",
            title(game),
            gamedata.display()
        ),
        Outcome::UpToDate(dir) | Outcome::Baked(dir) => {
            eprintln!("{}: {}", title(game), dir.display());
            Ok(dir)
        }
    }
}
