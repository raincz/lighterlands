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

mod ui;

/// `G.BLK` entries, by what they hold (the Shadowlands file of the same format).
mod g {
    pub const PALETTES: usize = 1; // palettes.dat
    pub const OBJECTS: usize = 2; // sprites.pak
    pub const LOGIC: usize = 3; // express.pak
    pub const FACES: usize = 4; // faces.dat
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
        // its own archetype for the specimen tanks' loop (`behaviour`)
        7 => TypeInfo {
            archetype: "column",
            box_frames: &[7, 8],
            shadowless_frames: &[5, 6],
            ..prop("upright")
        },
        // the shared interactive types: same class flags and record use as in Shadowlands
        1 | 3 | 5 | 6 | 8 | 9 | 13 | 14 | 18..=21 | 23..=26 | 39 | 41 => sl,
        // the WEAPON RECHARGE POINT: its uses left in +0x12, as the altar's (`twcharge+$182`)
        76 => TypeInfo {
            archetype: "recharger",
            record: RecordLayout {
                params: ParamKind::Altar,
                ..Default::default()
            },
            ..prop("wall")
        },
        // the stasis pods: class $8000 as a monster's, but their own tick (`teggs+$A4`)
        // and no creature bit (+0x27 = $0A): not monsters (`behaviour`, the rules' `pods`)
        78 => TypeInfo {
            archetype: "pod",
            ..prop("upright")
        },
        // the black wall screen: a nutrient dispenser (`behaviour`), not Shadowlands' fountain
        38 => TypeInfo {
            archetype: "dispenser",
            ..prop("wall")
        },
        // the light strips: their own archetype for their flicker (`behaviour`)
        62 => TypeInfo {
            archetype: "strip",
            ..prop("wall")
        },
        _ if class & CLASS_KIND == CLASS_MONSTER => TypeInfo {
            archetype: "monster",
            record: RecordLayout {
                params: ParamKind::Monster,
                ..Default::default()
            },
            ..prop("upright")
        },
        _ if class & CLASS_WALL != 0 => prop("wall"),
        // chests and books hold other objects, a scroll holds its spell, and a key (the
        // keycard) its code (+0x20, the code of the reader it opens), as in Shadowlands
        2 | 4 | 15 | 16 => TypeInfo {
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
    // the party UI (docs/shadoworlds-ui.md): the main screen's strip and the inventory screen
    let sheets = ui::sheets(
        s,
        get("faces.dat", g::FACES).ok().as_deref(),
        &mut provenance,
    );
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
        // the pistol (`tbow`) is a gun: it fires `tmissile` through the gun code
        // (`gun_pick_projectile` `$1307A`), which flies as a `shot`, not Shadowlands' arrow
        arrow: None,
        // no spells as released (shadoworlds-mechanics.md, Magic: present but unreachable)
        spell_effects: &[],
        shots,
        // the inventory screen's palette (`$1056A`: palettes `$46FF0` + 4 × 32)
        inventory_palette: 4,
        spell_icons: &super::SPELL_ICONS,
        // its main screen has no per-member figure panels but a strip of faces and one shared
        // figure, and its inventory screen shows the whole party: both are `sheets`
        panel: None,
        // its examine box (black inside, a blue bevelled frame, green text: party.md,
        // Light) isn't traced to palette indices
        message: None,
        // its inventory screen is a `sheets` entry (`party_inventory`)
        inventory: None,
        // each member's sprite in its colour, as Shadowlands' (`draw_object`'s member branch
        // `$F476`: the routine set `$F4D4` + 24·(record `+$26` + 1), whose blitters flip the
        // colour-15 pixels to 11 + member as `$D8B0`'s do [static]; that `+$26` holds the
        // member number is [inferred]); its fixed poses aren't turned with the view
        member_looks: Some(super::MemberLooks {
            type_name: "tplayer",
            tints: super::member_tints(),
            turn_sets: &[],
        }),
        sheets,
        // the program disk's 32,128-byte read (the title screen, shown before the language
        // menu); DOS `I.BLK` 6, the last picture of the intro script (docs/shadoworlds.md)
        title: super::title(s, "I/06.bin", &mut provenance),
        cinema: cinema(s, &mut provenance),
        sequences: sequences(),
        provenance,
    })
}

