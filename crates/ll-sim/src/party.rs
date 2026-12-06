//! Party members: for now the wizard, one fixed character with special powers that drives
//! the world while it is built (design.md, Wizard mode). Walking follows retail
//! (movement.md, Party members: `$1028E`, step `$10B4C`, check `$98F4`).

use crate::CELL;
use crate::behaviour::Behaviour;
use crate::collision::{self, Blocker, Mover};
use crate::world::{Object, World};

/// What the wizard can do that a party member can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Powers {
    pub invulnerable: bool,
    pub infinite_force: bool,
}

impl Powers {
    pub const WIZARD: Powers = Powers {
        invulnerable: true,
        infinite_force: true,
    };
}

/// One member.
#[derive(Debug, Clone)]
pub struct Member {
    /// The member as an object: position, facing, frame and animation, drawn with the party
    /// sprite (`tplayer`). Not in any level's object list: members move between levels.
    pub body: Object,
    /// The level it is on.
    pub level: usize,
    /// Where it walks to (position units, on the 1/8-cell lattice), if walking.
    pub target: Option<(i32, i32)>,
    /// Walking in a direction (0 north, clockwise) while a key is held: one step per tick
    /// for as long as it is set, with no target and no lattice (design.md, Controls: direct
    /// movement). Takes precedence over `target`.
    pub heading: Option<u8>,
    pub powers: Powers,
    /// Damage taken in all, never reset: the pending damage of every hit before FORCE soaks
    /// its share (`World::damage_member`), so an invulnerable member keeps count of what
    /// would have hurt it.
    pub damage_taken: u64,
    /// Distance per step on each axis the facing points along, in position units (retail
    /// 0x20: 1/8 cell per tick; the wizard can change it).
    pub step: i32,
    /// Falling through a pit (script `$10`): where it lands and the fall's ticks so far.
    pub fall: Option<Fall>,
    /// Armour (record `+0x22`): lowers monster to-hit 1:1 and cuts melee damage by band.
    pub armour: i32,
}

/// A fall in progress (movement.md, Landing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fall {
    /// The pit's destination: level index, x, y.
    pub dest: (usize, i32, i32),
    pub ticks: u8,
}

/// The fall script `$10` (combat.md, party scripts: `[face0] 71 72 72 72 72 [ev0] 71`): its
/// frames, one per member tick; the end event (landing) comes on the tick after the last.
const FALL_FRAMES: [u16; 5] = [71, 72, 72, 72, 72];

/// The wizard's light: a full torch's intensity (`$24`).
pub const WIZARD_LIGHT: u8 = 0x24;

/// Retail's step: 1/8 cell per tick on each axis (`$10C94`).
pub const RETAIL_STEP: i32 = 0x20;

/// One walk step per facing (`$10C94`): 0x20 on each axis the facing points along.
pub const STEP: [(i32, i32); 8] = [
    (0, -0x20),
    (0x20, -0x20),
    (0x20, 0),
    (0x20, 0x20),
    (0, 0x20),
    (-0x20, 0x20),
    (-0x20, 0),
    (-0x20, -0x20),
];

/// Landing spot of member n inside a destination cell (`$10C10`, `$FFFC`).
const SPOT: [(i32, i32); 4] = [(0x40, 0x40), (0xC0, 0x40), (0x40, 0xC0), (0xC0, 0xC0)];

/// The 8-way direction (0 north, clockwise) of a vector, binned as retail does
/// (`$10340-$10394`): each sector runs 45° clockwise from its direction, so dead east is
/// east but slightly north of east is north-east.
pub fn direction(dx: i32, dy: i32) -> Option<u8> {
    let (ax, ay) = (dx.abs(), dy.abs());
    Some(match (dx.signum(), dy.signum()) {
        (0, 0) => return None,
        (_, -1) if dx >= 0 && ax < ay => 0,
        (1, -1) => 1,
        (1, _) if dy >= 0 && ay < ax => 2,
        (1, 1) => 3,
        (_, 1) if dx <= 0 && ax < ay => 4,
        (-1, 1) => 5,
        (-1, _) if dy <= 0 && ay < ax => 6,
        _ => 7,
    })
}

/// The 1/8-cell lattice that targets and steps keep to (`& $FFE0`).
pub fn snap(v: i32) -> i32 {
    v & !0x1f
}

impl Member {
    /// The wizard, standing at (x, y) on `level`, facing south.
    pub fn wizard(level: usize, x: i32, y: i32, extent: (i32, i32)) -> Member {
        let body = Object {
            beh: Behaviour {
                creature: true,
                solid: true,
                ..Default::default()
            },
            type_name: "tplayer".into(),
            x: snap(x),
            y: snap(y),
            facing: 4,
            // tplayer +0x26 (movement.md, Pits, teleporters, floor switches)
            weight: 90,
            extent,
            // it carries a light as a full torch does (fuel 36: intensity $24; party.md,
            // Torches), so play treats its surroundings as lit, as the picture shows them
            lit: true,
            glow: Some(crate::light::Glow {
                intensity: WIZARD_LIGHT,
                mark: 0,
            }),
            ..Object::blank()
        };
        Member {
            body,
            level,
            target: None,
            heading: None,
            powers: Powers::WIZARD,
            damage_taken: 0,
            step: RETAIL_STEP,
            fall: None,
            armour: 0,
        }
    }
}

