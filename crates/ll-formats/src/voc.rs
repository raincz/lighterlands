//! Shadoworlds' digitised effects (`M.BLK` entry 5): a table of little-endian u32 offsets
//! (the first is the table's length, the last the end) over Creative VOC data blocks without
//! the VOC file header (docs/sound.md).

use crate::{Error, Result};

/// One effect: unsigned 8-bit mono PCM.
#[derive(Debug, Clone)]
pub struct Clip {
    /// Hz, from the block's time constant (1,000,000 / (256 − tc)).
    pub rate: u32,
    pub data: Vec<u8>,
}

fn le32(d: &[u8], o: usize) -> Result<usize> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or(Error::Truncated("offset table"))
}

/// Parses one VOC type-1 (sound data) block.
pub fn block(b: &[u8]) -> Result<Clip> {
    if b.len() < 6 || b[0] != 1 {
        return Err(Error::Corrupt("not a VOC sound data block"));
    }
    let len = b[1] as usize | (b[2] as usize) << 8 | (b[3] as usize) << 16;
    if b[5] != 0 {
        return Err(Error::Corrupt("packed VOC data"));
    }
    let data = b.get(6..4 + len).ok_or(Error::Truncated("VOC block"))?;
    Ok(Clip {
        rate: (1_000_000.0 / (256 - b[4] as u32) as f64).round() as u32,
        data: data.to_vec(),
    })
}

/// Splits the bank into its clips. Entries that aren't sound blocks (the bank starts with a
/// 2-byte stub) come out as `None`, so indices stay the bank's own.
pub fn bank(d: &[u8]) -> Result<Vec<Option<Clip>>> {
    let table = le32(d, 0)?;
    let offs = (0..table / 4)
        .map(|i| le32(d, i * 4))
        .collect::<Result<Vec<_>>>()?;
    Ok(offs
        .windows(2)
        .map(|w| d.get(w[0]..w[1]).and_then(|b| block(b).ok()))
        .collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn bank_with_stub() {
        // table (3 offsets), a 2-byte stub, one 4-sample block at tc 0x5F
        let mut d = vec![12, 0, 0, 0, 14, 0, 0, 0, 24, 0, 0, 0, 0x4f, 0];
        d.extend([1, 6, 0, 0, 0x5f, 0, 1, 2, 3, 4]);
        let b = super::bank(&d).unwrap();
        assert!(b[0].is_none());
        let c = b[1].as_ref().unwrap();
        assert_eq!((c.rate, c.data.as_slice()), (6211, &[1u8, 2, 3, 4][..]));
    }
}
