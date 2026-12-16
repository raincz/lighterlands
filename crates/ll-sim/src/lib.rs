//! Lighterlands world simulation.
//!
//! Deterministic, fixed-tick, no rendering. Built from the baked data (`data`), with behaviour
//! reimplemented from the original engine (see `docs/logic.md`, `docs/monsters.md`).
//!
//! Positions are in the original's units: 1/256 of a map cell.

pub mod anim;
pub mod attack;
pub mod behaviour;
pub mod collision;
pub mod combat;
pub mod data;
pub mod formation;
pub mod guns;
pub mod icon;
pub mod items;
pub mod light;
pub mod logic;
pub mod magic;
pub mod monster;
pub mod names;
pub mod panel;
pub mod party;
pub mod path;
pub mod rules;
pub mod save;
pub mod sheet;
pub mod sound;
pub mod spawn;
pub mod world;

pub use world::{Object, Tile, World};

/// Simulation ticks per second: a placeholder until play-testing. The rate is ours to
/// choose (design.md); retail runs about 12 ticks/s on a stock Amiga (party.md, Timing).
pub const TICK_HZ: f32 = 12.5;

/// One map cell in position units.
pub const CELL: i32 = 256;

/// Which retail game a bake came from (`bake.json` → `game`). The engine reads it to pick
/// per-game rules; data differences are the importer's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Game {
    Shadowlands,
    Shadoworlds,
}

impl Game {
    pub const ALL: [Game; 2] = [Game::Shadowlands, Game::Shadoworlds];

    /// The id used in `bake.json`, directory names and `--game`.
    pub fn id(self) -> &'static str {
        match self {
            Game::Shadowlands => "shadowlands",
            Game::Shadoworlds => "shadoworlds",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Game::Shadowlands => "Shadowlands",
            Game::Shadoworlds => "Shadoworlds",
        }
    }

    /// Accepts the id or a short alias (`sl`, `sw`).
    pub fn parse(s: &str) -> Option<Game> {
        match s.to_ascii_lowercase().as_str() {
            "shadowlands" | "sl" => Some(Game::Shadowlands),
            "shadoworlds" | "sw" => Some(Game::Shadoworlds),
            _ => None,
        }
    }
}

/// What an object is to the engine, independent of the retail type it came from. The importer
/// assigns one to every object (`objects/NN.json` → `archetype`); the simulation and renderer
/// branch only on these, never on retail type ids.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Archetype {
    /// Wall torch: emits light while lit.
    Torch,
    /// Door swinging 90° on the hinge at its cell's corner (frames: closed at 0 or 2).
    DoorSwing,
    /// Door sliding sideways along its edge.
    DoorSlide,
    /// One wing of a double sliding door, one wing per cell, standing 1/16 inside its cell.
    DoorSlidePair,
    /// Door lifting into the lintel (portcullis).
    DoorLift,
    /// Stairs: tall ones are a 3D wedge (up), low ones lie on the floor (down).
    Stairs,
    /// Wall lever: toggles its gates.
    Lever,
    /// Wall brick: a lever drawn to blend into the wall (secret switch).
    Brick,
    /// Lock: opens with a key.
    Lock,
    /// Sign: shows its message when read.
    Sign,
    /// Exit marker on the floor: transports, never drawn.
    Exit,
    /// Wall switch.
    WallSwitch,
    /// Pressure plate: pressed by a weight range.
    FloorSwitch,
    Teleporter,
    /// Coin slot: takes coins.
    Slot,
    Pit,
    Fountain,
    Altar,
    /// A recharge point (Shadoworlds' WEAPON RECHARGE POINT): refills guns and batteries.
    Recharger,
    /// Destroyable wall: removes its wall edge when triggered, never drawn.
    Destroyable,
    Monster,
    /// Anything without engine behaviour yet (items, furniture, decoration).
    #[serde(other)]
    Prop,
}

impl Archetype {
    pub fn is_monster(self) -> bool {
        self == Archetype::Monster
    }
    pub fn is_door(self) -> bool {
        use Archetype::*;
        matches!(self, DoorSwing | DoorSlide | DoorSlidePair | DoorLift)
    }
    /// Sliding doors: rest at frame 2 when open (slid into the wall).
    pub fn is_sliding_door(self) -> bool {
        matches!(self, Archetype::DoorSlide | Archetype::DoorSlidePair)
    }
    /// Objects that feed gates.
    pub fn is_input(self) -> bool {
        use Archetype::*;
        matches!(self, Lever | Brick | Lock | WallSwitch | FloorSwitch | Slot)
    }
    /// Objects the original never draws (their images are level-editor markers).
    pub fn never_drawn(self) -> bool {
        matches!(self, Archetype::Destroyable | Archetype::Exit)
    }
    pub fn is_transport(self) -> bool {
        use Archetype::*;
        matches!(self, Stairs | Exit | Teleporter | Pit)
    }
}

/// How an object is attached to the world, for drawing (`objects/NN.json` → `mount`). Which
/// wall or edge comes from the object's position.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Mount {
    /// Upright imposter (monsters, items, furniture).
    #[default]
    Upright,
    /// Upright at a wall line, always facing the viewer, in front of its wall (torches).
    WallUpright,
    /// Decal on a wall face (levers, signs, fountains…).
    Wall,
    /// Standing in a cell edge (doors).
    Edge,
    /// Lying on the floor, clipped to its cell (pits, plates, exits).
    Floor,
    /// A railing: a rail in a horizontal plane above the floor, upright posts and a shadow on
    /// the floor (frames carry a `rail` part split).
    Rail,
    /// Furniture rebuilt as a box: top face, four sides (the two the original never shows are
    /// copies of their opposites), and what stands on it (frames carry a `box` part).
    Box,
}

/// The original's pseudo-random generator (Galois LFSR, `$35376`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
