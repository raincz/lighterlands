//! World behaviours as components (bake `types.json`): what a type of object does, in the
//! engine's terms. The game profile in the importer assigns them; the simulation and the
//! renderer branch only on these, never on the archetype label or a retail type.

use serde::Deserialize;

/// Everything a type does. Every part is optional; a plain prop has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Behaviour {
    /// How it moves between its states (doors, levers).
    pub motion: Option<Motion>,
    /// Its on state feeds the gates it is wired to (levers, switches, locks, slots, plates).
    pub gate_input: bool,
    /// While on, it shows frame | 1 (a pressure plate pressed down).
    pub pressed_frame: bool,
    /// Removes the wall edge it sits on when triggered, once (secret passages).
    pub removes_wall: bool,
    /// Takes whoever uses it to its destination (record `dest_level`, `dest_x`, `dest_y`).
    pub transport: bool,
    /// Runs its frames in a loop by itself.
    pub cycle: Option<Cycle>,
    /// Gives light.
    pub light: Option<Emitter>,
    /// The original never draws it: its image is a level-editor marker.
    pub never_drawn: bool,
    /// The "show" action reveals it but keeps it undrawn (exits).
    pub show_keeps_undrawn: bool,
    /// Drawn to blend into its wall (secret switches): the editor tints it with hidden things.
    pub secret: bool,
    /// Runs the monster AI and its animation scripts.
    pub monster: bool,
    /// Blocks movers whose box overlaps it (module class bit 15; movement.md, Object scans).
    pub solid: bool,
    /// Woken by a mover's box touching it (module `+0x36` bit 3: stairs, exits, pits, plates,
    /// teleporters).
    pub trigger: bool,
    /// A creature: drawn facing relative to the view (monsters, party members).
    pub creature: bool,
}

/// How an object moves between its two states. Frames come in sets of 4 (frame & 3 is the
/// phase; bit 2 is the cutaway outline version, bit 3 a second orientation set).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Motion {
    /// One phase per tick through 0 → 1 → 2 (on) → 3 → 0, resting on even phases
    /// (levers, wall bricks).
    Toggle,
    /// A door sliding along its edge: phases as `Toggle`, open at 2 (slid into the wall, no
    /// image). Its sub-cell position follows `path[direction & 1][phase]` (x, y low bytes).
    /// `pair`: one wing of a double door, standing 1/16 inside its cell. `fade`: drawn
    /// fading out in place instead of sliding (Shadoworlds' force fields, deviations.md D-W9).
    Slide {
        path: [[[u8; 2]; 4]; 2],
        #[serde(default)]
        pair: bool,
        #[serde(default)]
        fade: bool,
    },
    /// A portcullis: up 0 → 3 (open) and back down, one phase per tick.
    Lift,
    /// A door swinging 90° on the hinge at its cell's corner: phase 0 stands in the west
    /// edge, 2 in the north edge; it rests on the one it was placed at (closed) or the other.
    Swing,
}

impl Motion {
    /// Doors stand in a cell edge and block it while closed.
    pub fn is_door(self) -> bool {
        !matches!(self, Motion::Toggle)
    }

    /// The frame that shows a door's state (bit 2, the cutaway outline, cleared).
    pub fn rest_frame(self, frame: u16, open: bool) -> u16 {
        let base = frame & !4;
        match self {
            // closed at 0 (west edge) or 2 (north edge); open is the other one
            Motion::Swing => {
                if open {
                    base ^ 2
                } else {
                    base
                }
            }
            Motion::Toggle | Motion::Slide { .. } => (base & !3) | if open { 2 } else { 0 },
            Motion::Lift => (base & !3) | if open { 3 } else { 0 },
        }
    }
}

/// A loop of frames: phase (frame & 3) advances by one every `period` ticks, wrapping at `len`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cycle {
    pub len: u8,
    #[serde(default = "one")]
    pub period: u8,
    /// Only while lit (torches).
    #[serde(default)]
    pub when_lit: bool,
    /// A phase that stops the loop (a dry fountain, an unlit bowl).
    #[serde(default)]
    pub stop_phase: Option<u8>,
    /// Frames from this one on don't loop (a burnt-out torch).
    #[serde(default)]
    pub below_frame: Option<u16>,
}

fn one() -> u8 {
    1
}

/// A light source: shines while lit, with the record's `light` intensity or this default.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    pub intensity: f32,
}

impl Behaviour {
    /// Something a click or a gate can operate: inputs, doors, removable walls.
    pub fn operable(&self) -> bool {
        self.gate_input || self.door().is_some() || self.removes_wall
    }

    /// The door motion, if it is a door.
    pub fn door(&self) -> Option<Motion> {
        self.motion.filter(|m| m.is_door())
    }
}

/// A type's entry in `types.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct TypeDef {
    /// The profile's word for it (`ll_sim::Archetype`, snake_case): a label for debugging
    /// and tests.
    pub archetype: String,
    #[serde(default)]
    pub behaviour: Behaviour,
}
