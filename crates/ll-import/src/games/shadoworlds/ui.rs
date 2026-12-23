//! Shadoworlds' party UI art (docs/shadoworlds-ui.md): the main screen's strip (four face
//! panels and the one shared figure, `ui/strip.json`) and the inventory screen that shows
//! the whole party (`ui/party_inventory.json`).
//!
//! The art is in the Amiga main program (canon; addresses below are runtime addresses, the
//! program loaded at `$1000`). Without the Amiga program disk it comes from DOS: `G.BLK` 5
//! holds the same pieces in runs byte-identical to the program (`G5_RUNS`), `SW.EXE` the
//! strip's palette and the face remap tables, `G.BLK` 12 the inventory background. The two
//! damage masks and the mouse pointers aren't found in the DOS files (the pointers' DOS
//! format isn't decoded), so a DOS-only bake has none.
//!
//! The faces are `faces.dat` (DOS `G.BLK` 4) from the data medium: a new game's default
//! squad (the HACKER, SOLDIER, SCOUT and MERC).

use super::super::{Sources, UiPalette, UiSheet};
use ll_formats::{amiga, st};

/// Runs of `G.BLK` 5 byte-identical to the Amiga program: (`G.BLK` 5 offset, Amiga address,
/// length). A piece may span two runs (the back ring arrow). The 16 bytes at `0x0816` serve
/// twice: as the end of the run from `$28B02` and as the away helmet's first row (`$29068`);
/// both are zero in the program.
const G5_RUNS: [(usize, usize, usize); 9] = [
    (0x0000, 0x285F4, 0x0510), // the skull
    (0x0816, 0x29068, 0x0010), // the away helmet's first row
    (0x0790, 0x28B02, 0x0096),
    (0x0826, 0x29078, 0x15E0), // the helmets, shoulders, the figure
    (0x1E96, 0x28344, 0x0203), // the formation pawns
    (0x2099, 0x28B8B, 0x03DD), // the ring arrows, eye, disk, injector
    (0x2476, 0x2A658, 0x1100), // lit parts, patches, bars, box frames, lens, boom
    (0x3576, 0x2B958, 0x0080), // the figure's skull head
    (0x35F6, 0x282C4, 0x0080), // the slot frame
];

/// Where the art is read from.
enum Art<'a> {
    /// The Amiga main program.
    Amiga(&'a [u8]),
    /// DOS `G.BLK` 5 and `SW.EXE`.
    Dos { g5: &'a [u8], exe: &'a [u8] },
}

impl Art<'_> {
    /// `n` bytes at Amiga address `addr`.
    fn at(&self, addr: usize, n: usize) -> Option<Vec<u8>> {
        match self {
            Art::Amiga(main) => main
                .get(addr - 0x1000..addr - 0x1000 + n)
                .map(<[u8]>::to_vec),
            Art::Dos { g5, .. } => (addr..addr + n)
                .map(|a| {
                    let (g, base, _) = G5_RUNS
                        .iter()
                        .find(|&&(_, b, len)| (b..b + len).contains(&a))?;
                    g5.get(g + a - base).copied()
                })
                .collect(),
        }
    }

    /// Amiga-only bytes (none on DOS).
    fn amiga(&self, addr: usize, n: usize) -> Option<Vec<u8>> {
        match self {
            Art::Amiga(_) => self.at(addr, n),
            Art::Dos { .. } => None,
        }
    }

    /// 16 bytes of a table: at Amiga `addr`, or in `SW.EXE` at `exe_off`.
    fn table(&self, addr: usize, exe_off: usize) -> Option<[u8; 16]> {
        let d = match self {
            Art::Amiga(_) => self.at(addr, 16)?,
            Art::Dos { exe, .. } => exe.get(exe_off..exe_off + 16)?.to_vec(),
        };
        d.try_into().ok()
    }

    /// ST pixels, `w`×`h` palette indices (word-interleaved, 4 planes).
    fn st(&self, addr: usize, w: usize, h: usize) -> Option<Vec<u8>> {
        Some(st::interleaved(&self.at(addr, w * h / 2)?, w, h, 4))
    }

    /// A transparent piece: ST pixels with colour 0 transparent (`blit16_xy` `$720C` →
    /// `icon_blit16` `$7260`, the mask the OR of the planes).
    fn piece(&self, addr: usize, w: usize, h: usize) -> Option<Vec<Option<u8>>> {
        Some(masked(self.st(addr, w, h)?))
    }

    /// An opaque piece.
    fn opaque(&self, addr: usize, w: usize, h: usize) -> Option<Vec<Option<u8>>> {
        Some(self.st(addr, w, h)?.into_iter().map(Some).collect())
    }

    /// A 1-bit mask drawn in `colour` (Amiga only): rows of `stride` words.
    fn mask(&self, addr: usize, w: usize, h: usize, stride: usize, colour: u8) -> Option<Px> {
        let bits = amiga::bit_mask(&self.amiga(addr, h * stride * 2)?, w, h, stride)?;
        Some(bits.into_iter().map(|b| b.then_some(colour)).collect())
    }

    /// The UI font's glyph table for ' '..'z' (`FONT_GLYPHS` glyphs of `FONT_BYTES`): at
    /// `$23A8` + 16·code in the program, at `FONT_EXE` in `SW.EXE` (byte-identical).
    fn font(&self) -> Option<Vec<u8>> {
        let n = FONT_GLYPHS * FONT_BYTES;
        match self {
            Art::Amiga(_) => self.at(0x23A8 + FONT_FIRST * FONT_BYTES, n),
            Art::Dos { exe, .. } => exe.get(FONT_EXE..FONT_EXE + n).map(<[u8]>::to_vec),
        }
    }

    /// A mouse pointer (Amiga only): 16×16, its colours the sprite colours 16–31.
    fn pointer(&self, addr: usize) -> Option<Px> {
        super::super::shadowlands::pointer(&self.amiga(addr, 128)?)
    }
}

