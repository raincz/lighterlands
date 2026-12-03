//! Read-only ISO 9660 access to a CD image held in memory: "cooked" (2,048-byte sectors) or a
//! raw Mode 1 dump (2,352-byte sectors, user data at offset 16), detected by the sync pattern.

use crate::{Error, Result};
use std::collections::BTreeMap;

const COOKED: usize = 2048;
const RAW: usize = 2352;
const RAW_DATA_OFFSET: usize = 16;
const MODE1_SYNC: [u8; 12] = [
    0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

#[derive(Clone, Copy, Debug)]
struct Extent {
    lba: u32,
    size: u32,
}

pub struct CdImage<'a> {
    data: &'a [u8],
    sector_size: usize,
    data_offset: usize,
    /// Upper-case `DIR/FILE.EXT` path → extent, version suffixes stripped.
    files: BTreeMap<String, Extent>,
}

impl<'a> CdImage<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let (sector_size, data_offset) = if data.starts_with(&MODE1_SYNC) {
            (RAW, RAW_DATA_OFFSET)
        } else {
            (COOKED, 0)
        };
        let mut cd = CdImage {
            data,
            sector_size,
            data_offset,
            files: BTreeMap::new(),
        };
        // primary volume descriptor at sector 16; the root directory record at its +156
        let pvd = cd.read_sectors(16, COOKED)?;
        if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
            return Err(Error::BadMagic {
                expected: "ISO 9660 volume descriptor (CD001)",
            });
        }
        let root = DirRecord::parse(&pvd[156..]).ok_or(Error::Corrupt("bad root record"))?;
        cd.walk(&root, "", 0)?;
        Ok(cd)
    }

    /// Upper-case paths of every file in the image, sorted.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// One file by its `DIR/FILE.EXT` path (case-insensitive).
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let e = self.files.get(&path.to_ascii_uppercase())?;
        self.read_sectors(e.lba, e.size as usize).ok()
    }

    /// `len` bytes of user data starting at sector `lba`.
    fn read_sectors(&self, lba: u32, len: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        let mut s = lba as usize;
        while out.len() < len {
            let at = s * self.sector_size + self.data_offset;
            let want = (len - out.len()).min(COOKED);
            let sec = self
                .data
                .get(at..at + want)
                .ok_or(Error::Truncated("sector past the end of the image"))?;
            out.extend_from_slice(sec);
            s += 1;
        }
        Ok(out)
    }

    fn walk(&mut self, dir: &DirRecord, prefix: &str, depth: usize) -> Result<()> {
        if depth > 16 {
            return Err(Error::Corrupt("directory tree too deep"));
        }
        let data = self.read_sectors(dir.extent.lba, dir.extent.size as usize)?;
        let mut pos = 0usize;
        while pos < data.len() {
            if data[pos] == 0 {
                // records never span sectors; a zero length pads to the next one
                pos = (pos / COOKED + 1) * COOKED;
                continue;
            }
            let Some(rec) = DirRecord::parse(&data[pos..]) else {
                break;
            };
            pos += rec.len;
            if rec.name.is_empty() {
                continue; // "." and ".."
            }
            let path = if prefix.is_empty() {
                rec.name.clone()
            } else {
                format!("{prefix}/{}", rec.name)
            };
            if rec.is_dir {
                self.walk(&rec, &path, depth + 1)?;
            } else {
                self.files.insert(path, rec.extent);
            }
        }
        Ok(())
    }
}

struct DirRecord {
    len: usize,
    extent: Extent,
    is_dir: bool,
    name: String,
}

impl DirRecord {
    fn parse(raw: &[u8]) -> Option<DirRecord> {
        let len = *raw.first()? as usize;
        if len < 34 || raw.len() < len {
            return None;
        }
        let lba = u32::from_le_bytes(raw[2..6].try_into().unwrap());
        let size = u32::from_le_bytes(raw[10..14].try_into().unwrap());
        let name_len = raw[32] as usize;
        let name_raw = raw.get(33..33 + name_len)?;
        // "\0" / "\x01" are . and ..; real names drop the ";1" version and a trailing dot
        let name = if name_raw == [0] || name_raw == [1] {
            String::new()
        } else {
            String::from_utf8_lossy(name_raw)
                .split(';')
                .next()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_ascii_uppercase()
        };
        Some(DirRecord {
            len,
            extent: Extent { lba, size },
            is_dir: raw[25] & 2 != 0,
            name,
        })
    }
}
