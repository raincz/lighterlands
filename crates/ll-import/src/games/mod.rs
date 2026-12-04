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
    /// Floor tiles (`floorsc.huf` indices) that show the sky, not ground: the engine draws
    /// a background there instead of a floor (Shadoworlds' starfield).
    pub sky_floor_tiles: &'static [u8],
    /// What the original draws on the map's edge ring and beyond (docs/levels.md). It shows
    /// as endless ground around the level, or as the sky when it's a sky tile.
    pub beyond: Beyond,
}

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

/// The raw pieces of a game, composed by its profile.
pub fn load(game: &str, s: &Sources) -> Result<Pieces> {
    match game {
        "shadowlands" => shadowlands::load(s),
        "shadoworlds" => shadoworlds::load(s),
        _ => bail!("unknown game {game}"),
    }
}
