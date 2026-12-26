//! Readers and decoders for the original Shadowlands (Teque/Domark, 1992) and Shadoworlds
//! (1993) data.
//!
//! This crate does no file-system I/O: everything works on byte slices, so it can be
//! used from a native importer as well as from a browser (wasm) importer.
//! Format documentation lives in `docs/` at the repository root.

pub mod amiga;
pub mod atari;
pub mod blk;
pub mod bytekiller;
pub mod flicker;
pub mod huf;
pub mod ice;
pub mod iff_anim;
pub mod iso;
pub mod level;
pub mod logic;
pub mod module;
pub mod protracker;
pub mod st;
pub mod text;
pub mod voc;

/// Errors produced while decoding original data.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad magic: expected {expected}")]
    BadMagic { expected: &'static str },
    #[error("data truncated: {0}")]
    Truncated(&'static str),
    #[error("corrupt stream: {0}")]
    Corrupt(&'static str),
    #[error("checksum mismatch (residue {0:#010x})")]
    Checksum(u32),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Version of the baked asset format (`bake.json` → `format`). Bump whenever consumers need
/// a re-bake. History: 2 = facing_map, flat wall-decal frames, full frame tables; 3 = footprint extents; 4 = stairs box faces;
/// 5 = stairs as a wedge (ramp, doorway, side); 6 = fountain/altar floor and float parts;
/// 7 = UI font; 8 = module class flags, objects' saved no-draw bit; 9 = `game` id,
/// level count read from bake.json, bakes under `baked/<game>/<source>/`; 10 = objects'
/// engine `archetype` and `mount`; 11 = railings (`rail` mount, `.rail`/`.post`/`.shadow`
/// parts), 32-pixel frames in 16-wide modules; 12 = railings as pipe runs with a profile
/// texture (`.rail`/`.shadow` images gone); 13 = railing knees: runs end at their posts, posts
/// placed on the rail lines (`at`), the profile taken from the posts; 14 = furniture boxes
/// (`box` mount, `.top`/`.sidez`/`.sidex`/`.above` parts); 15 = shadowless frames
/// (Shadoworlds' chairs); 16 = box sides inset under the top (`inset`, table legs), shadows'
/// soft edge; 17 = box sides split into slab (on the top's edge, `.slabz`/`.slabx`) and legs
/// (inset), short dark bridges kept out of shadows; 18 = box top as a rectangle over the
/// footprint, box fit with the legs' inset; 19 = box fit from the legs' feet, inset per axis;
/// 20 = levels' `floor` -1 for no floor (outside cells, sky), `sky` backgrounds; 21 = the beyond
/// tile: levels' `ground` (Shadowlands), the sky (Shadoworlds); 22 = bake.json `start_level`;
/// 23 = `types.json` (behaviour components per type), frames' `lies_flat`; 24 = `solid`,
/// `trigger`, `creature` components; 25 = `touch`, `pit_proof`, `teleport_proof`,
/// `defers_hide` components, monsters' `avoid_pits`/`avoid_teleporters`/`avoid_plates`;
/// 26 = monster AI fields (`period`, `countdown`, `counter`, `scan`, `sight`, light and
/// ranged flags; `speed` renamed `scan_nibble`), objects' `glow`, levels' `daylight`,
/// `sentient` and `pursuit_speedup` components; 27 = objects' `carried`, monsters'
/// `damage_class`, the `attacks` and `missile` components and types' `fires`; 28 = the `item`,
/// `uses` and `approach` components, types' module `weight`; 29 = the `arrow` component and
/// the bows' `fires`; 30 = inventory icons (`sprites/<type>/icon_NN.png`, types' `icon`
/// rule) and scrolls' `spell` param.
/// 31 = sprites.json `scripts`: the whole offset table (the party's 20 scripts, not 7).
/// 32 = frames past a module's direction banks read with the facing's bank added, as retail
/// draws them, and flagged `fixed` in sprites.json.
/// 33 = the `light_sensor` component (`tlswitch`).
/// 34 = the main screen's per-member panel (`ui/panel.json`, `ui/panel/`, `ui/font_small.png`).
/// 35 = the sign message box (`ui/message.json`: colours per level palette, the small font).
/// 36 = painted backdrops cut out of free-standing wall tiles (`Pieces::wall_backdrops`).
/// 37 = magic: the `spell_effect`, `undead`, `freeze_proof` and `ward` components.
/// 38 = the inventory screen's art (`ui/inventory.json`, `ui/inventory/`).
/// 39 = the party's sprite per member look (`sprites/<type>/F_NN.mM.pP.png`, `member_looks`).
/// 40 = light remap tables per game (`Pieces::light_luts`): Shadoworlds' tile copies (`.l1`–`.l3`)
///      and ground tiles now use its own tables (they used Shadowlands').
/// 41 = monsters' sound ids (`behaviour.sounds`, module `+0x38..3B`).
/// 42 = the party sprite's `turn_sets` (direction sets of its fixed poses).
/// 43 = the title picture (`ui/title.png`).
/// 44 = Shadoworlds' party sprite read through its per-facing frame tables (its standing
///      frame was missing, every frame two places late).
/// 45 = door motions name their cutaway outline bit (Shadoworlds' sliding doors: 8).
/// 46 = Shadoworlds' party UI art: the main-screen strip (`ui/strip.json`) and the inventory
///      screen (`ui/party_inventory.json`).
/// 47 = Shadoworlds' UI font (`text_box_print` `$2B72`) in both of them (`font`).
/// 48 = objects' `undrawn` (input types with record +0x07 bit 2: hidden switches, light
///      sensors, plates; drawn before, never in retail).
/// 49 = Shadoworlds' keycards (type 4) carry their key code (Shadowlands' key layout); they
///      had none, so no card reader took them.
/// 50 = Shadoworlds' party sprite: its shared poses (past the per-facing tables) in facing 0's
///      bank in every set (they read each facing's bank: garbage away from facing 0).
/// 51 = Shadoworlds' guns: the projectiles' `shot` component, the recharge point (`recharger`
///      archetype, `uses: recharge`, its uses as an altar's), and its pistol no longer an
///      `arrow` bow (no `fires`).
/// 52 = a wall image is straightened only if the flat copy keeps its picture
///      (`iso::straighten_keeps`; Shadoworlds' light sensor had become a 2-row strip).
/// 53 = the intro's and the ending's pieces (`cinema/<id>/NN.png`) and `cinema.json` (their
///      frames, and the sequences that play them).
/// 54 = monsters with a frame table per direction pair read each table to its own end, not
///      the shortest one's: the death poses in the pair their death script turns to (the
///      Lyncher's, the Minotaur's, the mummy's ...), `fixed` like poses past the banks.
/// 55 = Shadoworlds' teleporter loops 3 frames, not Shadowlands' 4, and its type 7 has its
///      own archetype `column` with a `cycle` `span` (the specimen tanks, frames 9–11).
/// 56 = Shadoworlds' light strips (type 62) have their own archetype `strip`, looping their
///      4 frames (their flicker).
/// 57 = Shadoworlds' stasis pods (type 78) are no longer monsters: archetype `pod`, the `pod`
///      behaviour (their own tick), no monster record.
/// 58 = Shadoworlds' UI font cut a byte later (each glyph's own 8 rows); its black wall
///      screens (type 38) are nutrient dispensers: archetype `dispenser`, `uses: refill`,
///      their picture looping.
/// 59 = objects rebuilt by a committed model with the impure library (ll-import `models.rs`):
///      frames carry `faces`, baked as `.faceN` images (Shadowlands' table first).
/// 60 = object frames only in the palettes they differ in visibly among those they meet
///      (D-V24; carried items in one, D-V25): `palettes` per type maps each level palette
///      to the baked one.
/// 61 = the one-off 3D fits are gone (box, stairs wedge, altar float and floor parts,
///      fountain floor part): those objects are models; no `box`, `wedge`, `float`,
///      `floor_part` in sprites.json, no `box` mount.
/// 62 = floor tiles also for the views turned a quarter (`tiles/floor/NN.pP.lL.turned.png`,
///      the impure floor model's from-aside textures: ll-import `models::turned_tile`).
pub const BAKE_FORMAT: u32 = 62;

pub(crate) fn be32(d: &[u8], off: usize) -> Result<u32> {
    d.get(off..off + 4)
        .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
        .ok_or(Error::Truncated("u32 read past end"))
}

pub(crate) fn be16(d: &[u8], off: usize) -> Result<u16> {
    d.get(off..off + 2)
        .map(|b| u16::from_be_bytes(b.try_into().unwrap()))
        .ok_or(Error::Truncated("u16 read past end"))
}
