//! Party members: for now the wizard, one fixed character with special powers that drives
//! the world while it is built (design.md, Wizard mode). Walking follows retail
//! (movement.md, Party members: `$1028E`, step `$10B4C`, check `$98F4`).

use crate::anim::AnimState;
use crate::behaviour::Behaviour;
use crate::collision::{self, Blocker};
use crate::world::{Object, World};
use crate::{Archetype, CELL, Mount};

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
    pub powers: Powers,
    /// Damage taken in all, never reset: an invulnerable member keeps count of what would
    /// have hurt it.
    pub damage_taken: u64,
    /// Distance per step on each axis the facing points along, in position units (retail
    /// 0x20: 1/8 cell per tick; the wizard can change it).
    pub step: i32,
}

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
            arch: Archetype::Prop,
            beh: Behaviour {
                creature: true,
                solid: true,
                ..Default::default()
            },
            mount: Mount::Upright,
            retail_kind: 0,
            type_name: "tplayer".into(),
            id: 0,
            hidden: false,
            x: snap(x),
            y: snap(y),
            frame: 0,
            facing: 4,
            on: false,
            lit: false,
            weight: 90,
            outputs: Vec::new(),
            params: serde_json::Value::Null,
            anim: AnimState::default(),
            monster: None,
            door_edge: None,
            change_requested: false,
            touched: false,
            signalled: false,
            door_step: 0,
            door_closed: 0,
            invisible: false,
            extent,
        };
        Member {
            body,
            level,
            target: None,
            powers: Powers::WIZARD,
            damage_taken: 0,
            step: RETAIL_STEP,
        }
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

    /// Member `m` takes `amount` damage. It is counted in `damage_taken`; an invulnerable
    /// member loses nothing else (the HP model comes with combat).
    pub fn damage_member(&mut self, m: usize, amount: u32) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.damage_taken += amount as u64;
        }
    }

    /// Order member `m` to walk to (x, y); it goes in a straight line and stops at the first
    /// obstacle, as in retail (pathfinding comes later: design.md, Controls).
    pub fn order_walk(&mut self, m: usize, x: i32, y: i32) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = Some((snap(x), snap(y)));
        }
    }

    /// Stop member `m` where it is.
    pub fn order_stop(&mut self, m: usize) {
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = None;
        }
    }

    /// One tick of every member on the current level (members tick first, as objects 0–3 do).
    pub(crate) fn party_tick(&mut self) {
        for m in 0..self.party.len() {
            if self.party[m].level != self.level.index {
                continue;
            }
            self.walk_tick(m);
            let scripts = self.scripts("tplayer").cloned();
            let mb = &mut self.party[m];
            let script = if mb.target.is_some() { 1 } else { 0 };
            mb.body.anim.start(script);
            if let Some(s) = &scripts {
                let out = mb.body.anim.step(s, &mut self.rng);
                if let Some(f) = out.frame {
                    mb.body.frame = f as u16;
                }
            }
        }
    }

    /// Retail walking (`$1028E`): turn 45° toward the target or take one step, never both.
    fn walk_tick(&mut self, m: usize) {
        let mb = &mut self.party[m];
        let Some((tx, ty)) = mb.target else { return };
        let (x, y) = (mb.body.x, mb.body.y);
        let Some(dir) = direction(tx - x, ty - y) else {
            mb.target = None; // arrived
            return;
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
        // one step on each axis the facing points along, never past the target (a step size
        // other than retail's 0x20 doesn't divide the distance)
        let (sx, sy) = STEP[dir as usize];
        let clamp = |s: i32, left: i32| s.signum() * mb.step.min(left.abs());
        let to = (x + clamp(sx, tx - x), y + clamp(sy, ty - y));
        let half = collision::half_extents(&mb.body);
        match collision::party_step(&mut self.level, to, (x, y), half) {
            None => {
                let mb = &mut self.party[m];
                mb.body.x = to.0;
                mb.body.y = to.1;
            }
            Some(Blocker::Object(i)) if self.level.objects[i].beh.transport => {
                // stairs and exits take the member at once (retail first plays the climb)
                self.party[m].target = None;
                if let Some((level, dx, dy)) = self.level.objects[i].destination() {
                    self.move_member(m, level, dx, dy);
                }
            }
            Some(_) => {
                // a wall or a solid object: the member stops walking
                self.party[m].target = None;
            }
        }
    }

    /// Put member `m` at its landing spot in the cell of (x, y) on `level`, entering that
    /// level when it is another one.
    pub fn move_member(&mut self, m: usize, level: usize, x: i32, y: i32) {
        let (sx, sy) = SPOT[m % 4];
        let mb = &mut self.party[m];
        mb.body.x = (x & !(CELL - 1)) | sx;
        mb.body.y = (y & !(CELL - 1)) | sy;
        mb.level = level;
        mb.target = None;
        self.enter_level(level);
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
