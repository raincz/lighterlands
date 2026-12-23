//! `ll-import`: the Lighterlands asset pipeline, from the command line. The viewer runs the
//! same bake on startup, so this is mostly for forcing a rebake and for exploring media.
//!
//! usage: ll-import bake [--game shadowlands|shadoworlds] [--force] [--tracker builtin]
//!                       [--gamedata DIR] [--out DIR]       (defaults: gamedata, assets/baked)
//!        ll-import status [--gamedata DIR]
//!            which copies gamedata/ holds, known or not, and what each game can be baked from
//!        ll-import accept <PATH> [--gamedata DIR]
//!            use a copy that is no known one, at your own risk: PATH (in gamedata/) is read
//!            with our own readers to find its game and role, and recorded by its hashes in
//!            gamedata/local-media.toml
//!        ll-import extract --out <DIR> <INPUT>...
//!            exploration: writes every file of each medium, decoded, plus manifest.json

use anyhow::{Context, Result, bail};
use ll_import::audio::Tracker;
use ll_import::media::{self, Medium};
use ll_import::pipeline::{self, Outcome};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

fn usage() -> String {
    include_str!("main.rs")
        .lines()
        .skip_while(|l| !l.starts_with("//! usage"))
        .take_while(|l| l.starts_with("//!"))
        .map(|l| l.trim_start_matches("//! "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("bake") => bake(args),
        Some("status") => status(args),
        Some("accept") => accept(args),
        Some("extract") => extract(args),
        _ => {
            eprintln!("{}", usage());
            Ok(())
        }
    }
}

fn bake(mut args: impl Iterator<Item = String>) -> Result<()> {
    // gamedata/ and assets/baked/ in the working directory, or beside the executable
    // (`pipeline::data_root`, as the game and the viewer find them)
    let root = pipeline::data_root();
    let (mut gamedata, mut out) = (root.join("gamedata"), root.join("assets/baked"));
    let (mut only, mut force, mut tracker) = (None, false, Tracker::Builtin);
    while let Some(a) = args.next() {
        let mut val = || args.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "--gamedata" => gamedata = PathBuf::from(val()?),
            "--out" | "-o" => out = PathBuf::from(val()?),
            "--game" => {
                only = Some(match val()?.as_str() {
                    "sl" | "shadowlands" => "shadowlands",
                    "sw" | "shadoworlds" => "shadoworlds",
                    g => bail!("unknown game {g}"),
                })
            }
            "--force" => force = true,
            "--tracker" => tracker = Tracker::parse(&val()?)?,
            _ => bail!("unknown argument {a}\n{}", usage()),
        }
    }
    let mut any = false;
    for (game, title) in pipeline::GAMES {
        if only.is_some_and(|g| g != game) {
            continue;
        }
        match pipeline::ensure_baked(&gamedata, &out, game, tracker, force)? {
            Outcome::NoData => eprintln!("{title}: no data in {}", gamedata.join(game).display()),
            Outcome::UpToDate(p) => {
                any = true;
                eprintln!("{title}: {} is up to date", p.display())
            }
            Outcome::Baked(_) => any = true,
        }
    }
    if !any {
        bail!(
            "nothing baked: put retail data into {} (see its README.md)",
            gamedata.display()
        );
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    importer: String,
    sources: Vec<SourceEntry>,
}

#[derive(Serialize, Deserialize)]
struct SourceEntry {
    id: String,
    #[serde(default)]
    game: String,
    platform: String,
    kind: String,
    input: String,
    input_sha256: String,
    files: Vec<FileEntry>,
}

#[derive(Serialize, Deserialize)]
struct FileEntry {
    name: String,
    codec: String,
    stored_size: usize,
    size: usize,
    sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

/// Reads one exploration input: any copy the extractor crate opens (a disk image, a DOS
/// folder, GOG's installer, a CD image), decoded. Returns it and the input's SHA-256 (empty
/// for a folder).
fn read_input(inp: &Path) -> Result<(Medium, String)> {
    let m = uni_assets_extractor::Medium::open(inp)?;
    let sha = if inp.is_file() {
        media::sha(&fs::read(inp)?)
    } else {
        String::new()
    };
    Ok((media::read_copy(&m)?, sha))
}

fn extract(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut out_dir = None;
    let mut inputs = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" | "-o" => {
                out_dir = Some(PathBuf::from(args.next().context("--out needs a value")?))
            }
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    let root = out_dir.context("missing --out <DIR>")?;
    if inputs.is_empty() {
        bail!("no inputs given");
    }
    fs::create_dir_all(&root)?;
    let mut sources: Vec<SourceEntry> = Vec::new();
    for inp in &inputs {
        eprintln!("importing {}", inp.display());
        let (m, input_sha256) = match read_input(inp) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("  error: {e:#}");
                continue;
            }
        };
        if sources.iter().any(|s| s.id == m.id) {
            eprintln!("  (duplicate of an already-imported source, content identical)");
            continue;
        }
        let dir = root.join(&m.id);
        let mut files = Vec::new();
        for (name, f) in m.files.iter() {
            let path = dir.join(name);
            if let Some(p) = path.parent() {
                fs::create_dir_all(p)?;
            }
            fs::write(&path, &f.data).with_context(|| format!("writing {}", path.display()))?;
            files.push(FileEntry {
                name: name.to_string(),
                codec: f.codec.into(),
                stored_size: f.stored_size,
                size: f.data.len(),
                sha256: media::sha(&f.data),
                note: f.note.clone(),
            });
        }
        eprintln!("  -> {} ({} files)", m.id, files.len());
        sources.push(SourceEntry {
            id: m.id,
            game: m.game.into(),
            platform: m.platform.into(),
            kind: format!("{:?}", m.kind).to_ascii_lowercase(),
            input: inp.display().to_string(),
            input_sha256,
            files,
        });
    }
    // Merge with an earlier manifest in the same directory; a source extracted again replaces
    // its old entry.
    let mpath = root.join("manifest.json");
    let mut all: Vec<SourceEntry> = fs::read_to_string(&mpath)
        .ok()
        .and_then(|s| serde_json::from_str::<Manifest>(&s).ok())
        .map(|m| m.sources)
        .unwrap_or_default();
    all.retain(|old| !sources.iter().any(|s| s.id == old.id));
    all.extend(sources);
    all.sort_by(|a, b| a.id.cmp(&b.id));
    let m = Manifest {
        format: 1,
        importer: concat!("ll-import ", env!("CARGO_PKG_VERSION")).into(),
        sources: all,
    };
    fs::write(mpath, serde_json::to_string_pretty(&m)?)?;
    Ok(())
}

