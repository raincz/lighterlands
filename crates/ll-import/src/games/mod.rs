//! Per-game knowledge. Each game's profile composes its raw pieces from the media available
//! (which file holds what, and which medium is preferred: Amiga, then Atari ST, then DOS) and
//! says what each retail type is to the engine: the canonical archetypes and mounts of the
//! bake format (`ll_sim::Archetype`, `ll_sim::Mount`, snake_case). The bake itself
//! (`crate::bake`) is shared.

pub mod shadowlands;
pub mod shadoworlds;

use crate::media::Medium;
use anyhow::{Result, bail};
use ll_formats::level::RecordLayout;

/// Engine-facing description of one retail object type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeInfo {
    /// `ll_sim::Archetype`, snake_case.
    pub archetype: &'static str,
    /// `ll_sim::Mount`, snake_case ("rail": split into rail, posts and shadow by the bake).
    pub mount: &'static str,
    /// How the type's code reads its record's type-specific fields.
    pub record: RecordLayout,
    /// Frames (facing 0) that are boxes (furniture): rebuilt in 3D by the bake, mount "box".
    pub box_frames: &'static [u16],
    /// Frames (facing 0) baked without their drawn shadow.
    pub shadowless_frames: &'static [u16],
}

impl TypeInfo {
    /// Drawn onto a wall face (or standing in an edge): its frames get a straightened copy.
    pub fn on_wall(self) -> bool {
        matches!(self.mount, "wall" | "wall_upright" | "edge")
    }
}

/// One retail object type (`Pieces::types` is indexed by type id).
pub struct TypeEntry {
    /// Sprite directory and provenance name (`sprites/<name>/`, objects' `type`).
    pub name: String,
    /// The type's module (sprites, class flags, scripts), if the source has it.
    pub module: Option<Vec<u8>>,
    pub info: TypeInfo,
}

