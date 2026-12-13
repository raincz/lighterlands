//! The automated pipeline: `gamedata/<game>/` (retail media under fixed names, see
//! `gamedata/README.md`) → `assets/baked/<game>/`, rebaked whenever the inputs or the importer
//! change.
//!
//! Layout per game, every part optional:
//!   amiga/disk1.adf  program disk      amiga/disk2.adf  data disk
//!   atari/disk1.st   program disk      atari/disk2.st   data disk   (program disk: not read yet)
//!   dos/             the DOS game's files (Shadowlands: MAIN.EXE, GRA/, TYPES/ …;
//!                    Shadoworlds: SW.EXE, G.BLK, I.BLK, M.BLK, T.BLK)

use crate::audio::Tracker;
use crate::games::{self, Sources};
use crate::media::{self, Kind, Medium};
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// The games, by id (`ll_sim::Game`), with their titles.
pub const GAMES: [(&str, &str); 2] = [
    ("shadowlands", "Shadowlands"),
    ("shadoworlds", "Shadoworlds"),
];

/// A hash of the importer's and the format crate's source code, made at build time, so that
/// any change to the importer rebakes.
const IMPORTER_HASH: &str = env!("LL_IMPORTER_HASH");

fn title(game: &str) -> &str {
    GAMES
        .iter()
        .find(|(g, _)| *g == game)
        .map_or(game, |(_, t)| t)
}

/// Every file under `dir`, recursively, sorted, as (path relative to `dir`, full path).
fn listing(dir: &Path) -> Vec<(String, PathBuf)> {
    fn walk(base: &Path, d: &Path, acc: &mut Vec<(String, PathBuf)>) {
        let Ok(rd) = fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, acc);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                acc.push((rel, p));
            }
        }
    }
    let mut acc = Vec::new();
    walk(dir, dir, &mut acc);
    acc.sort();
    acc
}

