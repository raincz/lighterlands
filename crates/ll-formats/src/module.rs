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
    /// The frame's offset lies past the direction banks (`+0x0E`), or (monsters with a frame
    /// table per direction pair) its index lies past the shortest pair's table: one pose
    /// drawn at the single facing its script sets, not one image per direction.
    pub past_banks: bool,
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
    // Frames at or past the smallest non-zero bank lie in no direction's bank.
    let first_bank = banks.iter().copied().filter(|&b| b > 0).min();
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
        // Retail always adds the facing's bank (`$D76E`), also to frames past the banks:
        // those are drawn at the one facing their script sets (tplayer's swing and handling
        // poses at facing 7, its death and cast poses at facing 0; monster deaths at 0 or 7,
        // projectile bursts at 0). At any other facing they read another bank's pixels.
        let base = hdr + bank + off;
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
            past_banks: first_bank.is_some_and(|b| off >= b),
            x_off,
            y_off,
            width,
            height,
            pixels,
        }))
    };

    // Shadoworlds' party module (`T.BLK` 0) has one frame table per facing: 8 offsets at
    // +0x44 (the first 0x10, past them), rising. Facing 0's table holds every frame (the
    // standing and walking frames, then the shared poses); the others only the standing and
    // walking ones, with their own offsets. A frame past those comes from facing 0's table,
    // read in facing 0's bank in every set: retail draws those poses only at facing 0 (the
    // scripts set it, or the gun commands clear it, `$15D50`); at another facing its draw
    // (`$F380`-`$F3B0`, the facing's table and bank) reads another facing's table entries
    // and bank, garbage, which no retail script shows.
    let face_words: Vec<usize> = (0..8)
        .map(|i| r.u16(0x44 + 2 * i).map(|v| v as usize))
        .collect::<Result<_>>()?;
    let per_facing = !directional
        && face_words[0] == 0x10
        && face_words.windows(2).all(|p| p[1] > p[0])
        && face_words.iter().all(|&w| w % 8 == 0 && 0x44 + w < hdr);
    if per_facing {
        let all = (face_words[1] - face_words[0]) / 8;
        let own = (face_words[2] - face_words[1]) / 8;
        let facings = (0..8)
            .map(|f| {
                (0..all)
                    .map(|i| {
                        let (table, bank) = if i < own {
                            (face_words[f], banks[f])
                        } else {
                            (face_words[0], banks[0])
                        };
                        frame_at(0x44 + table + 8 * i, bank)
                    })
                    .collect::<Result<_>>()
            })
            .collect::<Result<_>>()?;
        return Ok(Module {
            facings,
            facing_map: [0, 1, 2, 3, 4, 5, 6, 7],
            extent: (r.u16(0x20)?, r.u16(0x1e)?),
            class: u16::from_be_bytes([d[0x24], d[0x25]]),
        });
    }

    // Monsters also switch frame table per direction pair: +0x44 holds 4 table offsets.
    let dir_tables: Vec<usize> = if directional {
        (0..4)
            .map(|i| r.u16(0x44 + 2 * i).map(|v| v as usize))
            .collect::<Result<_>>()?
    } else {
        vec![0; 4]
    };
    // Each direction pair's table runs up to the next table, the last one up to the end of
    // the frame table. The pairs' tables can differ in length: the death poses come only in
    // the table of the pair the death script turns to (`83 7` → the 4th, e.g. the Lyncher's
    // dissolving frames 7–9, monsters.md Animation scripts). Retail's draw (`$D776`–`$D796`)
    // doesn't bound the index, so in a shorter table those frame numbers read the next
    // table's entries; no script shows them there.
    let table_len = |t: usize| -> usize {
        let next = dir_tables
            .iter()
            .copied()
            .filter(|&x| x > t)
            .min()
            .unwrap_or_else(|| table_end.saturating_sub(0x44));
        next.saturating_sub(t) / 8
    };
    // Frames past the shortest table exist in one pair only: a pose for one facing.
    let common = dir_tables.iter().map(|&t| table_len(t)).min().unwrap_or(0);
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
            (0..table_len(table))
                .map(|i| {
                    let f = frame_at(0x44 + table + 8 * i, bank)?;
                    Ok(f.map(|mut f| {
                        f.past_banks |= i >= common;
                        f
                    }))
                })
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
    // The offset table runs up to the first script (offsets count from the table): 7
    // entries for the monsters, 20 for the party's `tplayer` (combat.md, Party animation
    // scripts). Unused entries are 0.
    let mut offs: Vec<u16> = Vec::new();
    let mut first = u16::MAX;
    for i in 0..32 {
        if 2 * i as u16 >= first {
            break;
        }
        let o = r.u16(base + 2 * i).ok()?;
        if o != 0 {
            first = first.min(o);
        }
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

/// One inventory icon's size in the module: 16 rows of 4 plane words (the sprite pixel
/// layout at 16 px wide, docs/objects.md "Inventory icons").
pub const ICON_BYTES: usize = 128;
/// An icon is 16×16 pixels.
pub const ICON_SIZE: usize = 16;

/// A condition an icon handler tests (docs/objects.md, Inventory icons).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconWhen {
    /// The record's lit bit (`+0x15` bit 6): torches.
    Lit,
    /// Spent: `+0x1E` is 1 (torches, scrolls).
    Spent,
    /// The holder's magic level (ctrl `+0x3B`) is below the spell's minimum (`api $C2`):
    /// scrolls.
    Unreadable,
    /// The inventory screen is open and the item is in the hand of the member it shows
    /// (Shadowlands), or of any member (`any`, Shadoworlds): chests and books show open.
    Open { any: bool },
}

