//! Retail media → decoded files in memory. Every reader returns a [`Medium`]: the files it
//! holds, by name, unpacked (Pack-Ice, ByteKiller), plus what it is. Used by the automated
//! bake (`pipeline`) and by the exploration tool `ll-import extract`, which writes them out.

use anyhow::{Context, Result, bail};
use ll_formats::{amiga, atari, blk, bytekiller, cdimage, ice};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn sha(d: &[u8]) -> String {
    Sha256::digest(d)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Decompress if the file is in a known packed format; otherwise return it unchanged.
/// Returns the data, the codec and a note when decoding failed.
pub fn unpack(name: &str, stored: &[u8]) -> (Vec<u8>, &'static str, Option<String>) {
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

/// One decoded file of a medium.
pub struct File {
    pub data: Vec<u8>,
    pub codec: &'static str,
    pub stored_size: usize,
    pub note: Option<String>,
}

/// The files of one medium, by path as the medium names them (`GRA/MMAP001.CRU`,
/// `mmap001.pak`, `G/14.bin`). Lookups ignore case.
#[derive(Default)]
pub struct Files {
    map: BTreeMap<String, File>,
}

impl Files {
    fn insert(&mut self, name: String, stored: Vec<u8>) {
        let (data, codec, note) = unpack(&name, &stored);
        self.map.insert(
            name,
            File {
                data,
                codec,
                stored_size: stored.len(),
                note,
            },
        );
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &File)> {
        self.map.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// A file by its full path, any case.
    pub fn get(&self, path: &str) -> Option<&[u8]> {
        self.map
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(path))
            .map(|(_, f)| f.data.as_slice())
    }

    /// A file by base name, in any directory, any case. `stem_only` ignores the extension
    /// (maps are `.pak` on the Amiga, `.CRU` on DOS).
    pub fn find(&self, name: &str, stem_only: bool) -> Option<&[u8]> {
        self.map
            .iter()
            .find(|(k, _)| {
                let base = k.rsplit('/').next().unwrap_or(k);
                let key = if stem_only {
                    base.split('.').next().unwrap_or("")
                } else {
                    base
                };
                key.eq_ignore_ascii_case(name)
            })
            .map(|(_, f)| f.data.as_slice())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Program,
    Data,
    /// A DOS copy: program and data together.
    Install,
}

/// One retail medium, read.
pub struct Medium {
    /// Content id, the same for every dump of the same release (`amiga-data-47589f96`).
    pub id: String,
    pub game: &'static str,
    pub platform: &'static str,
    pub kind: Kind,
    pub files: Files,
}

fn short(h: &str) -> &str {
    &h[..8]
}

/// Content ids of data sets known to be pristine or flawed. Anything else bakes with a warning.
pub fn known_dump(id: &str) -> Option<(bool, &'static str)> {
    Some(match id {
        "amiga-data-47589f96" => (
            true,
            "the pristine Shadowlands data set (Amiga SKR, Atari ST Cynix)",
        ),
        "amiga-data-92d93cce" => (
            false,
            "Amiga VF data disk: a played game's state (doors toggled, items gone), not the pristine data",
        ),
        "sw-amiga-data-39bf8b2b" => (true, "Shadoworlds Amiga data disk (M5 original)"),
        "amiga-prog-4c42ea3d" => (true, "Shadowlands Amiga program, SKR"),
        "amiga-prog-b1df4d90" => (true, "Shadowlands Amiga program, VF"),
        "amiga-prog-0d3340e0" => (true, "Shadowlands Amiga program, VF with AGA patches"),
        "sw-amiga-prog-c560ce7c" => (true, "Shadoworlds Amiga program (M5 original)"),
        "dos-781cdbb1" => (true, "Shadowlands DOS"),
        "sw-dos-5c7f8342" => (true, "Shadoworlds DOS CD (GOG)"),
        _ => return None,
    })
}

/// A data disk's content id: its file names and live contents (dumps differ in slack).
fn data_id(prefix: &str, files: &[(String, Vec<u8>)]) -> Result<String> {
    let mut h = Sha256::new();
    for (n, d) in files {
        // only the live part of map slots counts
        let live = if bytekiller::looks_packed(d) {
            &d[..bytekiller::packed_len(d)?]
        } else {
            &d[..]
        };
        h.update(n.as_bytes());
        h.update(live);
    }
    Ok(format!(
        "{prefix}amiga-data-{}",
        short(&format!("{:x}", h.finalize()))
    ))
}

fn game_of(sw: bool) -> (&'static str, &'static str) {
    if sw {
        ("sw-", "shadoworlds")
    } else {
        ("", "shadowlands")
    }
}

fn data_disk(platform: &'static str, adf: &[u8]) -> Result<Medium> {
    let mut raw = Vec::new();
    for e in amiga::dos2_entries(adf)? {
        raw.push((e.name.clone(), e.data(adf)?.to_vec()));
    }
    // Shadoworlds' data disk has the same layout, with its own type modules
    let (prefix, game) = game_of(raw.iter().any(|(n, _)| amiga::is_shadoworlds(n.as_bytes())));
    let id = data_id(prefix, &raw)?;
    let mut files = Files::default();
    for (n, d) in raw {
        files.insert(n, d);
    }
    Ok(Medium {
        id,
        game,
        platform,
        kind: Kind::Data,
        files,
    })
}

/// An Amiga disk image: a program disk (`title.bin`, `main.bin`) or a data disk.
pub fn amiga_disk(adf: &[u8]) -> Result<Medium> {
    match amiga::identify(adf) {
        Some(amiga::DiskKind::Data) => data_disk("amiga", adf),
        Some(amiga::DiskKind::Program) => {
            let p = amiga::program_disk(adf)?;
            let (prefix, game) = game_of(amiga::is_shadoworlds(&p.main));
            let id = format!("{prefix}amiga-prog-{}", short(&sha(&p.main)));
            let mut files = Files::default();
            files.insert("title.bin".into(), p.title);
            files.insert("main.bin".into(), p.main);
            if let Some(intro) = p.intro {
                files.insert("intro.anim".into(), intro);
            }
            Ok(Medium {
                id,
                game,
                platform: "amiga",
                kind: Kind::Program,
                files,
            })
        }
        None => bail!("not a recognised Shadowlands or Shadoworlds Amiga disk"),
    }
}

/// An Atari ST disk image. Only the data disk is read (its files equal the Amiga data disk's);
/// the program disk isn't supported yet.
pub fn atari_disk(st: &[u8]) -> Result<Medium> {
    if atari::is_data_disk(st) {
        let mut m = data_disk("atari", &atari::data_disk_as_adf(st)?)?;
        m.platform = "atari";
        return Ok(m);
    }
    bail!("not an Atari ST data disk (ST program disks aren't supported yet)")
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

fn has_file(dir: &Path, name: &str) -> bool {
    fs::read_dir(dir).is_ok_and(|rd| {
        rd.flatten()
            .any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
    })
}

/// A DOS copy in a directory: Shadowlands (`MAIN.EXE`, `GRA/`, `TYPES/` …) or Shadoworlds
/// (`SW.EXE` and the four `.BLK` archives).
pub fn dos_dir(dir: &Path) -> Result<Medium> {
    if has_file(dir, "SW.EXE") {
        let mut names = BTreeMap::new();
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            if p.is_file() {
                names.insert(
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_ascii_uppercase(),
                    p,
                );
            }
        }
        return shadoworlds(|n| names.get(n).and_then(|p| fs::read(p).ok()));
    }
    let mut raw = Vec::new();
    walk(dir, Path::new(""), &mut raw)?;
    let main = raw.iter().find(|(n, _)| n == "MAIN.EXE").with_context(|| {
        format!(
            "{}: neither MAIN.EXE nor SW.EXE: not a DOS copy",
            dir.display()
        )
    })?;
    let id = format!("dos-{}", short(&sha(&main.1)));
    let mut files = Files::default();
    for (n, d) in raw {
        files.insert(n, d);
    }
    Ok(Medium {
        id,
        game: "shadowlands",
        platform: "dos",
        kind: Kind::Install,
        files,
    })
}

/// Shadoworlds' data files: the program and its four archives (the CD's root; its `WORLDS*`
/// directories hold identical copies, a mastering quirk).
pub const SW_FILES: [&str; 5] = ["SW.EXE", "G.BLK", "I.BLK", "M.BLK", "T.BLK"];

/// Shadoworlds DOS from its data files (by upper-case name): `SW.EXE` as is, and every
/// non-empty `.BLK` entry as `<archive>/NN.bin` (`G.BLK` entry 14 → `G/14.bin`), unpacked.
pub fn shadoworlds(mut get: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<Medium> {
    let exe = get("SW.EXE").context("no SW.EXE: not a Shadoworlds copy")?;
    let id = format!("sw-dos-{}", short(&sha(&exe)));
    let mut files = Files::default();
    files.insert("SW.EXE".into(), exe);
    for name in &SW_FILES[1..] {
        let d = get(name).with_context(|| format!("no {name}: incomplete Shadoworlds copy"))?;
        let stem = name.trim_end_matches(".BLK");
        for (i, e) in blk::entries(&d)
            .with_context(|| name.to_string())?
            .into_iter()
            .enumerate()
        {
            if !e.is_empty() {
                files.insert(format!("{stem}/{i:02}.bin"), e.to_vec());
            }
        }
    }
    Ok(Medium {
        id,
        game: "shadoworlds",
        platform: "dos",
        kind: Kind::Install,
        files,
    })
}

/// The Shadoworlds data files (`SW_FILES`) on a CD image (raw or cooked ISO 9660).
pub fn sw_cd_files(img: &[u8]) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let cd = cdimage::CdImage::parse(img).context("reading the CD image")?;
    SW_FILES
        .iter()
        .map(|n| Ok((*n, cd.read(n).with_context(|| format!("no {n} on the CD"))?)))
        .collect()
}

/// The CD image inside GOG's Shadoworlds installer, unpacked in process.
pub fn gog_cd_image(installer: &[u8]) -> Result<Vec<u8>> {
    let inst = crate::gog::Installer::parse(installer)?;
    let img = inst
        .paths()
        .find(|p| {
            let l = p.to_ascii_lowercase();
            l.ends_with(".img") || l.ends_with(".iso") || l.ends_with(".bin")
        })
        .map(str::to_owned)
        .context("no CD image in this installer: not a Shadoworlds installer")?;
    inst.read(&img)
}
