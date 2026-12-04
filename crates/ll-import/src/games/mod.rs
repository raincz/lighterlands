//! Per-game knowledge. Each game's profile gathers its raw pieces from a stage-1 source (which
//! file holds what) and says what each retail type is to the engine: the canonical archetypes
//! and mounts of the bake format (`ll_sim::Archetype`, `ll_sim::Mount`, snake_case). The bake
//! itself (`crate::bake`) is shared.

pub mod shadowlands;
pub mod shadoworlds;

use anyhow::{Context, Result, bail};
use ll_formats::level::RecordLayout;
use std::fs;
use std::path::{Path, PathBuf};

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

/// Everything the bake reads from one source, in the formats both games share.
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
}

impl Pieces {
    pub fn type_entry(&self, kind: u16) -> Option<&TypeEntry> {
        self.types.get(kind as usize)
    }
}

/// Which game a stage-1 source holds.
pub fn detect(src: &Path) -> Result<&'static str> {
    if find(src, "llist.obj", false).is_ok() {
        // Shadoworlds' Amiga data disk has the same layout, with its own type modules
        if find(src, "talien2.obj", false).is_ok() {
            return Ok("shadoworlds");
        }
        return Ok("shadowlands");
    }
    if src.join("SW.EXE").is_file() && src.join("G").is_dir() {
        return Ok("shadoworlds");
    }
    bail!(
        "{}: not a recognised source (neither Shadowlands nor Shadoworlds data)",
        src.display()
    )
}

/// The raw pieces of a stage-1 source, through its game's profile.
pub fn load(src: &Path) -> Result<Pieces> {
    match detect(src)? {
        "shadowlands" => shadowlands::load(src),
        _ => shadoworlds::load(src),
    }
}

/// Find a file in a stage-1 source dir by case-insensitive base name, searching subdirectories.
/// `stem_only` matches regardless of extension (maps are .pak on Amiga, .CRU on DOS).
pub fn find(dir: &Path, name: &str, stem_only: bool) -> Result<PathBuf> {
    let want = name.to_ascii_lowercase();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let f = p
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_lowercase();
            let key = if stem_only {
                f.split('.').next().unwrap_or("").to_string()
            } else {
                f
            };
            if key == want {
                return Ok(p);
            }
        }
    }
    bail!("{}: no {name} in this source", dir.display())
}

pub fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let p = find(dir, name, false)?;
    fs::read(&p).with_context(|| p.display().to_string())
}

/// An Amiga main program for this source: the source's own `main.bin`, or that of a sibling
/// extract whose id starts with `prefix` (`amiga-prog-` for Shadowlands, `sw-amiga-prog-` for
/// Shadoworlds). The extract puts a program disk there; a data disk or a DOS copy has none.
pub fn amiga_main(src: &Path, prefix: &str) -> Option<Vec<u8>> {
    if let Ok(d) = read(src, "main.bin") {
        return Some(d);
    }
    let mut progs: Vec<_> = std::fs::read_dir(src.parent()?)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(prefix))
        })
        .collect();
    progs.sort();
    progs
        .iter()
        .find_map(|p| std::fs::read(p.join("main.bin")).ok())
}