/// What a bake of `gamedata/<game>/` depends on: the bake format, the importer's code, the
/// renderer for tracker music and every input file's path and contents.
pub fn fingerprint(game_dir: &Path, tracker: Tracker) -> Result<String> {
    let mut h = Sha256::new();
    h.update(ll_formats::BAKE_FORMAT.to_le_bytes());
    h.update(IMPORTER_HASH.as_bytes());
    h.update(format!("{tracker:?}").as_bytes());
    for (rel, p) in listing(game_dir) {
        h.update(rel.as_bytes());
        h.update(fs::read(&p).with_context(|| p.display().to_string())?);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Reads `gamedata/<game>/` into media by role, checking that each disk is what its name says.
/// Returns the media and warnings (unknown or flawed dumps, unused files).
pub fn gather(game_dir: &Path, game: &str) -> Result<(Sources, Vec<String>)> {
    let mut s = Sources::default();
    let mut warn = Vec::new();
    let check = |m: Medium, rel: &str, kind: Kind, warn: &mut Vec<String>| -> Result<Medium> {
        if m.game != game {
            bail!(
                "{rel}: this is a {} medium, not {}",
                title(m.game),
                title(game)
            );
        }
        if m.kind != kind {
            bail!("{rel}: expected a {kind:?} disk, found a {:?} disk", m.kind);
        }
        match media::known_dump(&m.id) {
            Some((true, _)) => {}
            Some((false, why)) => warn.push(format!("{rel} ({}): {why}", m.id)),
            None => warn.push(format!(
                "{rel} ({}): not a known dump; it may be damaged or a different release",
                m.id
            )),
        }
        Ok(m)
    };
    let read = |rel: &str| -> Option<Result<Vec<u8>>> {
        let p = game_dir.join(rel);
        p.is_file()
            .then(|| fs::read(&p).with_context(|| p.display().to_string()))
    };
    let rel = |r: &str| format!("{game}/{r}");
    if let Some(d) = read("amiga/disk1.adf") {
        let m = media::amiga_disk(&d?).with_context(|| rel("amiga/disk1.adf"))?;
        s.amiga_program = Some(check(m, &rel("amiga/disk1.adf"), Kind::Program, &mut warn)?);
    }
    if let Some(d) = read("amiga/disk2.adf") {
        let m = media::amiga_disk(&d?).with_context(|| rel("amiga/disk2.adf"))?;
        s.amiga_data = Some(check(m, &rel("amiga/disk2.adf"), Kind::Data, &mut warn)?);
    }
    if game_dir.join("atari/disk1.st").is_file() {
        warn.push(format!("{}: Atari ST program disks aren't read yet (not needed: the data disk carries the game)", rel("atari/disk1.st")));
    }
    if let Some(d) = read("atari/disk2.st") {
        let m = media::atari_disk(&d?).with_context(|| rel("atari/disk2.st"))?;
        s.atari_data = Some(check(m, &rel("atari/disk2.st"), Kind::Data, &mut warn)?);
    }
    let dos = game_dir.join("dos");
    if dos.is_dir() && !listing(&dos).is_empty() {
        let m = media::dos_dir(&dos).with_context(|| rel("dos/"))?;
        s.dos = Some(check(m, &rel("dos/"), Kind::Install, &mut warn)?);
    }
    Ok((s, warn))
}

/// What happened to a game's bake.
pub enum Outcome {
    /// No retail data for the game in `gamedata/`.
    NoData,
    UpToDate(PathBuf),
    Baked(PathBuf),
}

/// Makes sure `baked_root/<game>/` is a current bake of `gamedata_root/<game>/`, baking it
/// if it's missing, stale, or `force` is set. The new bake is written next to the old one and
/// swapped in only when complete, so no stale file survives and a failed bake leaves the old.
pub fn ensure_baked(
    gamedata_root: &Path,
    baked_root: &Path,
    game: &str,
    tracker: Tracker,
    force: bool,
) -> Result<Outcome> {
    let game_dir = gamedata_root.join(game);
    if listing(&game_dir)
        .iter()
        .all(|(r, _)| r.eq_ignore_ascii_case("README.md"))
    {
        return Ok(Outcome::NoData);
    }
    let out = baked_root.join(game);
    let fp = fingerprint(&game_dir, tracker)?;
    let current = fs::read_to_string(out.join("bake.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("fingerprint")?.as_str().map(str::to_owned));
    if !force && current.as_deref() == Some(fp.as_str()) {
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
        game_dir.display()
    );
    let (sources, warnings) = gather(&game_dir, game)?;
    for w in &warnings {
        eprintln!("  warning: {w}");
    }
    if sources.is_empty() {
        bail!(
            "{}: nothing usable in {}; see gamedata/README.md",
            title(game),
            game_dir.display()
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

/// The directory holding `gamedata/` (and the bake under `assets/baked/`): the working
/// directory when it has a `gamedata/` (a source checkout, `cargo play`), else the directory
/// of the running executable when that has one (a release unpacked anywhere and started
/// from elsewhere: a double click, a desktop shortcut), else the working directory.
pub fn data_root() -> PathBuf {
    if Path::new("gamedata").is_dir() {
        return PathBuf::from(".");
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .filter(|dir| dir.join("gamedata").is_dir())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The bake a front end opens for `game`: `assets/baked/<game>/`, baked or updated from
/// `gamedata/<game>/` first when needed (both under `data_root`).
pub fn bake_for_launch(game: &str) -> Result<PathBuf> {
    let root = data_root();
    let (gamedata, baked) = (root.join("gamedata"), root.join("assets/baked"));
    let (gamedata, baked) = (gamedata.as_path(), baked.as_path());
    match ensure_baked(gamedata, baked, game, Tracker::Builtin, false)? {
        Outcome::NoData => bail!(
            "{}: no retail data in {}; see gamedata/README.md",
            title(game),
            gamedata.join(game).display()
        ),
        Outcome::UpToDate(dir) | Outcome::Baked(dir) => {
            eprintln!("{}: {}", title(game), dir.display());
            Ok(dir)
        }
    }
}