/// Everything the bake reads, in the formats both games share.
pub struct Pieces {
    /// Game id (`ll_sim::Game`): "shadowlands" or "shadoworlds".
    pub game: &'static str,
    /// ST palettes, 32 bytes each.
    pub palettes: Vec<u8>,
    /// The level table (40-byte records).
    pub level_table: Vec<u8>,
    /// One map per level table entry.
    pub maps: Vec<Vec<u8>>,
    pub floor_tiles: Vec<u8>,
    pub wall_tiles: Vec<u8>,
    /// Indexed by type id.
    pub types: Vec<TypeEntry>,
    pub object_lists: Vec<u8>,
    pub logic: Vec<u8>,
    pub text: Vec<u8>,
    /// The UI font's glyph bytes, '!'..'z', 8 bytes each.
    pub font: Option<Vec<u8>>,
    pub audio: crate::audio::AudioPieces,
    /// Which medium each piece came from: (piece, medium id).
    pub provenance: Vec<(String, String)>,
    /// The three 16-entry colour-index remap tables the game makes every resident floor and
    /// wall tile's light copies with: dark, dim, full (party.md, Light, Drawing). Not in any
    /// data file; each profile reproduces its program's.
    pub light_luts: &'static [[u8; 16]; 3],
    /// Floor tiles (`floorsc.huf` indices) that show the sky, not ground: the engine draws
    /// a background there instead of a floor (Shadoworlds' starfield).
    pub sky_floor_tiles: &'static [u8],
    /// What the original draws on the map's edge ring and beyond (docs/levels.md). It shows
    /// as endless ground around the level, or as the sky when it's a sky tile.
    pub beyond: Beyond,
    /// Wall tiles that are free-standing objects with the ground painted around them
    /// (docs/levels.md, Painted backdrops): (`wallsc.huf` index, the backdrop's source colour
    /// indices). The bake makes those colours transparent where they connect to the face's
    /// border, so only the object stands on the edge.
    pub wall_backdrops: &'static [(u8, &'static [u8])],
    /// The game's world behaviours per archetype (`behaviour` with the profile's departures).
    pub behaviour: fn(&str) -> serde_json::Value,
    /// What a carryable type (module class bit 8) is to the party (`ll_sim::behaviour::ItemKind`,
    /// snake_case); None for a plain item.
    pub item_kind: fn(u16) -> Option<&'static str>,
    /// The level a new game starts on (index into the level table).
    pub start_level: usize,
    /// Is level `index` (level record word `+0x24`: `palette`) outdoors, lit by the day phase?
    pub daylight: fn(usize, u16) -> bool,
    /// The type the monsters' fireball attacks spawn (Shadowlands `$155C2`/`$1569C`: type
    /// `$11`, `tfireb`), if the game has one.
    pub fireball: Option<u16>,
    /// The type a party bow shoots (Shadowlands `party_bow_tick` `$105AA`: type 28,
    /// `tmissile`), if the game has one: the bows' `fires`, flying as an `arrow`.
    pub arrow: Option<u16>,
    /// The spell effect objects by retail type id (`ll_sim::behaviour::Effect`, snake_case):
    /// what each one does when a spell makes it (docs/magic.md, Effect objects). Empty for a
    /// game without spells; the module bits only spells read (undead, freeze-proof, the fire
    /// and water ward) are baked only for a game with spells.
    pub spell_effects: &'static [(u16, &'static str)],
    /// A gun projectile's `shot` component (`ll_sim::behaviour::Shot`) by retail type id:
    /// how its module flies, hits and fades. None for every type of a game without guns.
    pub shots: fn(u16) -> Option<serde_json::Value>,
    /// The palette the inventory screen fades in (`PALETTES.DAT` entry 4: Shadowlands `$E7A4`,
    /// Shadoworlds `$1056A`): the inventory icons' colours (docs/objects.md, Inventory icons).
    pub inventory_palette: usize,
    /// A scroll's icon by its spell (the program's table at `api $C6`).
    pub spell_icons: &'static [u8],
    /// The main screen's per-member panel (docs/ui.md), if the source has its art. Without it
    /// the bake writes no `ui/panel.json` and the game keeps its stand-in panel.
    pub panel: Option<PanelPieces>,
    /// The colours of the box a sign's message is shown in (docs/ui.md, Messages), if the
    /// game's is traced. The bake writes them per level palette into `ui/message.json`.
    pub message: Option<MessageColours>,
    /// The inventory screen's art (docs/ui.md, Inventory screen), if the source has it. The
    /// bake writes it in the inventory palette (`ui/inventory.json`, `ui/inventory/`); without
    /// it there is no `ui/inventory.json` and the game keeps its own look.
    pub inventory: Option<InventoryPieces>,
    /// The party's world sprite drawn in each member's colours (docs/objects.md, The party's
    /// sprite), if the game's is traced: the bake writes a copy of every frame per member
    /// look (`sprites/<type>/F_NN.mM.pP.png`).
    pub member_looks: Option<MemberLooks>,
    /// Screens' art each in one 16-colour palette (`UiSheet`): Shadoworlds' main-screen strip
    /// and inventory screen. Empty for a game whose UI art takes the other forms above.
    pub sheets: Vec<UiSheet>,
    /// The title picture, if the source has it: 32,128 bytes, a 128-byte header (the ST
    /// palette at +4) and a 320×200 ST word-interleaved screen (docs/sources.md). The bake
    /// writes it as `ui/title.png`.
    pub title: Option<Vec<u8>>,
    /// The full-screen pieces of the game's intro and ending (docs/assets.md, Ending): the
    /// bake writes each as frames under `cinema/<id>/` and lists them, with the sequences
    /// that play them, in `cinema.json`.
    pub cinema: Vec<CinemaPiece>,
    /// How the intro and the ending play those pieces.
    pub sequences: Vec<Sequence>,
}

