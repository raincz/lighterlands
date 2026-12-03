//! Shadoworlds (1993): the same engine as Shadowlands, its data packed into `.BLK` archives
//! (extracted as `G/NN.bin` etc., see the importer's extract step). See docs/shadoworlds.md.
//!
//! `SW.EXE` has no type-name table (modules are loaded from `T.BLK` by index), so types are
//! named by id (`type05`). The first 62 type slots follow Shadowlands' table; archetypes and
//! record layouts are taken from there where the module's class flags and use agree, and from
//! the class flags for the new types.

use super::{Pieces, TypeEntry, TypeInfo};
use anyhow::{Context, Result};
use ll_formats::level::{self, ParamKind, RecordLayout};
use std::fs;
use std::path::Path;

/// `G.BLK` entries, by what they hold (the Shadowlands file of the same format).
mod g {
    pub const PALETTES: usize = 1; // palettes.dat
    pub const OBJECTS: usize = 2; // sprites.pak
    pub const LOGIC: usize = 3; // express.pak
    pub const TEXT_EN: usize = 6; // text.dat, English
    pub const LEVELS: usize = 13; // llist.obj
    pub const MAP_FIRST: usize = 14; // mmap001.. (one per level table entry)
    pub const FLOOR: usize = 28; // floorsc.huf
    pub const WALL: usize = 29; // wallsc.huf
}

/// Module class bits 15–14: `0x8000` alone is a monster (shared AI); `0xc000` is furniture
/// (columns, tables, trees: `tcolumn`, `ttable`, `ttree`, type 77).
const CLASS_KIND: u16 = 0xc000;
const CLASS_MONSTER: u16 = 0x8000;
/// Module class flag: wall-mounted.
const CLASS_WALL: u16 = 0x0800;
/// Module class flag: an item that can be carried.
const CLASS_ITEM: u16 = 0x0100;

/// What retail type `kind` (with module class flags `class`) is to the engine.
pub fn type_info(kind: u16, class: u16) -> TypeInfo {
    let sl = super::shadowlands::type_info(kind);
    let prop = |mount| TypeInfo {
        archetype: "prop",
        mount,
        record: RecordLayout::default(),
        box_frames: &[],
        shadowless_frames: &[],
    };
    match kind {
        0 => prop("upright"), // the party (class 0x8000, but not a monster)
        // railings: a rail in the air on posts, with its shadow drawn below (split in the bake)
        77 => prop("rail"),
        // furniture rebuilt as boxes: desks (plain, with a computer) and beds; the filing
        // cabinet's two orientations; the chairs (frames 5 and 6) stay cards, without their
        // drawn shadow
        10 => TypeInfo {
            box_frames: &[0, 1, 2, 3],
            ..prop("upright")
        },
        7 => TypeInfo {
            box_frames: &[7, 8],
            shadowless_frames: &[5, 6],
            ..prop("upright")
        },
        // the shared interactive types: same class flags and record use as in Shadowlands
        1 | 3 | 5 | 6 | 8 | 9 | 13 | 14 | 18..=21 | 23..=26 | 39 | 41 => sl,
        _ if class & CLASS_KIND == CLASS_MONSTER => TypeInfo {
            archetype: "monster",
            record: RecordLayout {
                params: ParamKind::Monster,
                ..Default::default()
            },
            ..prop("upright")
        },
        _ if class & CLASS_WALL != 0 => prop("wall"),
        // chests and books hold other objects, as in Shadowlands
        2 | 15 => TypeInfo {
            record: level::shadowlands_layout(kind),
            ..prop("upright")
        },
        _ if class & CLASS_ITEM != 0 => TypeInfo {
            record: RecordLayout {
                params: ParamKind::Item,
                ..Default::default()
            },
            ..prop("upright")
        },
        _ => prop("upright"),
    }
}

pub fn load(src: &Path) -> Result<Pieces> {
    let entry = |arc: &str, i: usize| -> Result<Vec<u8>> {
        let p = src.join(arc).join(format!("{i:02}.bin"));
        fs::read(&p).with_context(|| p.display().to_string())
    };
    let level_table = entry("G", g::LEVELS)?;
    let n = level::level_table(&level_table)?.len();
    let maps = (0..n)
        .map(|i| entry("G", g::MAP_FIRST + i))
        .collect::<Result<Vec<_>>>()?;
    let mut types = Vec::new();
    for k in 0.. {
        let p = src.join("T").join(format!("{k:02}.bin"));
        if !p.exists() {
            break;
        }
        let module = fs::read(&p)?;
        let class = ll_formats::module::parse(&module).map_or(0, |m| m.class);
        types.push(TypeEntry {
            name: format!("type{k:02}"),
            module: Some(module),
            info: type_info(k, class),
        });
    }
    Ok(Pieces {
        game: "shadoworlds",
        palettes: entry("G", g::PALETTES)?,
        level_table,
        maps,
        floor_tiles: entry("G", g::FLOOR)?,
        wall_tiles: entry("G", g::WALL)?,
        types,
        object_lists: entry("G", g::OBJECTS)?,
        logic: entry("G", g::LOGIC)?,
        text: entry("G", g::TEXT_EN)?,
        font: font(src),
    })
}

/// The UI font: glyphs '!'..'z', 8×8, 1 bit per pixel, in `SW.EXE` at 0x10BA8 (the same layout
/// as Shadowlands' font in its `MAIN.EXE`, with a squarer, sci-fi typeface).
fn font(src: &Path) -> Option<Vec<u8>> {
    const OFFSET: usize = 0x10ba8;
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let exe = fs::read(src.join("SW.EXE")).ok()?;
    exe.get(OFFSET..OFFSET + GLYPHS * 8).map(<[u8]>::to_vec)
}