/// `--gamedata DIR` out of `args` (default: `gamedata` under `pipeline::data_root`), and the
/// arguments left.
fn gamedata_arg(args: impl Iterator<Item = String>) -> Result<(PathBuf, Vec<String>)> {
    let mut gamedata = pipeline::data_root().join("gamedata");
    let mut rest = Vec::new();
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        if a == "--gamedata" {
            gamedata = PathBuf::from(args.next().context("--gamedata needs a value")?);
        } else {
            rest.push(a);
        }
    }
    Ok((gamedata, rest))
}

/// What `gamedata/` holds and what each game can be baked from.
fn status(args: impl Iterator<Item = String>) -> Result<()> {
    let (gamedata, _) = gamedata_arg(args)?;
    let survey = pipeline::Survey::new(&gamedata)?;
    let report = survey.report();
    for f in &report.found {
        let verdict = match &f.verdict {
            uni_assets_extractor::manifest::Verdict::Good => "good".to_string(),
            uni_assets_extractor::manifest::Verdict::Flawed(w) => format!("flawed: {w}"),
            uni_assets_extractor::manifest::Verdict::Unusable(w) => format!("not used: {w}"),
        };
        println!("{}\n  {} [{}]: {verdict}", f.location(), f.title, f.id);
        for p in &f.problems {
            println!("  problem: {p}");
        }
    }
    for (game, title) in pipeline::GAMES {
        println!("{title}:");
        for role in pipeline::ROLES {
            match survey.filled(game, role) {
                Some(f) => println!("  {role}: {} ({})", f.title, f.location()),
                None => println!("  {role}: none"),
            }
        }
        for w in survey.warnings(game) {
            if w.contains("not a known copy of either game") && game != pipeline::GAMES[0].0 {
                continue; // said once
            }
            println!("  warning: {w}");
        }
    }
    Ok(())
}

