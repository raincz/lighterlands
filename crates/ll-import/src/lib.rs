//! The Lighterlands asset pipeline: retail media (`gamedata/`) → engine-ready assets
//! (`assets/baked/<game>/`). `pipeline::ensure_baked` is the entry point; the viewer calls it
//! on startup. See docs/importer.md.

pub mod audio;
pub mod bake;
pub mod games;
pub mod media;
pub mod models;
pub mod pipeline;
