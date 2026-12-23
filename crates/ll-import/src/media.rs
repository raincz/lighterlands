//! The games' own formats on the player's copies → decoded files in memory. Every reader
//! returns a [`Medium`]: the files it holds, by name, unpacked (Pack-Ice, ByteKiller), plus
//! what it is. Which copy is which, and getting at its bytes (a disk image, a folder, the CD
//! inside GOG's installer) is the `uni_assets_extractor` crate's (`pipeline`); this module
//! reads what the games made: their disk layouts (`DOS2` on the Amiga, the Atari's block
//! order), the program disk's loader, Shadoworlds' `.BLK` archives. Used by the bake
//! (`pipeline`) and by the exploration tool `ll-import extract`, which writes them out.

use anyhow::{Context, Result, bail};
use ll_formats::{amiga, atari, blk, bytekiller, ice};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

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
    /// Content id, the same for every dump of the same data (`amiga-data-47589f96`): a stable
    /// name for the data (`ll-import extract`'s folders, provenance), and how the bake tells
    /// the program builds apart (the font's offset). Which copies are good is the manifest's
    /// (`media.toml`), not this.
    pub id: String,
    pub game: &'static str,
    pub platform: &'static str,
    pub kind: Kind,
    pub files: Files,
}

fn short(h: &str) -> &str {
    &h[..8]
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

/// A DOS copy from its files (path, upper case, and bytes): Shadowlands (`MAIN.EXE`, `GRA/`,
/// `TYPES/` …) or Shadoworlds (`SW.EXE` and the four `.BLK` archives).
pub fn dos_files(raw: Vec<(String, Vec<u8>)>) -> Result<Medium> {
    if raw.iter().any(|(n, _)| n == "SW.EXE") {
        return shadoworlds(|n| raw.iter().find(|(f, _)| f == n).map(|(_, d)| d.clone()));
    }
    let main = raw
        .iter()
        .find(|(n, _)| n == "MAIN.EXE")
        .context("neither MAIN.EXE nor SW.EXE: not a DOS copy")?;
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

/// Any copy of either game, as the `uni_assets_extractor` crate opened it, decoded: an Amiga
/// or Atari ST disk from its raw image, a DOS folder from its files, Shadoworlds from its CD
/// image or the GOG installer holding one. For exploring (`ll-import extract`) and for the
/// player's own copies (`ll-import accept`); the bake goes through the manifest's sets.
pub fn read_copy(m: &uni_assets_extractor::Medium) -> Result<Medium> {
    use uni_assets_extractor::Kind as K;
    match m.kind() {
        K::AmigaDisk => amiga_disk(
            m.disk_image()
                .context("an Amiga disk with AmigaDOS files, not a game disk")?,
        ),
        K::FloppyDisk => atari_disk(
            m.disk_image()
                .context("a floppy with FAT files, not a game disk")?,
        ),
        K::Folder => {
            let mut raw = Vec::new();
            for e in m.entries() {
                raw.push((e.path.to_ascii_uppercase(), m.read(&e.path)?));
            }
            dos_files(raw)
        }
        K::DiscImage => shadoworlds(|n| m.read(n).ok()),
        K::GogInstaller | K::InnoInstaller => {
            let disc = m
                .nested()
                .find_map(|(_, r)| r.ok().filter(|d| d.kind() == K::DiscImage))
                .context("no CD image in this installer: not Shadoworlds")?;
            shadoworlds(|n| disc.read(n).ok())
        }
    }
}
