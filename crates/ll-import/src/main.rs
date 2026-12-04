//! `ll-import`: the Lighterlands asset pipeline.
//!
//! * `extract` (stage 1): reads original Shadowlands media (Amiga ADF images, the DOS install
//!   directory) and writes every file it contains, decompressed, plus a `manifest.json`.
//! * `bake` (stage 2): turns one extracted source into engine-ready assets (RGBA tiles, levels…).
//!
//! usage: ll-import extract --out <DIR> <INPUT>...
//!        ll-import bake <SOURCE_DIR> [--out <DIR>] [--tracker builtin]   (default: <SOURCE_DIR>/../baked/<game>/<source>)

use anyhow::{Context, Result, bail};
use ll_formats::{amiga, blk, bytekiller, cdimage, ice};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

mod audio;
mod bake;
mod games;
mod gog;

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    importer: String,
    sources: Vec<Source>,
}

#[derive(Serialize, Deserialize)]
struct Source {
    id: String,
    /// Game id, as in `bake.json`.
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

fn sha(d: &[u8]) -> String {
    Sha256::digest(d)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Decompress if the file is in a known packed format; otherwise return it unchanged.
fn unpack(name: &str, stored: &[u8]) -> (Vec<u8>, &'static str, Option<String>) {
    if ice::is_ice(stored) {
        return match ice::decode(stored) {
            Ok(v) => (v, "pack-ice", None),
            Err(e) => (
                stored.to_vec(),
                "raw",
                Some(format!("pack-ice decode failed: {e}")),
            ),
        };
    }
    if name.to_ascii_lowercase().ends_with(".pak")
        && bytekiller::looks_packed(stored)
        && let Ok(v) = bytekiller::decode(stored)
    {
        return (v, "bytekiller", None);
    }
    (stored.to_vec(), "raw", None)
}

struct Out {
    root: PathBuf,
}

impl Out {
    fn write_source(&self, mut src: Source, files: Vec<(String, Vec<u8>)>) -> Result<Source> {
        let dir = self.root.join(&src.id);
        fs::create_dir_all(&dir)?;
        for (name, stored) in files {
            let (data, codec, note) = unpack(&name, &stored);
            let path = dir.join(&name);
            if let Some(p) = path.parent() {
                fs::create_dir_all(p)?;
            }
            fs::write(&path, &data).with_context(|| format!("writing {}", path.display()))?;
            src.files.push(FileEntry {
                sha256: sha(&data),
                size: data.len(),
                stored_size: stored.len(),
                name,
                codec: codec.into(),
                note,
            });
        }
        eprintln!("  -> {} ({} files)", src.id, src.files.len());
        Ok(src)
    }
}

fn short(h: &str) -> &str {
    &h[..8]
}

fn import_adf(out: &Out, path: &Path) -> Result<Source> {
    let adf = fs::read(path)?;
    let input_sha256 = sha(&adf);
    let input = path.display().to_string();
    match amiga::identify(&adf) {
        Some(amiga::DiskKind::Data) => {
            let entries = amiga::dos2_entries(&adf)?;
            let mut files = Vec::new();
            for e in &entries {
                files.push((e.name.clone(), e.data(&adf)?.to_vec()));
            }
            // Identify the data set by its content, not by the disk image (dumps differ in slack).
            let mut h = Sha256::new();
            for (n, d) in &files {
                // Only the live part of map slots counts.
                let live = if bytekiller::looks_packed(d) {
                    &d[..bytekiller::packed_len(d)?]
                } else {
                    &d[..]
                };
                h.update(n.as_bytes());
                h.update(live);
            }
            // Shadoworlds' data disk has the same layout, with its own type modules
            let sw = files
                .iter()
                .any(|(n, _)| amiga::is_shadoworlds(n.as_bytes()));
            let (prefix, game) = if sw {
                ("sw-", "shadoworlds")
            } else {
                ("", "shadowlands")
            };
            let id = format!(
                "{prefix}amiga-data-{}",
                short(&format!("{:x}", h.finalize()))
            );
            let src = Source {
                id,
                platform: "amiga".into(),
                game: game.into(),
                kind: "data-disk".into(),
                input,
                input_sha256,
                files: vec![],
            };
            out.write_source(src, files)
        }
        Some(amiga::DiskKind::Program) => {
            let p = amiga::program_disk(&adf)?;
            let (prefix, game) = if amiga::is_shadoworlds(&p.main) {
                ("sw-", "shadoworlds")
            } else {
                ("", "shadowlands")
            };
            let id = format!("{prefix}amiga-prog-{}", short(&sha(&p.main)));
            let src = Source {
                id,
                platform: "amiga".into(),
                game: game.into(),
                kind: "program-disk".into(),
                input,
                input_sha256,
                files: vec![],
            };
            out.write_source(
                src,
                vec![("title.bin".into(), p.title), ("main.bin".into(), p.main)],
            )
        }
        None => bail!(
            "{}: not a recognised Shadowlands or Shadoworlds Amiga disk",
            path.display()
        ),
    }
}

fn walk(dir: &Path, rel: &Path, acc: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    let mut ents: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    ents.sort_by_key(|e| e.file_name());
    for e in ents {
        let p = e.path();
        let r = rel.join(e.file_name());
        if p.is_dir() {
            walk(&p, &r, acc)?;
        } else {
            let name = r.to_string_lossy().replace('\\', "/").to_ascii_uppercase();
            acc.push((name, fs::read(&p)?));
        }
    }
    Ok(())
}

fn import_dos(out: &Out, dir: &Path) -> Result<Source> {
    let main = ["MAIN.EXE", "main.exe"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.exists());
    let main = main.with_context(|| {
        format!(
            "{}: no MAIN.EXE, not a Shadowlands DOS directory",
            dir.display()
        )
    })?;
    let main_sha = sha(&fs::read(&main)?);
    let mut files = Vec::new();
    walk(dir, Path::new(""), &mut files)?;
    let id = format!("dos-{}", short(&main_sha));
    let src = Source {
        id,
        platform: "dos".into(),
        game: "shadowlands".into(),
        kind: "install-dir".into(),
        input: dir.display().to_string(),
        input_sha256: main_sha,
        files: vec![],
    };
    out.write_source(src, files)
}

/// Shadoworlds' data files: the program and its four archives (the CD's root; its `WORLDS*`
/// directories hold identical copies, a mastering quirk).
const SW_FILES: [&str; 5] = ["SW.EXE", "G.BLK", "I.BLK", "M.BLK", "T.BLK"];

/// A Shadoworlds source from its data files (by name, any case): `SW.EXE` as is, and every
/// non-empty `.BLK` entry as `<archive>/NN.bin` (`G.BLK` entry 14 → `G/14.bin`), unpacked
/// like any other file.
fn import_shadoworlds(
    out: &Out,
    input: &Path,
    kind: &str,
    input_sha256: String,
    mut get: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Source> {
    let exe = get("SW.EXE").context("no SW.EXE: not a Shadoworlds copy")?;
    let mut files = vec![("SW.EXE".to_string(), exe.clone())];
    for name in &SW_FILES[1..] {
        let d = get(name).with_context(|| format!("no {name}: incomplete Shadoworlds copy"))?;
        let stem = name.trim_end_matches(".BLK");
        for (i, e) in blk::entries(&d)
            .with_context(|| name.to_string())?
            .into_iter()
            .enumerate()
        {
            if !e.is_empty() {
                files.push((format!("{stem}/{i:02}.bin"), e.to_vec()));
            }
        }
    }
    let src = Source {
        id: format!("sw-dos-{}", short(&sha(&exe))),
        game: "shadoworlds".into(),
        platform: "dos".into(),
        kind: kind.into(),
        input: input.display().to_string(),
        input_sha256,
        files: vec![],
    };
    out.write_source(src, files)
}

/// Shadoworlds from its CD image (raw or cooked ISO 9660).
fn import_sw_cd(
    out: &Out,
    input: &Path,
    kind: &str,
    img: &[u8],
    input_sha256: String,
) -> Result<Source> {
    let cd = cdimage::CdImage::parse(img).context("reading the CD image")?;
    import_shadoworlds(out, input, kind, input_sha256, |n| cd.read(n))
}

/// Shadoworlds from GOG's offline installer: its CD image, unpacked in process.
fn import_gog(out: &Out, path: &Path) -> Result<Source> {
    let data = fs::read(path)?;
    let inst = gog::Installer::parse(&data)?;
    let img = inst
        .paths()
        .find(|p| {
            let l = p.to_ascii_lowercase();
            l.ends_with(".img") || l.ends_with(".iso") || l.ends_with(".bin")
        })
        .map(str::to_owned)
        .context("no CD image in this installer: not a Shadoworlds installer")?;
    let img = inst.read(&img)?;
    import_sw_cd(out, path, "gog-installer", &img, sha(&data))
}

/// Shadoworlds from a directory holding its files (an installed copy, a CD's contents).
fn import_sw_dir(out: &Out, dir: &Path) -> Result<Source> {
    let mut names = std::collections::HashMap::new();
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_file() {
            let n = p
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_uppercase();
            names.insert(n, p);
        }
    }
    let exe_sha = names
        .get("SW.EXE")
        .map(|p| fs::read(p).map(|d| sha(&d)))
        .transpose()?;
    import_shadoworlds(out, dir, "install-dir", exe_sha.unwrap_or_default(), |n| {
        names.get(n).and_then(|p| fs::read(p).ok())
    })
}

fn has_file(dir: &Path, name: &str) -> bool {
    fs::read_dir(dir).is_ok_and(|rd| {
        rd.flatten()
            .any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
    })
}

const USAGE: &str =
    "usage: ll-import extract --out <DIR> <INPUT>...   (INPUT: see extract --help)
       ll-import bake <SOURCE_DIR> [--out <DIR>] [--tracker builtin]
                                                     (SOURCE_DIR: one source from extract;
                                                      default out: <SOURCE_DIR>/../baked/<game>/<source>)";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("extract") => extract(args),
        Some("bake") => {
            let (mut src, mut out, mut tracker) = (None, None, audio::Tracker::Builtin);
            while let Some(a) = args.next() {
                match a.as_str() {
                    "--out" | "-o" => {
                        out = Some(PathBuf::from(args.next().context("--out needs a value")?))
                    }
                    "--tracker" => {
                        tracker =
                            audio::Tracker::parse(&args.next().context("--tracker needs a value")?)?
                    }
                    _ => src = Some(PathBuf::from(a)),
                }
            }
            let src = src.context(USAGE)?;
            let game = bake::detect_game(&src)?;
            let out = match out {
                Some(o) => o,
                None => {
                    let name = src.file_name().context("source dir has no name")?;
                    let root = src.parent().unwrap_or(Path::new("."));
                    root.join("baked").join(game).join(name)
                }
            };
            bake::bake(&src, &out, tracker)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(())
        }
    }
}

