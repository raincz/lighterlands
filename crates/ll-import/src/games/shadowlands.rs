//! Shadowlands (1992): its files (DOS install or Amiga data disk) and its retail type ids
//! (`ll_formats::module::TYPE_NAMES`) → engine archetypes.

use super::{Pieces, TypeEntry, TypeInfo, find, read};
use anyhow::Result;
use ll_formats::{level, module};
use std::fs;
use std::path::Path;

/// What retail type `kind` is to the engine. Types without engine behaviour yet are props.
pub fn type_info(kind: u16) -> TypeInfo {
    let (archetype, mount) = match kind {
        1 => ("torch", "wall_upright"),              // ttorch
        3 => ("door_swing", "edge"),                 // tdoor
        5 => ("stairs", "upright"),                  // tstairs (tall: wedge; low: on the floor)
        6 => ("lever", "wall"),                      // tlever
        8 => ("brick", "wall"),                      // tbrick
        9 => ("lock", "wall"),                       // tlock
        13 => ("exit", "floor"),                     // texit
        14 => ("sign", "wall"),                      // tsign
        18 => ("wall_switch", "wall"),               // tlswitch
        19 => ("floor_switch", "floor"),             // tfswitch
        20 => ("teleporter", "upright"),             // ttele
        21 => ("slot", "wall"),                      // tslot
        23 => ("pit", "floor"),                      // tpit
        24 => ("door_slide", "edge"),                // tsdoor
        25 => ("door_slide_pair", "edge"),           // tsdoor1
        26 => ("door_lift", "edge"),                 // tnsdoor
        31..=37 | 56..=61 => ("monster", "upright"), // monster1–7, tmummy … tlyncher
        38 => ("fountain", "wall"),                  // fountain
        39 => ("destroyable", "wall"),               // destroy
        41 => ("altar", "wall"),                     // altar
        _ => ("prop", "upright"),
    };
    TypeInfo {
        archetype,
        mount,
        record: level::shadowlands_layout(kind),
        // the wooden table (ttable frame 0) as a box; the three-legged stool (tcolumn frame 4)
        // without its drawn shadow
        box_frames: if kind == 10 { &[0] } else { &[] },
        shadowless_frames: if kind == 7 { &[4] } else { &[] },
    }
}

pub fn load(src: &Path) -> Result<Pieces> {
    let level_table = read(src, "llist.obj")?;
    let n = level::level_table(&level_table)?.len();
    let maps = (1..=n)
        .map(|i| Ok(fs::read(find(src, &format!("mmap{i:03}"), true)?)?))
        .collect::<Result<Vec<_>>>()?;
    let types = module::TYPE_NAMES
        .iter()
        .enumerate()
        .map(|(k, &name)| {
            let path = find(src, name, true).or_else(|_| find(src, &module::dos_stem(name), true));
            TypeEntry {
                name: name.into(),
                module: path.ok().and_then(|p| fs::read(p).ok()),
                info: type_info(k as u16),
            }
        })
        .collect();
    Ok(Pieces {
        game: "shadowlands",
        palettes: read(src, "palettes.dat")?,
        level_table,
        maps,
        floor_tiles: read(src, "floorsc.huf")?,
        wall_tiles: read(src, "wallsc.huf")?,
        types,
        object_lists: read(src, "sprites.pak")?,
        logic: read(src, "express.pak")?,
        text: read(src, "text.dat")?,
        font: font(src),
    })
}

/// The UI font's glyph bytes from the source's main program.
fn font(src: &Path) -> Option<Vec<u8>> {
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let cut = |d: Vec<u8>, off: usize| d.get(off..off + GLYPHS * 8).map(<[u8]>::to_vec);
    if let Ok(d) = read(src, "main.exe") {
        return cut(d, 0x11108);
    }
    if let Ok(d) = read(src, "main.bin") {
        return cut(d, 0x2018);
    }
    // Amiga: the program is extracted into a sibling amiga-prog-* directory
    let parent = src.parent()?;
    for e in fs::read_dir(parent).ok()?.flatten() {
        let p = e.path();
        if p.file_name()?.to_string_lossy().starts_with("amiga-prog-")
            && let Ok(d) = fs::read(p.join("main.bin"))
        {
            return cut(d, 0x2018);
        }
    }
    None
}
