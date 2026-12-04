//! Object-type modules (`*.obj` Amiga, `TYPES/*.OVR` DOS): sprite frames plus, for some types,
//! native code. See `docs/objects.md`.
//!
//! Header fields used here (big-endian on Amiga; the DOS files store them little-endian):
//!   +0x08 u16 file size        +0x0A u16 start of pixel data
//!   +0x10/14/18/1C u16 pixel bank per facing (0 → single facing)
//!   +0x22 u16 width code (4 → 32 px, else 16 px)
//!   +0x24 2 bytes class flags, same byte order on DOS (bit 15: monster, bit 11: wall-mounted)
//!   +0x30 u16 frame count (non-directional)
//!   +0x44 frame table: { u16 offset; s16 x_off; s16 y_off; u16 height } (offset 0xFFFF = none)
//!         or, for modules with facings, 4 × u16 table offsets (relative to +0x44, first = 8).
//! Pixel rows: 4 planes, each `width/16` big-endian words, plane-major. Colour 0 = transparent.

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian {
    Big,
    Little,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub x_off: i16,
    pub y_off: i16,
    pub width: usize,
    pub height: usize,
    /// One palette index per pixel.
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Module {
    /// One image set per distinct pixel bank: `facings[facing_map[dir]][frame]`.
    pub facings: Vec<Vec<Option<Frame>>>,
    /// Record direction (+0x08 & 7) → index into `facings`.
    pub facing_map: [usize; 8],
    /// Footprint half-extents in position units: (x from +0x20, y from +0x1E). Swapped when
    /// the record's direction has bit 1 set (`$9860`, teleporter/pit overlap tests).
    pub extent: (u16, u16),
    /// Class flag bytes +0x24/+0x25 as a big-endian word (the same bytes on DOS and Amiga).
    /// Bit 15 (byte +0x24 bit 7): monster. Bit 11 (byte +0x24 bit 3): wall-mounted; the
    /// engine recomputes such objects' "don't draw" state bit every frame.
    pub class: u16,
}

struct R<'a> {
    d: &'a [u8],
    e: Endian,
}

impl R<'_> {
    fn u16(&self, o: usize) -> Result<u16> {
        let b = self
            .d
            .get(o..o + 2)
            .ok_or(Error::Truncated("module header"))?;
        Ok(match self.e {
            Endian::Big => u16::from_be_bytes([b[0], b[1]]),
            Endian::Little => u16::from_le_bytes([b[0], b[1]]),
        })
    }
}

/// Header words are byte-swapped on DOS; pixel data is identical.
pub fn detect_endian(d: &[u8]) -> Endian {
    let be = u16::from_be_bytes([d[8], d[9]]) as usize;
    if be == d.len() {
        Endian::Big
    } else {
        Endian::Little
    }
}