/// How an icon handler picks its icon (an index into `Icons::images`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconPick {
    Index(u8),
    /// The record's frame (`+0x0A`), masked (`and`), or less `wrap` when at least `wrap`.
    Frame {
        mask: Option<u16>,
        wrap: Option<u16>,
    },
    /// By the record's spell (`+0x29`) through the program's spell icon table (`api $C6`,
    /// Shadowlands `$13E0C`); the table isn't in the module.
    Spell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconCase {
    /// None: the default, taken when no earlier case applies.
    pub when: Option<IconWhen>,
    pub pick: IconPick,
}

/// A type's inventory icons (module `+0x04`) and the rule its handler applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icons {
    /// 16×16 palette indices each, colour 0 transparent (the blitter's mask is the OR of
    /// the four planes, `$65CC`).
    pub images: Vec<Vec<u8>>,
    /// Tested in order; the last has no condition.
    pub cases: Vec<IconCase>,
    /// The handler tests something the rule can't say (Shadoworlds' `tsword`: its holder's
    /// `+0x15` bit 4); `cases` gives its default icon.
    pub unmodelled: bool,
}

/// `pat` at `at` in `d`, `None` bytes matching anything.
fn sig_at(d: &[u8], at: usize, pat: &[Option<u8>]) -> bool {
    d.get(at..at + pat.len())
        .is_some_and(|s| s.iter().zip(pat).all(|(b, p)| p.is_none_or(|p| p == *b)))
}

/// The first offset of `pat` in `d`.
fn sig(d: &[u8], pat: &[Option<u8>]) -> Option<usize> {
    (0..d.len()).find(|&i| sig_at(d, i, pat))
}

/// A byte pattern: literals, `_` for any byte.
macro_rules! pat {
    (@ _) => { None };
    (@ $b:literal) => { Some($b) };
    ($($b:tt)*) => { &[$(pat!(@ $b)),*] };
}

/// The features of an icon handler that decide its rule, read from its code: 68000 on the
/// Amiga and ST (big-endian modules), 8086 on DOS. The handlers of both games use a handful
/// of idioms (docs/objects.md, Inventory icons), matched here by their instruction bytes.
#[derive(Default)]
struct Handler {
    base: Option<usize>,
    frame: bool,
    mask: Option<u16>,
    wrap: Option<u16>,
    added: bool,
    lit: bool,
    spent: bool,
    spell: bool,
    open: bool,
    any_hand: bool,
    holder_bit: bool,
}

