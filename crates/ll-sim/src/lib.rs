//! Lighterlands world simulation.
//!
//! Deterministic, fixed-tick, no rendering. Built from the baked data (`data`), with behaviour
//! reimplemented from the original engine (see `docs/logic.md`, `docs/monsters.md`).
//!
//! Positions are in the original's units: 1/256 of a map cell.

pub mod anim;
pub mod data;
pub mod logic;
pub mod monster;
pub mod world;

pub use world::{Object, Tile, World};

/// Simulation ticks per second. The original's game-tick rate is not established yet
/// (PAL frame rate 50 Hz; the logic appears to run at a fraction of it).
pub const TICK_HZ: f32 = 12.5;

/// One map cell in position units.
pub const CELL: i32 = 256;

/// Type ids (index into the engine's type table).
pub mod kind {
    pub const TORCH: u16 = 1;
    pub const DOOR: u16 = 3;
    pub const STAIRS: u16 = 5;
    pub const LEVER: u16 = 6;
    pub const BRICK: u16 = 8;
    pub const LOCK: u16 = 9;
    pub const EXIT: u16 = 13;
    pub const LSWITCH: u16 = 18;
    pub const FSWITCH: u16 = 19;
    pub const TELE: u16 = 20;
    pub const SLOT: u16 = 21;
    pub const PIT: u16 = 23;
    pub const SDOOR: u16 = 24;
    pub const SDOOR1: u16 = 25;
    pub const NSDOOR: u16 = 26;
    pub const FOUNTAIN: u16 = 38;
    pub const ALTAR: u16 = 41;
    pub const DESTROY: u16 = 39;

    pub fn is_monster(k: u16) -> bool {
        (31..=37).contains(&k) || (56..=61).contains(&k)
    }
    pub fn is_door(k: u16) -> bool {
        matches!(k, DOOR | SDOOR | SDOOR1 | NSDOOR)
    }
    /// Types that feed gates.
    pub fn is_input(k: u16) -> bool {
        matches!(k, LEVER | BRICK | LOCK | LSWITCH | FSWITCH | SLOT)
    }
    /// Types the original never draws: their module init sets state +0x14 bit 3 (destroy,
    /// texit). Their images are level-editor markers.
    pub fn never_drawn(k: u16) -> bool {
        matches!(k, DESTROY | EXIT)
    }
    pub fn is_transport(k: u16) -> bool {
        matches!(k, STAIRS | EXIT | TELE | PIT)
    }
}

/// The original's pseudo-random generator (Galois LFSR, `$35376`).
#[derive(Debug, Clone)]
pub struct Rng(pub u32);

impl Rng {
    pub fn next_u32(&mut self) -> u32 {
        let carry = self.0 & 0x8000_0000 != 0;
        self.0 = self.0.wrapping_add(self.0);
        if !carry {
            self.0 ^= 0x1d87_2b41;
        }
        self.0
    }
    /// 0..=255, as most callers use the low byte.
    pub fn byte(&mut self) -> u8 {
        self.next_u32() as u8
    }
}
