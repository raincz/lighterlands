//! Aiming: where a shot, a flying spell or a throw would go if it left now, for the front
//! end's aiming line (design.md, Aiming; D-C31). Nothing here changes the world: the flight is
//! stepped with the same velocity (`vec_toward`, its rounding included) and the same
//! collision test as the real thing (`collision::probe`, which marks nothing).
//!
//! It is a prediction of the direction, not of the outcome: creatures move meanwhile, and the
//! caller decides which objects count (the front end leaves out what the player can't see,
//! so the line leaks nothing).

use crate::CELL;
use crate::attack::Wield;
use crate::behaviour::{Effect, Touch};
use crate::collision::{self, Avoids, Blocker, Mover};
use crate::combat::vec_toward;
use crate::items::HAND;
use crate::party::snap;
use crate::world::{Object, World};

/// What would fly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    /// An arrow from the bow in the hand.
    Bow,
    /// A shot from the Shadoworlds gun in the hand.
    Gun,
    /// A spell that flies (`Effect::flies`).
    Spell(Effect),
    /// The hand item, thrown.
    Throw,
}

/// Where a launch would end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceEnd {
    /// On a wall (or off the map).
    Wall,
    /// On a level object: a creature, furniture, stairs or a teleporter that catches it.
    Object(usize),
    /// On a party member.
    Member(usize),
    /// A throw coming down where its flight runs out.
    Landed,
    /// Nothing stopped it within `MAX_STEPS`.
    Far,
}

/// A predicted flight (`World::trace_launch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trace {
    /// Where it leaves from (position units).
    pub from: (i32, i32),
    /// Where it stops: the last position it reaches (a throw: where it comes down).
    pub to: (i32, i32),
    /// Its velocity per step (the direction exactly as the sim rounds it).
    pub v: (i32, i32),
    pub end: TraceEnd,
}

/// The most steps a trace follows (a 0x40 step: 64 cells).
const MAX_STEPS: usize = 256 * 4;

/// The largest angle (degrees) at which an aim locks onto one of the eight ways
/// (`snap_aim`).
pub const LOCK_DEGREES: f32 = 2.0;

/// The aim point for a click at `p` from `from` (position units): on the 1/8-cell lattice, as
/// retail's click (`pick_floor_point` `$CA64`), and locked onto the nearest of the eight ways
/// when it lies within `LOCK_DEGREES` of it, exactly (dx or dy 0, or |dx| = |dy|), so a
/// straight or diagonal shot along a corridor is easy to make.
pub fn snap_aim(from: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let p = (snap(p.0), snap(p.1));
    let (dx, dy) = ((p.0 - from.0) as f32, (p.1 - from.1) as f32);
    let len = dx.hypot(dy);
    if len < 1.0 {
        return p;
    }
    let angle = dy.atan2(dx).to_degrees();
    let way = (angle / 45.0).round();
    if (angle - way * 45.0).abs() > LOCK_DEGREES {
        return p;
    }
    let w = (way as i32).rem_euclid(8);
    let (ux, uy) = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ][w as usize];
    // the length along that way, kept on the lattice
    let along = if ux != 0 && uy != 0 {
        snap(((dx.abs() + dy.abs()) / 2.0) as i32)
    } else {
        snap(len as i32)
    }
    .max(0x20);
    (from.0 + ux * along, from.1 + uy * along)
}

impl World {
    /// What a ranged click by member `m` would launch now with the hand item (`Throw` is the
    /// caller's to choose: the put/throw cursor): a bow or gun that can fire; else a flying
    /// spell the hand's scroll or book would cast.
    pub fn hand_launch(&self, m: usize) -> Option<Launch> {
        match self.wield(m) {
            Wield::Bow if self.bow_ready(m) => return Some(Launch::Bow),
            Wield::Gun if self.gun_ready(m) => return Some(Launch::Gun),
            _ => {}
        }
        let hand = self.slot(m, HAND)?;
        self.flying_spell(m, hand).map(Launch::Spell)
    }

