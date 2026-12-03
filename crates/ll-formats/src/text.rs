//! In-game messages (`text.dat`): signs, scrolls, shop boards. See `docs/levels.md`.
//!
//! Record: `u16 id` (from 10000), text bytes with 0x01 = line break, NUL, padded to even length.
//! The file is a fixed-size buffer; parsing stops at an id of 0 or 0xFFFF.

use crate::{Result, be16};

#[derive(Debug, Clone)]
pub struct Message {
    pub id: u16,
    /// Lines of text (the original's 0x01 separators).
    pub lines: Vec<String>,
}

pub fn messages(data: &[u8]) -> Result<Vec<Message>> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 2 < data.len() {
        let id = be16(data, p)?;
        if id == 0 || id == 0xffff {
            break;
        }
        let start = p + 2;
        let end = data[start..]
            .iter()
            .position(|&b| b == 0)
            .map_or(data.len(), |n| start + n);
        let text = String::from_utf8_lossy(&data[start..end]);
        let lines = text
            .split('\x01')
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        out.push(Message { id, lines });
        p = (end + 2) & !1;
    }
    Ok(out)
}
