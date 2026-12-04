//! Atari ST disk images (`.st`: raw sectors, 10 per track, each track's side 0 then side 1).
//! See docs/sources.md.
//!
//! The data disk carries the Amiga data disk's file table and files (byte-identical in the
//! dumps we know), with the `DOS2` tag zeroed and another block order: the ST loader fills
//! side 0 of every track first, then side 1.

use crate::{Error, Result, amiga};

const SECTOR: usize = 512;
const PER_TRACK: usize = 10;
const TRACKS: usize = 80;

/// Image sector holding loader block `b`.
fn sector(b: usize) -> usize {
    let (side, b) = if b < TRACKS * PER_TRACK {
        (0, b)
    } else {
        (1, b - TRACKS * PER_TRACK)
    };
    (b / PER_TRACK) * 2 * PER_TRACK + side * PER_TRACK + b % PER_TRACK
}

/// Whether an `.st` image is a data disk: the file table's end word and `MK` tag at the Amiga
/// offsets, and a first entry named `llist.obj`.
pub fn is_data_disk(st: &[u8]) -> bool {
    st.len() >= TRACKS * 2 * PER_TRACK * SECTOR
        && st.get(0x0e..0x10) == Some(b"MK")
        && st.get(0x10..0x19) == Some(b"llist.obj")
}

/// The data disk rearranged into Amiga block order with its `DOS2` tag restored, so that
/// `amiga::dos2_entries` and `Dos2Entry::data` read it.
pub fn data_disk_as_adf(st: &[u8]) -> Result<Vec<u8>> {
    if !is_data_disk(st) {
        return Err(Error::Corrupt("not a Shadowlands Atari ST data disk"));
    }
    let blocks = amiga::ADF_SIZE / SECTOR;
    let mut out = vec![0u8; amiga::ADF_SIZE];
    for b in 0..blocks.min(TRACKS * 2 * PER_TRACK) {
        let s = sector(b) * SECTOR;
        if let Some(src) = st.get(s..s + SECTOR) {
            out[b * SECTOR..(b + 1) * SECTOR].copy_from_slice(src);
        }
    }
    out[..4].copy_from_slice(b"DOS2");
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sector_order() {
        // side 0 of tracks 0..79 first, then side 1
        assert_eq!(super::sector(14), 24);
        assert_eq!(super::sector(472), 942);
        assert_eq!(super::sector(801), 11);
        assert_eq!(super::sector(841), 91);
    }
}