/// The gun projectiles' `shot` components (`ll_sim::behaviour::Shot`), read from their
/// modules' ticks: `tmissile+$194` (the pistol's, `tmiss1`'s code), `tflame+$B4`,
/// `tmiss1+$194`, `tlaser+$214`, `tlaser1+$254`, `tflame1+$214`, `tfraz+$314`,
/// `tfraz1+$AC`, `tgrenade+$394`; the muzzle offsets by aim (N, NE … NW) are the gun's
/// tables `$12E30`–`$12F20` (`gun_fire_shot` `$12E10`), one per projectile type; the burst
/// lights are the modules' `+0x23` tables by frame (shadoworlds-mechanics.md, Combat and
/// guns).
fn shots(kind: u16) -> Option<serde_json::Value> {
    use serde_json::json;
    const N: i8 = -16;
    const P: i8 = 16;
    // muzzle tables, (x, y) by aim
    let e30 = [
        [P, N],
        [P, N],
        [P, 0],
        [P, P],
        [0, P],
        [0, P],
        [N, 0],
        [N, N],
    ];
    let e58 = [
        [0, N],
        [0, N],
        [P, 0],
        [P, 0],
        [0, P],
        [0, P],
        [N, 0],
        [N, 0],
    ];
    let e80 = [
        [0, N],
        [0, N],
        [N, P],
        [N, P],
        [0, P],
        [0, P],
        [P, P],
        [P, P],
    ];
    let ea8 = [
        [0, N],
        [P, N],
        [P, 0],
        [P, P],
        [0, P],
        [N, P],
        [N, 0],
        [N, N],
    ];
    let ed0 = ea8;
    let ef8 = [
        [0, N],
        [0, N],
        [P, 0],
        [P, P],
        [0, P],
        [N, P],
        [N, 0],
        [N, N],
    ];
    let f20 = [
        [0, N],
        [0, N],
        [P, 0],
        [P, 0],
        [0, P],
        [0, P],
        [N, 0],
        [N, 0],
    ];
    let v = match kind {
        // tmissile, tmiss1: frame 0 for the launch countdown (+0x29 = 3), flying at frame 1
        // from the tick it runs out; a hit fades 2-4, removed at 5
        28 => json!({"wait": 3, "step_at_launch": true, "fly": [1, 1], "hit": 2, "end": 5,
                     "muzzle": e30}),
        68 => json!({"wait": 3, "step_at_launch": true, "fly": [1, 1], "hit": 2, "end": 5,
                     "muzzle": e80}),
        // tflame: a stream, at least 1 a hit; burst range 13 frames, removed at 14
        67 => json!({"fly": [0, 0], "hit": 1, "end": 14, "stream": true, "min_one": true,
                     "muzzle": e58}),
        // tlaser: launched at frame 1, flying 2, 3, 1 …; a hit fades 5, 6, removed at 7
        69 => json!({"wait": 3, "fly": [1, 3], "hit": 5, "end": 7, "muzzle": ea8}),
        // tlaser1 (area): flying 1-4; bursts at frame 4, fades 5-7, removed at 8
        70 => json!({"wait": 1, "fly": [1, 4], "hit": 5, "end": 8, "area": true,
                     "light": [0x64, 0x32, 0x18, 0], "muzzle": ed0}),
        // tflame1 (area): flying 1, 2; bursts at frame 2, fades 3-6, removed at 7
        71 => json!({"wait": 1, "fly": [1, 2], "hit": 3, "end": 7, "area": true,
                     "light": [0x64, 0x58, 0x4C, 0x32], "muzzle": ef8}),
        // tfraz: flying at frame 1 (2 when started late); a hit fades 3-10, removed at 11
        72 => json!({"wait": 3, "fly": [1, 1], "hit": 3, "end": 11, "muzzle": ef8}),
        // tfraz1: tflame's stream, removed at 13
        73 => json!({"fly": [0, 0], "hit": 1, "end": 13, "stream": true, "min_one": true,
                     "muzzle": f20}),
        // tgrenade (area): flying 1-8; bursts at frame 9, fades 10-12, removed at 13
        74 => json!({"wait": 1, "fly": [1, 8], "hit": 10, "end": 13, "area": true,
                     "light": [0x64, 0x58, 0x4C, 0x32], "muzzle": f20}),
        _ => return None,
    };
    Some(v)
}

