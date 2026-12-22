//! Loading the baked asset format (`ll-import bake` output). This is the only place the
//! simulation touches files.

use crate::{Archetype, Game, Mount};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

/// The bake format this build reads (`ll_formats::BAKE_FORMAT`; a test keeps them equal).
pub const BAKE_FORMAT: u32 = 57;

#[derive(Debug, Clone, Deserialize)]
pub struct LevelFile {
    pub palette: u16,
    pub width: u16,
    pub height: u16,
    pub floor_ids: [u8; 16],
    pub wall_ids: [u8; 16],
    /// Local floor slot per cell, -1 for no floor (outside the level, or sky).
    pub floor: Vec<i8>,
    pub north: Vec<i8>,
    pub west: Vec<i8>,
    /// Background image where there's no floor (relative to the bake), if any.
    #[serde(default)]
    pub sky: Option<String>,
    /// Endless ground around the level (relative to the bake), if any: a seamless image on
    /// the floor's diamond lattice.
    #[serde(default)]
    pub ground: Option<String>,
    /// Outdoors: the day phase sets every cell's base light (party.md, `light_reset`).
    #[serde(default)]
    pub daylight: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ObjectFile {
    /// Retail type name and id: provenance for debugging, never branched on by the engine.
    #[serde(rename = "type")]
    pub type_name: String,
    pub kind: u16,
    pub archetype: Archetype,
    #[serde(default)]
    pub mount: Mount,
    pub inactive: bool,
    pub x: f32,
    pub y: f32,
    pub frame: u16,
    pub facing: u8,
    pub on: bool,
    pub lit: bool,
    /// Saved state +0x14 bit 3: not drawn (unless the type is wall-mounted, see `SpriteType::class`).
    #[serde(default)]
    pub no_draw: bool,
    /// Never drawn, whatever its wall: an input type (module +0x27 bit 0: levers, switches,
    /// plates, bricks, locks, slots) whose record +0x07 bit 2 is set (the draw-list builder
    /// skips it: SL `$DE80`, SW `$FBF4`). A hidden developer switch, or a light sensor.
    #[serde(default)]
    pub undrawn: bool,
    /// Saved state +0x14 bit 0: carried by a creature or inside a container.
    #[serde(default)]
    pub carried: bool,
    pub weight: u8,
    pub id: u16,
    /// A container's contents (chests and books): indices into the level's list.
    #[serde(default)]
    pub contents: Vec<usize>,
    pub outputs: Vec<usize>,
    pub params: serde_json::Value,
    /// A light emitter's record light (`crate::light::Glow`), shining while `lit`.
    #[serde(default)]
    pub glow: Option<crate::light::Glow>,
    pub raw: String,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct GateInput {
    pub object: Option<usize>,
    pub reset_delay: u16,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct GateFile {
    pub all_inputs: bool,
    pub revert_on_release: bool,
    pub inputs: Vec<GateInput>,
    pub target: Option<usize>,
    pub action_code: u16,
    pub delay_ticks: u32,
    pub revert_after_ticks: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Scripts {
    pub offsets: Vec<u16>,
    pub code: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FrameInfo {
    pub x_off: i16,
    pub y_off: i16,
    pub w: u32,
    pub h: u32,
    /// A pose past the module's direction banks, drawn at the one facing its script sets
    /// (tplayer's swing, handling, death and cast poses; monster deaths; bursts). Its other
    /// image sets hold other banks' pixels, so the view doesn't turn it.
    #[serde(default)]
    pub fixed: bool,
    /// Straightened copy for wall decals.
    pub flat: Option<FlatInfo>,
    /// Tall stairs: ramp, doorway and side pieces (`ll_formats::iso::stairs_wedge`).
    pub wedge: Option<Wedge>,
    /// The frame has a part lying on the floor in front (fountain basin, altar shadow),
    /// baked as a separate `.floor` image of the frame's size.
    #[serde(default)]
    pub floor_part: bool,
    /// Drawn lying on the floor, clipped to its cell (low, descending stairs).
    #[serde(default)]
    pub lies_flat: bool,
    /// A floating object (the altar's fire bowl), baked as `.float`: drawn upright above the
    /// floor point this far from the object's position, in cells.
    #[serde(rename = "float")]
    pub float_part: Option<FloatPart>,
    /// A railing frame: the rail as runs of pipe, the posts baked as a `.post` image.
    pub rail: Option<RailPart>,
    /// Furniture as a box, baked as `.top`, `.sidez`, `.sidex` (and `.above`) images.
    #[serde(rename = "box")]
    pub boxed: Option<BoxPart>,
}

/// A frame rebuilt as a box (`ll_formats::iso::box_fit`): in cells from the object; heights
/// in original pixels. The top face is the `.top` image, a rectangle over the footprint
/// (`ll_formats::iso::TOP_TEXELS` texels per cell, row 0 at the +z edge), `height_px` up; the sides are straightened images `rows` high, whose columns are the
/// frame's; `.above` (if `above`: the floor point under its base) is what stands on the top,
/// drawn as a flat picture facing the original view.
#[derive(Debug, Clone, Deserialize)]
pub struct BoxPart {
    pub centre: [f32; 2],
    pub half: [f32; 2],
    pub height_px: f32,
    /// How far the sides (legs) stand in from the top's edge along x and z, in cells.
    #[serde(default)]
    pub inset: [f32; 2],
    pub rows: u32,
    pub above: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RailPart {
    /// The rail's height above the floor, in original screen pixels.
    pub height_px: f32,
    /// The shadow's screen offset from the rail (x right, y down), in pixels.
    pub shadow: [f32; 2],
    /// The pipe's width on screen, px (its cross-section is the type's `profile.pP.png`).
    pub tube_px: f32,
    /// The rail's centre lines in its plane: (x0, z0, x1, z1), cells from the object.
    pub runs: Vec<[f32; 4]>,
    pub posts: Vec<RailPost>,
}

/// A post's pixel box in the frame (columns x0..x1, rows y0..y1), its foot point in frame
/// pixels, and its place on the floor (x, z cells from the object, on the rail lines).
#[derive(Debug, Clone, Deserialize)]
pub struct RailPost {
    pub x0: u32,
    pub x1: u32,
    pub y0: u32,
    pub y1: u32,
    pub foot: [f32; 2],
    pub at: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct FloatPart {
    pub dx: f32,
    pub dz: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wedge {
    /// false: ramp up to the north edge, doorway on the north wall, side on the west edge.
    /// true: ramp up to the east edge, doorway on the east wall, side on the south edge.
    pub mirror: bool,
    /// Ramp height at the doorway wall, in original screen pixels.
    pub rise_px: f32,
    pub entry: WedgeFace,
    pub side: WedgeFace,
    /// The doorway opening: entry-face columns [a, b) along the wall from its start corner,
    /// from the ramp up to `door_top_px`. Cut through the real wall (a window from outside).
    pub door_cols: [u32; 2],
    pub door_top_px: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WedgeFace {
    pub w: u32,
    pub h: u32,
    /// Top edge height above the floor, in original screen pixels.
    pub top_px: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlatInfo {
    /// "x": lies on an edge along map x ('/'); "z": along map y ('\\').
    pub edge: String,
    pub h: u32,
    /// Top edge height above the floor, in original screen pixels.
    pub top_px: f32,
}

impl SpriteType {
    /// Frame `frame` as a view turned by `quarters` quarter turns from the original's sees it
    /// (positive as the creature facings turn, `Camera::facing_index`): a frame of a turn set
    /// moves to the set `quarters` further round (north → east → south → west); any other
    /// frame stays.
    pub fn turned_frame(&self, frame: usize, quarters: i32) -> usize {
        for &[first, len] in &self.turn_sets {
            let (first, len) = (first as usize, len.max(1) as usize);
            if frame >= first && frame < first + 4 * len {
                let (set, k) = ((frame - first) / len, (frame - first) % len);
                let set = (set as i32 + quarters).rem_euclid(4) as usize;
                return first + set * len + k;
            }
        }
        frame
    }

    /// Image set for a record direction. Falls back to the 4-set rule (`dir >> 1`) when the
    /// bake has no explicit map.
    pub fn facing(&self, dir: usize) -> usize {
        let n = self.facings.len().max(1);
        match &self.facing_map {
            Some(m) => m[dir & 7].min(n - 1),
            None if n >= 8 => dir & 7,
            None if n >= 4 => (dir & 7) >> 1,
            None => 0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpriteType {
    pub facings: Vec<Vec<Option<FrameInfo>>>,
    /// Record direction (0–7) → index into `facings`.
    pub facing_map: Option<[usize; 8]>,
    /// Module class flags (+0x24): bit 11 = wall-mounted (draw state managed every frame).
    #[serde(default)]
    pub class: u16,
    /// Footprint half-extents (x, y) in position units.
    pub extent: Option<[u16; 2]>,
    pub scripts: Option<Scripts>,
    /// The party's sprite: how many member looks the bake drew it in (each member's colours,
    /// `F_NN.mM.pP.png`; objects.md, The party's sprite); 0 for any other type.
    #[serde(default)]
    pub member_looks: usize,
    /// Fixed poses that come in a set per quarter (north, east, south, west): first frame,
    /// frames per set. The renderer turns the set with the view (`SpriteType::turned_frame`).
    #[serde(default)]
    pub turn_sets: Vec<[u16; 2]>,
}

/// Everything the simulation needs from one baked source.
pub struct GameData {
    pub game: Game,
    /// The bake's format (`bake.json` → `format`): `BAKE_FORMAT` or newer.
    pub format: u32,
    pub levels: Vec<LevelFile>,
    /// Per level (13 lists; level 14 has none).
    pub objects: Vec<Vec<ObjectFile>>,
    pub logic: Vec<Vec<GateFile>>,
    pub sprites: HashMap<String, Option<SpriteType>>,
    /// In-game messages (signs, scrolls…) by object id: lines of text.
    pub text: HashMap<u16, Vec<String>>,
    /// The level a new game starts on (index).
    pub start_level: usize,
    /// What each type does, by type name (`types.json`).
    pub types: HashMap<String, crate::behaviour::TypeDef>,
}

fn json<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    let s = std::fs::read_to_string(p).with_context(|| p.display().to_string())?;
    serde_json::from_str(&s).with_context(|| p.display().to_string())
}

impl GameData {
    pub fn load(dir: &Path) -> Result<Self> {
        let bake: serde_json::Value = json(&dir.join("bake.json"))?;
        let format = bake.get("format").and_then(|v| v.as_u64()).unwrap_or(0);
        if format < BAKE_FORMAT as u64 {
            anyhow::bail!(
                "{}: baked with format {format}, this build needs {BAKE_FORMAT}; re-run `ll-import bake`",
                dir.display()
            );
        }
        let game_id = bake.get("game").and_then(|v| v.as_str()).unwrap_or("");
        let game = Game::parse(game_id)
            .with_context(|| format!("{}: unknown game {game_id:?}", dir.display()))?;
        let n_levels = bake.get("levels").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let mut levels = Vec::new();
        let mut objects = Vec::new();
        let mut logic = Vec::new();
        for n in 1..=n_levels {
            levels.push(json(&dir.join(format!("levels/{n:02}.json")))?);
            let op = dir.join(format!("objects/{n:02}.json"));
            objects.push(if op.exists() { json(&op)? } else { vec![] });
            let lp = dir.join(format!("logic/{n:02}.json"));
            logic.push(if lp.exists() { json(&lp)? } else { vec![] });
        }
        let start_level = bake
            .get("start_level")
            .and_then(|v| v.as_u64())
            .map_or(0, |n| (n as usize).saturating_sub(1))
            .min(n_levels.saturating_sub(1));
        let sprites = json(&dir.join("sprites.json"))?;
        let types = json(&dir.join("types.json"))?;
        let raw: HashMap<String, Vec<String>> = json(&dir.join("text.json"))?;
        let text = raw
            .into_iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v)))
            .collect();
        Ok(GameData {
            game,
            format: format as u32,
            levels,
            objects,
            logic,
            sprites,
            text,
            start_level,
            types,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bake_format_matches_the_importer() {
        assert_eq!(super::BAKE_FORMAT, ll_formats::BAKE_FORMAT);
    }

    /// A turn set's frames move round the quarters with the view (north → east → south →
    /// west), keeping their place in the set; other frames stay.
    #[test]
    fn turn_sets_turn() {
        let st = super::SpriteType {
            facings: Vec::new(),
            facing_map: None,
            class: 0,
            extent: None,
            scripts: None,
            member_looks: 0,
            turn_sets: vec![[12, 4], [73, 3]],
        };
        // the west swing (24–27) seen from a view turned 2 quarters is the east pose
        assert_eq!(st.turned_frame(25, 2), 17);
        assert_eq!(st.turned_frame(25, -2), 17);
        assert_eq!(st.turned_frame(13, 1), 17, "north → east");
        assert_eq!(st.turned_frame(13, -1), 25, "north → west");
        assert_eq!(st.turned_frame(27, 0), 27);
        // the bow, 3 a quarter
        assert_eq!(st.turned_frame(74, 1), 77);
        assert_eq!(st.turned_frame(84, 1), 75, "west → north");
        // not a set
        assert_eq!(st.turned_frame(5, 1), 5);
        assert_eq!(st.turned_frame(86, 3), 86);
    }
}