pub fn parse(d: &[u8]) -> Result<Module> {
    if d.len() < 0x4c {
        return Err(Error::Truncated("module too small"));
    }
    let r = R {
        d,
        e: detect_endian(d),
    };
    let end = (r.u16(0x08)? as usize).min(d.len());
    let hdr = r.u16(0x0a)? as usize;
    let width = if r.u16(0x22)? == 4 { 32 } else { 16 };
    // Pixel bank per 8-way direction (record +0x08): header word +0x0E + 2·dir (`$D76E`).
    let mut banks = [0usize; 8];
    for (f, b) in banks.iter_mut().enumerate() {
        *b = r.u16(0x0e + 2 * f)? as usize;
    }
    // Frames whose offset is beyond the first bank are shared by all directions (monsters).
    let stride = banks.iter().copied().filter(|&b| b > 0).min().unwrap_or(0);
    // The frame table runs up to the first handler entry point or the pixel data; the count
    // word at +0x30 is not authoritative (tsdoor: count 8, 16 entries).
    let mut table_end = hdr;
    for h in [0x02usize, 0x06, 0x0c] {
        let v = r.u16(h)? as usize;
        if v > 0x44 && v < table_end {
            table_end = v;
        }
    }
    let use_h = r.u16(0x04)? as i16;
    if use_h < 0 && (-(use_h as i32)) as usize > 0x44 && ((-(use_h as i32)) as usize) < table_end {
        table_end = (-(use_h as i32)) as usize;
    }
    // Per-facing frame tables: +0x44 starts with 4 offsets (the first is always 8). A plain
    // frame table starts with a pixel offset instead. (+0x24 bit 15 marks monsters, but not
    // every monster has facings.)
    let dir_words: Vec<usize> = (0..4)
        .map(|i| r.u16(0x44 + 2 * i).map(|v| v as usize))
        .collect::<Result<_>>()?;
    let directional = dir_words[0] == 8
        && dir_words
            .iter()
            .all(|&w| w % 8 == 0 && w >= 8 && 0x44 + w < hdr);

    let frame_at = |entry: usize, bank: usize| -> Result<Option<Frame>> {
        let off = r.u16(entry)? as usize;
        let x_off = r.u16(entry + 2)? as i16;
        let y_off = r.u16(entry + 4)? as i16;
        // A negative height marks a 32-pixel-wide frame in a 16-wide module (Shadoworlds:
        // wide poses such as a raised gun).
        let h = r.u16(entry + 6)? as i16;
        let (width, height) = if h < 0 {
            (32, (-(h as i32)) as usize)
        } else {
            (width, h as usize)
        };
        let row = width / 8 * 4;
        if off == 0xffff || height == 0 || height > 200 {
            return Ok(None);
        }
        let base = hdr + off + if stride != 0 && off < stride { bank } else { 0 };
        let Some(src) = d
            .get(base..base + height * row)
            .filter(|_| base + height * row <= end)
        else {
            return Ok(None);
        };
        let wpp = width / 16;
        let mut pixels = vec![0u8; width * height];
        for y in 0..height {
            for p in 0..4 {
                for w in 0..wpp {
                    let o = (y * 4 + p) * wpp * 2 + w * 2;
                    let word = u16::from_be_bytes([src[o], src[o + 1]]);
                    for b in 0..16 {
                        pixels[y * width + w * 16 + b] |= (((word >> (15 - b)) & 1) as u8) << p;
                    }
                }
            }
        }
        Ok(Some(Frame {
            x_off,
            y_off,
            width,
            height,
            pixels,
        }))
    };

    // Monsters also switch frame table per direction pair: +0x44 holds 4 table offsets.
    let dir_tables: Vec<usize> = if directional {
        (0..4)
            .map(|i| r.u16(0x44 + 2 * i).map(|v| v as usize))
            .collect::<Result<_>>()?
    } else {
        vec![0; 4]
    };
    let span = dir_tables
        .iter()
        .filter(|&&x| x > dir_tables[0])
        .min()
        .map_or(8, |&n| n - dir_tables[0]);
    // One image set per distinct (bank, frame table); `facing_map[dir]` picks it.
    let key = |f: usize| (banks[f], dir_tables[f >> 1]);
    let mut unique: Vec<(usize, usize)> = Vec::new();
    let mut facing_map = [0usize; 8];
    for (f, slot) in facing_map.iter_mut().enumerate() {
        let k = key(f);
        *slot = unique.iter().position(|&u| u == k).unwrap_or_else(|| {
            unique.push(k);
            unique.len() - 1
        });
    }
    let mut facings = Vec::new();
    for &(bank, table) in &unique {
        let fr = if directional {
            (0..span / 8)
                .map(|i| frame_at(0x44 + table + 8 * i, bank))
                .collect::<Result<_>>()?
        } else {
            let n = table_end.saturating_sub(0x44) / 8;
            (0..n)
                .map(|i| frame_at(0x44 + 8 * i, bank))
                .collect::<Result<_>>()?
        };
        facings.push(fr);
    }
    let extent = (r.u16(0x20)?, r.u16(0x1e)?);
    Ok(Module {
        facings,
        facing_map,
        extent,
        // two flag bytes, copied as-is on DOS (not byte-swapped like the other header words)
        class: u16::from_be_bytes([d[0x24], d[0x25]]),
    })
}