impl Member {
    /// Alive (HP ≠ 0, the AI's test): always, until members have hit points.
    pub fn alive(&self) -> bool {
        true
    }
}

impl World {
    /// Put the wizard at (x, y) on `level` (entering it), replacing any party.
    pub fn spawn_wizard(&mut self, level: usize, x: i32, y: i32) {
        self.enter_level(level);
        let extent = self
            .data
            .sprites
            .get("tplayer")
            .and_then(|s| s.as_ref())
            .and_then(|s| s.extent)
            .map_or((0x40, 0x40), |[ex, ey]| (ex as i32, ey as i32));
        self.party = vec![Member::wizard(level, x, y, extent)];
    }

    /// Order member `m` to walk to (x, y); it goes in a straight line and stops at the first
    /// obstacle, as in retail (pathfinding comes later: design.md, Controls).
    pub fn order_walk(&mut self, m: usize, x: i32, y: i32) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = Some((snap(x), snap(y)));
            mb.heading = None;
        }
    }

    /// Walk member `m` in direction `dir` (0 north, clockwise) until told otherwise; None
    /// stops it. Keyboard walking: it turns toward the direction first, as any walk does.
    pub fn order_heading(&mut self, m: usize, dir: Option<u8>) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.heading = dir;
            if dir.is_some() {
                mb.target = None;
            }
        }
    }

    /// Stop member `m` where it is.
    pub fn order_stop(&mut self, m: usize) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = None;
            mb.heading = None;
        }
    }

    /// One tick of every member on the current level (members tick first, as objects 0–3 do).
    /// A member in teleport transit counts it down instead, and one caught by a teleporter
    /// (frozen) doesn't tick (`$FA96-$FAB2`).
    pub(crate) fn party_tick(&mut self) {
        for m in 0..self.party.len() {
            if self.party[m].level != self.level.index {
                continue;
            }
            let body = &mut self.party[m].body;
            if body.transit != 0 {
                crate::world::transit_step(body);
                continue;
            }
            if body.frozen {
                continue;
            }
            if self.party[m].fall.is_some() {
                self.fall_tick(m);
                continue;
            }
            self.walk_tick(m);
            let scripts = self.scripts("tplayer").cloned();
            let mb = &mut self.party[m];
            let script = if mb.target.is_some() || mb.heading.is_some() {
                1
            } else {
                0
            };
            mb.body.anim.start(script);
            if let Some(s) = &scripts {
                let out = mb.body.anim.step(s, &mut self.rng);
                if let Some(f) = out.frame {
                    mb.body.frame = f as u16;
                }
            }
        }
    }

    /// Member `m` starts falling through a pit (`tpit+$110-$142`): it stops, stands at the
    /// pit's position and plays the fall; it lands at `dest` when the fall ends.
    pub(crate) fn start_fall(&mut self, m: usize, pit: (i32, i32), dest: (usize, i32, i32)) {
        let mb = &mut self.party[m];
        mb.target = None;
        mb.body.x = pit.0;
        mb.body.y = pit.1;
        mb.body.facing = 0;
        mb.fall = Some(Fall { dest, ticks: 0 });
    }

    /// One tick of a fall; at its end the member lands (`party_land` `$FF84`): fall damage
    /// `rand_range(5, 20)` (combat.md, Damage sources), then the landing spot at the pit's
    /// destination.
    fn fall_tick(&mut self, m: usize) {
        let mb = &mut self.party[m];
        let Some(f) = mb.fall.as_mut() else { return };
        f.ticks += 1;
        if let Some(&frame) = FALL_FRAMES.get(f.ticks as usize - 1) {
            mb.body.frame = frame;
            return;
        }
        let (level, x, y) = f.dest;
        mb.fall = None;
        mb.body.frame = 0;
        let [lo, hi] = self.rules.rules().falls.pit_damage;
        let d = crate::rules::rand_range(&self.rng, lo, hi);
        self.damage_member(m, d.max(0) as u32);
        self.place_member(m, level, x, y);
    }

    /// Retail walking (`$1028E`): turn 45° toward the target or take one step, never both.
    fn walk_tick(&mut self, m: usize) {
        let mb = &mut self.party[m];
        let (x, y) = (mb.body.x, mb.body.y);
        let (dir, to) = if let Some(d) = mb.heading {
            // a held direction: a full step on each axis it points along
            let (sx, sy) = STEP[d as usize & 7];
            (
                d & 7,
                (x + sx.signum() * mb.step, y + sy.signum() * mb.step),
            )
        } else {
            let Some((tx, ty)) = mb.target else { return };
            let Some(dir) = direction(tx - x, ty - y) else {
                mb.target = None; // arrived
                return;
            };
            // one step on each axis the facing points along, never past the target (a step
            // size other than retail's 0x20 doesn't divide the distance)
            let (sx, sy) = STEP[dir as usize];
            let clamp = |s: i32, left: i32| s.signum() * mb.step.min(left.abs());
            (dir, (x + clamp(sx, tx - x), y + clamp(sy, ty - y)))
        };
        let facing = mb.body.facing & 7;
        if dir != facing {
            // an opposite direction turns clockwise
            let d = facing.wrapping_sub(dir) & 7;
            mb.body.facing = if d & 4 != 0 {
                (facing + 1) & 7
            } else {
                (facing + 7) & 7
            };
            return;
        }
        let half = collision::half_extents(&mb.body);
        match collision::step_check(&mut self.level, &[], Mover::Member, to, (x, y), half) {
            None => {
                let mb = &mut self.party[m];
                mb.body.x = to.0;
                mb.body.y = to.1;
            }
            Some(Blocker::Object(i)) if self.level.objects[i].beh.transport => {
                // stairs and exits take the member at once (retail first plays the climb)
                self.party[m].target = None;
                self.party[m].heading = None;
                if let Some((level, dx, dy)) = self.level.objects[i].destination() {
                    self.place_member(m, level, dx, dy);
                }
            }
            Some(b) => {
                // a wall or a solid object: the member stops walking (a held direction
                // stays, and keeps pressing); walking into a creature alerts it
                // (`party_bump_creature` `$10CB4`, `monster_alert`)
                self.party[m].target = None;
                if let Blocker::Object(i) = b
                    && self.level.objects[i].beh.sentient
                {
                    self.monster_alert(i, m);
                }
            }
        }
    }

    /// Put member `m` at its landing spot in the cell of (x, y) on `level`, entering that
    /// level when it is another one.
    pub fn move_member(&mut self, m: usize, level: usize, x: i32, y: i32) {
        self.place_member(m, level, x, y);
        self.enter_level(level);
    }

    /// Put member `m` at its landing spot in the cell of (x, y) on `level`, without entering
    /// that level: the view follows at the end of the tick (`World::step`).
    pub(crate) fn place_member(&mut self, m: usize, level: usize, x: i32, y: i32) {
        let (sx, sy) = SPOT[m % 4];
        let mb = &mut self.party[m];
        mb.body.x = (x & !(CELL - 1)) | sx;
        mb.body.y = (y & !(CELL - 1)) | sy;
        mb.level = level;
        mb.target = None;
    }

    /// The nearest lattice point to (x, y) on the current level where a member's box is free
    /// of walls and solid objects (searched in growing squares, up to 16 cells out).
    pub fn free_spot_near(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let half = (0x40, 0x40);
        let free = |px: i32, py: i32| {
            collision::wall_free(&self.level, px, py, half.0, half.1)
                && self.level.objects.iter().all(|o| {
                    o.hidden
                        || !o.beh.solid
                        || (o.x - px).abs() >= half.0 + collision::half_extents(o).0
                        || (o.y - py).abs() >= half.1 + collision::half_extents(o).1
                })
        };
        let (x, y) = (snap(x), snap(y));
        for r in 0..16 * 8i32 {
            let mut best: Option<(i32, i32, i32)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let (px, py) = (x + dx * 0x20, y + dy * 0x20);
                    let d = dx * dx + dy * dy;
                    if best.is_none_or(|b| d < b.2) && free(px, py) {
                        best = Some((px, py, d));
                    }
                }
            }
            if let Some((px, py, _)) = best {
                return Some((px, py));
            }
        }
        None
    }

    /// Teleport member `m` to exactly (x, y) on `level` (snapped to the lattice), entering
    /// that level when it is another one. Wizard mode.
    pub fn move_member_to(&mut self, m: usize, level: usize, x: i32, y: i32) {
        let mb = &mut self.party[m];
        mb.body.x = snap(x);
        mb.body.y = snap(y);
        mb.level = level;
        mb.target = None;
        self.enter_level(level);
    }

    /// The members on the current level.
    pub fn members_here(&self) -> impl Iterator<Item = &Member> {
        self.party.iter().filter(|m| m.level == self.level.index)
    }
}

#[cfg(test)]
mod tests {
    use super::direction;

    /// movement.md, Direction: sectors run 45° clockwise from their direction.
    #[test]
    fn direction_binning() {
        assert_eq!(direction(1, 0), Some(2), "dead east");
        assert_eq!(direction(100, -1), Some(1), "slightly north of east");
        assert_eq!(direction(0, 1), Some(4), "dead south");
        assert_eq!(direction(1, 100), Some(3), "slightly east of south");
        assert_eq!(direction(0, -5), Some(0));
        assert_eq!(direction(5, -5), Some(1));
        assert_eq!(direction(5, 5), Some(3));
        assert_eq!(direction(-5, 5), Some(5));
        assert_eq!(direction(-5, 0), Some(6));
        assert_eq!(direction(-5, -5), Some(7));
        assert_eq!(direction(-1, -100), Some(7), "slightly west of north");
        assert_eq!(direction(0, 0), None);
    }
}