type Px = Vec<Option<u8>>;

fn masked(px: Vec<u8>) -> Px {
    px.into_iter().map(|c| (c != 0).then_some(c)).collect()
}

/// The UI font (`text_box_print` `$2B72`, glyphs drawn by `sub_2d0e`): glyph c at `$23A8` +
/// 16·c, 7 rows of one word each (the glyph left-aligned in it), byte 14 its advance (0: 4
/// pixels). Codes ' '..'z'; every glyph is at most 3 pixels wide. DOS `SW.EXE` holds the same
/// table at `FONT_EXE`.
const FONT_FIRST: usize = 0x20;
const FONT_GLYPHS: usize = 91;
const FONT_BYTES: usize = 16;
const FONT_ROWS: usize = 7;
const FONT_EXE: usize = 0x112DE;
/// A glyph's cell in the baked image: 4 pixels (no glyph is wider than 3).
const FONT_CELL: usize = 4;

/// The font as a piece (glyph cells side by side, colour 8: white in both palettes, drawn
/// as a mask) and its description: `first`, `count`, `cell`, `advances` (each glyph's, 0
/// read as 4).
fn font(art: &Art) -> Option<(Px, serde_json::Value)> {
    let d = art.font()?;
    let w = FONT_GLYPHS * FONT_CELL;
    let mut px: Px = vec![None; w * FONT_ROWS];
    let mut advances = Vec::new();
    for g in 0..FONT_GLYPHS {
        let b = &d[g * FONT_BYTES..(g + 1) * FONT_BYTES];
        for r in 0..FONT_ROWS {
            let word = u16::from_be_bytes([b[2 * r], b[2 * r + 1]]);
            for x in 0..FONT_CELL {
                if word & (0x8000 >> x) != 0 {
                    px[r * w + g * FONT_CELL + x] = Some(8);
                }
            }
        }
        advances.push(if b[14] == 0 { 4 } else { b[14] });
    }
    let spec = serde_json::json!({
        "image": "font", "first": FONT_FIRST, "count": FONT_GLYPHS,
        "cell": [FONT_CELL, FONT_ROWS], "advances": advances,
    });
    Some((px, spec))
}

/// A face: 48×54 ST, `$510` bytes each.
const FACE: usize = 0x510;

/// The two sheets, or none when the program (or DOS's `G.BLK` 5 and `SW.EXE`) isn't there
/// or isn't the known build.
pub(super) fn sheets(
    s: &Sources,
    faces: Option<&[u8]>,
    provenance: &mut Vec<(String, String)>,
) -> Vec<UiSheet> {
    // `palette_set_panel` `$17542` starts `lea $E1B8,a0` (the strip's palette) and
    // `inv_unpack_bg` has `lea $282C4,a0; lea $471F0,a1` at `$10E92`: the known build
    let amiga = s.amiga_main().filter(|(m, main)| {
        let known = main.get(0x17546 - 0x1000..0x1754C - 0x1000)
            == Some(&[0x41, 0xF9, 0, 0, 0xE1, 0xB8])
            && main.get(0x10E92 - 0x1000..0x10E9E - 0x1000)
                == Some(&[0x41, 0xF9, 0, 2, 0x82, 0xC4, 0x43, 0xF9, 0, 4, 0x71, 0xF0]);
        if !known {
            eprintln!(
                "warning: {}: not the known Shadoworlds program, its party UI art isn't taken",
                m.id
            );
        }
        known
    });
    let (art, id) = if let Some((m, main)) = amiga {
        (Art::Amiga(main), m.id.clone())
    } else if let Some(m) = &s.dos
        && let (Some(g5), Some(exe)) = (m.files.get("G/05.bin"), m.files.get("SW.EXE"))
    {
        (Art::Dos { g5, exe }, m.id.clone())
    } else {
        eprintln!("note: no party UI art for this source (ui/strip.json, ui/party_inventory.json)");
        return Vec::new();
    };
    let faces: Vec<Vec<u8>> = faces
        .filter(|f| f.len() >= 4 * FACE)
        .map(|f| {
            (0..4)
                .map(|m| st::interleaved(&f[m * FACE..], 48, 54, 4))
                .collect()
        })
        .unwrap_or_default();
    if faces.is_empty() {
        eprintln!("warning: no faces.dat (G.BLK 4): the party UI has no faces");
    }
    let mut out = Vec::new();
    match strip(&art, &faces) {
        Some(sheet) => {
            provenance.push(("strip".into(), id.clone()));
            out.push(sheet);
        }
        None => {
            eprintln!("warning: {id}: the main-screen strip's art is incomplete (ui/strip.json)")
        }
    }
    let background = match &art {
        Art::Amiga(main) => inventory_background(main, 0x27C0C - 0x1000, 0x282C4 - 0x1000),
        Art::Dos { .. } => s.dos.as_ref().and_then(|m| {
            let d = m.files.get("G/12.bin")?;
            inventory_background(d, 4, ll_formats::bytekiller::packed_len(d).ok()?)
        }),
    };
    match background.and_then(|bg| party_inventory(&art, &faces, bg)) {
        Some(sheet) => {
            provenance.push(("party inventory".into(), id));
            out.push(sheet);
        }
        None => eprintln!(
            "warning: {id}: the inventory screen's art is incomplete (ui/party_inventory.json)"
        ),
    }
    out
}