fn handler_68k(code: &[u8], at: usize) -> Handler {
    let w = |i: usize| u16::from_be_bytes([code[i], code[i + 1]]);
    // lea d16(pc),a2 / a3: the first icon
    let base = sig(code, pat!(0x45 0xfa _ _))
        .or_else(|| sig(code, pat!(0x47 0xfa _ _)))
        .map(|i| (at + i + 2).wrapping_add_signed(w(i + 2) as i16 as isize));
    // move.w $a(a1),d0, then andi.w #m,d0 or cmpi.w #n,d0
    let frame = sig(code, pat!(0x30 0x29 0x00 0x0a));
    let after = |op: u8| {
        frame
            .filter(|&i| sig_at(code, i + 4, &[Some(op), Some(0x40)]) && i + 8 <= code.len())
            .map(|i| w(i + 6))
    };
    Handler {
        base,
        frame: frame.is_some(),
        mask: after(0x02),
        wrap: after(0x0c),
        added: sig(code, pat!(0xd4 0xc0)).is_some(), // adda.w d0,a2
        lit: sig(code, pat!(0x08 0x29 0x00 0x06 0x00 0x15)).is_some(), // btst #6,$15(a1)
        spent: sig(code, pat!(0x0c 0x29 0x00 0x01 0x00 0x1e)).is_some(), // cmpi.b #1,$1e(a1)
        spell: sig(code, pat!(0x10 0x29 0x00 0x29)).is_some(), // move.b $29(a1),d0
        open: sig(code, pat!(0x08 0x2e 0x00 0x00 _ _)).is_some(), // btst #0,d16(a6)
        any_hand: sig(code, pat!(0xb0 0x6b 0x00 0xbe)).is_some(), // cmp.w $be(a3),d0
        holder_bit: sig(code, pat!(0x08 0x2b 0x00 0x04 0x00 0x15)).is_some(),
    }
}

fn handler_x86(code: &[u8]) -> Handler {
    let w = |i: usize| u16::from_le_bytes([code[i], code[i + 1]]);
    // lea bx/si/dx,[imm16]: the first icon (an offset into the module)
    let base = [0x1e, 0x36, 0x16]
        .iter()
        .filter_map(|&r| sig(code, &[Some(0x8d), Some(r), None, None]))
        .min()
        .map(|i| w(i + 2) as usize);
    // mov ax,[di+0xa], then and ax,imm16 or cmp ax,imm16
    let frame = sig(code, pat!(0x8b 0x45 0x0a));
    let after = |op: u8| {
        frame
            .filter(|&i| code.get(i + 3) == Some(&op) && i + 6 <= code.len())
            .map(|i| w(i + 4))
    };
    Handler {
        base,
        frame: frame.is_some(),
        mask: after(0x25),
        wrap: after(0x3d),
        added: sig(code, pat!(0x03 0xd8)).is_some(), // add bx,ax
        lit: sig(code, pat!(0xf6 0x45 0x15 0x40)).is_some(), // test byte [di+0x15],0x40
        spent: sig(code, pat!(0x80 0x7d 0x1e 0x01)).is_some(), // cmp byte [di+0x1e],1
        spell: sig(code, pat!(0x8a 0x45 0x29)).is_some(), // mov al,[di+0x29]
        open: sig(code, pat!(0xf6 0x86 _ _ 0x01)).is_some(), // test byte [bp+d16],1
        any_hand: sig(code, pat!(0x3b 0x84 0xbe 0x00)).is_some(), // cmp ax,[si+0xbe]
        holder_bit: sig(code, pat!(0xf6 0x44 0x15 0x10)).is_some(),
    }
}

