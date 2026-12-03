//! `ll-import`: the Lighterlands asset pipeline.
//!
//! * `extract` (stage 1): reads original Shadowlands media (Amiga ADF images, the DOS install
//!   directory) and writes every file it contains, decompressed, plus a `manifest.json`.
//! * `bake` (stage 2): turns one extracted source into engine-ready assets (RGBA tiles, levels…).
//!
//! usage: ll-import extract --out <DIR> <INPUT>...
//!        ll-import bake <SOURCE_DIR> --out <DIR>

use anyhow::{Context, Result, bail};
use ll_formats::{amiga, bytekiller, ice};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

mod bake;

#[derive(Serialize)]
struct Manifest {
    format: u32,
    importer: &'static str,
    sources: Vec<Source>,
}

#[derive(Serialize)]
struct Source {
    id: String,
    platform: &'static str,
    kind: &'static str,
    input: String,
    input_sha256: String,
    files: Vec<FileEntry>,
}

#[derive(Serialize)]
struct FileEntry {
    name: String,
    codec: &'static str,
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
                codec,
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
            let id = format!("amiga-data-{}", short(&format!("{:x}", h.finalize())));
            let src = Source {
                id,
                platform: "amiga",
                kind: "data-disk",
                input,
                input_sha256,
                files: vec![],
            };
            out.write_source(src, files)
        }
        Some(amiga::DiskKind::Program) => {
            let p = amiga::program_disk(&adf)?;
            let id = format!("amiga-prog-{}", short(&sha(&p.main)));
            let src = Source {
                id,
                platform: "amiga",
                kind: "program-disk",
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
            "{}: not a recognised Shadowlands Amiga disk",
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
        platform: "dos",
        kind: "install-dir",
        input: dir.display().to_string(),
        input_sha256: main_sha,
        files: vec![],
    };
    out.write_source(src, files)
}

const USAGE: &str =
    "usage: ll-import extract --out <DIR> <INPUT>...   (INPUT: Amiga .adf or DOS game directory)
       ll-import bake <SOURCE_DIR> --out <DIR>      (SOURCE_DIR: one source from extract)";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("extract") => extract(args),
        Some("bake") => {
            let (mut src, mut out) = (None, None);
            while let Some(a) = args.next() {
                match a.as_str() {
                    "--out" | "-o" => {
                        out = Some(PathBuf::from(args.next().context("--out needs a value")?))
                    }
                    _ => src = Some(PathBuf::from(a)),
                }
            }
            bake::bake(&src.context(USAGE)?, &out.context(USAGE)?)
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
                    "usage: ll-import --out <DIR> <INPUT>...\n  INPUT: Amiga .adf (program or data disk) or DOS game directory"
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
        let r = if inp.is_dir() {
            import_dos(&out, inp)
        } else {
            match inp
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("adf") => import_adf(&out, inp),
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
    let m = Manifest {
        format: 1,
        importer: concat!("ll-import ", env!("CARGO_PKG_VERSION")),
        sources,
    };
    fs::write(
        out.root.join("manifest.json"),
        serde_json::to_string_pretty(&m)?,
    )?;
    Ok(())
}