    /// Follow `launch` by member `m` toward the point `at` (position units) from where `m`
    /// stands now, until it would stop. Only the objects `counts` accepts can stop it (walls
    /// and party members always can); a teleporter it reaches ends the trace (it would be
    /// carried off). None if `m` isn't here.
    pub fn trace_launch(
        &self,
        m: usize,
        launch: Launch,
        at: (i32, i32),
        counts: impl Fn(usize, &Object) -> bool,
    ) -> Option<Trace> {
        let mb = self
            .party
            .get(m)
            .filter(|mb| mb.level == self.level.index)?;
        let body = (mb.body.x, mb.body.y);
        let (dx, dy) = (at.0 - body.0, at.1 - body.1);
        let r = self.rules.rules();
        // the speed, the box, where it starts, and for a throw the steps it flies
        let extent = |ty: Option<&String>| {
            ty.and_then(|t| self.data.sprites.get(t))
                .and_then(|s| s.as_ref())
                .and_then(|s| s.extent)
                .map_or((0x20, 0x20), |[ex, ey]| (ex as i32, ey as i32))
        };
        let hand = self.slot(m, HAND);
        let fires = || {
            hand.and_then(|h| self.data.types.get(&self.level.objects[h].type_name))
                .and_then(|t| t.fires.clone())
        };
        let (speed, half, start_ahead, steps) = match launch {
            Launch::Bow => (r.bow.arrow_speed, extent(fires().as_ref()), true, None),
            Launch::Gun => {
                let speed = r.guns.as_ref().map_or(0x40, |g| g.shot_speed);
                (speed, (0x20, 0x20), false, None)
            }
            Launch::Spell(e) => {
                let ty = self
                    .data
                    .types
                    .iter()
                    .find(|(_, t)| t.behaviour.spell_effect == Some(e))
                    .map(|(n, _)| n.clone());
                (r.magic.cast_speed, extent(ty.as_ref()), false, None)
            }
            Launch::Throw => {
                let item = hand?;
                let t = &r.thrown;
                let ticks = t.flight_ticks(
                    crate::items::octlen(dx, dy),
                    mb.sheet.strength,
                    self.level.objects[item].weight as i32,
                    r.party.weight_units_per_kg,
                );
                (
                    t.speed,
                    (0x40, 0x40),
                    false,
                    Some(ticks.max(0) as usize + 1),
                )
            }
        };
        let mut v = vec_toward(dx, dy, speed);
        if launch == Launch::Spell(Effect::Freeze) {
            // the freeze steps half its velocity (magic.md, Effect objects)
            v = (v.0 / 2, v.1 / 2);
        }
        let from = if start_ahead {
            (body.0 + v.0, body.1 + v.1)
        } else {
            body
        };
        let mover = Mover::Other {
            me: None,
            avoids: Avoids::default(),
        };
        let mut pos = from;
        for _ in 0..steps.unwrap_or(MAX_STEPS) {
            let to = (pos.0 + v.0, pos.1 + v.1);
            // a throw's old position is the thrower's (movement.md, Thrown and dropped items)
            let old = if launch == Launch::Throw { body } else { pos };
            let mut caught = None;
            let hit = collision::probe(
                &self.level,
                &self.party,
                mover,
                to,
                old,
                half,
                &counts,
                |i| {
                    if caught.is_none() && self.level.objects[i].beh.touch == Some(Touch::Send) {
                        caught = Some(i);
                    }
                },
            );
            let end = match (hit, caught) {
                (_, Some(i)) => Some(TraceEnd::Object(i)),
                (Some(Blocker::Wall), _) => Some(TraceEnd::Wall),
                (Some(Blocker::Object(i)), _) => Some(TraceEnd::Object(i)),
                (Some(Blocker::Member(k)), _) => Some(TraceEnd::Member(k)),
                (None, _) => None,
            };
            if let Some(end) = end {
                let to = match (caught, launch) {
                    (Some(_), _) => to,
                    // a thrown item stopped falls where it is, onto the lattice
                    (None, Launch::Throw) => (snap(pos.0), snap(pos.1)),
                    (None, _) => pos,
                };
                return Some(Trace { from, to, v, end });
            }
            pos = to;
        }
        let end = match launch {
            Launch::Throw => {
                pos = (snap(pos.0), snap(pos.1));
                TraceEnd::Landed
            }
            _ => TraceEnd::Far,
        };
        Some(Trace {
            from,
            to: pos,
            v,
            end,
        })
    }
}

/// The length of a trace in cells (for tests and the line's arrowhead).
pub fn trace_cells(t: &Trace) -> f32 {
    let (dx, dy) = ((t.to.0 - t.from.0) as f32, (t.to.1 - t.from.1) as f32);
    dx.hypot(dy) / CELL as f32
}