/// A carryable type's inventory icons: module `+0x04` (`object_icon` `$11C18`). Positive:
/// one icon at `module + value`. Negative: the handler at `module − value` returns one of
/// several, which `Icons::cases` restates. None for types that aren't items (module class
/// bit 8), have no icon, or whose handler isn't understood.
pub fn icons(d: &[u8]) -> Option<Icons> {
    if d.len() < 0x4c || d[0x24] & 0x01 == 0 {
        return None;
    }
    let r = R {
        d,
        e: detect_endian(d),
    };
    let end = (r.u16(0x08).ok()? as usize).min(d.len());
    let v = r.u16(0x04).ok()? as i16;
    let fixed = |base: usize, n: usize| -> Option<Icons> {
        let images = icon_images(d, base, n, end);
        (!images.is_empty()).then_some(Icons {
            images,
            cases: vec![IconCase {
                when: None,
                pick: IconPick::Index(0),
            }],
            unmodelled: false,
        })
    };
    if v == 0 {
        return None;
    }
    if v > 0 {
        return fixed(v as usize, 1);
    }
    // the handler runs up to the next entry point or the pixel data
    let at = -(v as i32) as usize;
    let mut stop = (r.u16(0x0a).ok()? as usize).min(end);
    for h in [0x02usize, 0x06, 0x0c] {
        let e = r.u16(h).ok()? as usize;
        if e > at && e < stop {
            stop = e;
        }
    }
    let code = d.get(at..stop.max(at))?;
    let h = match r.e {
        Endian::Big => handler_68k(code, at),
        Endian::Little => handler_x86(code),
    };
    let base = h.base?;
    let available = end.saturating_sub(base) / ICON_BYTES;
    let case = |when, pick| IconCase { when, pick };
    let (cases, n, unmodelled) = if h.spell {
        // a spent or unreadable scroll shows the blank parchment, icon 0
        let cases = vec![
            case(Some(IconWhen::Spent), IconPick::Index(0)),
            case(Some(IconWhen::Unreadable), IconPick::Index(0)),
            case(None, IconPick::Spell),
        ];
        (cases, available, false)
    } else if h.open {
        let cases = vec![
            case(Some(IconWhen::Open { any: h.any_hand }), IconPick::Index(1)),
            case(None, IconPick::Index(0)),
        ];
        (cases, 2, false)
    } else if h.lit {
        // icon 0 lit; each further test that fails steps one icon on
        let mut cases = vec![case(Some(IconWhen::Lit), IconPick::Index(0))];
        if h.spent {
            cases.push(case(Some(IconWhen::Spent), IconPick::Index(1)));
        }
        let n = cases.len();
        cases.push(case(None, IconPick::Index(n as u8)));
        (cases, n + 1, false)
    } else if h.holder_bit {
        (vec![case(None, IconPick::Index(0))], 2, true)
    } else if h.frame && h.added {
        let pick = IconPick::Frame {
            mask: h.mask,
            wrap: h.wrap,
        };
        let n = match (h.mask, h.wrap) {
            (Some(m), _) => available.min(m as usize + 1),
            (_, Some(w)) => available.min(w as usize),
            _ => available,
        };
        (vec![case(None, pick)], n, false)
    } else {
        // the frame is read but never added (Shadoworlds' tbow): always the first icon
        (vec![case(None, IconPick::Index(0))], 1, !h.frame)
    };
    let images = icon_images(d, base, n, end);
    if images.is_empty() {
        return None;
    }
    Some(Icons {
        images,
        cases,
        unmodelled,
    })
}

/// `n` icons from `base`, as many as fit before `end`.
fn icon_images(d: &[u8], base: usize, n: usize, end: usize) -> Vec<Vec<u8>> {
    (0..n)
        .map_while(|k| {
            let o = base + k * ICON_BYTES;
            (o + ICON_BYTES <= end).then(|| decode_icon(&d[o..o + ICON_BYTES]))
        })
        .collect()
}

/// One icon: 16 rows of 4 big-endian plane words (the same bytes on DOS).
fn decode_icon(src: &[u8]) -> Vec<u8> {
    let mut px = vec![0u8; ICON_SIZE * ICON_SIZE];
    for y in 0..ICON_SIZE {
        for p in 0..4 {
            let o = y * 8 + p * 2;
            let word = u16::from_be_bytes([src[o], src[o + 1]]);
            for b in 0..16 {
                px[y * 16 + b] |= (((word >> (15 - b)) & 1) as u8) << p;
            }
        }
    }
    px
}
