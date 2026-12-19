//! The XOR-delta animations ("FLICKERS", docs/assets.md): Shadowlands' ending (`end.dat`),
//! and in Shadoworlds its ending (`end.dat` = DOS `G.BLK` 30+31), the Krisalis logo
//! (`I.BLK` 1) and the story intro (`I.BLK` 4+5). Transcribed from the Shadowlands Amiga
//! player (`$16152`; its frame decoder `$16210`, the placement `$1631C`, the palette
//! `$16358`), after `tools/endanim.py`.
//!
//! Layout: a 0x80-byte header (`fe db`, the frame count as a big-endian word at +6), then
//! at +0x80 one big-endian long per frame: its offset from the file's start. Each frame
//! starts with its own 0x80-byte header (16 ST palette words at +4, the name `FLICKERS.0`,
//! the changed rectangle's x, y, width, height as words at +0x36, a key-frame flag at +0x3E:
//! byte bit 0 clear, the screen is cleared first), then its data: the
//! rectangle's words, column by column (16 pixels wide, top to bottom), plane by plane, as
//! runs: a word n, then with bit 15 set `n & 0x7fff` literal words, else one word repeated n
//! times. Each word is shifted into place and XORed into the screen (the previous frame).

use crate::{Error, Result};

use crate::st::{self, Rgb};

/// The screen size the animations are drawn on.
pub const W: usize = 320;
pub const H: usize = 200;

/// One frame as shown: the whole screen after it, in its own palette.
pub struct Frame {
    /// Colour indices, `W` × `H`, row-major.
    pub pixels: Vec<u8>,
    /// The frame's palette (16 colours).
    pub palette: Vec<Rgb>,
    /// The rectangle it changed: x, y, width, height (pixels).
    pub rect: (u16, u16, u16, u16),
}

fn word(d: &[u8], at: usize) -> Result<u16> {
    d.get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or(Error::Truncated("animation"))
}

/// Is `d` one of these animations (its `fe db` magic)?
pub fn is_flicker(d: &[u8]) -> bool {
    d.len() > 0x84 && d[0] == 0xfe && d[1] == 0xdb
}

/// Where the next word of a frame's data goes.
struct Cursor {
    base: usize,
    shift: u32,
    cols: usize,
    rows: usize,
    plane: usize,
    col: usize,
    row: usize,
}

impl Cursor {
    /// XOR word `v` into place and move on (down the column, then the next column, then the
    /// next plane); false once all four planes are done.
    fn put(&mut self, v: u16, planes: &mut [Vec<u8>]) -> Result<bool> {
        let a = self.base + self.col * 2 + self.row * (W / 8);
        let dst = planes[self.plane]
            .get_mut(a..a + 4)
            .ok_or(Error::Corrupt("animation: rectangle off the screen"))?;
        let cur = u32::from_be_bytes([dst[0], dst[1], dst[2], dst[3]]) ^ ((v as u32) << self.shift);
        dst.copy_from_slice(&cur.to_be_bytes());
        self.row += 1;
        if self.row == self.rows {
            self.row = 0;
            self.col += 1;
            if self.col == self.cols {
                self.col = 0;
                self.plane += 1;
            }
        }
        Ok(self.plane < 4)
    }
}

/// Every frame of the animation `d`, in order.
pub fn decode(d: &[u8]) -> Result<Vec<Frame>> {
    if !is_flicker(d) {
        return Err(Error::BadMagic {
            expected: "fe db (XOR-delta animation)",
        });
    }
    let n = word(d, 6)? as usize;
    // the screen's four planes, 40 bytes a row, with slack for the last long write
    const ROW: usize = W / 8;
    let mut planes = vec![vec![0u8; ROW * H + 8]; 4];
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let at = 0x80 + 4 * k;
        let off = d
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .ok_or(Error::Truncated("animation frame table"))?;
        let head = d
            .get(off..off + 0x80)
            .ok_or(Error::Truncated("animation frame"))?;
        let palette = st::palette(&head[4..36], 16);
        let (x, y, w, h) = (
            word(head, 0x36)?,
            word(head, 0x38)?,
            word(head, 0x3a)?,
            word(head, 0x3c)?,
        );
        // a key frame (header byte +$3E bit 0 clear: the high byte of the big-endian word)
        // starts from a cleared screen (assets/analysis/sw/drafts/cinematics.md,
        // Reproduction notes): Shadoworlds' story at each scene change (0, 14, 31, 54, 60,
        // 61), its ending at 14 frames; in Shadowlands' ending only frame 0
        if head[0x3e] & 1 == 0 {
            for p in planes.iter_mut() {
                p.fill(0);
            }
        }
        let cols = (w as usize).div_ceil(16);
        let rows = h as usize;
        // `$1631C`: the shift into the long at the column's word (15 − x mod 16)
        let shift = 15 - (x as u32 & 15);
        let base = (x as usize >> 4) * 2 + y as usize * ROW;
        let mut p = off + 0x80;
        let mut at = Cursor {
            base,
            shift,
            cols,
            rows,
            plane: 0,
            col: 0,
            row: 0,
        };
        if cols > 0 && rows > 0 {
            'runs: while at.plane < 4 {
                let n = word(d, p)?;
                p += 2;
                if n & 0x8000 != 0 {
                    for _ in 0..n & 0x7fff {
                        let v = word(d, p)?;
                        p += 2;
                        if !at.put(v, &mut planes)? {
                            break 'runs;
                        }
                    }
                } else {
                    let v = word(d, p)?;
                    p += 2;
                    for _ in 0..n {
                        if !at.put(v, &mut planes)? {
                            break 'runs;
                        }
                    }
                }
            }
        }
        // compose: the data sit one pixel left of the long boundary, read back at x + 1
        let mut pixels = vec![0u8; W * H];
        for yy in 0..H {
            for (pl, plane) in planes.iter().enumerate() {
                let r = &plane[yy * ROW..];
                for xx in 0..W {
                    let b = xx + 1;
                    let bit = (r[b >> 3] >> (7 - (b & 7))) & 1;
                    pixels[yy * W + xx] |= bit << pl;
                }
            }
        }
        out.push(Frame {
            pixels,
            palette,
            rect: (x, y, w, h),
        });
    }
    Ok(out)
}