/// Use a copy that is no known one, at the player's own risk: read it with our own readers
/// to find its game and role, describe it and whatever is nested in it by their hashes (the
/// extractor's draft), and record that in `gamedata/local-media.toml`, filling the role.
fn accept(args: impl Iterator<Item = String>) -> Result<()> {
    use uni_assets_extractor::manifest::{self as mf, DraftOptions, Manifest as Mf, Verdict};
    let (gamedata, rest) = gamedata_arg(args)?;
    let [path] = rest.as_slice() else {
        bail!("{}", usage());
    };
    let path = Path::new(path);
    let canon = |p: &Path| fs::canonicalize(p).with_context(|| p.display().to_string());
    if canon(path)?.parent() != Some(canon(&gamedata)?.as_path()) {
        bail!(
            "{}: put the copy in {} first (directly, as a file or a folder), then accept it there",
            path.display(),
            gamedata.display()
        );
    }
    let medium = uni_assets_extractor::Medium::open(path)?;
    let copy = media::read_copy(&medium)
        .with_context(|| format!("{}: not a copy Lighterlands can read", path.display()))?;
    let role = match (copy.kind, copy.platform) {
        (media::Kind::Program, _) => "amiga-program",
        (media::Kind::Data, "atari") => "atari-data",
        (media::Kind::Data, _) => "amiga-data",
        (media::Kind::Install, _) => "dos",
    };
    let survey = pipeline::Survey::new(&gamedata)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("copy");
    if survey
        .report()
        .found
        .iter()
        .any(|f| f.at.first().is_some_and(|a| a.ends_with(name)) && f.usable())
    {
        println!("{}: already a known copy; nothing to do", path.display());
        return Ok(());
    }
    let draft = mf::draft(&[path], &DraftOptions::default())?;
    // our ids: the game's prefix, `local-`, and the drafted id
    let local_id = |id: &str| format!("{}local-{id}", pipeline::prefix(copy.game));
    let mut media_new = draft.manifest.media;
    let outer = local_id(&media_new.first().context("nothing described")?.id);
    for m in &mut media_new {
        m.id = local_id(&m.id);
        m.holds = m.holds.iter().map(|h| local_id(h)).collect();
        m.title = format!("{} (accepted copy: {})", m.title, copy.id);
        m.verdict =
            Verdict::Flawed("not a known copy: accepted by the player, at their own risk".into());
        // an installer is known by what it holds, so a scan looks inside it for the CD
        if m.kind == Some(uni_assets_extractor::Kind::GogInstaller) && !m.holds.is_empty() {
            m.variants.clear();
        }
    }
    let disc = media_new
        .iter()
        .find(|m| m.kind == Some(uni_assets_extractor::Kind::DiscImage))
        .map(|m| m.id.clone());
    let set = mf::Set {
        id: pipeline::set_id(copy.game, role),
        title: String::new(),
        alternatives: vec![mf::Alternative {
            roles: vec![mf::Role {
                role: "copy".into(),
                media: vec![outer.clone()],
                optional: false,
            }],
        }],
        mounts: match (role, disc) {
            ("dos", Some(d)) => vec![mf::Mount {
                medium: Some(d),
                ..Default::default()
            }],
            ("dos", None) => vec![mf::Mount {
                medium: Some(outer.clone()),
                ..Default::default()
            }],
            _ => vec![],
        },
    };
    let file = gamedata.join(pipeline::LOCAL_MANIFEST);
    let mut local = match fs::read_to_string(&file) {
        Ok(t) => Mf::from_toml(&t).with_context(|| file.display().to_string())?,
        Err(_) => Mf::default(),
    };
    let new_ids: Vec<String> = media_new.iter().map(|m| m.id.clone()).collect();
    local.media.retain(|m| !new_ids.contains(&m.id));
    local.media.extend(media_new);
    match local.sets.iter_mut().find(|s| s.id == set.id) {
        Some(s) => {
            let r = &mut s.alternatives[0].roles[0];
            if !r.media.contains(&outer) {
                r.media.push(outer.clone());
            }
            for m in set.mounts {
                if !s.mounts.contains(&m) {
                    s.mounts.push(m);
                }
            }
        }
        None => local.sets.push(set),
    }
    let header = "# Copies accepted by the player at their own risk (ll-import accept): not known\n\
                  # copies of Lighterlands' manifest. Delete an entry, or this file, to stop using one.\n\n";
    fs::write(&file, format!("{header}{}", local.to_toml()))
        .with_context(|| file.display().to_string())?;
    let survey = pipeline::Survey::new(&gamedata)?;
    match survey.filled(copy.game, role) {
        Some(f) if f.id.contains("local-") => println!(
            "{}: accepted as {} {role} ({}), recorded in {}",
            path.display(),
            copy.game,
            copy.id,
            file.display()
        ),
        Some(f) => println!(
            "{}: recorded in {}, but {} {role} is filled by the known copy {} first",
            path.display(),
            file.display(),
            copy.game,
            f.title
        ),
        None => bail!(
            "{}: recorded, but it still doesn't fill {} {role}",
            path.display(),
            copy.game
        ),
    }
    Ok(())
}
