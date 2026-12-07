//! Shadowlands (1992): its files (DOS install or Amiga data disk) and its retail type ids
//! (`ll_formats::module::TYPE_NAMES`) → engine archetypes.

use super::{Beyond, PanelPart, PanelPieces, Pieces, Sources, TypeEntry, TypeInfo};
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
        // level 1's gravestones (cells 48,8 and 26,17): grass greens 2, 4, 7 and the grave
        // mound's browns 9, 12 around the stone; its black (8) outline and opening stay
        wall_backdrops: &[(27, &[2, 4, 7, 9, 12])],
        behaviour: super::behaviour,
        item_kind,
        start_level: 0,
        // `light_reset` `$B70E`: palette index `$3381C` == 1 (levels 1, 7, 13; party.md)
        daylight: |_, palette| palette == 1,
        // `monster_ranged_1`/`_3` `$155C2`/`$1569C` spawn type `$11`, `tfireb` (monsters.md)
        fireball: Some(0x11),
        // the party bow's arrow, `tmissile` (type 28; combat.md "The arrow")
        arrow: Some(28),
        // the spells' objects (magic.md, The spells: `$13FE8` handlers make types $11, $2A-$30)
        spell_effects: &[
            (0x11, "fireball"),   // tfireb
            (42, "mine"),         // mine
            (43, "freeze"),       // freeze
            (44, "waterball"),    // twaterb
            (45, "lightning"),    // tlightin
            (46, "poison_cloud"), // tpcloud
            (47, "unlock"),       // tunlock
            (48, "undead_bolt"),  // tnonmat
        ],
        // the inventory screen's palette (`$E7A4`: `$4AEA0` = palettes + 4 × 32)
        inventory_palette: 4,
        spell_icons: &super::SPELL_ICONS,
        panel: panel(s, data.files.find("faces.dat", false), &mut provenance),
        // `message_box_draw` `$1CD0` and its frame lines `$1DBA`-`$1E20`; `msg_dark` `$1C1E`
        message: Some(super::MessageColours {
            face: 10,
            ink: 7,
            light: 6,
            bottom: 5,
            right: 4,
            dark: 7,
        }),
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

