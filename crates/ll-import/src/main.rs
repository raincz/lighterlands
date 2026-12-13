//! `ll-import`: the Lighterlands asset pipeline, from the command line. The viewer runs the
//! same bake on startup, so this is mostly for forcing a rebake and for exploring media.
//!
//! usage: ll-import bake [--game shadowlands|shadoworlds] [--force] [--tracker builtin]
//!                       [--gamedata DIR] [--out DIR]       (defaults: gamedata, assets/baked)
//!        ll-import unpack-gog <INSTALLER.exe|CD.img> <DIR>
//!            writes Shadoworlds' DOS files (SW.EXE and the .BLK archives) into DIR, e.g.
//!            gamedata/shadoworlds/dos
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
        Some("unpack-gog") => {
            let (Some(input), Some(dir)) = (args.next(), args.next()) else {
                bail!("{}", usage());
            };
            unpack_gog(Path::new(&input), Path::new(&dir))
        }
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

/// Shadoworlds' DOS files from GOG's installer or the CD image, into `dir`.
fn unpack_gog(input: &Path, dir: &Path) -> Result<()> {
    let data = fs::read(input).with_context(|| input.display().to_string())?;
    let is_exe = input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    let img = if is_exe {
        media::gog_cd_image(&data)?
    } else {
        data
    };
    fs::create_dir_all(dir)?;
    for (name, d) in media::sw_cd_files(&img)? {
        fs::write(dir.join(name), d)?;
        eprintln!("wrote {}", dir.join(name).display());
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

/// Reads one exploration input: a disk image, a DOS directory, a GOG installer or a CD image.
fn read_input(inp: &Path) -> Result<(Medium, String)> {
    if inp.is_dir() {
        let m = media::dos_dir(inp)?;
        return Ok((m, String::new()));
    }
    let d = fs::read(inp)?;
    let sha = media::sha(&d);
    let ext = inp
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let m = match ext.as_deref() {
        Some("adf") => media::amiga_disk(&d)?,
        Some("st") => media::atari_disk(&d)?,
        Some("exe") => {
            let files = media::sw_cd_files(&media::gog_cd_image(&d)?)?;
            media::shadoworlds(|n| files.iter().find(|(f, _)| *f == n).map(|(_, d)| d.clone()))?
        }
        Some("img") | Some("iso") | Some("bin") => {
            let files = media::sw_cd_files(&d)?;
            media::shadoworlds(|n| files.iter().find(|(f, _)| *f == n).map(|(_, d)| d.clone()))?
        }
        _ => bail!("unknown input type"),
    };
    Ok((m, sha))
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