/// Object type names by type id (engine constant; type 0 is the player party).
/// Amiga module file: `<name>.obj`; DOS: first 8 characters, upper case, `.OVR`.
pub const TYPE_NAMES: [&str; 62] = [
    "tplayer", "ttorch", "tchest", "tdoor", "tkey", "tstairs", "tlever", "tcolumn", "tbrick",
    "tlock", "ttable", "tsword", "tbones", "texit", "tsign", "tbook", "tscroll", "tfireb",
    "tlswitch", "tfswitch", "ttele", "tslot", "tcoin", "tpit", "tsdoor", "tsdoor1", "tnsdoor",
    "tfood", "tmissile", "tbow", "tflask", "monster1", "monster2", "monster3", "monster4",
    "monster5", "monster6", "monster7", "fountain", "destroy", "shield", "altar", "mine", "freeze",
    "twaterb", "tlightin", "tpcloud", "tunlock", "tnonmat", "taxe", "tdaxe", "thammer", "ttree",
    "tdagger", "tstaff", "tstick", "tmummy", "trat", "tfireman", "tvalk", "tanubis", "tlyncher",
];

/// Shadoworlds' type names by type id: Shadowlands' 62, then 20 of its own. From the Amiga
/// main program's module file table (`ttorch.obj` … `tbattery.obj`, ids 1–81; type 0 lives in
/// the program). The DOS version has no such table, but its `T.BLK` entries are the same
/// modules by id (79 of 81 decode pixel-identical; `tunlock` and `tnonmat` differ).
pub const SW_TYPE_NAMES: [&str; 82] = [
    "tplayer", "ttorch", "tchest", "tdoor", "tkey", "tstairs", "tlever", "tcolumn", "tbrick",
    "tlock", "ttable", "tsword", "tbones", "texit", "tsign", "tbook", "tscroll", "tfireb",
    "tlswitch", "tfswitch", "ttele", "tslot", "tcoin", "tpit", "tsdoor", "tsdoor1", "tnsdoor",
    "tfood", "tmissile", "tbow", "tflask", "monster1", "monster2", "monster3", "monster4",
    "monster5", "monster6", "monster7", "fountain", "destroy", "shield", "altar", "mine", "freeze",
    "twaterb", "tlightin", "tpcloud", "tunlock", "tnonmat", "taxe", "tdaxe", "thammer", "ttree",
    "tdagger", "tstaff", "tstick", "tmummy", "trat", "tfireman", "tvalk", "tanubis", "tlyncher",
    "tstrip", "tvisor", "tsoft", "tstock", "tbarrel", "tflame", "tmiss1", "tlaser", "tlaser1",
    "tflame1", "tfraz", "tfraz1", "tgrenade", "tnumbers", "twcharge", "tpipes", "teggs", "talien2",
    "talien3", "tbattery",
];

/// DOS file stem for a type name (the DOS table stores 8-byte names; `fountain` → `TFOUNT`).
pub fn dos_stem(name: &str) -> String {
    match name {
        "fountain" => "TFOUNT".into(),
        "destroy" => "TDESTROY".into(),
        "altar" => "TALTAR".into(),
        "mine" => "TMINE".into(),
        "freeze" => "TFREEZE".into(),
        n => n[..n.len().min(8)].to_ascii_uppercase(),
    }
}

/// Monster animation scripts: module `+0x02` points at a table of up to 7 word offsets
/// (relative to the table) into a bytecode; see docs/monsters.md. Returns (table offsets, bytes
/// of the script block starting at the table), or None for modules without scripts.
pub fn anim_scripts(d: &[u8]) -> Option<(Vec<u16>, Vec<u8>)> {
    let r = R {
        d,
        e: detect_endian(d),
    };
    let base = r.u16(0x02).ok()? as usize;
    if base == 0 || base >= d.len() {
        return None;
    }
    let mut offs = Vec::new();
    for i in 0..7 {
        let o = r.u16(base + 2 * i).ok()?;
        offs.push(o);
    }
    // The block runs up to the next handler entry (tick/init) or the pixel data.
    let mut end = r.u16(0x0a).ok()? as usize;
    for h in [0x06usize, 0x0c] {
        let v = r.u16(h).ok()? as usize;
        if v > base && v < end {
            end = v;
        }
    }
    Some((offs, d.get(base..end)?.to_vec()))
}