/// The UI font: glyphs '!'..'z', 8×8, 1 bit per pixel: in the Amiga program at 0x27D5, or in
/// `SW.EXE` at 0x10BA9 (the same glyphs; the layout of Shadowlands' font, with a squarer,
/// sci-fi typeface). Returns the glyphs and the medium they came from. (Cut a byte earlier,
/// until format 58, each glyph had the previous one's last row on top and lost its own: the
/// dot of '!' at the top of '"', the comma's tail over '-', '(' without its foot; letters and
/// digits, 5 rows tall, didn't show it.)
fn font(s: &Sources) -> (Option<Vec<u8>>, Option<String>) {
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let cut = |d: &[u8], off: usize| d.get(off..off + GLYPHS * 8).map(<[u8]>::to_vec);
    if let Some((m, main)) = s.amiga_main() {
        return (cut(main, 0x27d5), Some(m.id.clone()));
    }
    if let Some(m) = &s.dos
        && let Some(exe) = m.files.get("SW.EXE")
    {
        return (cut(exe, 0x10ba9), Some(m.id.clone()));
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
/// D-W9). Blocking keeps the retail states. Their frames come in sets of 8, so the cutaway
/// outline version is bit 3 (Shadowlands' sets of 4: bit 2; `Motion::outline_bit`).
///
/// Its tick routines also differ: the teleporter (`ttele+$80`: `addq` the frame, `cmpi #3`,
/// `clr`) loops 3 frames where Shadowlands' (`ttele+$88`: `andi #3`) loops 4; and type 7
/// (`tcolumn+$D2`), still furniture otherwise, loops frames 9, 10, 11 when a record's frame
/// is among them: the specimen tanks (files 02 and 06); the light strip (`tstrip+$B8`:
/// `frame = frame & ~3 | (frame + 1) & 3`) loops its 4 frames every tick, two pictures
/// alternating (0 = 2, 1 = 3): its flicker.
fn behaviour(archetype: &str) -> serde_json::Value {
    let mut b = super::behaviour(archetype);
    if matches!(archetype, "door_slide" | "door_slide_pair") {
        b["motion"]["fade"] = serde_json::json!(true);
        b["motion"]["outline"] = serde_json::json!(8);
    }
    if archetype == "teleporter" {
        b["cycle"]["len"] = serde_json::json!(3);
    }
    if archetype == "pod" {
        b["pod"] = serde_json::json!(true);
    }
    // the black wall screen (`fountain+$C2`): its picture loops frames 0, 1, 2 of its wall's
    // set (phase 3 stops it), a step per tick of the record's period (+0x10 = 2: every 3rd
    // game tick); an empty flask used on it becomes a NUTRIENT one; members stand $C0 in
    // front of it (module +0x36 bit 1)
    if archetype == "dispenser" {
        b["cycle"] = serde_json::json!({"len": 3, "period": 3, "stop_phase": 3});
        b["uses"] = serde_json::json!("refill");
        b["approach"] = serde_json::json!(0xC0);
    }
    if archetype == "strip" {
        b["cycle"] = serde_json::json!({"len": 4});
    }
    if archetype == "column" {
        b["cycle"] = serde_json::json!({"len": 1, "span": [9, 11]});
    }
    b
}

/// Shadoworlds' cinema pieces (docs/shadoworlds.md, Other archives): the ending (the Amiga
/// data disk's `end.dat`, DOS `G.BLK` 30+31), and the intro script's pieces from DOS
/// `I.BLK`: the Krisalis logo (1), the Teque London logo (2), the credits (3), the story
/// (4+5); the title (6) is `ui/title.png`.
fn cinema(s: &Sources, provenance: &mut Vec<(String, String)>) -> Vec<super::CinemaPiece> {
    use super::CinemaKind::{Anim, Picture};
    let pieces: [(&'static str, super::CinemaKind, &[&[&str]]); 5] = [
        ("end", Anim, &[&["end.dat"], &["G/30.bin", "G/31.bin"]]),
        ("logo", Anim, &[&["I/01.bin"]]),
        ("teque", Picture, &[&["I/02.bin"]]),
        ("credits", Picture, &[&["I/03.bin"]]),
        ("story", Anim, &[&["I/04.bin", "I/05.bin"]]),
    ];
    pieces
        .into_iter()
        .filter_map(|(id, kind, alts)| super::cinema_piece(s, id, kind, alts, provenance))
        .collect()
}

/// How Shadoworlds plays its cinema pieces (`Pieces::sequences`;
/// assets/analysis/sw/drafts/cinematics.md). The Amiga's, as canon: its boot's stage 2 plays
/// the intro hard-coded (`$202A`, table `$495E`), the same pieces and order as DOS's script
/// `a1+N51+N51+AA1+N60-` (docs/shadoworlds.md, Other archives).
fn sequences() -> Vec<super::Sequence> {
    use super::Step;
    // the Krisalis logo: forward and back, three passes (DOS: `[0xAFCD]` starts at 2), with no
    // frame delay (the Amiga's d2 = 0): taken as 2 vblanks, about the decode time [inferred]
    let logo = || Step::Play {
        piece: "logo",
        per_frame: 2,
        back: true,
        hold: 0,
    };
    // a picture: 0.64 s fade in (16 steps × 2 vblanks), 150 vblanks (3 s), 0.64 s fade out
    let picture = |piece| Step::Show {
        piece,
        vblanks: 150,
        fade: 32,
    };
    vec![
        super::Sequence {
            id: "intro",
            source: "SW Amiga stage 2 $202A, table $495E: logo d1 = 2, d2 = 0; pictures 32-vblank \
                     fades, 150-vblank holds; story forward, d2 = 11 [static]; silent on the \
                     Amiga (DOS starts M.BLK 0)",
            steps: vec![
                logo(),
                logo(),
                logo(),
                picture("teque"),
                picture("credits"),
                Step::Play {
                    piece: "story",
                    per_frame: 11,
                    back: false,
                    hold: 0,
                },
            ],
            // the title tune from the intro on, into the main menu (the user, 2026-12-19:
            // the Amiga's intro is silent, DOS's plays M.BLK 0; D-C34)
            music: Some("title"),
        },
        super::Sequence {
            id: "ending",
            // `ending_run` `$1904A`: a 16-vblank fade out (here black), the screen cleared,
            // the 50 frames forward once at 14 vblanks each, the palette blanked, then the
            // program hangs (`bra.s *`) on black; silent
            source: "SW Amiga ending_run $1904A: fade 16, 50 frames at 14 vblanks, palette \
                     blanked, hang [static]",
            steps: vec![
                Step::Black { vblanks: 16 },
                Step::Play {
                    piece: "end",
                    per_frame: 14,
                    back: false,
                    hold: 0,
                },
                Step::Black { vblanks: 50 },
            ],
            // the title tune over the ending too, carrying on into the main menu (the
            // user, 2026-12-19: retail's ending is silent; D-C34)
            music: Some("title"),
        },
    ]
}