/// One full-screen piece of the intro or the ending.
pub struct CinemaPiece {
    pub id: &'static str,
    pub kind: CinemaKind,
    /// The file as read (unpacked): an XOR-delta animation (`ll_formats::flicker`), an IFF
    /// ANIM (`ll_formats::iff_anim`) or a 32,128-byte picture in the title's format.
    pub data: Vec<u8>,
    /// Only the first this many frames are shown (the rest baked never).
    pub frames: Option<usize>,
    /// Text that the animation scrolls through a window in steps, to be played smoothly
    /// (`ScrollSpec`; design.md, Intro and ending).
    pub scrolls: Vec<ScrollSpec>,
}

/// A stretch of an animation whose frames only scroll text up through a window, a few rows a
/// frame (Shadowlands' ending: 7 rows a second). The bake rebuilds the text as one tall strip
/// (every pixel of the window that differs from the background frame, from all the frames
/// it passes through) with each frame's offset into it, so the player can move it smoothly.
#[derive(Clone, Copy, Debug)]
pub struct ScrollSpec {
    /// The first and last frame that scroll.
    pub first: usize,
    pub last: usize,
    /// The frame whose window shows no text: what lies under the strip in the window (the
    /// rest of the picture is the last frame's, which may differ from it outside the window).
    pub background: usize,
    /// The window: x, y, width, height (pixels of the 320×200 screen).
    pub window: (usize, usize, usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CinemaKind {
    Anim,
    IffAnim,
    Picture,
}

/// A sequence of pieces the game plays at one moment (`cinema.json` `sequences`): the
/// intro before the title, the ending after the win.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Sequence {
    pub id: &'static str,
    pub steps: Vec<Step>,
    /// The music track (`audio.json` id) playing from its start, carrying on after it (an
    /// intro's into the main menu); None: silent.
    pub music: Option<&'static str>,
    /// Where its timing comes from (addresses, [static] or [emulator]).
    pub source: &'static str,
}

/// One step of a `Sequence`. Times are in 50 Hz vblanks (retail's Amiga frame counter).
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// The screen black for `vblanks`.
    Black { vblanks: u32 },
    /// Piece `piece`'s frames in order, each held `per_frame` vblanks; with `back`, then
    /// back down to the first again (Shadoworlds' `a`); the last frame then held `hold`.
    Play {
        piece: &'static str,
        per_frame: u32,
        back: bool,
        hold: u32,
    },
    /// A picture piece faded in over `fade` vblanks, shown for `vblanks`, faded out over
    /// `fade` (from and to black).
    Show {
        piece: &'static str,
        vblanks: u32,
        fade: u32,
    },
    /// The last picture stays until the player goes on (retail hangs there).
    Stay,
}

/// The first of the data media holding one of `names` (case ignored), Pack-Ice unpacked:
/// the file and the medium's id.
fn data_file(s: &Sources, names: &[&str]) -> Option<(Vec<u8>, String)> {
    for m in s.data() {
        for n in names {
            if let Some(d) = m.files.get(n) {
                let d = if ll_formats::ice::is_ice(d) {
                    ll_formats::ice::decode(d).ok()?
                } else {
                    d.to_vec()
                };
                return Some((d, m.id.clone()));
            }
        }
    }
    None
}

/// A cinema piece read from the data media: the first medium holding all of one of the
/// alternatives' parts, joined (a `.BLK` animation split at 48 KiB); none found, a note.
fn cinema_piece(
    s: &Sources,
    id: &'static str,
    kind: CinemaKind,
    alternatives: &[&[&str]],
    provenance: &mut Vec<(String, String)>,
) -> Option<CinemaPiece> {
    for parts in alternatives {
        let mut data = Vec::new();
        let mut from = None;
        for p in *parts {
            match data_file(s, &[p]) {
                Some((d, m)) => {
                    data.extend(d);
                    from.get_or_insert(m);
                }
                None => {
                    from = None;
                    break;
                }
            }
        }
        let Some(from) = from else { continue };
        let ok = match kind {
            CinemaKind::Anim => ll_formats::flicker::is_flicker(&data),
            CinemaKind::IffAnim => ll_formats::iff_anim::is_anim(&data),
            CinemaKind::Picture => data.len() == ll_formats::amiga::TITLE_LEN as usize,
        };
        if !ok {
            eprintln!(
                "warning: {from}: {} isn't a {kind:?} piece",
                parts.join("+")
            );
            continue;
        }
        provenance.push((format!("cinema/{id}"), from));
        return Some(CinemaPiece {
            id,
            kind,
            data,
            frames: None,
            scrolls: Vec::new(),
        });
    }
    eprintln!("note: no {id} for this source (cinema/{id})");
    None
}