/// The inventory background: a ByteKiller stream at `d[start..end]` (read backwards), 32,000
/// bytes unpacked, a 320×200 ST screen (`inv_unpack_bg` `$10E8C`; DOS `G.BLK` 12 from its
/// byte 4, its first long the stream's end).
fn inventory_background(d: &[u8], start: usize, end: usize) -> Option<Vec<u8>> {
    match ll_formats::bytekiller::decode_stream(d, start, end) {
        Ok(b) if b.len() == 32000 => Some(st::interleaved(&b, 320, 200, 4)),
        Ok(b) => {
            eprintln!(
                "warning: inventory screen unpacked to {} bytes, not 32000",
                b.len()
            );
            None
        }
        Err(e) => {
            eprintln!("warning: inventory screen: {e}");
            None
        }
    }
}

/// The figure's six leader-colour patches (`$140F6`: x, y on the screen, rows), from
/// `$2AA78` + `$148`·(leader − 1), one after another.
const PATCHES: [(usize, usize, usize); 6] = [
    (162, 157, 3),
    (151, 163, 5),
    (174, 163, 5),
    (162, 171, 8),
    (154, 187, 10),
    (173, 187, 10),
];

/// The figure's lit parts (`figure_lit_parts` `$140BA`): name, `panel_highlight` bit, x, y on
/// the screen, rows, image.
const LIT: [(&str, u8, usize, usize, usize, usize); 5] = [
    ("head", 0, 157, 146, 16, 0x2A658),
    ("arm_right", 4, 172, 152, 30, 0x2A6D8),
    ("arm_left", 3, 145, 152, 30, 0x2A7C8),
    ("leg_right", 6, 166, 172, 28, 0x2A8B8),
    ("leg_left", 5, 151, 172, 28, 0x2A998),
];

/// The figure's origin on the screen.
const FIG: (usize, usize) = (128, 146);

/// The main screen's strip, in its own palette (`panel_palette` `$E1B8`).
fn strip(art: &Art, faces: &[Vec<u8>]) -> Option<UiSheet> {
    let palette = match art {
        Art::Amiga(_) => art.at(0xE1B8, 32)?,
        // `SW.EXE` 0x192D7: the same 16 words, little-endian
        Art::Dos { exe, .. } => exe
            .get(0x192D7..0x192D7 + 32)?
            .chunks(2)
            .flat_map(|w| [w[1], w[0]])
            .collect(),
    };
    // a face pixel p shows as remap[p] (`faces_build_normal` `$14A40` through
    // `face_remap_normal` `$143D2`; the head lamp's through `face_remap_lamp` `$143C2` at
    // draw time, `panel_face_lamp` `$14310`); DOS `SW.EXE` 0xB071 / 0xB061
    let normal = art.table(0x143D2, 0xB071)?;
    let lamp = art.table(0x143C2, 0xB061)?;
    let mut images: Vec<(String, usize, Px)> = Vec::new();
    let mut add = |name: String, w: usize, px: Px| images.push((name, w, px));
    for (m, f) in faces.iter().enumerate() {
        let remap = |t: &[u8; 16]| f.iter().map(|&p| Some(t[p as usize & 15])).collect();
        add(format!("face_m{m}"), 48, remap(&normal));
        add(format!("face_lamp_m{m}"), 48, remap(&lamp));
    }
    add("skull".into(), 48, art.opaque(0x285F4, 48, 54)?);
    add("helmet".into(), 64, art.piece(0x29728, 64, 54)?);
    add("helmet_away".into(), 64, art.piece(0x29068, 64, 54)?);
    for m in 1..4 {
        // 32×9 row-planar (`blit32_xy` `$75B2`), colour 0 transparent
        let d = art.at(0x29DE8 + 0x90 * (m - 1), 0x90)?;
        add(
            format!("shoulder_m{m}"),
            32,
            masked(amiga::row_planar(&d, 32, 9, 4)?),
        );
    }
    for (k, off) in [0, 0x98, 0x130].into_iter().enumerate() {
        add(format!("mic_{k}"), 16, art.piece(0x2B590 + off, 16, 19)?);
    }
    add("lens".into(), 16, art.piece(0x2B510, 16, 16)?);
    for m in 0..4 {
        add(
            format!("box_hand_m{m}"),
            16,
            art.piece(0x2B110 + 0x100 * m, 16, 16)?,
        );
        add(
            format!("box_slot1_m{m}"),
            16,
            art.piece(0x2B190 + 0x100 * m, 16, 16)?,
        );
    }
    for (name, addr) in [
        ("ring_back", 0x28B88),
        ("ring_forward", 0x28BC0),
        ("ring_back_lit", 0x28BF8),
        ("ring_forward_lit", 0x28C30),
    ] {
        add(name.into(), 16, art.piece(addr, 16, 7)?);
    }
    // the damage displays: `blit_mask48_c11` `$14866` (colour 11) and `blit_mask32_c12`
    // `$148D8` (colour 12); not in the DOS files
    let damage = [
        art.mask(0x28544, 48, 15, 4, 11),
        art.mask(0x285BC, 32, 14, 2, 12),
    ];
    if let [Some(taken), Some(dealt)] = damage {
        add("damage_taken".into(), 48, taken);
        add("damage_dealt".into(), 32, dealt);
    }
    let figure = art.opaque(0x29F98, 64, 54)?;
    add("figure".into(), 64, figure.clone());
    add("figure_dead_head".into(), 16, art.piece(0x2B958, 16, 16)?);
    for (name, _, _, _, rows, addr) in LIT {
        add(format!("lit_{name}"), 16, art.piece(addr, 16, rows)?);
    }
    // the figure in each leader's colours: the base (member 0's red), and for leaders 1–3
    // the six patches, each piece also on its own
    add("figure_m0".into(), 64, figure.clone());
    for m in 1..4 {
        let mut composed = figure.clone();
        let mut addr = 0x2AA78 + 0x148 * (m - 1);
        for (k, (x, y, rows)) in PATCHES.into_iter().enumerate() {
            let px = art.piece(addr, 16, rows)?;
            addr += rows * 8;
            for (i, c) in px.iter().enumerate() {
                let (px_x, px_y) = (x - FIG.0 + i % 16, y - FIG.1 + i / 16);
                if c.is_some() && px_x < 64 {
                    composed[px_y * 64 + px_x] = *c;
                }
            }
            add(format!("patch_m{m}_{k}"), 16, px);
        }
        add(format!("figure_m{m}"), 64, composed);
    }
    // the pointers (`ui_block` +$10E): sprites, in colours 16–31, which `$174A8` loads with
    // the screen's palette (the level's on the main screen; the copper split loads only
    // colours 0–15 for the strip)
    let mut level_images = Vec::new();
    for (name, addr) in [
        ("pointer_arrow", 0x27A88),
        ("pointer_reticle_closed", 0x27A08),
        ("pointer_reticle_open", 0x27B08),
        ("pointer_reticle_pressed", 0x27B88),
    ] {
        if let Some(px) = art.pointer(addr) {
            level_images.push((name.to_string(), 16, px));
        }
    }
    let (glyphs, font_spec) = font(art)?;
    images.push(("font".into(), FONT_GLYPHS * FONT_CELL, glyphs));
    let mut layout = strip_layout(normal, lamp);
    layout["font"] = font_spec;
    Some(UiSheet {
        name: "strip",
        palette: UiPalette::Own(palette),
        images,
        level_images,
        colours: vec![
            // the name (`text_box_print` `$2B72`) and the HP bar (`$13A78`): 11 + member
            ("member", vec![11, 12, 13, 14]),
            // a panel is cleared to colour 0 before it is drawn (`$1411C`)
            ("clear", vec![0]),
            // damage numbers: taken in colour 11, dealt in colour 8 (on the colour-12 block)
            ("damage_taken", vec![11]),
            ("damage_dealt", vec![8]),
        ],
        layout,
    })
}

