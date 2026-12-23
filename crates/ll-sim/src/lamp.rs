//! Shadoworlds' head lamp (shadoworlds-mechanics.md, Head lamp; the rules' `[lamp]`, none in
//! Shadowlands).
//!
//! - **Switch** (`sw_lamp_hold_button` `$C0CC`, the panel figure's head held): off at any
//!   time; on only with a charged battery in the member's slots 0–15 (`battery_find_charged`
//!   `$16594`). Either way the beam point and its aim go to the member's own spot.
//! - **Battery** (`party_effects_member` `$16600`): a lamp with no charged battery goes off;
//!   every `drain_ticks` game ticks the first charged battery loses a charge.
//! - **Aim** (`beam_follow_leader` `$DE50`, D-W18): the leader's aim is the floor point
//!   under the pointer whenever the pointer is over the world (`World::aim_lamp`; retail:
//!   only in the examine and attack/use modes, and only cells of the visible set); a member
//!   other than the leader aims at the creature it attacks. The idle leader in examine or
//!   attack/use mode turns toward the beam a step a tick while it is more than 45° off, its
//!   visor looking straight at it (`Member::visor_facing`).
//! - **Beam** (D-W19, ours): every tick the beam point goes from the member toward its aim,
//!   at most `range` cells, and stops short of the first wall or closed door on the way
//!   (`World::beam_point`); so a pointer further out or behind a wall still steers it.
//! - **Light** (D-W19, ours; retail lights fixed cell shapes by distance, `light_member`
//!   `$D006`): a round spot at the beam point whose radius grows with its distance from the
//!   member (`radius_at_feet` + `widening` · d) and whose peak falls with the square of the
//!   radius (`power` / r², at most 1): tight and bright at the feet, wide and faint far off
//!   (`World::beam_spot`, `light::Shape::Spot`). For play the cells it reaches are raised a
//!   step, and the cell under it is bright while the peak is at least `bright_peak`.

use crate::CELL;
use crate::light::{Glow, LightKind, LightOwner, LightSource, Shape};
use crate::world::World;

impl World {
    /// Does this game have head lamps (the rules' `[lamp]`)?
    pub fn has_lamps(&self) -> bool {
        self.rules.rules().lamp.is_some()
    }

    /// Member `m`'s first charged battery in slots 0–15 (`battery_find_charged` `$16594`):
    /// its object index on the member's level.
    fn charged_battery(&self, m: usize) -> Option<usize> {
        let mb = self.party.get(m)?;
        let lvl = self.level_ref(mb.level)?;
        let types = &self.rules.rules().items.battery_types;
        mb.slots[..crate::items::RING]
            .iter()
            .flatten()
            .copied()
            .find(|&i| {
                lvl.objects
                    .get(i)
                    .is_some_and(|o| !o.gone && o.charges > 0 && types.contains(&o.type_name))
            })
    }

    /// The panel's head held (or the HEAD LAMP key) for member `m`: the lamp goes off, or on
    /// with a charged battery (`$C0CC`). True when it switched.
    pub fn lamp_button(&mut self, m: usize) -> bool {
        if !self.has_lamps() || m >= self.party.len() || !self.party[m].alive() {
            return false;
        }
        if !self.party[m].lamp && self.charged_battery(m).is_none() {
            return false;
        }
        let on = !self.party[m].lamp;
        self.lamp_switch(m, on);
        true
    }

    /// Switch member `m`'s lamp, the beam back at its feet (`$C108`–`$C136`).
    fn lamp_switch(&mut self, m: usize, on: bool) {
        let mb = &mut self.party[m];
        mb.lamp = on;
        let at = (mb.body.x, mb.body.y);
        mb.beam = at;
        mb.beam_prev = at;
        mb.aim = at;
    }

    /// The front end, every frame: whether the leader's cursor is in retail's aiming modes
    /// (examine, attack/use: the idle leader turns toward its beam), and the floor point
    /// under the pointer (cells) when the pointer is over the world: the leader's aim, in any
    /// cursor mode (D-W18). Off the world the aim stays where it was.
    pub fn aim_lamp(&mut self, aiming: bool, point: Option<(f32, f32)>) {
        self.lamp_aiming = aiming;
        let Some((x, y)) = point else { return };
        let l = self.leader;
        if l < self.party.len() {
            self.party[l].aim = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
        }
    }

    /// One game tick of the lamps: the battery, then the beams (`$16600`, `$DE50`).
    pub(crate) fn lamp_tick(&mut self) {
        let Some(r) = self.rules.rules().lamp.clone() else {
            return;
        };
        for m in 0..self.party.len() {
            if !self.party[m].lamp {
                continue;
            }
            match self.charged_battery(m) {
                None => self.lamp_switch(m, false),
                Some(b) if self.tick.is_multiple_of(r.drain_ticks.max(1)) => {
                    let lvl = self.party[m].level;
                    if let Some(o) = self.level_mut(lvl).objects.get_mut(b) {
                        o.charges -= 1;
                    }
                    if self.charged_battery(m).is_none() {
                        self.lamp_switch(m, false);
                    }
                }
                Some(_) => {}
            }
        }
        for m in 0..self.party.len() {
            self.beam_tick(m);
        }
    }

