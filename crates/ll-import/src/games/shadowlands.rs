//! Shadowlands (1992): its files (DOS install or Amiga data disk) and its retail type ids
//! (`ll_formats::module::TYPE_NAMES`) → engine archetypes.

use super::{
    Beyond, InventoryPieces, PanelPart, PanelPieces, Pieces, Sources, TypeEntry, TypeInfo,
};
use crate::audio::AudioPieces;
use anyhow::{Context, Result};
use ll_formats::{level, module};

/// What retail type `kind` is to the engine. Types without engine behaviour yet are props.
/// The light remap tables (Amiga SKR `light_lut` `$3AF0`/`$3B00`/`$3B10`, made into the tile
/// copies by `$3D3A`; the same bytes in DOS `MAIN.EXE` 0x1FBBA): dark, dim, full. Entry 0 is
/// identity, so transparency survives.
pub const LIGHT_LUTS: [[u8; 16]; 3] = [
    [0, 7, 7, 1, 7, 7, 1, 1, 7, 7, 15, 15, 7, 15, 15, 1],
    [0, 7, 1, 3, 1, 14, 2, 2, 7, 15, 10, 5, 7, 5, 5, 2],
    [0, 1, 3, 8, 2, 8, 3, 12, 7, 5, 6, 14, 15, 4, 10, 9],
];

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
        light_luts: &LIGHT_LUTS,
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
        // no guns
        shots: |_| None,
        // the inventory screen's palette (`$E7A4`: `$4AEA0` = palettes + 4 × 32)
        inventory_palette: 4,
        spell_icons: &super::SPELL_ICONS,
        panel: panel(s, data.files.find("faces.dat", false), &mut provenance),
        // `draw_object` `$D7F4`-`$D8AE`: a type-0 record (a member) of a 16-pixel module
        // (`+$22` = 3, as tplayer's) is blitted by its member's routines (`$D8B0`, 3 pairs per
        // member), which flip its colour-15 pixels as the panel does (member 0 `$7F06`: plane
        // 2; confirmed in the emulator, tools/retail_cases/FORM.py)
        member_looks: Some(super::MemberLooks {
            type_name: "tplayer",
            tints: member_tints(),
            // the swing (frames 12-27, 4 a quarter), the cast's end (67-70, 1), the bow
            // (73-84, 3) and the punch (86-101, 4: 3 used of each): combat.md, Party
            // animation scripts
            turn_sets: &[(12, 4), (67, 1), (73, 3), (86, 4)],
        }),
        // `message_box_draw` `$1CD0` and its frame lines `$1DBA`-`$1E20`; `msg_dark` `$1C1E`
        message: Some(super::MessageColours {
            face: 10,
            ink: 7,
            light: 6,
            bottom: 5,
            right: 4,
            dark: 7,
        }),
        inventory: inventory(s, &mut provenance),
        sheets: Vec::new(),
        // the loader's first read (blocks 44-106); DOS `TITLE.CRU`
        title: super::title(s, "TITLE.CRU", &mut provenance),
        // the ending (docs/party.md, Winning): `end.dat` on the data disk, DOS `GRA/END.DAT`
        cinema: [
            super::cinema_piece(
                s,
                "end",
                super::CinemaKind::Anim,
                &[&["end.dat"], &["GRA/END.DAT"]],
                &mut provenance,
            )
            .map(|mut p| {
                // Vashnar's speech scrolls up through a window 7 rows a frame (frames 1–33,
                // over frame 0), and after his wink "you have done well, my disciples"
                // (45–48, over frame 44's empty window; 49 clears it, "the end" follows)
                const WINDOW: (usize, usize, usize, usize) = (111, 65, 86, 42);
                p.scrolls = vec![
                    super::ScrollSpec {
                        first: 1,
                        last: 33,
                        background: 0,
                        window: WINDOW,
                    },
                    super::ScrollSpec {
                        first: 45,
                        last: 48,
                        background: 44,
                        window: WINDOW,
                    },
                ];
                p
            }),
            intro(s, &mut provenance),
        ]
        .into_iter()
        .flatten()
        .collect(),
        sequences: sequences(),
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