/// The strip as data (docs/shadoworlds-ui.md). Positions are pixels of the 320×200 screen
/// (`[x, y]`, zones `[x, y, w, h]`); "panel" positions are relative to a face panel's origin,
/// "figure" ones to the figure's. A piece name with `{m}` is one per member.
fn strip_layout(normal: [u8; 16], lamp: [u8; 16]) -> serde_json::Value {
    let rel = |x: usize, y: usize| [x - FIG.0, y - FIG.1];
    let parts: Vec<serde_json::Value> = LIT
        .iter()
        .map(|&(name, bit, x, y, _, _)| {
            serde_json::json!({
                "name": name, "highlight_bit": bit, "at": rel(x, y), "image": format!("lit_{name}"),
            })
        })
        .collect();
    let patches: Vec<serde_json::Value> = PATCHES
        .iter()
        .enumerate()
        .map(|(k, &(x, y, _))| serde_json::json!({"at": rel(x, y), "image": format!("patch_m{{m}}_{k}")}))
        .collect();
    serde_json::json!({
        "screen": [320, 200],
        // `party_portrait_layout` `$13C66`, table `$13CB4`; zones `panel_zone_table` `$15022`
        // (the faces, then the figure); one layout (Esc only refreshes)
        "panel_size": [64, 54],
        "faces_at": [[0, 146], [64, 146], [192, 146], [256, 146]],
        "figure_at": [FIG.0, FIG.1],
        // one face panel (`panel_member_draw` `$1411C`, `panel_member_overlay` `$14536`), in
        // drawing order; redrawn only when dirty (twice, once per buffer)
        "panel": {
            // 1. cleared to colour "clear"
            // 2. unless away: the face (`panel_face_draw` `$143E2`), opaque: the skull when
            //    dead, the head-lamp face while the lamp is on (ctrl +$2A bit 7, and once
            //    more after it goes off), else the normal face
            "face": {"at": [16, 0], "image": "face_m{m}", "lamp": "face_lamp_m{m}",
                     "dead": "skull"},
            // 3. unless away: the microphone boom (`panel_mic_swing` `$14AEE`), frame by
            //    swing step (ctrl +$AB, 0-3): `mic_frame_offsets` `$14B4A`, x 32 +
            //    `mic_frame_x` `$14B52`. A new leader swings 0 → 1 → 2 (down to the mouth)
            //    and stays; the old leader 2 → 3 → 0; one step per panel redraw
            "mic": {"y": 15, "x": 32, "frames": ["mic_0", "mic_1", "mic_2"],
                    "step_frame": [0, 1, 2, 1], "step_dx": [6, 2, 3, 2], "leader_step": 2},
            // 4. the helmet, or the closed-visor one when away
            "helmet": {"at": [0, 0], "image": "helmet", "away": "helmet_away"},
            // 5. unless away: the shoulder in the member's colour (member 0's red is in the
            //    helmet), the head lamp's lens while the lamp is on
            "shoulder": {"at": [21, 45], "image": "shoulder_m{m}", "members": [1, 2, 3]},
            "lens": {"at": [46, 17], "image": "lens"},
            // 6. the name (ctrl +$7C) in the UI font ("font", `text_box_print` `$2B72`),
            //    always
            "name": {"at": [6, 0], "colour": "member"},
            // 7. nothing more when dead; when away only the damage taken. Otherwise:
            // the box frames (only for the leader and members in the leader's sight), then
            // the items' inventory icons in them (slot 0 the hand, slot 1; the picked box
            // in mode 5 as a flat white silhouette, colour 8), the ring arrows (lit only on
            // the leader's panel while its highlight bit is set), damage taken, dealt.
            // Zones `panel_box_zones` `$152BE`; buttons 7-10 (`panel_button_jt` `$BD34`)
            "boxes": [
                {"slot": 0, "at": [0, 38], "frame": "box_hand_m{m}", "zone": [0, 40, 16, 16],
                 "button": 7},
                {"slot": 1, "at": [16, 38], "frame": "box_slot1_m{m}", "zone": [16, 40, 16, 16],
                 "button": 8},
            ],
            "silhouette_colour": 8,
            "ring": [
                {"name": "back", "at": [0, 31], "image": "ring_back", "lit": "ring_back_lit",
                 "zone": [0, 31, 8, 8], "button": 9, "highlight_bit": 2,
                 "action": "rotate_ring_back", "cursor_mode": 12},
                {"name": "forward", "at": [8, 31], "image": "ring_forward",
                 "lit": "ring_forward_lit", "zone": [8, 31, 8, 8], "button": 10,
                 "highlight_bit": 1, "action": "rotate_ring_forward", "cursor_mode": 12},
            ],
            // `portrait_dmg_display` `$147B2` (ctrl +$44, else +$48) and `panel_dmg_dealt`
            // `$1472E` (+$46, else +$4A; melee only): the mask, then up to 3 digits (capped
            // at 999), each leading zero dropped moving the text `zero_skip` px right; a
            // value stays for two redraws. Absent from a DOS-only bake: no mask image
            "damage_taken": {"mask": "damage_taken", "at": [0, 6], "text": [23, 10],
                             "colour": "damage_taken", "max": 999, "zero_skip": 2},
            "damage_dealt": {"mask": "damage_dealt", "at": [0, 39], "text": [10, 42],
                             "colour": "damage_dealt", "max": 999, "zero_skip": 2},
            // `party_hp_bars` `$139F2`, every pass, alive and HP > 0: length
            // max(1, 22·min(HP, max)/max), the rest of the 22 px cleared; the frame is in
            // the helmet
            "hp_bar": {"x": 40, "y": 49, "w": 22, "h": 2, "colour": "member"},
        },
        // the shared figure (`panel_figure_draw` `$13FD2`), drawn every pass: the leader's
        // figure (opaque; `figure_m{m}` = the base `figure` with leader m's `patches`), the
        // skull head if the leader is dead, then each set `panel_highlight` bit's lit part
        "figure": {
            "image": "figure_m{m}", "base": "figure", "patches": patches,
            "dead_head": {"at": rel(158, 146), "image": "figure_dead_head"},
            "parts": parts,
            // `figure_button_zones` `$1504C`, relative to the figure, first match wins (the
            // leg before the arm where they overlap); none while the leader's HP is 0.
            // Buttons 0 and 1 (x 400) are SL's ring arrows, never hit
            "buttons": [
                {"button": 2, "part": "leg_right", "zone": [38, 21, 18, 27], "highlight_bit": 6,
                 "action": "walk", "cursor_mode": 2},
                {"button": 3, "part": "arm_left", "zone": [17, 6, 16, 29], "highlight_bit": 3,
                 "action": "attack_use", "cursor_mode": 6},
                {"button": 4, "part": "arm_right", "zone": [44, 6, 16, 29], "highlight_bit": 4,
                 "action": "take", "cursor_mode": 3},
                {"button": 5, "part": "leg_left", "zone": [18, 21, 18, 27], "highlight_bit": 5,
                 "action": "walk_formation", "cursor_mode": 4},
                {"button": 6, "part": "head", "zone": [30, 0, 16, 14], "highlight_bit": 0,
                 "action": "examine", "cursor_mode": 10, "held": "head_lamp"},
            ],
        },
        // the pointer (`ui_block` +$10E image, +$114 hotspot): the arrow by default; in the
        // examine and attack/use modes the reticles (closed off the map or out of sight,
        // open over a visible cell, pressed while the button is down). Level palette images
        "pointer": {
            "arrow": "pointer_arrow", "arrow_hotspot": [0, 0],
            "reticle_closed": "pointer_reticle_closed", "reticle_open": "pointer_reticle_open",
            "reticle_pressed": "pointer_reticle_pressed", "reticle_hotspot": [8, 8],
        },
        // for reference: the faces are baked through them already (`faces.dat` pixel p →
        // strip colour remap[p])
        "face_remap": {"normal": normal, "lamp": lamp},
    })
}