    /// Member `m`'s aim and beam point this tick, and the idle leader's turn.
    fn beam_tick(&mut self, m: usize) {
        self.party[m].visor_facing = None;
        self.party[m].beam_prev = self.party[m].beam;
        // a member other than the leader aims at the creature it attacks
        if m != self.leader
            && let Some(t) = self.party[m].attack.and_then(|a| a.target)
            && let Some(o) = self.level.objects.get(t)
            && !o.gone
            && !o.hidden
        {
            self.party[m].aim = (o.x, o.y);
        }
        let beam = self.beam_point(m);
        self.party[m].beam = beam;
        let mb = &self.party[m];
        let idle = mb.target.is_none()
            && mb.heading.is_none()
            && mb.acting.is_none()
            && mb.attack.is_none()
            && mb.cast.is_none()
            && !mb.passing();
        if !(m == self.leader && self.lamp_aiming && idle && mb.lamp) {
            return;
        }
        // turn toward the beam a step while more than 45° off; the visor looks at it
        let mb = &mut self.party[m];
        let (dx, dy) = (mb.beam.0 - mb.body.x, mb.beam.1 - mb.body.y);
        if dx.abs().max(dy.abs()) < CELL / 4 {
            return;
        }
        let dir = direction8(dx, dy);
        let off = (mb.body.facing as i8 - dir as i8).rem_euclid(8);
        if matches!(off, 0 | 1 | 7) {
            mb.visor_facing = Some(dir);
        } else {
            let step = if off & 4 != 0 { 1 } else { -1 };
            mb.body.facing = (mb.body.facing as i8 + step).rem_euclid(8) as u8;
        }
    }

    /// Where member `m`'s beam falls (D-W19): from the member toward its aim, at most the
    /// rules' `range` cells, short of the first wall or closed door on the way by
    /// `wall_margin` (position units).
    pub fn beam_point(&self, m: usize) -> (i32, i32) {
        let Some(r) = self.rules.rules().lamp.as_ref() else {
            return (0, 0);
        };
        let mb = &self.party[m];
        let from = (mb.body.x as f32, mb.body.y as f32);
        let (mut dx, mut dy) = (mb.aim.0 as f32 - from.0, mb.aim.1 as f32 - from.1);
        let len = (dx * dx + dy * dy).sqrt();
        let max = r.range * CELL as f32;
        if len > max {
            (dx, dy) = (dx * max / len, dy * max / len);
        }
        let len = len.min(max);
        if len < 1.0 || mb.level != self.level.index {
            return (from.0 as i32 + dx as i32, from.1 as i32 + dy as i32);
        }
        // march along the ray a sixteenth of a cell at a time; a step into another cell
        // must cross an open edge (the light's own step test)
        let n = (len / (CELL as f32 / 16.0)).ceil() as i32;
        let cell = |x: f32, y: f32| {
            (
                x.div_euclid(CELL as f32) as i32,
                y.div_euclid(CELL as f32) as i32,
            )
        };
        let mut c = cell(from.0, from.1);
        let mut reached = len;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let p = (from.0 + dx * t, from.1 + dy * t);
            let nc = cell(p.0, p.1);
            if nc != c {
                let (sx, sy) = ((nc.0 - c.0).signum(), (nc.1 - c.1).signum());
                if !crate::light::step_open(&self.level, c.0, c.1, sx, sy) {
                    reached = (len * t - r.wall_margin * CELL as f32).max(0.0);
                    break;
                }
                c = nc;
            }
        }
        let t = if len > 0.0 { reached / len } else { 0.0 };
        (
            from.0 as i32 + (dx * t) as i32,
            from.1 as i32 + (dy * t) as i32,
        )
    }

    /// The spot a beam point `d` cells from its member makes (D-W19): its radius, its peak,
    /// and whether the cell under it is bright for play.
    pub fn beam_spot(&self, d: f32) -> Shape {
        let Some(r) = self.rules.rules().lamp.as_ref() else {
            return Shape::Spread;
        };
        let radius = r.radius_at_feet + r.widening * d.max(0.0);
        let peak = (r.power / (radius * radius)).min(1.0);
        Shape::Spot {
            radius,
            peak,
            bright: peak >= r.bright_peak,
        }
    }

    /// The lamps' light on the current level, for `World::light_sources`.
    pub(crate) fn lamp_lights(&self, out: &mut Vec<LightSource>) {
        if !self.has_lamps() {
            return;
        }
        for (k, mb) in self.party.iter().enumerate() {
            if !mb.lamp || mb.level != self.level.index || mb.body.hidden || mb.body.transit != 0 {
                continue;
            }
            let (dx, dy) = (
                (mb.beam.0 - mb.body.x) as f32,
                (mb.beam.1 - mb.body.y) as f32,
            );
            let d = (dx * dx + dy * dy).sqrt() / CELL as f32;
            let mut s = LightSource::new(
                mb.beam.0,
                mb.beam.1,
                Glow {
                    intensity: SPOT_INTENSITY,
                    mark: 0,
                },
                LightKind::Beam,
                LightOwner::Lamp(k),
            );
            s.shape = self.beam_spot(d);
            out.push(s);
        }
    }
}

/// A spot's nominal intensity: what the picture eases a beam coming on or going out by (its
/// light is the spot's peak).
pub const SPOT_INTENSITY: u8 = 64;

/// The 8-way direction of (dx, dy), 0 north, clockwise.
fn direction8(dx: i32, dy: i32) -> u8 {
    let a = (dx as f32).atan2(-(dy as f32));
    let t = (a / std::f32::consts::TAU).rem_euclid(1.0);
    ((t * 8.0 + 0.5).floor() as i32).rem_euclid(8) as u8
}

#[cfg(test)]
mod tests {
    use super::direction8;

    #[test]
    fn directions() {
        assert_eq!(direction8(0, -10), 0);
        assert_eq!(direction8(10, 0), 2);
        assert_eq!(direction8(0, 10), 4);
        assert_eq!(direction8(-10, 0), 6);
        assert_eq!(direction8(10, 10), 3);
    }
}