/// The members' colours: each panel routine (`$123DC`..`$1276C`) and each member's sprite
/// blitter (`$D8B0`) flips planes of the pixels that are colour 15 (all planes set): member 0
/// plane 2, 1 planes 0 and 1, 2 plane 1, 3 plane 0, so 15 becomes 11, 12, 13, 14.
fn member_tints() -> Vec<[u8; 16]> {
    (0..4u8)
        .map(|n| {
            let mut t: [u8; 16] = std::array::from_fn(|i| i as u8);
            t[15] = 11 + n;
            t
        })
        .collect()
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
    let tints = member_tints();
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
        let bits = ll_formats::amiga::bit_mask(at(addr, rows * stride * 2)?, w, rows, stride)?;
        Some(
            bits.into_iter()
                .map(|b| b.then_some(colour))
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
        ("pointer_sword", 16, pointer(at(0x22A04, 128)?)?),
        ("pointer_hand", 16, pointer(at(0x22A84, 128)?)?),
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

/// The inventory screen's art (docs/ui.md, Inventory screen), from the Amiga SKR main program
/// (runtime addresses, loaded at `$1000`), in the inventory palette. Only the SKR build is
/// known; another program or a DOS-only source (DOS keeps the screen in `INVENT3.PAK`, not
/// traced) gives none.
fn inventory(s: &Sources, provenance: &mut Vec<(String, String)>) -> Option<InventoryPieces> {
    let (m, main) = s.amiga_main()?;
    let pieces = inventory_pieces(main);
    match &pieces {
        Some(_) => provenance.push(("inventory screen".into(), m.id.clone())),
        None => eprintln!(
            "warning: {}: not the SKR program, no inventory art (ui/inventory.json)",
            m.id
        ),
    }
    pieces
}

/// The inventory screen's pieces from the SKR main program's bytes (`None` for another build).
fn inventory_pieces(main: &[u8]) -> Option<InventoryPieces> {
    let at = |addr: usize, n: usize| main.get(addr - 0x1000..addr - 0x1000 + n);
    // the screen's set-up `$F1DC` has `lea $24A44,a0; lea $4B020,a1` at `$F1E2`: the SKR layout
    if at(0xF1E2, 12)? != [0x41, 0xF9, 0, 2, 0x4A, 0x44, 0x43, 0xF9, 0, 4, 0xB0, 0x20] {
        return None;
    }
    // the background: a ByteKiller stream (the object lists' decruncher `$43DC`, which reads
    // backwards from a0) ending at `$24A44`, unpacked to `$4B020` and converted from ST
    // word-interleaved to the screen's planes (`$DF78`); redrawn from there (`$18338`)
    let end = 0x24A44 - 0x1000;
    let bg = match ll_formats::bytekiller::decode_stream(main, 0, end) {
        Ok(d) if d.len() == 32000 => ll_formats::st::interleaved(&d, 320, 200, 4),
        Ok(d) => {
            eprintln!(
                "warning: inventory screen unpacked to {} bytes, not 32000",
                d.len()
            );
            return None;
        }
        Err(e) => {
            eprintln!("warning: inventory screen: {e}");
            return None;
        }
    };
    let masked = |px: Vec<u8>| -> Vec<Option<u8>> {
        px.into_iter().map(|c| (c != 0).then_some(c)).collect()
    };
    // 16-wide pieces (`$6578` → `icon_blit16` `$65CC`): ST word-interleaved rows of 8
    // bytes, colour 0 transparent
    let st16 = |addr: usize, rows: usize| {
        at(addr, rows * 8).map(|d| masked(ll_formats::st::interleaved(d, 16, rows, 4)))
    };
    // 32-wide pieces (`$6906`): per row the four planes one after another, 4 bytes each
    let planar32 =
        |addr: usize| ll_formats::amiga::row_planar(at(addr, 16 * 16)?, 32, 16, 4).map(masked);
    let mut sprites = vec![
        // `$F60E`: the frame of every slot box left of x `$108` (the ring, the chest/book
        // boxes), and of the hand and shield boxes beside the portraits
        ("slot_frame", 16, st16(0x24A44, 16)?),
        ("slot_frame_portrait", 16, st16(0x26792, 16)?),
        // `$F2D2`: the ring rotation arrows beside a portrait, 16×6 (`$263B2` forward,
        // `$263EA` back; `+$70` lit while clicked, `$E242`)
        ("ring_forward", 16, st16(0x263B2, 6)?),
        ("ring_back", 16, st16(0x263EA, 6)?),
        ("ring_forward_lit", 16, st16(0x26422, 6)?),
        ("ring_back_lit", 16, st16(0x2645A, 6)?),
        // `$F25A`: the FORCE button, the scales, by `$E243`: level, tipped while FORCE goes
        // into the hand item (1), tipped the other way while the item's charge goes into
        // FORCE (2)
        ("force", 32, planar32(0x26492)?),
        ("force_fill", 32, planar32(0x26592)?),
        ("force_drain", 32, planar32(0x26692)?),
        // `$F27E`: the eye (sleep; `+$80` closed while asleep, object `+$07` bit 5), the
        // disk (save/load), the mouth (eat/drink; `+$80` its second frame, toggled 5 times
        // when something is consumed, `$E314`/`$E316`)
        ("sleep", 16, st16(0x26812, 16)?),
        ("sleep_asleep", 16, st16(0x26892, 16)?),
        ("disk", 16, st16(0x26912, 16)?),
        ("mouth", 16, st16(0x26A12, 16)?),
        ("mouth_eating", 16, st16(0x26A92, 16)?),
    ];
    // `$F5E6`: a formation grid cell's marker by its value n (1-4), `$24A44 + n·$80`
    for (n, name) in [
        "formation_marker_1",
        "formation_marker_2",
        "formation_marker_3",
        "formation_marker_4",
    ]
    .into_iter()
    .enumerate()
    {
        sprites.push((name, 16, st16(0x24A44 + 0x80 * (n + 1), 16)?));
    }
    Some(InventoryPieces {
        background: (320, 200, bg),
        sprites,
        colours: vec![
            // `text_small` colours: labels (8), values (14; a current value below its
            // maximum 6, above it 11), the hand item's name (10), the weight figure (6)
            ("label", vec![8]),
            ("value", vec![14]),
            ("value_low", vec![6]),
            ("value_high", vec![11]),
            ("item_name", vec![10]),
            ("weight", vec![6]),
            // `$F8E6`..: FOOD, WATER, FORCE bars; food and water turn 11 below 30
            ("bar_food", vec![12]),
            ("bar_water", vec![13]),
            ("bar_force", vec![10]),
            ("bar_low", vec![11]),
            // names and the shown member's frame: 11 + member (as the main panel)
            ("member", vec![11, 12, 13, 14]),
            ("clear", vec![0]),
        ],
        layout: inventory_layout(),
    })
}

/// The retail inventory screen as data (docs/ui.md, Inventory screen): positions are pixels of
/// the 320×200 screen, `[x, y]` or zones `[x, y, w, h]`.
fn inventory_layout() -> serde_json::Value {
    serde_json::json!({
        "screen": [320, 200],
        // `$12D38`: slot 0 (the hand) and slots 1-15 (the pack, four rows), 16×16 boxes
        "slot_size": [16, 16],
        "hand": [140, 48],
        "pack": [[59, 30], [40, 30], [21, 30],
                 [21, 47], [40, 47], [59, 47], [78, 47],
                 [78, 64], [59, 64], [40, 64], [21, 64],
                 [21, 81], [40, 81], [59, 81], [78, 81]],
        // `$12D98`: a chest's or book's six boxes (its `+$12 +$18 +$1C +$20 +$22 +$24`),
        // only while one is in the hand
        "container": [[168, 31], [187, 31], [206, 31], [168, 48], [187, 48], [206, 48]],
        // the portrait strip (`$E322`): per member a 54×47 zone (`$12E4C`, a left click shows
        // that member), its hand and shield boxes (`$12D78`, `$12D88`: the drop targets for
        // giving and the shield), the ring arrows (`$12E5E`, 8×8 zones), the name on a black
        // 49×6 bar, and the shown member's frame (`$1E64`, 74×47 lines, colour member)
        "portraits": [
            {"zone": [265, 0, 54, 47], "hand": [264, 13], "shield": [293, 7],
             "ring": [[253, 12], [253, 23]], "name": [266, 38], "frame": [246, 0, 74, 47]},
            {"zone": [265, 49, 54, 47], "hand": [264, 62], "shield": [293, 56],
             "ring": [[253, 61], [253, 72]], "name": [266, 87], "frame": [246, 49, 74, 47]},
            {"zone": [265, 98, 54, 47], "hand": [264, 111], "shield": [293, 105],
             "ring": [[253, 110], [253, 121]], "name": [266, 136], "frame": [246, 98, 74, 47]},
            {"zone": [265, 147, 54, 47], "hand": [264, 160], "shield": [293, 154],
             "ring": [[253, 159], [253, 170]], "name": [266, 185], "frame": [246, 147, 74, 47]},
        ],
        // `$12E80`, `$12E8E`: the buttons (FORCE repeats while held; interaction.md)
        "buttons": [
            {"name": "force", "at": [137, 31], "zone": [137, 31, 32, 16],
             "images": ["force", "force_fill", "force_drain"]},
            {"name": "sleep", "at": [125, 165], "zone": [125, 165, 16, 16],
             "images": ["sleep", "sleep_asleep"]},
            {"name": "mouth", "at": [148, 165], "zone": [148, 165, 16, 16],
             "images": ["mouth", "mouth_eating"]},
            {"name": "disk", "at": [186, 165], "zone": [186, 165, 16, 16],
             "images": ["disk"]},
        ],
        // `text_small`: 6-row lines; codes 1 newline, 2 c colour, 3 n skip n pixels
        "text": {
            // `$F83A`/`$F824`: the hand item's name, then WEIGHT: and for a module with
            // `+$36` bit 0 clear MAGIK FORCE:charge/max
            "item_name": {"at": [123, 69], "colour": "item_name"},
            "item_weight": {"at": [123, 77], "colour": "label"},
            // `$E0FC`: TOTAL / WEIGHT:000.00 KG. (colour 11 when overloaded)
            "total_weight": {"at": [14, 101], "colour": "value"},
            // `$F850`: COMBAT LVL, MAGIK LVL, STRENGTH, HEALTH, ARMOUR; values from (189, 101)
            "stats": {"at": [123, 101], "colour": "label", "values_at": [189, 101]},
            // `$F8D4`: FOOD, WATER, FORCE
            "bars_label": {"at": [129, 134], "colour": "label"},
            // `$F526`: the shown member's name under the formation grids
            "member_name": {"at": [24, 182], "colour": "member"},
            "save_load": {"at": [206, 165], "colour": "value", "lines": ["SAVE/", "LOAD", "GAME"]},
            "presets": {"at": [17, 123], "lines": ["F1 F2 F3 F4 F5"]},
        },
        // `$169A` fills: x 160, 4 rows, length = the value (0-70)
        "bars": [
            {"name": "food", "at": [160, 134], "h": 4, "colour": "bar_food", "low_below": 30},
            {"name": "water", "at": [160, 140], "h": 4, "colour": "bar_water", "low_below": 30},
            {"name": "force", "at": [160, 146], "h": 4, "colour": "bar_force"},
        ],
        // the formation editor (party.md, Formations): 11×11 cells, preset buttons 18×6
        "formation": {
            "grids": [[9, 131], [66, 131]], "cell": [11, 11], "cells": [4, 4],
            "presets": [[13, 123], [31, 123], [49, 123], [67, 123], [85, 123]],
            "preset_size": [18, 6],
        },
        // pieces of the background worth reusing, `[x, y, w, h]` in background.png
        "regions": {
            // the crest with its ribbons, and the whole top band with the corner scrolls
            "crest": [48, 4, 141, 53],
            "header": [3, 4, 242, 53],
            // the rope the frames are made of: a 2×6 vertical and a 6×2 horizontal tile
            "rope_v": [9, 42, 2, 6],
            "rope_h": [120, 93, 6, 2],
            // the rope-framed panes (outer rope included): the pack and total weight, the
            // hand and item line (under the crest), the stats and bars, the buttons; the
            // formation grids; the portrait strip (four figures)
            "pane_pack": [9, 12, 110, 106],
            "pane_hand": [117, 12, 122, 83],
            "pane_stats": [117, 93, 122, 68],
            "pane_buttons": [117, 159, 122, 30],
            "formation_grids": [9, 131, 100, 44],
            "portrait_strip": [246, 0, 74, 196],
        },
    })
}

/// An attached-sprite pointer image (`ll_formats::amiga::attached_sprite`), 0 transparent.
pub(super) fn pointer(d: &[u8]) -> Option<Vec<Option<u8>>> {
    let px = ll_formats::amiga::attached_sprite(d)?;
    Some(px.into_iter().map(|c| (c != 0).then_some(c)).collect())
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

/// The makers' intro (docs/sources.md; assets/analysis/sw/drafts/cinematics.md, Shadowlands
/// intro): the IFF ANIM of the SKR program disk's intro program (`intro.anim`, read by
/// `ll_formats::amiga::program_disk`); its player shows frames 0–171 only. The Atari ST disk
/// 1 holds the same ANIM (not read yet); VF, AGA and DOS have no intro.
fn intro(s: &Sources, provenance: &mut Vec<(String, String)>) -> Option<super::CinemaPiece> {
    let m = s.amiga_program.as_ref()?;
    let data = m.files.get("intro.anim")?.to_vec();
    provenance.push(("cinema/intro".into(), m.id.clone()));
    Some(super::CinemaPiece {
        id: "intro",
        kind: super::CinemaKind::IffAnim,
        data,
        // the counter `$1800` = $AB: frames 0–171 (172 shown)
        frames: Some(172),
        scrolls: Vec::new(),
    })
}

/// How Shadowlands plays its cinema pieces (`Pieces::sequences`).
fn sequences() -> Vec<super::Sequence> {
    use super::Step;
    vec![
        super::Sequence {
            id: "intro",
            // the SKR intro program `$1000`–`$10DA`: frame 0 shown, then each next frame once
            // the vblank counter `$17FE` reaches 5 (10 frames a second), 172 frames, no fades,
            // silent, unskippable (cinematics.md); then the loader shows the title
            source: "SKR intro $1000-$10DA, counter $1800 = $AB, wait $17FE >= 5 [static]",
            // the last frame (the logo) held 3 s before the main menu comes in (the user,
            // 2026-12-19: retail cuts to the plain title picture at once)
            steps: vec![Step::Play {
                piece: "intro",
                per_frame: 5,
                back: false,
                hold: 150,
            }],
            // the title tune from the intro on, into the main menu (the user, 2026-12-19;
            // retail's intro is silent: D-C34)
            music: Some("title"),
        },
        super::Sequence {
            id: "ending",
            // the win path `$163D2`: 150 frames' wait (`$184D4` × $96), `end.dat` loaded, then
            // `ending_play` `$16152` with d0 = 0 (forward only), d1 = 0 (once), d2 = 50 (each
            // frame held until the vblank counter `$32F9E` reaches 50, `$163A6`), then the
            // program hangs on the last frame (`bra.b *`, `$1642E`)
            source: "$163D2, $16152, $163A6 [static]; hangs on the last frame (O16) [emulator]",
            steps: vec![
                Step::Black { vblanks: 150 },
                Step::Play {
                    piece: "end",
                    per_frame: 50,
                    back: false,
                    hold: 0,
                },
                Step::Stay,
            ],
            // the title tune over the ending too, carrying on into the main menu (the
            // user, 2026-12-19: retail's ending is silent; D-C34)
            music: Some("title"),
        },
    ]
}

#[cfg(test)]
mod tests {
    /// The inventory screen's art comes out of the SKR program whole: the background unpacks
    /// (its checksum holds) to 320×200, every button names baked pieces, and the layout has
    /// 15 pack slots, 6 container boxes and 4 portraits. Skipped without the game data.
    #[test]
    fn inventory_pieces_from_the_amiga_program() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../gamedata/shadowlands/amiga/disk1.adf");
        let Ok(adf) = std::fs::read(&p) else {
            eprintln!("skipping: {} not present", p.display());
            return;
        };
        let main = ll_formats::amiga::program_disk(&adf).unwrap().main;
        let inv = super::inventory_pieces(&main).expect("SKR program");
        let (w, h, bg) = &inv.background;
        assert_eq!((*w, *h, bg.len()), (320, 200, 64000));
        let names: Vec<&str> = inv.sprites.iter().map(|s| s.0).collect();
        for b in inv.layout["buttons"].as_array().unwrap() {
            for i in b["images"].as_array().unwrap() {
                assert!(names.contains(&i.as_str().unwrap()), "{i}");
            }
        }
        assert_eq!(inv.layout["pack"].as_array().unwrap().len(), 15);
        assert_eq!(inv.layout["container"].as_array().unwrap().len(), 6);
        assert_eq!(inv.layout["portraits"].as_array().unwrap().len(), 4);
        // another build (here: the bytes shifted) gives none
        assert!(super::inventory_pieces(&main[32..]).is_none());
    }
}