fn extract(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut out_dir = None;
    let mut inputs = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" | "-o" => {
                out_dir = Some(PathBuf::from(args.next().context("--out needs a value")?))
            }
            "-h" | "--help" => {
                eprintln!(
                    "usage: ll-import extract --out <DIR> <INPUT>...
  INPUT, Shadowlands: Amiga .adf (program or data disk), DOS game directory
  INPUT, Shadoworlds: Amiga .adf (program or data disk),
                      GOG installer (setup_shadoworlds_*.exe), its CD image (.img/.iso/.bin),
                      or a directory with SW.EXE and the .BLK archives"
                );
                return Ok(());
            }
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    let out = Out {
        root: out_dir.context("missing --out <DIR>")?,
    };
    if inputs.is_empty() {
        bail!("no inputs given");
    }
    fs::create_dir_all(&out.root)?;
    let mut sources = Vec::new();
    for inp in &inputs {
        eprintln!("importing {}", inp.display());
        let r = if inp.is_dir() && has_file(inp, "SW.EXE") {
            import_sw_dir(&out, inp)
        } else if inp.is_dir() {
            import_dos(&out, inp)
        } else {
            match inp
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("adf") => import_adf(&out, inp),
                Some("exe") => import_gog(&out, inp),
                Some("img") | Some("iso") | Some("bin") => fs::read(inp)
                    .map_err(anyhow::Error::from)
                    .and_then(|d| import_sw_cd(&out, inp, "cd-image", &d, sha(&d))),
                Some("st") | Some("msa") => {
                    eprintln!(
                        "  skipped: Atari ST images are not supported yet (no ST data disk available)"
                    );
                    continue;
                }
                _ => Err(anyhow::anyhow!("unknown input type")),
            }
        };
        match r {
            Ok(s) => {
                if sources.iter().any(|x: &Source| x.id == s.id) {
                    eprintln!("  (duplicate of an already-imported source, content identical)");
                } else {
                    sources.push(s);
                }
            }
            Err(e) => eprintln!("  error: {e:#}"),
        }
    }
    // Merge with an earlier manifest in the same directory (sources of other games or
    // copies extracted separately); a source extracted again replaces its old entry.
    let mpath = out.root.join("manifest.json");
    let mut all: Vec<Source> = fs::read_to_string(&mpath)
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