/// The type whose frames each party member draws in its own colours, and per member look the
/// colour-index remap that makes them.
pub struct MemberLooks {
    pub type_name: &'static str,
    pub tints: Vec<[u8; 16]>,
    /// Poses past the direction banks that come in one set per quarter, north, east,
    /// south, west in turn: (first frame, frames per set). Each is drawn as the fixed view
    /// sees it, so the renderer picks the set for the quarter as the turned view sees it.
    pub turn_sets: &'static [(u16, u16)],
}

/// The inventory screen's art as palette indices of the inventory palette, and the game's
/// description of the retail screen. The bake colours and writes it (`ui/inventory/`,
/// `ui/inventory.json`, docs/importer.md).
pub struct InventoryPieces {
    /// The full screen the pieces are drawn on: `w`×`h` palette indices, drawn opaque.
    pub background: (usize, usize, Vec<u8>),
    /// Small pieces: name, width, pixels (`None`: transparent).
    pub sprites: Vec<(&'static str, usize, Vec<Option<u8>>)>,
    /// Named palette indices the description refers to.
    pub colours: Vec<(&'static str, Vec<u8>)>,
    /// The game's description (pieces' meaning, positions on the retail screen, zones, text
    /// and colours); the bake adds file names and RGB colours.
    pub layout: serde_json::Value,
}

/// One screen's art in one 16-colour palette, as palette indices, and the game's description
/// of the retail screen. The bake colours and writes it as `ui/<name>.json` with its pieces
/// under `ui/<name>/` (docs/importer.md).
pub struct UiSheet {
    /// The manifest's name (`ui/<name>.json`).
    pub name: &'static str,
    pub palette: UiPalette,
    /// Pieces in `palette`: name, width, pixels (`None`: transparent; an opaque piece has
    /// none).
    pub images: Vec<(String, usize, Vec<Option<u8>>)>,
    /// Pieces drawn in the palette of the screen under them (the mouse pointer: the sprite
    /// colours 16–31 the game loads with the screen's palette), baked once per level palette
    /// the levels use.
    pub level_images: Vec<(String, usize, Vec<Option<u8>>)>,
    /// Named palette indices the description refers to (e.g. "member": one per member).
    pub colours: Vec<(&'static str, Vec<u8>)>,
    /// The game's description (positions, zones, which piece is drawn where and when); the
    /// bake adds the files, the palette as RGB and the colours.
    pub layout: serde_json::Value,
}

/// Where a `UiSheet`'s palette comes from.
pub enum UiPalette {
    /// The program's own: 16 big-endian ST words.
    Own(Vec<u8>),
    /// A `PALETTES.DAT` entry.
    Entry(usize),
}

/// A message box's colours as palette indices of the level's palette (Shadowlands
/// `message_box_draw` `$1CD0`: face 10, text 7, top and left 6, bottom 5, right 4; all 7 when the
/// sign's cell is dark, `msg_dark` `$1C1E`).
pub struct MessageColours {
    pub face: u8,
    pub ink: u8,
    /// The top and left lines.
    pub light: u8,
    pub bottom: u8,
    pub right: u8,
    /// The one colour of the whole box in a dark cell.
    pub dark: u8,
}

/// The main screen's per-member panel: its art as palette indices and the game's description
/// of it. The bake tints, colours and writes it (`ui/panel/`, `ui/panel.json`, docs/importer.md).
pub struct PanelPieces {
    pub w: usize,
    pub h: usize,
    /// Full-size images (palette indices, `w`×`h`, drawn opaque; colour 0 is black, not
    /// transparent): name → pixels.
    pub images: Vec<(&'static str, Vec<u8>)>,
    /// The party's faces, one per member (`w`×`h`), shown in place of the figure for an
    /// unavailable member.
    pub faces: Vec<Vec<u8>>,
    /// Per member: the colour-index remap applied to every full-size image and face (the
    /// member's colour).
    pub tints: Vec<[u8; 16]>,
    /// Highlight overlays: pixels of a lit image under a mask, `w` wide.
    pub parts: Vec<PanelPart>,
    /// Small pieces: name, width, pixels (`None`: transparent).
    pub sprites: Vec<(&'static str, usize, Vec<Option<u8>>)>,
    /// The panel's small font: the first character and 6-row glyphs (bit 15 leftmost).
    pub font: Option<(u8, Vec<[u16; 6]>)>,
    /// Named palette indices the description refers to (e.g. "member": one per member).
    pub colours: Vec<(&'static str, Vec<u8>)>,
    /// The game's description (sizes, positions, zones, buttons, layouts); the bake adds the
    /// file names, palettes and colours.
    pub layout: serde_json::Value,
}

/// One highlight overlay of the panel figure.
pub struct PanelPart {
    pub name: &'static str,
    /// Top row in the panel.
    pub y: usize,
    /// `w` × rows; `None` keeps what is under it.
    pub px: Vec<Option<u8>>,
}

/// The scroll icon per spell id (Shadowlands `spell_icon_tab` `$13E0C`; the same bytes in
/// Shadoworlds' Amiga program and both DOS programs). Icon 0 is the blank parchment of a
/// spent or unreadable scroll.
pub const SPELL_ICONS: [u8; 15] = [3, 3, 1, 1, 2, 1, 1, 4, 2, 3, 2, 3, 4, 2, 2];

impl Pieces {
    pub fn type_entry(&self, kind: u16) -> Option<&TypeEntry> {
        self.types.get(kind as usize)
    }
}

/// Where a game's *beyond tile* comes from.
pub enum Beyond {
    /// Not available (the program that holds it is missing).
    None,
    /// One tile built into the program, 32×16 palette indices (Shadowlands).
    Program(Vec<u8>),
    /// A floor tile per level: the high byte of the level record's second `extra` word
    /// (Shadoworlds).
    LevelFloorTile,
}

/// The media available for one game, by role.
#[derive(Default)]
pub struct Sources {
    pub amiga_program: Option<Medium>,
    pub amiga_data: Option<Medium>,
    pub atari_data: Option<Medium>,
    pub dos: Option<Medium>,
}

impl Sources {
    /// The media holding the game's data files, preferred first: Amiga, Atari ST, DOS.
    pub fn data(&self) -> impl Iterator<Item = &Medium> {
        [&self.amiga_data, &self.atari_data, &self.dos]
            .into_iter()
            .flatten()
    }

    /// The Amiga main program, if the program disk is present.
    pub fn amiga_main(&self) -> Option<(&Medium, &[u8])> {
        let m = self.amiga_program.as_ref()?;
        Some((m, m.files.get("main.bin")?))
    }

    pub fn is_empty(&self) -> bool {
        self.amiga_program.is_none() && self.data().next().is_none()
    }

    /// The preferred data medium, or an error naming what's missing.
    pub fn primary(&self, game: &str) -> Result<&Medium> {
        match self.data().next() {
            Some(m) => Ok(m),
            None => {
                bail!("{game}: no data disk or DOS copy (an Amiga program disk alone isn't enough)")
            }
        }
    }
}

/// The title picture (`Pieces::title`): the Amiga program disk's (its loader's 32,128-byte
/// read, `ll_formats::amiga::program_disk`), else the DOS file `dos_file` (Pack-Ice unpacked
/// if packed: Shadowlands `TITLE.CRU`, byte-identical to the Amiga's once unpacked).
fn title(s: &Sources, dos_file: &str, provenance: &mut Vec<(String, String)>) -> Option<Vec<u8>> {
    let len = ll_formats::amiga::TITLE_LEN as usize;
    if let Some(m) = &s.amiga_program
        && let Some(t) = m.files.get("title.bin")
        && t.len() == len
    {
        provenance.push(("title".into(), m.id.clone()));
        return Some(t.to_vec());
    }
    let m = s.dos.as_ref()?;
    let d = m.files.get(dos_file)?;
    let t = if ll_formats::ice::is_ice(d) {
        ll_formats::ice::decode(d).ok()?
    } else {
        d.to_vec()
    };
    if t.len() != len {
        eprintln!(
            "warning: {}: {dos_file} is {} bytes, not a title picture",
            m.id,
            t.len()
        );
        return None;
    }
    provenance.push(("title".into(), m.id.clone()));
    Some(t)
}

/// The raw pieces of a game, composed by its profile.
pub fn load(game: &str, s: &Sources) -> Result<Pieces> {
    match game {
        "shadowlands" => shadowlands::load(s),
        "shadoworlds" => shadoworlds::load(s),
        _ => bail!("unknown game {game}"),
    }
}

/// The world behaviours (`ll_sim::behaviour::Behaviour`, bake `types.json`) of an archetype:
/// the defaults both games share. The retail sources are the Shadowlands module tick routines
/// named per entry; a profile can depart from them per type.
pub fn behaviour(archetype: &str) -> serde_json::Value {
    use serde_json::json;
    // tsdoor / tsdoor1 position tables (module +0xB0): the sub-cell (x, y) low bytes per
    // direction (record +0x08 & 1) and phase. tsdoor (in a y-edge) slides along y, tsdoor1
    // (in an x-edge) along x; direction 1 slides the other way, so a pair's wings part.
    const TSDOOR: [[[u8; 2]; 4]; 2] = [
        [[0x00, 0x80], [0x00, 0x40], [0x00, 0x00], [0x00, 0x40]],
        [[0x00, 0x80], [0x00, 0xc0], [0x00, 0xff], [0x00, 0xc0]],
    ];
    const TSDOOR1: [[[u8; 2]; 4]; 2] = [
        [[0x80, 0xf0], [0x40, 0xf0], [0x00, 0xf0], [0x40, 0xf0]],
        [[0x80, 0xf0], [0xc0, 0xf0], [0xff, 0xf0], [0xc0, 0xf0]],
    ];
    // "sound": the event its own action plays (`ll_sim::sound::Sound`; the game's rules give
    // the effect id): a door or lever starting to move, a lock or slot accepting, a plate
    // pressed, a teleporter or exit sending, a secret wall opening (sound.md)
    match archetype {
        // ttorch tick ($0272): 4 flame frames every tick while lit; frames 12+ are burnt out
        "torch" => json!({
            "cycle": {"len": 4, "when_lit": true, "below_frame": 12},
            "light": {"intensity": 20.0},
        }),
        "door_swing" => json!({"motion": {"kind": "swing"}, "sound": "door_swing"}),
        "door_slide" => json!({"motion": {"kind": "slide", "path": TSDOOR}, "sound": "door_slide"}),
        "door_slide_pair" => json!({
            "motion": {"kind": "slide", "path": TSDOOR1, "pair": true}, "sound": "door_slide",
        }),
        "door_lift" => json!({"motion": {"kind": "lift"}, "sound": "door_slide"}),
        // triggers (module +0x36 bit 3): woken by a mover's box touching them
        "stairs" => json!({"transport": true, "trigger": true}),
        // tpit: drops what stands on it to its destination
        "pit" => json!({"transport": true, "trigger": true, "touch": "drop"}),
        "lever" => json!({"motion": {"kind": "toggle"}, "gate_input": true, "sound": "lever"}),
        // a lever drawn to blend into the wall
        "brick" => json!({
            "motion": {"kind": "toggle"}, "gate_input": true, "secret": true, "sound": "brick",
        }),
        // locks and coin slots take an item used on them (`tlock`, `tslot`; interaction.md)
        "lock" => json!({"gate_input": true, "uses": "key", "sound": "lock_opens"}),
        "slot" => json!({"gate_input": true, "uses": "coins", "sound": "coin_accepted"}),
        // tlswitch: a light sensor, on while its cell is lit (interaction.md); the same code
        // in Shadoworlds (shadoworlds-mechanics.md, Unchanged code)
        "wall_switch" => json!({"gate_input": true, "light_sensor": true}),
        // tfswitch tick: shows frame 1 while pressed
        "floor_switch" => json!({
            "gate_input": true, "pressed_frame": true, "trigger": true, "touch": "weigh",
            "sound": "plate",
        }),
        // texit: an editor marker; "show" keeps it undrawn ($2C84)
        "exit" => json!({
            "transport": true, "trigger": true, "never_drawn": true, "show_keeps_undrawn": true,
            "sound": "exit_step",
        }),
        // ttele tick (+0x88): 4 frames every tick
        "teleporter" => json!({
            "transport": true, "trigger": true, "touch": "send", "cycle": {"len": 4},
            "sound": "teleport",
        }),
        // water / fire bowl: 3 frames every other tick, phase 3 the dry fountain / unlit
        // bowl (the altar's rate is a guess)
        // members stand `$C0` in front of them, not `$60` (interaction.md, The approach point)
        "fountain" => json!({
            "cycle": {"len": 3, "period": 2, "stop_phase": 3}, "uses": "water", "approach": 0xC0,
        }),
        "altar" => json!({
            "cycle": {"len": 3, "period": 2, "stop_phase": 3}, "uses": "altar", "approach": 0xC0,
        }),
        // Shadoworlds' WEAPON RECHARGE POINT (`twcharge`): takes a gun or battery used on it
        "recharger" => json!({"uses": "recharge"}),
        // destroy module: removes its wall when triggered; never drawn
        "destroyable" => {
            json!({"removes_wall": true, "never_drawn": true, "sound": "wall_removed"})
        }
        "monster" => json!({"monster": true, "creature": true}),
        _ => json!({}),
    }
}

/// The members' colours, both games: each member's sprite blitter (Shadowlands `$D8B0`, its
/// panel routines `$123DC`..`$1276C`; Shadoworlds `$F4D4`, picked in `$F476`) flips planes of
/// the pixels that are colour 15 (all planes set): member 0 plane 2, 1 planes 0 and 1, 2 plane
/// 1, 3 plane 0, so 15 becomes 11, 12, 13, 14.
pub(super) fn member_tints() -> Vec<[u8; 16]> {
    (0..4u8)
        .map(|n| {
            let mut t: [u8; 16] = std::array::from_fn(|i| i as u8);
            t[15] = 11 + n;
            t
        })
        .collect()
}

#[cfg(test)]
mod tests {
    /// `SPELL_ICONS` is the Amiga program's `spell_icon_tab` (`$13E0C`; the program is
    /// loaded at `$1000`). Skipped without the game data.
    #[test]
    fn spell_icons_match_the_amiga_program() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../gamedata/shadowlands/amiga/disk1.adf");
        let Ok(adf) = std::fs::read(&p) else {
            eprintln!("skipping: {} not present", p.display());
            return;
        };
        let main = ll_formats::amiga::program_disk(&adf).unwrap().main;
        let at = 0x13E0C - 0x1000;
        assert_eq!(main[at..at + 15], super::SPELL_ICONS);
    }
}