/// The inventory screen in the inventory palette (`palettes.dat` entry 4).
fn party_inventory(art: &Art, faces: &[Vec<u8>], background: Vec<u8>) -> Option<UiSheet> {
    let mut images: Vec<(String, usize, Px)> = vec![(
        "background".into(),
        320,
        background.into_iter().map(Some).collect(),
    )];
    let mut add = |name: String, w: usize, px: Px| images.push((name, w, px));
    // `inv_slot_frame` `$282C4`; the formation pawns `$282C4` + n·`$80`, n 1-4
    add("slot_frame".into(), 16, art.piece(0x282C4, 16, 16)?);
    for n in 1..=4 {
        add(
            format!("pawn_{n}"),
            16,
            art.piece(0x282C4 + 0x80 * n, 16, 16)?,
        );
    }
    for m in 0..4 {
        add(
            format!("box_hand_m{m}"),
            16,
            art.piece(0x2B110 + 0x100 * m, 16, 16)?,
        );
        add(
            format!("box_slot1_m{m}"),
            16,
            art.piece(0x2B190 + 0x100 * m, 16, 16)?,
        );
    }
    // the lit bars (`inv_bar_art`): 22 rows, the left 8 columns of a 16-wide piece
    for (name, addr) in [
        ("bar_strength", 0x2AE50),
        ("bar_food", 0x2AF00),
        ("bar_battery", 0x2AFB0),
        ("bar_hp", 0x2B060),
    ] {
        let px = art.piece(addr, 16, 22)?;
        add(
            name.into(),
            8,
            px.chunks(16).flat_map(|r| r[..8].to_vec()).collect(),
        );
    }
    for (name, addr) in [
        ("eye", 0x28C68),
        ("eye_closed", 0x28CE8),
        ("disk", 0x28D68),
        ("injector", 0x28E68),
        ("injector_used", 0x28EE8),
    ] {
        add(name.into(), 16, art.piece(addr, 16, 16)?);
    }
    // a dead member (status 0): the skull from its row 4, 47 rows (`$102B2`: `$285F4` + `$60`)
    add("skull".into(), 48, art.piece(0x285F4 + 0x60, 48, 47)?);
    // the faces in their own colours (`$102CA`; not the main screen's remap), rows 4-50
    for (m, f) in faces.iter().enumerate() {
        add(
            format!("face_m{m}"),
            48,
            masked(f[4 * 48..51 * 48].to_vec()),
        );
    }
    if let Some(taken) = art.mask(0x28544, 48, 15, 4, 11) {
        add("damage_taken".into(), 48, taken);
    }
    // the pointer on this screen: the arrow, in the inventory palette (`$1056A` loads entry 4
    // into `$175D0`, whose colours `$174A8` also gives the sprites)
    if let Some(px) = art.pointer(0x27A88) {
        add("pointer_arrow".into(), 16, px);
    }
    let (glyphs, font_spec) = font(art)?;
    images.push(("font".into(), FONT_GLYPHS * FONT_CELL, glyphs));
    let mut layout = party_inventory_layout();
    layout["font"] = font_spec;
    Some(UiSheet {
        name: "party_inventory",
        palette: UiPalette::Entry(4),
        images,
        level_images: Vec::new(),
        colours: vec![
            // names: 11 + member; the slot and pawn colours are in the art
            ("member", vec![11, 12, 13, 14]),
            // labels (COMBAT LVL, TECH LVL, TOTAL WEIGHT, LOAD SAVE, F1-F5): 2; a level
            // label just raised, the current preset: 8
            ("label", vec![2]),
            ("label_lit", vec![8]),
            // level values, the weight figure, TOTAL WEIGHT while overloaded, a full charge
            ("value", vec![11]),
            // the held item's name
            ("item_name", vec![14]),
            ("clear", vec![0]),
        ],
        layout,
    })
}

