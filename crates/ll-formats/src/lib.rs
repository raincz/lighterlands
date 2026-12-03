//! Readers and decoders for the original Shadowlands (Teque/Domark, 1992) data.
//!
//! This crate does no file-system I/O: everything works on byte slices, so it can be
//! used from a native importer as well as from a browser (wasm) importer.
//! Format documentation lives in `docs/` at the repository root.

pub mod amiga;
pub mod bytekiller;
pub mod huf;
pub mod ice;
pub mod iso;
pub mod level;
pub mod logic;
pub mod module;
pub mod st;
pub mod text;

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
/// 7 = UI font; 8 = module class flags, objects' saved no-draw bit.
pub const BAKE_FORMAT: u32 = 8;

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
