//! Shadoworlds `.BLK` archives (`G.BLK`, `I.BLK`, `M.BLK`, `T.BLK`): a table of little-endian
//! u32 offsets, the first of which is the table's own length; each entry runs to the next
//! offset, the last to the end of the file. Entries may be Pack-Ice packed.

use crate::{Error, Result};

/// The entries of a `.BLK` archive, in order (empty entries included).
pub fn entries(d: &[u8]) -> Result<Vec<&[u8]>> {
    let le = |i: usize| -> Result<usize> {
        d.get(i * 4..i * 4 + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
            .ok_or(Error::Truncated("BLK offset table"))
    };
    let first = le(0)?;
    if first == 0 || first % 4 != 0 || first > d.len() {
        return Err(Error::BadMagic {
            expected: "BLK offset table",
        });
    }
    let n = first / 4;
    let mut offs = (0..n).map(le).collect::<Result<Vec<_>>>()?;
    offs.push(d.len());
    if offs.windows(2).any(|w| w[0] > w[1]) {
        return Err(Error::Corrupt("BLK offsets out of order"));
    }
    Ok(offs.windows(2).map(|w| &d[w[0]..w[1]]).collect())
}
