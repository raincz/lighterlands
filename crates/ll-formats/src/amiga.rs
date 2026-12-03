//! Amiga disk images (plain 901120-byte ADF, standard sectors). See `docs/sources.md`.
//!
//! * Program disk ("DOS1" bootblock): raw block ranges read by the second-stage loader.
//! * Data disk ("DOS2"): Teque's own flat file table.

use crate::{Error, Result, be16, be32};

pub const BLOCK: usize = 512;
pub const ADF_SIZE: usize = 901_120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskKind {
    Program,
    Data,
}

/// Identify a Shadowlands Amiga disk from its bootblock.
pub fn identify(adf: &[u8]) -> Option<DiskKind> {
    if adf.len() != ADF_SIZE {
        return None;
    }
    if &adf[0..4] == b"DOS2" {
        return Some(DiskKind::Data);
    }
    if &adf[0..3] == b"DOS" && find_loads(adf).iter().any(|l| l.len == MAIN_LEN) {
        return Some(DiskKind::Program);
    }
    None
}

/// One entry of the data disk's file table.
#[derive(Debug, Clone)]
pub struct Dos2Entry {
    pub name: String,
    pub flags: u8,
    pub block: u32,
    pub size: u32,
}

impl Dos2Entry {
    pub fn data<'a>(&self, adf: &'a [u8]) -> Result<&'a [u8]> {
        let s = self.block as usize * BLOCK;
        adf.get(s..s + self.size as usize)
            .ok_or(Error::Truncated("dos2: file extends past disk"))
    }
}

/// Parse the "DOS2" file table of the data disk.
pub fn dos2_entries(adf: &[u8]) -> Result<Vec<Dos2Entry>> {
    if adf.get(0..4) != Some(b"DOS2") {
        return Err(Error::BadMagic { expected: "DOS2" });
    }
    let end = be16(adf, 12)? as usize;
    let mut v = Vec::new();
    let mut off = 0x10;
    while off + 20 <= end {
        let raw = &adf[off..off + 12];
        let name = String::from_utf8_lossy(raw)
            .trim_end_matches([' ', '\0'])
            .to_string();
        let a = be32(adf, off + 12)?;
        let size = be32(adf, off + 16)?;
        v.push(Dos2Entry {
            name,
            flags: (a >> 24) as u8,
            block: a & 0x00ff_ffff,
            size,
        });
        off += 20;
    }
    Ok(v)
}

/// A read issued by the second-stage loader: `move.l #dst,d0 / move.l #len,d1 / (move.l|moveq) #blk,d2 / move.l #'DOS',d3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoaderRead {
    pub dest: u32,
    pub len: u32,
    pub block: u32,
}

pub const TITLE_LEN: u32 = 32128;
pub const MAIN_LEN: u32 = 380_000;

/// Scan the program disk's loader blocks (22..44) for disk read calls.
pub fn find_loads(adf: &[u8]) -> Vec<LoaderRead> {
    let region = &adf[..(44 * BLOCK).min(adf.len())];
    let mut v = Vec::new();
    let mut i = 0;
    while i + 18 <= region.len() {
        let r = &region[i..];
        if r[0..2] == [0x20, 0x3c] && r[6..8] == [0x22, 0x3c] {
            let dest = u32::from_be_bytes(r[2..6].try_into().unwrap());
            let len = u32::from_be_bytes(r[8..12].try_into().unwrap());
            let (block, next) = if r[12..14] == [0x24, 0x3c] {
                (u32::from_be_bytes(r[14..18].try_into().unwrap()), 18)
            } else if r[12] == 0x74 {
                (r[13] as u32, 14)
            } else {
                i += 2;
                continue;
            };
            if region.len() >= i + next + 6
                && region[i + next..i + next + 6] == [0x26, 0x3c, 0x00, 0x44, 0x4f, 0x53]
            {
                v.push(LoaderRead { dest, len, block });
            }
        }
        i += 2;
    }
    v
}

fn region(adf: &[u8], l: &LoaderRead) -> Result<Vec<u8>> {
    let s = l.block as usize * BLOCK;
    adf.get(s..s + l.len as usize)
        .map(|b| b.to_vec())
        .ok_or(Error::Truncated("loader read past disk"))
}

/// Contents of the program disk.
pub struct ProgramDisk {
    /// Title picture: 128-byte header (ST palette at +4) followed by a 320x200 ST-interleaved screen.
    pub title: Vec<u8>,
    /// Main program image, loaded and entered at `$1000`. Raw (not hunk format).
    pub main: Vec<u8>,
    pub main_load: LoaderRead,
}

pub fn program_disk(adf: &[u8]) -> Result<ProgramDisk> {
    let loads = find_loads(adf);
    let title = loads
        .iter()
        .find(|l| l.len == TITLE_LEN)
        .ok_or(Error::Corrupt("no title load found"))?;
    let main = loads
        .iter()
        .find(|l| l.len == MAIN_LEN)
        .ok_or(Error::Corrupt("no main-program load found"))?;
    Ok(ProgramDisk {
        title: region(adf, title)?,
        main: region(adf, main)?,
        main_load: *main,
    })
}
