//! Damage marks (engine.md, Damage marks; design.md, Damage shown where it happens): as
//! damage is dealt, the world records a mark for each hit, what was struck, how much, who
//! dealt it and where; the front end drains them after its ticks (`World::take_marks`), as
//! it does the sound cues, and flashes the numbers over the creatures in the view, on the
//! panels and on the sheets. Display only: nothing in the simulation reads a mark, and
//! marks are not saved.
//!
//! Every path that takes HP marks: a member's through `World::damage_member` (blows,
//! missiles, arrows, shots, thrown items, area effects, the poison cloud, falls,
//! starvation), a creature's through `World::damage_monster` (the party's blows, arrows,
//! shots, thrown items, spells, area effects, the WIZARD DAMAGE tool). Their `_by` forms
//! name the party member who dealt it: the striker, or the shooter, caster or thrower of
//! what hit (`Object::by`, `Throw::thrower`).
//!
//! The amount is the number retail's panels would show: a member's whole hit, before FORCE
//! soaks its share (the panel's damage-taken number is the pending damage, ctrl `+$44`,
//! ui.md), a creature's damage as dealt (before its HP stops at 0, as the panel's
//! damage-dealt number, ctrl `+$46`). A hit of 0 marks nothing, nor one on a dead member or
//! on a creature already at 0 HP or gone.

use crate::World;
use crate::sheet::Life;

/// The most marks kept for a front end that doesn't take them (a headless run, the editor).
const MAX_PENDING: usize = 256;

/// What a hit struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Struck {
    /// Party member `m`.
    Member(usize),
    /// The creature at this index of the current level's objects, with its id (a front end
    /// following it can tell when the slot holds another object).
    Object { index: usize, id: u16 },
}

/// One hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub struck: Struck,
    /// The damage (above 0): what the panels would show (the module's comment).
    pub amount: u32,
    /// The party member who dealt it: struck it, or shot, cast or threw what did. None for
    /// a creature, a trap, a fall, starvation or a tool.
    pub by: Option<usize>,
    /// The level it happened on, and where (position units) at the hit.
    pub level: usize,
    pub at: (i32, i32),
    /// The tick of the hit (`World::tick`).
    pub tick: u64,
}

impl World {
    /// Record a hit (the module's rules: nothing for an amount of 0).
    pub(crate) fn mark(&mut self, struck: Struck, amount: u32, by: Option<usize>) {
        if amount == 0 {
            return;
        }
        let (level, at) = match struck {
            Struck::Member(m) => match self.party.get(m) {
                Some(mb) if mb.life != Life::Dead => (mb.level, (mb.body.x, mb.body.y)),
                _ => return,
            },
            Struck::Object { index, .. } => match self.level.objects.get(index) {
                Some(o) => (self.level.index, (o.x, o.y)),
                None => return,
            },
        };
        if self.marks.len() >= MAX_PENDING {
            self.marks.remove(0);
        }
        self.marks.push(Mark {
            struck,
            amount,
            by,
            level,
            at,
            tick: self.tick,
        });
    }

    /// The hits since the last call, oldest first.
    pub fn take_marks(&mut self) -> Vec<Mark> {
        std::mem::take(&mut self.marks)
    }
}
