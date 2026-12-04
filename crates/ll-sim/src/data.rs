//! Loading the baked asset format (`ll-import bake` output). This is the only place the
//! simulation touches files.

use crate::{Archetype, Game, Mount};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Minimum bake format this build reads (must match `ll_formats::BAKE_FORMAT`).
pub const BAKE_FORMAT: u32 = 19;

#[derive(Debug, Clone, Deserialize)]
pub struct LevelFile {
    pub palette: u16,
    pub width: u16,
    pub height: u16,
    pub floor_ids: [u8; 16],
    pub wall_ids: [u8; 16],
    pub floor: Vec<u8>,
    pub north: Vec<i8>,
    pub west: Vec<i8>,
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
    pub weight: u8,
    pub id: u16,
    pub outputs: Vec<usize>,
    pub params: serde_json::Value,
    pub raw: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GateInput {
    pub object: Option<usize>,
    pub reset_delay: u16,
}

#[derive(Debug, Clone, Deserialize)]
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
    /// Straightened copy for wall decals.
    pub flat: Option<FlatInfo>,
    /// Tall stairs: ramp, doorway and side pieces (`ll_formats::iso::stairs_wedge`).
    pub wedge: Option<Wedge>,
    /// The frame has a part lying on the floor in front (fountain basin, altar shadow),
    /// baked as a separate `.floor` image of the frame's size.
    #[serde(default)]
    pub floor_part: bool,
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
}

/// Everything the simulation needs from one baked source.
pub struct GameData {
    pub game: Game,
    pub levels: Vec<LevelFile>,
    /// Per level (13 lists; level 14 has none).
    pub objects: Vec<Vec<ObjectFile>>,
    pub logic: Vec<Vec<GateFile>>,
    pub sprites: HashMap<String, Option<SpriteType>>,
    /// In-game messages (signs, scrolls…) by object id: lines of text.
    pub text: HashMap<u16, Vec<String>>,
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
        let sprites = json(&dir.join("sprites.json"))?;
        let raw: HashMap<String, Vec<String>> = json(&dir.join("text.json"))?;
        let text = raw
            .into_iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v)))
            .collect();
        Ok(GameData {
            game,
            levels,
            objects,
            logic,
            sprites,
            text,
        })
    }
}

/// Picks a bake of `game` under `root` (normally `assets/baked`): `root/<game>/<source>/`.
/// With several sources, a DOS one is preferred (the reference port), then the first by name.
pub fn find_bake(root: &Path, game: Game) -> Result<PathBuf> {
    let dir = root.join(game.id());
    let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
        .with_context(|| {
            format!(
                "{}: no {} bakes; run `ll-import extract` and `ll-import bake` first",
                dir.display(),
                game.title()
            )
        })?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("bake.json").is_file())
        .collect();
    found.sort();
    let pick = found
        .iter()
        .find(|p| {
            p.file_name()
                // the DOS bakes carry the party's sprites (on the Amiga they're in the program)
                .is_some_and(|n| {
                    let n = n.to_string_lossy();
                    n.starts_with("dos-") || n.starts_with("sw-dos-")
                })
        })
        .or(found.first())
        .with_context(|| format!("{}: no bake.json in any subdirectory", dir.display()))?;
    Ok(pick.clone())
}