/// The inventory screen as data (docs/shadoworlds-ui.md, Inventory screen): pixels of the
/// 320×200 screen. "member" positions are relative to member k's panel at (0, 50·k);
/// zones are `[x, y, w, h]`.
fn party_inventory_layout() -> serde_json::Value {
    serde_json::json!({
        "screen": [320, 200],
        // four member panels of 50 rows, x 0-237; then the side column
        "member_panel": {"size": [238, 50], "step": [0, 50]},
        "member": {
            // `inv_slot_zones` `$15086` (16×16 boxes): slot 0 the hand, 1 its partner (the
            // barrel slot), 2-9 and 10-15 the pack; the frames drawn at the zones for a
            // status-4 member (hand and slot 1 in the member's coloured pair, the rest
            // `slot_frame`); the icons for any member on the current level
            "slot_size": [16, 16],
            "slots": [[5, 30], [21, 30],
                      [109, 5], [125, 5], [141, 5], [157, 5], [173, 5], [189, 5], [205, 5],
                      [221, 5],
                      [141, 21], [157, 21], [173, 21], [189, 21], [205, 21], [221, 21]],
            "slot_frames": ["box_hand_m{m}", "box_slot1_m{m}"], "slot_frame": "slot_frame",
            // `$15186`: a crate's or medi kit's six boxes (record +$12 +$18 +$1C +$20 +$22
            // +$24), over the face while one is in the hand (frames `slot_frame`)
            "contents": [[7, 13], [23, 13], [39, 13], [55, 13], [39, 29], [55, 29]],
            "content_offsets": [0x12, 0x18, 0x1C, 0x20, 0x22, 0x24],
            // `inv_face_zones` `$15282`: a left click shows that member
            "face_zone": [0, 0, 54, 47],
            // status 2-4 and no container in hand: the face (rows 4-50 of `faces.dat`,
            // colour 0 transparent); status 0: the skull, at the same place; status 1:
            // nothing
            "face": {"at": [32, 0], "image": "face_m{m}", "dead": "skull"},
            "damage_taken": {"mask": "damage_taken"},
            // the name (ctrl +$7C), in the UI font ("font")
            "name": {"at": [5, 4], "colour": "member"},
            // `inv_draw_bars` `$11470`: HP, strength, food, battery; the empty bars are in
            // the background. q = ((v·16/max)·22 + 8)/16, capped at 21; q + 1 rows of the
            // lit art from the bottom (rows 21 - q .. 21 drawn at y 6 + row); none at v = 0
            "bars": [
                {"name": "hp", "x": 74, "image": "bar_hp"},
                {"name": "strength", "x": 82, "image": "bar_strength"},
                {"name": "food", "x": 90, "image": "bar_food", "max": 70},
                {"name": "battery", "x": 98, "image": "bar_battery"},
            ],
            "bar_top": 6, "bar_rows": 22,
            // `$11386`: labels (colour "label", "label_lit" for 600 ticks after a level-up)
            // and two-digit values (colour "value")
            "levels": {"at": [73, 31], "line": 8, "labels": ["COMBAT LVL:", "TECH   LVL:"],
                       "values_x": 119},
            // `inv_draw_weight` `$FEA0`: "TOTAL WEIGHT:" (colour "label", "value" while
            // overloaded) and "000.00 KG." (colour "value"), for a member on the current
            // level; in the panel of the member a held item came from, its name (colour
            // "item_name") and for a module with +$37 bit 5 its charge "cc/mm" at x 169
            // (colour "value" if full, else "label")
            "weight": {"at": [137, 39], "label": "TOTAL WEIGHT:", "unit": " KG."},
            "item_name": {"at": [137, 39], "charge_x": 169},
            // `inv_draw_eyes` `$10EC6`: alive and not away
            "eye": {"at": [238, 5], "zone": [238, 5, 20, 16], "image": "eye",
                    "asleep": "eye_closed"},
            "injector": {"at": [238, 24], "zone": [238, 24, 16, 16], "image": "injector",
                         "used": "injector_used", "used_passes": 10},
        },
        // `inv_eye_zones` `$15296` entry 4: the disk (save / load), drawn once
        "disk": {"at": [294, 178], "zone": [294, 178, 20, 16], "image": "disk"},
        "load_save": {"at": [270, 179], "line": 8, "lines": ["LOAD", "SAVE"], "colour": "label"},
        // the formation grids, drawn as diamonds (`inv_grid1_zones` `$151E8`,
        // `inv_grid2_zones` `$1522A`): cell 4r + c; a cell holding member + 1 draws
        // `pawn_{n}` at its point - (4, 3). Hit boxes: 5×11 (`$10850`), 11×11 (`$10DF2`)
        "formation": {
            "cell_hit": [5, 11], "cell_hit_drop": [11, 11], "pawn_offset": [-4, -3],
            "pawns": ["pawn_1", "pawn_2", "pawn_3", "pawn_4"],
            "grids": [
                {"name": "B1", "cells": [[277, 32], [281, 24], [285, 16], [289, 8],
                                         [281, 40], [285, 32], [289, 24], [293, 16],
                                         [285, 48], [289, 40], [293, 32], [297, 24],
                                         [289, 56], [293, 48], [297, 40], [301, 32]]},
                {"name": "B2", "cells": [[277, 99], [281, 91], [285, 83], [289, 75],
                                         [281, 107], [285, 99], [289, 91], [293, 83],
                                         [285, 115], [289, 107], [293, 99], [297, 91],
                                         [289, 123], [293, 115], [297, 107], [301, 99]]},
            ],
            // `inv_preset_zones` `$1526C` (12×9): F1-F5, labels at zone + (3, 1), colour
            // "label", the current one "label_lit"
            "preset_size": [12, 9],
            "presets": [[272, 145], [296, 145], [284, 153], [272, 161], [296, 161]],
            "preset_label": [3, 1],
        },
        "pointer": {"arrow": "pointer_arrow", "hotspot": [0, 0], "held_item_hotspot": [8, 8]},
    })
}

