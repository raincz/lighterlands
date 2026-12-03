//! Huffman tile archives (`wallsc.huf`, `floorsc.huf`). See `docs/levels.md`.

use crate::{Error, Result, be16, be32};

/// A parsed archive; entries decode on demand.
pub struct HufArchive<'a> {
    data: &'a [u8],
    entries: Vec<(u32, u32)>,
    root: usize,
    base: usize,
}

impl<'a> HufArchive<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let n = be16(data, 0)? as usize;
        let entries = (0..n)
            .map(|i| Ok((be32(data, 2 + 8 * i)?, be32(data, 6 + 8 * i)?)))
            .collect::<Result<Vec<_>>>()?;
        let hdr = 2 + 8 * n;
        let root = hdr + be16(data, hdr)? as usize;
        Ok(Self {
            data,
            entries,
            root,
            base: hdr + 2,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Decoded size of entry `i` in bytes (2 pixels per byte).
    pub fn size(&self, i: usize) -> usize {
        self.entries[i].1 as usize
    }

    /// Decode entry `i` to raw chunky-4bpp bytes.
    pub fn decode(&self, i: usize) -> Result<Vec<u8>> {
        let (pos, size) = *self
            .entries
            .get(i)
            .ok_or(Error::Corrupt("huf: no such entry"))?;
        let mut bit = (pos as usize >> 4) * 8 + (pos as usize & 15);
        let mut out = Vec::with_capacity(size as usize);
        let mut node = self.root;
        let word = |o: usize| be16(self.data, o).map(|v| v as i16);
        while out.len() < size as usize {
            let byte = *self
                .data
                .get(bit >> 3)
                .ok_or(Error::Truncated("huf: bitstream past end"))?;
            let b = (byte >> (7 - (bit & 7))) & 1;
            bit += 1;
            let v = if b == 1 { word(node)? } else { word(node + 2)? };
            if v < 0 {
                out.push(v as u8);
                node = self.root;
            } else {
                node = self.base + v as usize;
            }
        }
        Ok(out)
    }

    /// Decode entry `i` to one palette index per pixel (`width` pixels per row).
    pub fn decode_pixels(&self, i: usize) -> Result<Vec<u8>> {
        Ok(self
            .decode(i)?
            .iter()
            .flat_map(|b| [b >> 4, b & 15])
            .collect())
    }
}
