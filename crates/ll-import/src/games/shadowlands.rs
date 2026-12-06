//! Shadowlands (1992): its files (DOS install or Amiga data disk) and its retail type ids
//! (`ll_formats::module::TYPE_NAMES`) → engine archetypes.

use super::{Beyond, Pieces, Sources, TypeEntry, TypeInfo};
use crate::audio::AudioPieces;
use anyhow::{Context, Result};
use ll_formats::{level, module};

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

/// What a carryable retail type is to the party (`ll_sim::behaviour::ItemKind`): party.md
/// (Inventory, Eating and drinking), interaction.md (locks, slots, containers), combat.md
/// (Armour, bones). Weapons, staffs and sticks are plain items with a melee range.
pub fn item_kind(kind: u16) -> Option<&'static str> {
    Some(match kind {
        1 => "torch",   // ttorch
        2 => "chest",   // tchest
        4 => "key",     // tkey
        12 => "bones",  // tbones
        15 => "book",   // tbook
        16 => "scroll", // tscroll
        22 => "coin",   // tcoin
        27 => "food",   // tfood
        29 => "bow",    // tbow
        30 => "flask",  // tflask
        40 => "shield", // shield: the armour slot takes only type 40 (combat.md, Armour)
        _ => return None,
    })
}

pub fn load(s: &Sources) -> Result<Pieces> {
    let data = s.primary("Shadowlands")?;
    let mut provenance = vec![("data".to_string(), data.id.clone())];
    let get = |name: &str, stem: bool| -> Result<Vec<u8>> {
        data.files
            .find(name, stem)
            .map(<[u8]>::to_vec)
            .with_context(|| format!("{}: no {name}", data.id))
    };
    let level_table = get("llist.obj", false)?;
    let n = level::level_table(&level_table)?.len();
    let maps = (1..=n)
        .map(|i| get(&format!("mmap{i:03}"), true))
        .collect::<Result<Vec<_>>>()?;
    // A type's module: from the preferred medium that has it (Amiga `tname.obj`, DOS
    // `TYPES/TNAME.OVR`); the party's module isn't on the Amiga or ST data disk, only in DOS.
    let mut types = Vec::new();
    for (k, &name) in module::TYPE_NAMES.iter().enumerate() {
        let found = s.data().find_map(|m| {
            m.files
                .find(name, true)
                .or_else(|| m.files.find(&module::dos_stem(name), true))
                .map(|d| (m, d.to_vec()))
        });
        if let Some((m, _)) = &found
            && m.id != data.id
        {
            provenance.push((format!("type {name}"), m.id.clone()));
        }
        types.push(TypeEntry {
            name: name.into(),
            module: found.map(|(_, d)| d),
            info: type_info(k as u16),
        });
    }
    let (font, font_src) = font(s);
    if let Some(f) = font_src {
        provenance.push(("font".into(), f));
    }
    let audio = match s.amiga_main() {
        Some((m, main)) => {
            provenance.push(("audio".into(), m.id.clone()));
            crate::audio::amiga_pieces(main, "title")
        }
        // the DOS AdLib/MT-32 versions (`TUNE`/`FX` `.CAL`/`.CRL`) aren't decoded
        None => AudioPieces::default(),
    };
    Ok(Pieces {
        game: "shadowlands",
        palettes: get("palettes.dat", false)?,
        level_table,
        maps,
        floor_tiles: get("floorsc.huf", false)?,
        wall_tiles: get("wallsc.huf", false)?,
        types,
        object_lists: get("sprites.pak", false)?,
        logic: get("express.pak", false)?,
        text: get("text.dat", false)?,
        font,
        audio,
        sky_floor_tiles: &[],
        beyond: beyond_tile(s, &mut provenance).map_or(Beyond::None, Beyond::Program),
        behaviour: super::behaviour,
        item_kind,
        start_level: 0,
        // `light_reset` `$B70E`: palette index `$3381C` == 1 (levels 1, 7, 13; party.md)
        daylight: |_, palette| palette == 1,
        // `monster_ranged_1`/`_3` `$155C2`/`$1569C` spawn type `$11`, `tfireb` (monsters.md)
        fireball: Some(0x11),
        // the party bow's arrow, `tmissile` (type 28; combat.md "The arrow")
        arrow: Some(28),
        // the inventory screen's palette (`$E7A4`: `$4AEA0` = palettes + 4 × 32)
        inventory_palette: 4,
        spell_icons: &super::SPELL_ICONS,
        provenance,
    })
}

/// The UI font's glyph bytes, from a main program: the Amiga's (SKR `$3018`, file offset
/// 0x2018; VF 0x1FF8) or DOS `MAIN.EXE` (0x11108). Returns the glyphs and the medium they came from.
fn font(s: &Sources) -> (Option<Vec<u8>>, Option<String>) {
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let cut = |d: &[u8], off: usize| d.get(off..off + GLYPHS * 8).map(<[u8]>::to_vec);
    if let Some((m, main)) = s.amiga_main() {
        // SKR's program has it at 0x2018; the VF builds' (relocated code) 32 bytes earlier
        let off = match m.id.as_str() {
            "amiga-prog-b1df4d90" | "amiga-prog-0d3340e0" => 0x1ff8,
            _ => 0x2018,
        };
        return (cut(main, off), Some(m.id.clone()));
    }
    if let Some(m) = &s.dos
        && let Some(exe) = m.files.get("MAIN.EXE")
    {
        return (cut(exe, 0x11108), Some(m.id.clone()));
    }
    (None, None)
}

/// The beyond tile, the "dirt" speckle around every level: from the Amiga program, else from
/// DOS `MAIN.EXE` (0x10240, the same Atari ST format).
fn beyond_tile(s: &Sources, provenance: &mut Vec<(String, String)>) -> Option<Vec<u8>> {
    if let Some((m, main)) = s.amiga_main()
        && let Some(t) = ll_formats::amiga::beyond_tile(main)
    {
        provenance.push(("beyond tile".into(), m.id.clone()));
        return Some(t);
    }
    let m = s.dos.as_ref()?;
    let tile = m.files.get("MAIN.EXE")?.get(0x10240..0x10240 + 256)?;
    provenance.push(("beyond tile".into(), m.id.clone()));
    Some(ll_formats::st::interleaved(tile, 32, 16, 4))
}