#[cfg(test)]
mod tests {
    use super::{Art, G5_RUNS};

    /// The checkout's Shadoworlds copies, found through the manifest: the Amiga program
    /// disk's image (`amiga/disk1.adf`) or a DOS file (`dos/G.BLK`).
    fn read(rel: &str) -> Option<Vec<u8>> {
        match rel.split_once('/') {
            Some(("amiga", _)) => crate::pipeline::checkout_disk("shadoworlds", "amiga-program"),
            Some(("dos", file)) => crate::pipeline::checkout_dos_file("shadoworlds", file),
            _ => None,
        }
    }

    /// `G.BLK` 5's runs are byte-identical to the Amiga program, and every piece of both
    /// sheets reads the same from DOS as from the Amiga (but the Amiga-only masks and
    /// pointers). Skipped without both copies.
    #[test]
    fn dos_art_matches_the_amiga_program() {
        let (Some(adf), Some(gblk), Some(exe)) = (
            read("amiga/disk1.adf"),
            read("dos/G.BLK"),
            read("dos/SW.EXE"),
        ) else {
            eprintln!("skipping: Shadoworlds Amiga program or DOS files not present");
            return;
        };
        let main = ll_formats::amiga::program_disk(&adf).unwrap().main;
        let entries = ll_formats::blk::entries(&gblk).unwrap();
        // stored Pack-Ice packed (the media layer unpacks it)
        let g5 = &ll_formats::ice::decode(entries[5]).unwrap()[..];
        for &(g, a, len) in &G5_RUNS {
            assert_eq!(
                g5[g..g + len],
                main[a - 0x1000..a - 0x1000 + len],
                "run {g:#x}"
            );
        }
        let faces = ll_formats::st::interleaved(&entries[4][..super::FACE], 48, 54, 4);
        let faces = vec![faces];
        let amiga = super::strip(&Art::Amiga(&main), &faces).unwrap();
        let dos = super::strip(&Art::Dos { g5, exe: &exe }, &faces).unwrap();
        let pal = |p: &super::UiPalette| match p {
            super::UiPalette::Own(w) => w.clone(),
            super::UiPalette::Entry(_) => unreachable!(),
        };
        assert_eq!(pal(&amiga.palette), pal(&dos.palette));
        assert_eq!(amiga.layout, dos.layout);
        let only_amiga = ["damage_taken", "damage_dealt"];
        let a: Vec<_> = amiga
            .images
            .iter()
            .filter(|i| !only_amiga.contains(&i.0.as_str()))
            .collect();
        assert_eq!(a.len(), dos.images.len());
        for (x, y) in a.iter().zip(&dos.images) {
            assert_eq!(x.0, y.0);
            assert!(x.2 == y.2, "{}", x.0);
        }
        assert_eq!(amiga.level_images.len(), 4);
        assert!(dos.level_images.is_empty());
        let bg_a = super::inventory_background(&main, 0x27C0C - 0x1000, 0x282C4 - 0x1000).unwrap();
        let g12 = entries[12];
        let bg_d =
            super::inventory_background(g12, 4, ll_formats::bytekiller::packed_len(g12).unwrap())
                .unwrap();
        assert!(bg_a == bg_d);
        let inv_a = super::party_inventory(&Art::Amiga(&main), &faces, bg_a).unwrap();
        let inv_d = super::party_inventory(&Art::Dos { g5, exe: &exe }, &faces, bg_d).unwrap();
        let only_amiga = ["damage_taken", "pointer_arrow"];
        let a: Vec<_> = inv_a
            .images
            .iter()
            .filter(|i| !only_amiga.contains(&i.0.as_str()))
            .collect();
        assert_eq!(a.len(), inv_d.images.len());
        for (x, y) in a.iter().zip(&inv_d.images) {
            assert!(x.0 == y.0 && x.2 == y.2, "{}", x.0);
        }
    }