/// The main screen's per-member panel (docs/ui.md), from the Amiga SKR main program (loaded at
/// `$1000`; the addresses below are runtime addresses) and the faces from `faces.dat`. Only
/// the SKR build is known: another program (the VF builds' code is shifted) gives no panel, and
/// so does a DOS-only source (DOS keeps this art in `PORTS.DAT`, not traced).
fn panel(
    s: &Sources,
    faces: Option<&[u8]>,
    provenance: &mut Vec<(String, String)>,
) -> Option<PanelPieces> {
    const W: usize = 48;
    const H: usize = 60;
    let (m, main) = s.amiga_main()?;
    let at = |addr: usize, n: usize| main.get(addr - 0x1000..addr - 0x1000 + n);
    // the panel draw `$123DC` starts `lea $254AC,a0` (the skull): the SKR layout
    if at(0x123DC, 6)? != [0x41, 0xF9, 0x00, 0x02, 0x54, 0xAC] {
        eprintln!(
            "warning: {}: not the SKR program, no panel art (ui/panel.json)",
            m.id
        );
        return None;
    }
    let img = |addr: usize| at(addr, W * H / 2).map(|d| ll_formats::st::interleaved(d, W, H, 4));
    // `$123DC`..`$1276C`, one routine per member: the skull (dead), the leader's figure with
    // the selected parts lit (`$34B5C`, composed by `$11E00` from `$22090` and `$21AF0`), the
    // figure (`$22090`), the face (unavailable: not in the leader's sight) or the away emblem
    let images = vec![
        ("body", img(0x22090)?),
        ("lit", img(0x21AF0)?),
        ("dead", img(0x254AC)?),
        ("away", img(0x26C12)?),
    ];
    // each routine flips planes of the pixels that are colour 15 (all planes set): member 0
    // plane 2, 1 planes 0 and 1, 2 plane 1, 3 plane 0, so 15 becomes 11, 12, 13, 14
    let tints = (0..4u8)
        .map(|n| {
            let mut t: [u8; 16] = std::array::from_fn(|i| i as u8);
            t[15] = 11 + n;
            t
        })
        .collect();
    // `$11E7C`..`$11F7C`: per panel_highlight bit, rows of `$21AF0` under a 1-bit mask
    // (3 words a row) are copied into the leader's figure
    let lit = img(0x21AF0)?;
    let mut parts = Vec::new();
    for (name, mask, y, rows) in [
        ("rotate_forward", 0x25CCE, 12, 7),
        ("rotate_back", 0x25CF8, 40, 7),
        ("walk", 0x25B24, 26, 26),
        ("attack", 0x25C5C, 13, 19),
        ("take", 0x25AA0, 13, 22),
        ("formation", 0x25BC0, 26, 26),
        ("head", 0x25A4C, 5, 14),
    ] {
        let d = at(mask, rows * 6)?;
        let px = (0..rows * W)
            .map(|i| {
                let (r, x) = (i / W, i % W);
                let word = u16::from_be_bytes([d[r * 6 + x / 16 * 2], d[r * 6 + x / 16 * 2 + 1]]);
                (word >> (15 - x % 16) & 1 != 0).then_some(lit[(y + r) * W + x])
            })
            .collect();
        parts.push(PanelPart { name, y, px });
    }
    // 1-bit masks drawn in one colour: rows of `stride` words, `w` pixels used
    let mask = |addr: usize, w: usize, rows: usize, stride: usize, colour: u8| {
        let d = at(addr, rows * stride * 2)?;
        Some(
            (0..rows * w)
                .map(|i| {
                    let (r, x) = (i / w, i % w);
                    let o = (r * stride + x / 16) * 2;
                    let word = u16::from_be_bytes([d[o], d[o + 1]]);
                    (word >> (15 - x % 16) & 1 != 0).then_some(colour)
                })
                .collect::<Vec<_>>(),
        )
    };
    let light = ll_formats::st::interleaved(at(0x25D22, 48)?, 16, 6, 4);
    let sprites = vec![
        // ctrl +$2A bit 0 (the member gives light): 16×6, drawn opaque at (32, 5) (`$12176`)
        ("light", 16, light.into_iter().map(Some).collect()),
        // damage taken (`$12274`): colour 11 (planes 0, 1, 3) at (0, 2)
        ("badge_taken", 48, mask(0x24CC4, 48, 11, 4, 11)?),
        // damage dealt (`$121E4`): colour 12 (planes 2, 3) at (0, 19)
        ("badge_dealt", 32, mask(0x24D1C, 32, 14, 2, 12)?),
        // the mouse pointer (ui_block +$10E, copied into two attached sprites by `$DCDA`):
        // the sword `$22A04`, and the gauntlet `$22A84` the cursor-mode handlers show while a
        // click would act (e.g. `$B058`); sprite colours 16-31 are the level palette (`$18498`)
        ("pointer_sword", 16, pointer(at(0x22A04, 128)?)),
        ("pointer_hand", 16, pointer(at(0x22A84, 128)?)),
    ];
    // the names' and numbers' font (`$2520`): 16 bytes per character from `$1F08`, 6 rows of
    // one word, then an advance byte (0: 6); ' '..'^', with '\' drawn as a pound sign
    let font = (0x20u8..=0x5E)
        .map(|c| {
            let g = at(0x1F08 + 16 * c as usize, 12)?;
            Some(std::array::from_fn(|r| {
                u16::from_be_bytes([g[2 * r], g[2 * r + 1]])
            }))
        })
        .collect::<Option<Vec<[u16; 6]>>>()
        .map(|g| (0x20, g));
    let faces = faces
        .filter(|f| f.len() >= 4 * W * H / 2)
        .map(|f| {
            (0..4)
                .map(|n| ll_formats::st::interleaved(&f[n * W * H / 2..], W, H, 4))
                .collect()
        })
        .unwrap_or_default();
    provenance.push(("panel".into(), m.id.clone()));
    Some(PanelPieces {
        w: W,
        h: H,
        images,
        faces,
        tints,
        parts,
        sprites,
        font,
        colours: vec![
            // names (`$12144`: colour 11 + member) and HP bars (`$11A20`)
            ("member", vec![11, 12, 13, 14]),
            // damage numbers (`$12246`, `$122F8`)
            ("number", vec![8]),
            // the name strip cleared before the name (`$12112`)
            ("clear", vec![0]),
        ],
        layout: panel_layout(),
    })
}

