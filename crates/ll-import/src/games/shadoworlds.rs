//! Shadoworlds (1993): the same engine as Shadowlands. Two layouts of the same data (see
//! docs/shadoworlds.md):
//! - DOS: packed into `.BLK` archives (extracted as `G/NN.bin` etc.);
//! - Amiga: a `DOS2` data disk of named files, as Shadowlands' Amiga version.
//!
//! Types are named by `module::SW_TYPE_NAMES` (the Amiga program's table; DOS has none and
//! loads `T.BLK` by index, the same modules). The first 62 type slots follow Shadowlands'
//! table; archetypes and record layouts are taken from there where the module's class flags
//! and use agree, and from the class flags for the new types.

use super::{Beyond, Pieces, Sources, TypeEntry, TypeInfo};
use crate::audio::AudioPieces;
use crate::media::Kind;
use anyhow::{Context, Result};
use ll_formats::level::{self, ParamKind, RecordLayout};
use ll_formats::module::{self, SW_TYPE_NAMES};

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
/// The light remap tables: dark, dim, full (Amiga `$4416`/`$4426`/`$4436`, made into the tile
/// copies by `$46AA`; the same bytes in DOS `SW.EXE` 0x2447A). Not Shadowlands' tables: the
/// tile art's index space differs (party.md, Light, Drawing).
pub const LIGHT_LUTS: [[u8; 16]; 3] = [
    [0, 7, 7, 7, 7, 3, 2, 12, 7, 2, 7, 7, 7, 15, 5, 13],
    [0, 2, 7, 15, 7, 14, 3, 3, 7, 15, 13, 2, 2, 5, 4, 6],
    [0, 12, 13, 11, 2, 8, 14, 1, 7, 5, 6, 3, 15, 4, 10, 9],
];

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
        // chests and books hold other objects, and a scroll holds its spell, as in Shadowlands
        2 | 15 | 16 => TypeInfo {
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

pub fn load(s: &Sources) -> Result<Pieces> {
    let data = s.primary("Shadoworlds")?;
    let dos_layout = data.kind == Kind::Install;
    let mut provenance = vec![("data".to_string(), data.id.clone())];
    // a data piece: a named file on the Amiga data disk, a `G.BLK` entry on DOS (identical
    // contents, except the Amiga's `express.pak`, zero-padded to 8 KB)
    let get = |amiga: &str, g: usize| -> Result<Vec<u8>> {
        let d = if dos_layout {
            data.files.get(&format!("G/{g:02}.bin"))
        } else {
            data.files.find(amiga, false)
        };
        d.map(<[u8]>::to_vec)
            .with_context(|| format!("{}: no {amiga} (G.BLK {g})", data.id))
    };
    let level_table = get("llist.obj", g::LEVELS)?;
    let n = level::level_table(&level_table)?.len();
    let maps = (0..n)
        .map(|i| get(&format!("mmap{:03}.pak", i + 1), g::MAP_FIRST + i))
        .collect::<Result<Vec<_>>>()?;
    // a type's module from the preferred medium that has it: `<name>.obj` on the Amiga disk,
    // `T.BLK` entry k on DOS (the same modules by id); the party's is only on DOS
    let mut types = Vec::new();
    for (k, &name) in SW_TYPE_NAMES.iter().enumerate() {
        let found = s.data().find_map(|m| {
            let d = if m.kind == Kind::Install {
                m.files.get(&format!("T/{k:02}.bin"))
            } else {
                m.files.find(&format!("{name}.obj"), false)
            };
            d.map(|d| (m, d.to_vec()))
        });
        if let Some((m, _)) = &found
            && m.id != data.id
        {
            provenance.push((format!("type {name}"), m.id.clone()));
        }
        let module = found.map(|(_, d)| d);
        let class = module
            .as_deref()
            .and_then(|m| module::parse(m).ok())
            .map_or(0, |m| m.class);
        types.push(TypeEntry {
            name: name.to_string(),
            module,
            info: type_info(k as u16, class),
        });
    }
    let (font, font_src) = font(s);
    if let Some(f) = font_src {
        provenance.push(("font".into(), f));
    }
    let audio = audio(s, &mut provenance)?;
    Ok(Pieces {
        game: "shadoworlds",
        palettes: get("palettes.dat", g::PALETTES)?,
        level_table,
        maps,
        floor_tiles: get("floorsc.huf", g::FLOOR)?,
        wall_tiles: get("wallsc.huf", g::WALL)?,
        types,
        object_lists: get("sprites.pak", g::OBJECTS)?,
        logic: get("express.pak", g::LOGIC)?,
        text: get("text.dat", g::TEXT_EN)?,
        font,
        audio,
        light_luts: &LIGHT_LUTS,
        // the starfield around the stations (levels 1–6 and 12)
        sky_floor_tiles: &[22],
        // each level names its beyond tile (the program's own, a starfield left over from
        // Shadowlands' engine, is converted at startup but never drawn)
        beyond: Beyond::LevelFloorTile,
        // every wall tile is a whole face (stations, rock, hedges, ice)
        wall_backdrops: &[],
        // a new game starts in the tutorial corridor, file 12 (shadoworlds-mechanics.md)
        behaviour,
        // the first 62 type slots follow Shadowlands' table (same names and class flags);
        // the new carryables (barrels, batteries, stocks…) are plain items until mapped
        item_kind: |k| {
            if k < 62 {
                super::shadowlands::item_kind(k)
            } else {
                None
            }
        },
        start_level: 11,
        // `$CEEA`: level word +0x24 != 0 and level index != 4 (shadoworlds-mechanics.md, Day
        // and night)
        daylight: |index, palette| palette != 0 && index != 4,
        // its own AI generator's attacks aren't decoded yet (deviations.md D-W3)
        fireball: None,
        // the first 62 type slots follow Shadowlands' table, so type 28 is its `tmissile`
        // too (unchecked: whether a Shadoworlds bow shoots it isn't traced)
        arrow: Some(28),
        // no spells as released (shadoworlds-mechanics.md, Magic: present but unreachable)
        spell_effects: &[],
        // the inventory screen's palette (`$1056A`: palettes `$46FF0` + 4 × 32)
        inventory_palette: 4,
        spell_icons: &super::SPELL_ICONS,
        // its panel (a figure with head, arms and legs; cursor modes `$C32E`) is drawn by
        // different code and isn't traced yet (docs/ui.md, Shadoworlds)
        panel: None,
        // its examine box (black inside, a blue bevelled frame, green text: party.md,
        // Light) isn't traced to palette indices
        message: None,
        // its inventory screen (Amiga `$1056A` fades in entry 4 too) is not traced
        inventory: None,
        // whether its members' sprites are drawn in their colours isn't traced
        member_looks: None,
        // the program disk's 32,128-byte read (the title screen, shown before the language
        // menu); DOS `I.BLK` 6, the last picture of the intro script (docs/shadoworlds.md)
        title: super::title(s, "I/06.bin", &mut provenance),
        provenance,
    })
}

/// The UI font: glyphs '!'..'z', 8×8, 1 bit per pixel: in the Amiga program at 0x27D4, or in
/// `SW.EXE` at 0x10BA8 (the same glyphs; the layout of Shadowlands' font, with a squarer,
/// sci-fi typeface). Returns the glyphs and the medium they came from.
fn font(s: &Sources) -> (Option<Vec<u8>>, Option<String>) {
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let cut = |d: &[u8], off: usize| d.get(off..off + GLYPHS * 8).map(<[u8]>::to_vec);
    if let Some((m, main)) = s.amiga_main() {
        return (cut(main, 0x27d4), Some(m.id.clone()));
    }
    if let Some(m) = &s.dos
        && let Some(exe) = m.files.get("SW.EXE")
    {
        return (cut(exe, 0x10ba8), Some(m.id.clone()));
    }
    (None, None)
}

/// Sound: the Amiga version's (its tracker intro and sampled effects, canon like Shadowlands'
/// Amiga sound) when its program disk is present; otherwise the DOS version's Sound Blaster
/// effects (`M.BLK` 5). The DOS FM music and effects aren't decoded.
fn audio(s: &Sources, provenance: &mut Vec<(String, String)>) -> Result<AudioPieces> {
    if let Some((m, main)) = s.amiga_main() {
        provenance.push(("audio".into(), m.id.clone()));
        return Ok(crate::audio::amiga_pieces(main, "title"));
    }
    let Some(m) = &s.dos else {
        return Ok(AudioPieces::default());
    };
    let Some(bank) = m.files.get("M/05.bin") else {
        return Ok(AudioPieces::default());
    };
    provenance.push(("audio".into(), m.id.clone()));
    Ok(AudioPieces {
        effects: crate::audio::voc_effects(bank, "M.BLK")?,
        ..Default::default()
    })
}

/// Shadoworlds' world behaviours: the shared ones, except that its sliding doors (types 24
/// and 25) are force fields that fade out instead of sliding into the wall (deviations.md
/// D-W9). Blocking keeps the retail states.
fn behaviour(archetype: &str) -> serde_json::Value {
    let mut b = super::behaviour(archetype);
    if matches!(archetype, "door_slide" | "door_slide_pair") {
        b["motion"]["fade"] = serde_json::json!(true);
    }
    b
}