    /// The layout's zones are the program's tables. Skipped without the Amiga program.
    #[test]
    fn layout_matches_the_program_tables() {
        let Some(adf) = read("amiga/disk1.adf") else {
            eprintln!("skipping: Shadoworlds Amiga program not present");
            return;
        };
        let main = ll_formats::amiga::program_disk(&adf).unwrap().main;
        let w = |a: usize| i16::from_be_bytes([main[a - 0x1000], main[a - 0x0FFF]]) as i64;
        // (x, y) lists ended by a negative x
        let pairs = |a: usize| {
            let mut v = Vec::new();
            let mut p = a;
            while w(p) >= 0 {
                v.push(serde_json::json!([w(p), w(p + 2)]));
                p += 4;
            }
            v
        };
        let inv = super::party_inventory_layout();
        let slots = pairs(0x15086);
        assert_eq!(slots[..16], inv["member"]["slots"].as_array().unwrap()[..]);
        for k in 0..4 {
            for s in 0..16 {
                let base = &inv["member"]["slots"][s];
                assert_eq!(
                    slots[k * 16 + s],
                    serde_json::json!([base[0], base[1].as_i64().unwrap() + 50 * k as i64])
                );
            }
        }
        assert_eq!(
            pairs(0x15186)[..6],
            inv["member"]["contents"].as_array().unwrap()[..]
        );
        assert_eq!(
            serde_json::Value::Array(pairs(0x151E8)),
            inv["formation"]["grids"][0]["cells"]
        );
        assert_eq!(
            serde_json::Value::Array(pairs(0x1522A)),
            inv["formation"]["grids"][1]["cells"]
        );
        assert_eq!(
            serde_json::Value::Array(pairs(0x1526C)),
            inv["formation"]["presets"]
        );
        assert_eq!(pairs(0x15296)[4], serde_json::json!([294, 178]));
        assert_eq!(pairs(0x15296)[0], serde_json::json!([238, 5]));
        assert_eq!(pairs(0x152AC)[0], serde_json::json!([238, 24]));
        let strip = super::strip_layout([0; 16], [0; 16]);
        // (x, y, w, h) zones ended by -1
        let rect = |a: usize| serde_json::json!([w(a), w(a + 2), w(a + 4), w(a + 6)]);
        for b in strip["figure"]["buttons"].as_array().unwrap() {
            let n = b["button"].as_u64().unwrap() as usize;
            assert_eq!(rect(0x1504C + 8 * n), b["zone"]);
        }
        for (i, b) in strip["panel"]["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .chain(strip["panel"]["ring"].as_array().unwrap())
            .enumerate()
        {
            assert_eq!(rect(0x152BE + 8 * i), b["zone"]);
        }
        for (m, at) in strip["faces_at"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                serde_json::json!([w(0x15022 + 8 * m), w(0x15024 + 8 * m)]),
                *at
            );
        }
    }
}