/// An attached-sprite pointer image: 16 lines of 8 bytes (sprite A's two words, then sprite
/// B's), colour = A0 | A1 << 1 | B0 << 2 | B1 << 3, 0 transparent.
fn pointer(d: &[u8]) -> Vec<Option<u8>> {
    (0..256)
        .map(|i| {
            let (y, x) = (i / 16, i % 16);
            let c = (0..4).fold(0u8, |c, k| {
                let w = u16::from_be_bytes([d[y * 8 + 2 * k], d[y * 8 + 2 * k + 1]]);
                c | ((w >> (15 - x) & 1) as u8) << k
            });
            (c != 0).then_some(c)
        })
        .collect()
}

/// The Shadowlands panel as data (docs/ui.md has the behaviour). Positions are pixels in the
/// 48×60 panel; zones are `[x, y, w, h]` (hit test `$AABA` → `$12C84`, first match wins).
fn panel_layout() -> serde_json::Value {
    serde_json::json!({
        // the per-member zone table `$12CDC` (x, y, 48, 60) and the 7 button zones `$12CFE`,
        // relative to it; panel_button_jt `$A800`; panel_highlight bits `$358E4`
        "buttons": [
            {"button": 0, "part": "rotate_forward", "zone": [2, 11, 7, 9], "highlight_bit": 2,
             "action": "rotate_ring_forward", "cursor_mode": 12, "lit_while_held": true},
            {"button": 1, "part": "rotate_back", "zone": [2, 39, 7, 9], "highlight_bit": 1,
             "action": "rotate_ring_back", "cursor_mode": 12, "lit_while_held": true},
            {"button": 2, "part": "walk", "zone": [22, 36, 26, 24], "highlight_bit": 6,
             "action": "walk", "cursor_mode": 2},
            {"button": 3, "part": "attack", "zone": [0, 14, 22, 22], "highlight_bit": 3,
             "action": "attack_use", "cursor_mode": 6},
            {"button": 4, "part": "take", "zone": [22, 14, 26, 22], "highlight_bit": 4,
             "action": "take", "cursor_mode": 3,
             "after_attack_with_hand_item": {"action": "put_throw", "cursor_mode": 5,
                                             "highlight_bits": [3, 4]}},
            {"button": 5, "part": "formation", "zone": [0, 36, 22, 24], "highlight_bit": 5,
             "action": "walk_formation", "cursor_mode": 4},
            {"button": 6, "part": "head", "zone": [0, 0, 48, 14], "highlight_bit": 0,
             "action": "examine", "cursor_mode": 10,
             "after_attack_with_edible_hand_item": {"action": "consume_now", "cursor_mode": 0}},
        ],
        // `$12106`: rows 0-5 cleared, then the name (ctrl +$7C, 8 characters) in the small
        // font, colour member
        "name": {"x": 0, "y": 0, "w": 48, "h": 6, "colour": "member"},
        // `$121C0`: the hand item's inventory icon (`object_icon` `$11C18`), 16×16, colour 0
        // transparent; retail draws it in the level's palette (deviations.md D-V10)
        "hand_icon": {"x": 0, "y": 21, "w": 16, "h": 16},
        "light_icon": {"x": 32, "y": 5},
        // the pointer's image: the sword, or the gauntlet while a click would act; drawn at
        // the pointer position (hotspot top left, inferred)
        "pointer": {"idle": "pointer_sword", "target": "pointer_hand", "hotspot": [0, 0]},
        // `$11994`: one row, x 14..45, length max(1, 32·HP/maxHP) (HP capped at max), none at
        // HP 0 or dead
        "hp_bar": {"x": 14, "y": 56, "w": 32, "h": 1, "colour": "member"},
        // `$12274`: ctrl +$44, else +$48; `$121D8`: ctrl +$46, else +$4A; 3 digits, capped
        // at 999, leading zeros skipped, each moving the text 3 px right
        "damage_taken": {"badge": {"x": 0, "y": 2}, "text": {"x": 16, "y": 5, "colour": "number"},
                         "max": 999, "zero_skip": 3},
        "damage_dealt": {"badge": {"x": 0, "y": 19}, "text": {"x": 3, "y": 23, "colour": "number"},
                         "max": 999, "zero_skip": 3},
        // `$11BF2`, chosen by Esc (`$11B8E`, `$11C12`); the screen is 320×200
        "screen": [320, 200],
        "layouts": [
            {"name": "bottom_row", "origins": [[0, 140], [64, 140], [192, 140], [256, 140]]},
            {"name": "corners", "origins": [[0, 16], [256, 16], [0, 140], [256, 140]]},
        ],
    })
}
