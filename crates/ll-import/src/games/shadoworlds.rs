//! Shadoworlds (1993): the same engine as Shadowlands. Two layouts of the same data (see
//! docs/shadoworlds.md):
//! - DOS: packed into `.BLK` archives (extracted as `G/NN.bin` etc.);
//! - Amiga: a `DOS2` data disk of named files, as Shadowlands' Amiga version.
//!
//! Types are named by `module::SW_TYPE_NAMES` (the Amiga program's table; DOS has none and
//! loads `T.BLK` by index, the same modules). The first 62 type slots follow Shadowlands'
//! table; archetypes and record layouts are taken from there where the module's class flags
//! and use agree, and from the class flags for the new types.

use super::{Pieces, TypeEntry, TypeInfo, find, read};
use anyhow::{Context, Result};
use ll_formats::level::{self, ParamKind, RecordLayout};
use ll_formats::module::{self, SW_TYPE_NAMES};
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
    if src.join("llist.obj").is_file() {
        return load_amiga(src);
    }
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
    for k in 0u16.. {
        let p = src.join("T").join(format!("{k:02}.bin"));
        if !p.exists() {
            break;
        }
        let module = fs::read(&p)?;
        let class = module::parse(&module).map_or(0, |m| m.class);
        types.push(TypeEntry {
            name: type_name(k as usize),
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
        audio: audio(src)?,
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

/// Sound: the Amiga version's (its tracker intro and sampled effects, canon like Shadowlands'
/// Amiga sound) when its program disk is extracted next to this source; otherwise the DOS
/// version's Sound Blaster effects (`M.BLK` 5). The DOS FM music and effects aren't decoded.
fn audio(src: &Path) -> Result<crate::audio::AudioPieces> {
    if let Some(main) = super::amiga_main(src, "sw-amiga-prog-") {
        return Ok(crate::audio::amiga_pieces(&main, "title"));
    }
    Ok(crate::audio::AudioPieces {
        effects: match fs::read(src.join("M").join("05.bin")) {
            Ok(d) => crate::audio::voc_effects(&d, "M.BLK")?,
            Err(_) => vec![],
        },
        ..Default::default()
    })
}

fn type_name(k: usize) -> String {
    SW_TYPE_NAMES
        .get(k)
        .map_or_else(|| format!("type{k:02}"), |n| n.to_string())
}

/// The Amiga data disk: Shadowlands' file names (identical contents to the DOS `G.BLK`
/// entries, except `express.pak`, zero-padded to 8 KB), type modules by name.
fn load_amiga(src: &Path) -> Result<Pieces> {
    let level_table = read(src, "llist.obj")?;
    let n = level::level_table(&level_table)?.len();
    let maps = (1..=n)
        .map(|i| Ok(fs::read(find(src, &format!("mmap{i:03}"), true)?)?))
        .collect::<Result<Vec<_>>>()?;
    let types = (0..SW_TYPE_NAMES.len())
        .map(|k| {
            let module = fs::read(src.join(format!("{}.obj", SW_TYPE_NAMES[k]))).ok();
            let class = module
                .as_deref()
                .and_then(|m| module::parse(m).ok())
                .map_or(0, |m| m.class);
            TypeEntry {
                name: type_name(k),
                module,
                info: type_info(k as u16, class),
            }
        })
        .collect();
    // the UI font sits in the program (main+0x27D4), the same glyphs as SW.EXE's
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let font = super::amiga_main(src, "sw-amiga-prog-")
        .and_then(|m| m.get(0x27d4..0x27d4 + GLYPHS * 8).map(<[u8]>::to_vec));
    Ok(Pieces {
        game: "shadoworlds",
        palettes: read(src, "palettes.dat")?,
        level_table,
        maps,
        floor_tiles: read(src, "floorsc.huf")?,
        wall_tiles: read(src, "wallsc.huf")?,
        types,
        object_lists: read(src, "sprites.pak")?,
        logic: read(src, "express.pak")?,
        text: read(src, "text.dat")?,
        font,
        audio: audio(src)?,
    })
}
