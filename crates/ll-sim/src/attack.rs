//! The party's attacks (docs/combat.md "The attack", "Ranged attacks", "Experience and
//! levels"; docs/balance.md "Hitting", "Damage"): melee swings and punches, the bow and its
//! arrows. Monster blows on the party, missiles and area damage are in `crate::combat`.
//!
//! **Melee.** An attack order on a creature (`World::order_attack`, retail command 6) walks
//! the member to it, following it as it moves, for as long as it lives: with PATHFINDING to
//! a side of it no other attacker has taken (`World::attack_side`), so a party ganging up
//! surrounds it; off, straight at it (retail). In reach, the member swings with the weapon in
//! its hand (16 ticks a swing, the blow at 11) or punches with an empty hand (14, the blow at
//! 3). Each blow: combat XP +20, the weapon worn 1 in 4 blows (never below 1), then, with the
//! creature still in reach, `monster_alert` and the to-hit roll; a hit does the rules' damage
//! (condition-scaled weapon damage, strength bonus, the defence band cut), adds 2 XP a
//! point and comes off the creature's HP, which starts its death at 0 (`damage_monster`).
//! After the swing it swings again while the creature lives.
//!
//! **The bow.** The member stands and shoots while the creature lives: the first arrow 7
//! ticks after the order, then one every 25. Each shot costs 1–3 charges (clamped to leave
//! 1; at 1 the bow doesn't fire) and gives 20 XP; the arrow's power comes from the levels and
//! the cost, and what it hits with HP loses that less the arrow armour table, without a roll,
//! XP or alert. A shot at a floor point fires once.
//!
//! Departures (docs/deviations.md): the member hits the creature it was ordered to attack,
//! and only from where it touches it with no wall between: no reach slab picking the first
//! creature in table order, no swings at air, no sidesteps, no retarget on a bump (D-C1,
//! D-C2); any creature can be attacked (D-C4); an order for a swinging member waits for the
//! swing's end, and a walk ends the attack (D-C5, D-C6); swings always play in full (D-F1); a
//! walk blocked short of the creature steps on toward it instead of retail's random detour
//! (D-C15). Reach is one rule for members and monsters, symmetric (`bodies_in_reach`, D-F5).

use crate::behaviour::ItemKind;
use crate::collision::{self, Mover};
use crate::combat::{Flight, missile_facing, vec_toward};
use crate::items::{Act, HAND};
use crate::monster::dir4;
use crate::party::snap;
use crate::rules::WeaponState;
use crate::sound::Sound;
use crate::world::{Level, Object, World};

/// The party animation scripts the attacks play (combat.md, Party animation scripts): the
/// weapon swing, the bow shot, the punch.
const SWING_SCRIPT: u8 = 2;
const BOW_SCRIPT: u8 = 0x11;
const PUNCH_SCRIPT: u8 = 0x12;
/// The bow script's pace (combat.md "Party animation scripts", BOW): the member's tick
/// period is 2 during a volley, so the script steps every 3rd game tick; its shot step (event
/// 1, the 3rd) comes 6 ticks after its start and its last step (event 0) 24 ticks after.
const BOW_STEP_TICKS: u32 = 3;
const BOW_SHOT_LEAD: u32 = 6;

/// Melee reach, for members and monsters alike (D-C1, D-F5): the gap between two boxes, on
/// each axis, below one retail party step (`$10C94`, 0x20). A gap only on the axis between
/// them is a body beside the other; a gap on both is a diagonal neighbour.
pub const REACH: i32 = 0x20;

/// An attack under way (retail record `+0x15` bit 4 with ctrl `+4` the target; `+0x07` bit 0
/// bow mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Attack {
    /// The creature attacked (an index on `level`); None for a bow shot at a floor point.
    pub target: Option<usize>,
    /// The level the target is on: the attack ends when the member leaves it.
    pub level: usize,
    /// Where a shot at a floor point goes.
    pub point: (i32, i32),
    /// Shooting with the bow, not walking up to swing.
    pub bow: bool,
    /// The swing or punch under way.
    pub swing: Option<Swing>,
    /// Bow: game ticks until the next shot.
    pub next_shot: u32,
    /// Bow: game ticks into the bow script's run (None between runs). Each run shows one
    /// shot: it starts `BOW_SHOT_LEAD` ticks before it and ends at the script's event 0.
    pub pose: Option<u32>,
    /// Bow: no more shots; the attack ends with the script's run (a shot at a floor point,
    /// a target gone mid-run).
    pub last: bool,
    /// A walk was ordered during the swing: the attack ends with it (D-C6).
    pub stop: bool,
    /// Shadoworlds: a gun volley (`crate::guns`).
    #[serde(default)]
    pub gun: Option<crate::guns::Volley>,
    /// Melee: the side of the creature it takes (an index into `SIDES`), so attackers
    /// spread around it instead of piling up where they arrive (`World::attack_side`).
    #[serde(default)]
    pub side: Option<u8>,
}

/// The eight sides of a creature a melee attacker can take: the four beside it, then the
/// four diagonal (axis signs).
const SIDES: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

/// How far apart an attacker's box stays from its creature's at its side: touching, as a
/// walk into it ends.
const SIDE_GAP: i32 = 0;

/// A swing (script 2) or punch (script `$12`) under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Swing {
    /// Game ticks since it started: the blow comes at the rules' blow tick, the end at its
    /// length.
    pub t: u32,
    /// A punch: nothing (no weapon) in the hand when it started.
    pub fist: bool,
}

impl Attack {
    fn new(target: Option<usize>, level: usize, point: (i32, i32), bow: bool) -> Attack {
        Attack {
            target,
            level,
            point,
            bow,
            swing: None,
            next_shot: 0,
            pose: None,
            last: false,
            stop: false,
            gun: None,
            side: None,
        }
    }
}

/// What the hand holds, to the attack (command 6, `cmd_attack` `$136FA`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wield {
    Fists,
    Melee,
    Bow,
    /// Shadoworlds: a pistol, or a gun body with a barrel in slot 1 (`crate::guns`).
    Gun,
    /// Anything else: no attack.
    Other,
}

/// Are two bodies (centres `a`, `b`; half-extents `ah`, `bh`) in melee reach of each other?
/// Their boxes are less than `REACH` apart on both axes (beside, or diagonal neighbours) and
/// no wall stands between their centres (D-M4). The one test for members and monsters, and
/// symmetric: if A reaches B, B reaches A (D-F5).
pub(crate) fn bodies_in_reach(
    lvl: &Level,
    a: (i32, i32),
    ah: (i32, i32),
    b: (i32, i32),
    bh: (i32, i32),
) -> bool {
    (a.0 - b.0).abs() - ah.0 - bh.0 < REACH
        && (a.1 - b.1).abs() - ah.1 - bh.1 < REACH
        && clear_between(lvl, a, b)
}

/// Is there no wall between two points? An axis-aligned thin slab between them, or, off an
/// axis, either L-shaped path of two (as the area effect's diagonals: `area_occlude`).
pub(crate) fn clear_between(lvl: &Level, a: (i32, i32), b: (i32, i32)) -> bool {
    let seg = |p: (i32, i32), q: (i32, i32)| {
        let c = ((p.0 + q.0) / 2, (p.1 + q.1) / 2);
        let h = (
            ((p.0 - q.0).abs() / 2).max(1),
            ((p.1 - q.1).abs() / 2).max(1),
        );
        collision::wall_free(lvl, c.0, c.1, h.0, h.1)
    };
    if a.0 == b.0 || a.1 == b.1 {
        return seg(a, b);
    }
    let (via_x, via_y) = ((b.0, a.1), (a.0, b.1));
    (seg(a, via_x) && seg(via_x, b)) || (seg(a, via_y) && seg(via_y, b))
}

impl Object {
    /// A creature the party can attack: a monster with hit points that is solid and a
    /// creature in retail's sense (module `+0x27` bit 5); rats are neither and can't be
    /// attacked (combat.md "Rats are immune to the party", C4).
    pub fn attackable(&self) -> bool {
        !self.gone
            && !self.hidden
            && !self.carried
            && self.beh.solid
            && self.beh.sentient
            && self.monster.as_ref().is_some_and(|a| a.hp != 0)
    }
}

impl World {
    // ------------------------------------------------------------------------------------
    // Orders

    /// Attack creature `i` (command 6): with a melee weapon (a torch too) or an empty hand,
    /// walk to it and swing; with a bow, shoot at it from here; with a Shadoworlds gun, fire
    /// at it from here (`crate::guns`). Refused for anything that can't be attacked (a rat,
    /// an item, a dead monster), with any other item in the hand, with a bow down to its
    /// last charge or a gun at charge 0. While the member swings, the order waits for the
    /// swing's end (D-C5).
    pub fn order_attack(&mut self, m: usize, i: usize) -> bool {
        if !self.level.objects.get(i).is_some_and(Object::attackable) {
            return false;
        }
        match self.wield(m) {
            Wield::Fists | Wield::Melee => {}
            Wield::Bow if self.bow_ready(m) => {}
            Wield::Gun if self.gun_ready(m) => {}
            _ => return false,
        }
        self.order(m, Act::Attack(i))
    }

    /// Shoot the bow or gun in member `m`'s hand once at the floor point (x, y) (command 6
    /// without a target; a gun plays one run of its fire script). Refused without a bow or
    /// gun that can fire.
    pub fn order_shoot(&mut self, m: usize, x: i32, y: i32) -> bool {
        self.can_shoot(m) && self.order(m, Act::Shoot(x, y))
    }

    /// Member `m`'s hand item is used up for the attack/use cursor: a spent scroll (a book
    /// turns to its next page instead), a bow down to its last charge, a gun at charge 0.
    /// Nothing but an altar's recharge, which the plain cursor reaches, is left to do with it
    /// there (the front end then lets an explicitly chosen attack/use go, D-C33).
    pub fn hand_spent(&self, m: usize) -> bool {
        let Some(o) = self.slot_object(m, HAND) else {
            return false;
        };
        match self.wield(m) {
            Wield::Bow => !self.bow_ready(m),
            Wield::Gun => !self.gun_ready(m),
            _ => o.item_kind() == Some(crate::behaviour::ItemKind::Scroll) && o.spent(),
        }
    }

    /// Member `m` holds a bow or gun that can fire now, so a click at a floor point shoots
    /// there (`order_shoot`'s own test, without the order).
    pub fn can_shoot(&self, m: usize) -> bool {
        match self.wield(m) {
            Wield::Bow => self.bow_ready(m),
            Wield::Gun => self.gun_ready(m),
            _ => false,
        }
    }

    /// Member `m` is in the middle of a swing or punch (retail script ≥ 2): orders wait.
    pub fn swinging(&self, m: usize) -> bool {
        self.party
            .get(m)
            .and_then(|mb| mb.attack)
            .is_some_and(|a| a.swing.is_some())
    }

    /// Start an attack order (`Order::act` `Attack` or `Shoot`). A gun volley already at the
    /// ordered creature goes on as it is.
    pub(crate) fn start_attack(&mut self, m: usize, act: Act) {
        let level = self.party[m].level;
        let gun = self.wield(m) == Wield::Gun;
        // a gun volley at the same creature goes on: a second click mustn't restart its
        // run and hold back the next shot
        if let (Act::Attack(i), Some(a)) = (act, self.party[m].attack)
            && gun
            && a.gun.is_some()
            && a.target == Some(i)
        {
            return;
        }
        let mut a = match act {
            Act::Attack(i) => {
                let p = self.level.objects.get(i).map_or((0, 0), |o| (o.x, o.y));
                let bow = self.wield(m) == Wield::Bow;
                Attack::new(Some(i), level, p, bow)
            }
            Act::Shoot(x, y) => Attack::new(None, level, (x, y), !gun),
            _ => return,
        };
        if gun {
            a.gun = self.start_volley(m, a.point);
            if a.gun.is_none() {
                return;
            }
        }
        let first = self.rules.rules().bow.first_shot_ticks;
        let mb = &mut self.party[m];
        mb.order = None;
        mb.target = None;
        mb.heading = None;
        mb.attack = Some(Attack {
            next_shot: first.max(1),
            ..a
        });
    }

    /// A walk ordered while attacking ends the attack (D-C6), at once or, mid-swing, when
    /// the swing ends.
    pub(crate) fn end_attack_for_walk(&mut self, m: usize) {
        let Some(mb) = self.party.get_mut(m) else {
            return;
        };
        match mb.attack.as_mut() {
            Some(a) if a.swing.is_some() => a.stop = true,
            _ => mb.attack = None,
        }
    }

    // ------------------------------------------------------------------------------------
    // The tick

    /// Member `m`'s attack this tick, after its item order and before its walk: the swing
    /// under way (the blow at its tick; at its end the next order, or the next swing), the
    /// bow's volley, or the walk toward the creature, which follows it. True while the
    /// member stands attacking (it doesn't walk).
    pub(crate) fn attack_tick(&mut self, m: usize) -> bool {
        if let Some(sw) = self.party[m].attack.and_then(|a| a.swing) {
            let fist = sw.fist;
            let melee = &self.rules.rules().melee;
            let (blow_at, len) = if fist {
                (melee.punch_blow_tick, melee.punch_ticks)
            } else {
                (melee.swing_blow_tick, melee.swing_ticks)
            };
            let t = sw.t + 1;
            if let Some(Some(sw)) = self.party[m].attack.as_mut().map(|a| a.swing.as_mut()) {
                sw.t = t;
            }
            self.attack_anim(m, t);
            if t == blow_at.max(1) {
                self.blow(m);
            }
            if t < len.max(blow_at.max(1) + 1) {
                return true;
            }
            // the end (event 0): the next order, else swing again while the target lives
            let mb = &mut self.party[m];
            if let Some(a) = mb.attack.as_mut() {
                a.swing = None;
                if a.stop {
                    mb.attack = None;
                }
            }
            if let Some(next) = mb.next.take() {
                self.start_waiting(m, next);
            }
        }
        let Some(a) = self.party[m].attack else {
            return false;
        };
        if a.gun.is_some() {
            // a volley goes on to its re-aim, which tests the target (`gun_reaim` `$12F6C`)
            if a.level != self.party[m].level || a.level != self.level.index {
                self.party[m].attack = None;
                return false;
            }
            return self.gun_tick(m);
        }
        // a level change, a death of the target, its record gone or hidden, or carried
        let target = match a.target {
            Some(i) => {
                let valid = a.level == self.party[m].level
                    && a.level == self.level.index
                    && self.level.objects.get(i).is_some_and(Object::attackable);
                let here = a.level == self.party[m].level && a.level == self.level.index;
                if !valid && a.bow && here && a.pose.is_some() {
                    // the bow's run plays to its end, without another shot (retail checks
                    // the target at the script's event 0, `$106F4`)
                    if let Some(a) = self.party[m].attack.as_mut() {
                        a.target = None;
                        a.last = true;
                    }
                    return self.bow_tick(m);
                }
                if !valid {
                    self.party[m].attack = None;
                    return false;
                }
                Some(i)
            }
            None => None,
        };
        if a.bow {
            return self.bow_tick(m);
        }
        let Some(i) = target else {
            self.party[m].attack = None;
            return false;
        };
        match self.wield(m) {
            Wield::Fists | Wield::Melee => {}
            // the hand changed to something that isn't a melee weapon: no attack
            _ => {
                self.party[m].attack = None;
                return false;
            }
        }
        // its side of the creature (attackers spread around it), and whether it stands on
        // another member here: then it walks on to its side, unless it can't get there
        let side = self.attack_side(m, i);
        let mb = &self.party[m];
        let crowded = self.party.iter().enumerate().any(|(k, other)| {
            k != m
                && other.level == mb.level
                && other.alive()
                && !other.body.hidden
                && collision::overlap(
                    (mb.body.x, mb.body.y),
                    collision::half_extents(&mb.body),
                    (other.body.x, other.body.y),
                    collision::half_extents(&other.body),
                )
        });
        let at_side = side.is_some_and(|p| p == (mb.body.x, mb.body.y));
        if self.in_melee_reach(m, i) && (!crowded || side.is_none() || at_side || mb.stalled) {
            self.start_swing(m, i);
            return true;
        }
        // walk to it: its side, else its position, is the walk target every tick (`$102B8`);
        // the walk's bump into it alerts it (`party_bump_creature` `$10CB4`)
        let o = &self.level.objects[i];
        let to = side.unwrap_or((snap(o.x), snap(o.y)));
        self.party[m].target = Some(to);
        false
    }

    /// Where member `m` stands to attack creature `i`: the side it took, if it is still
    /// free, else the nearest free side (`SIDES`), taken. A side is free where the member's
    /// box stands clear of walls and solids, the creature in reach, and no other member
    /// attacking it has taken it, nor stands there. None when no side is free (the member
    /// then walks at the creature, as retail's). With PATHFINDING only (off: retail's walk
    /// straight at it).
    fn attack_side(&mut self, m: usize, i: usize) -> Option<(i32, i32)> {
        if !self.pathfinding {
            return None;
        }
        let o = self.level.objects.get(i)?;
        let (c, ch) = ((o.x, o.y), collision::half_extents(o));
        let mb = &self.party[m];
        let (pos, half) = ((mb.body.x, mb.body.y), collision::half_extents(&mb.body));
        let spot = |s: usize| {
            let (dx, dy) = SIDES[s];
            (
                c.0 + dx * (ch.0 + half.0 + SIDE_GAP),
                c.1 + dy * (ch.1 + half.1 + SIDE_GAP),
            )
        };
        let taken: Vec<u8> = (self.party.iter().enumerate())
            .filter(|&(k, other)| k != m && other.level == mb.level)
            .filter_map(|(_, other)| other.attack.filter(|a| a.target == Some(i))?.side)
            .collect();
        let free = |s: usize| {
            let p = spot(s);
            !taken.contains(&(s as u8))
                && bodies_in_reach(&self.level, p, half, c, ch)
                && collision::probe(
                    &self.level,
                    &self.party,
                    Mover::Member(m),
                    p,
                    pos,
                    half,
                    |k, _| k != i,
                    |_| {},
                )
                .is_none()
                && !(self.party.iter().enumerate()).any(|(k, other)| {
                    k != m
                        && other.level == mb.level
                        && other.alive()
                        && !other.body.hidden
                        && other.attack.is_none_or(|a| a.target != Some(i))
                        && collision::overlap(
                            p,
                            half,
                            (other.body.x, other.body.y),
                            collision::half_extents(&other.body),
                        )
                })
        };
        let kept = mb
            .attack
            .and_then(|a| a.side)
            .map(usize::from)
            .filter(|&s| free(s));
        let dist = |p: (i32, i32)| (p.0 - pos.0).abs().max((p.1 - pos.1).abs());
        let side = kept.or_else(|| {
            (0..SIDES.len())
                .filter(|&s| free(s))
                .min_by_key(|&s| dist(spot(s)))
        });
        if let Some(a) = self.party[m].attack.as_mut() {
            a.side = side.map(|s| s as u8);
        }
        side.map(spot)
    }

    /// A melee attack walk whose step from `from` to `to` was blocked: where the member can
    /// step instead to get on toward its creature (D-C15), if anywhere. In turn: the step cut
    /// short where it would run into the creature (a step size above retail's 0x20 would
    /// otherwise stop it more than a reach away), then a step of `step` along each axis
    /// toward the creature's walk target (its position on the lattice), the one with more of
    /// the way left first (retail's detour also tries the direct cardinal first, `$10DA0`):
    /// past a wall corner or an obstacle beside the creature. Each is cut short before the
    /// creature the same way and must pass the step check; the facing stays. Every move
    /// brings the member nearer on one axis and no farther on the other, so it can't go
    /// back and forth.
    pub(crate) fn attack_closer(
        &mut self,
        m: usize,
        from: (i32, i32),
        to: (i32, i32),
        step: i32,
    ) -> Option<(i32, i32)> {
        let a = self.party[m].attack?;
        let i = a.target.filter(|_| !a.bow && a.level == self.level.index)?;
        let o = self.level.objects.get(i).filter(|o| o.attackable())?;
        let (o_pos, oh) = ((o.x, o.y), collision::half_extents(o));
        let (tx, ty) = (snap(o.x) - from.0, snap(o.y) - from.1);
        let half = collision::half_extents(&self.party[m].body);
        // a move cut short where it would overlap the creature: each axis on which the boxes
        // are apart moves at most to touching, so they can't overlap
        let gap = |d: i32, c: i32, h: i32, oh: i32| (c - d).abs() - h - oh;
        let (gx, gy) = (
            gap(from.0, o_pos.0, half.0, oh.0),
            gap(from.1, o_pos.1, half.1, oh.1),
        );
        let cut = |(mx, my): (i32, i32)| {
            if !collision::overlap((from.0 + mx, from.1 + my), half, o_pos, oh) {
                return (mx, my);
            }
            if gx <= 0 && gy <= 0 {
                return (0, 0); // touching on both axes: in reach already
            }
            let limit = |mv: i32, g: i32| {
                if g > 0 {
                    mv.signum() * mv.abs().min(g)
                } else {
                    mv
                }
            };
            (limit(mx, gx), limit(my, gy))
        };
        let x_part = cut((tx.signum() * step.min(tx.abs()), 0));
        let y_part = cut((0, ty.signum() * step.min(ty.abs())));
        let mut moves = vec![cut((to.0 - from.0, to.1 - from.1))];
        if tx.abs() >= ty.abs() {
            moves.extend([x_part, y_part]);
        } else {
            moves.extend([y_part, x_part]);
        }
        moves.into_iter().filter(|&mv| mv != (0, 0)).find_map(|mv| {
            let p = (from.0 + mv.0, from.1 + mv.1);
            collision::step_check(
                &mut self.level,
                &self.party,
                Mover::Member(m),
                p,
                from,
                half,
            )
            .is_none()
            .then_some(p)
        })
    }

    /// Start the order that waited for the swing's end.
    fn start_waiting(&mut self, m: usize, next: crate::items::Order) {
        self.party[m].attack = None;
        self.restart_order(m, next);
    }

    /// Is creature `i` in member `m`'s melee reach? `bodies_in_reach` (D-C1, D-F5; design.md
    /// "No probe exploits").
    pub fn in_melee_reach(&self, m: usize, i: usize) -> bool {
        let (Some(mb), Some(o)) = (self.party.get(m), self.level.objects.get(i)) else {
            return false;
        };
        mb.level == self.level.index
            && o.attackable()
            && bodies_in_reach(
                &self.level,
                (mb.body.x, mb.body.y),
                collision::half_extents(&mb.body),
                (o.x, o.y),
                collision::half_extents(o),
            )
    }

    /// Arrival in reach (`$10550`): face the creature (a cardinal), alert it as the walk's
    /// bump would, and start the swing, or a punch with an empty hand.
    fn start_swing(&mut self, m: usize, i: usize) {
        let fist = self.wield(m) == Wield::Fists;
        let (ox, oy) = (self.level.objects[i].x, self.level.objects[i].y);
        self.monster_alert(i, m);
        let mb = &mut self.party[m];
        mb.target = None;
        mb.heading = None;
        mb.body.facing = dir4(ox - mb.body.x, oy - mb.body.y);
        if let Some(a) = mb.attack.as_mut() {
            a.swing = Some(Swing { t: 0, fist });
        }
        // the swing and the punch have an entry per quarter (`$10560`–`$10582`): its pose,
        // and at its end the facing toward the creature
        let script = if fist { PUNCH_SCRIPT } else { SWING_SCRIPT };
        self.start_member_script(m, script, true);
        self.attack_anim(m, 0);
    }

    /// The attack's picture: its script, one step every 2nd game tick (the member's tick
    /// period 1 during a swing).
    fn attack_anim(&mut self, m: usize, t: u32) {
        if !t.is_multiple_of(2) {
            return;
        }
        self.member_script_step(m);
    }

    /// The blow (event 1 of the swing, `$1077C`): combat XP +20 hit or miss; a weapon in the
    /// hand is worn 1 in 4 blows (`rng & 3 == 0`, `$107A2`; never below 1); then, with the
    /// target still in reach, `monster_alert` and `party_to_hit` (`$1175A`): on a hit, XP
    /// + 2·damage and the damage off its HP.
    fn blow(&mut self, m: usize) {
        let r = self.rules.rules();
        let (per_swing, per_damage, mask) = (
            r.experience.combat_per_swing,
            r.experience.combat_per_damage,
            r.melee.wear_mask,
        );
        let mb = &mut self.party[m];
        mb.blows += 1;
        mb.sheet.combat_xp = mb.sheet.combat_xp.saturating_add(per_swing);
        let weapon = self.slot(m, HAND).filter(|&h| {
            self.level
                .objects
                .get(h)
                .and_then(|o| o.beh.item)
                .is_some_and(|it| it.melee.is_some())
        });
        if let Some(h) = weapon {
            let wear = self.rng.next_u32() & mask == 0;
            let o = &mut self.level.objects[h];
            if wear && o.charges > 1 {
                o.charges -= 1;
            }
        }
        let at = (self.party[m].body.x, self.party[m].body.y);
        let Some(i) = self.party[m].attack.and_then(|a| a.target) else {
            return;
        };
        if !self.in_melee_reach(m, i) {
            // it got away: the blow finds nothing
            self.sound(Sound::MeleeMiss, at);
            return;
        }
        self.monster_alert(i, m);
        let w = weapon.map(|h| {
            let o = &self.level.objects[h];
            WeaponState {
                damage: o.beh.item.and_then(|it| it.melee).unwrap_or([1, 1]),
                condition: o.charges,
                max_condition: o.max_charges,
            }
        });
        let defence = self.level.objects[i]
            .monster
            .as_ref()
            .map_or(0, |a| a.defence as i32);
        let sh = &self.party[m].sheet;
        let (level, strength) = (sh.combat_level, sh.strength);
        let Some(d) = self
            .rules
            .party_melee(&mut self.rng, level, w, strength, defence)
        else {
            self.sound(Sound::MeleeMiss, at);
            return;
        };
        let d = d.max(0);
        let mb = &mut self.party[m];
        mb.hits += 1;
        mb.damage_dealt += d as u64;
        mb.recent_dealt[0] = mb.recent_dealt[0].saturating_add(d as u32);
        mb.sheet.combat_xp = mb.sheet.combat_xp.saturating_add(per_damage * d);
        // with anything in the hand or bare-handed (Shadoworlds tells them apart, `$12220`)
        let hit = if self.slot(m, HAND).is_some() {
            Sound::MeleeHit
        } else {
            Sound::MeleeHitBare
        };
        self.sound(hit, at);
        self.damage_monster_by(i, d as u32, Some(m));
    }

    // ------------------------------------------------------------------------------------
    // The bow (`party_bow_tick` `$105AA`)

    /// What member `m`'s hand holds, to command 6 (in a game with guns, a pistol or a
    /// gun body with its barrel is a gun: `World::gun`).
    pub(crate) fn wield(&self, m: usize) -> Wield {
        match self.slot_object(m, HAND) {
            None => Wield::Fists,
            Some(_) if self.gun(m).is_some() => Wield::Gun,
            Some(o) => match o.beh.item {
                Some(it) if it.kind == ItemKind::Bow => Wield::Bow,
                Some(it) if it.melee.is_some() => Wield::Melee,
                _ => Wield::Other,
            },
        }
    }

    /// The bow in member `m`'s hand can fire: above its last charge, with an arrow type.
    pub(crate) fn bow_ready(&self, m: usize) -> bool {
        let min = self.rules.rules().bow.min_charges;
        self.slot_object(m, HAND).is_some_and(|o| {
            o.charges > min
                && self
                    .data
                    .types
                    .get(&o.type_name)
                    .is_some_and(|t| t.fires.is_some())
        })
    }

    /// The volley: the member stands and shoots when the count runs out; it ends when the
    /// target dies, after a shot at a floor point, and when the bow can't fire any more.
    /// True while it goes on.
    ///
    /// The picture is the bow script `$11`, one run per shot (combat.md "Party animation
    /// scripts", BOW): entered at the target's quarter (`$1D` = dir4·2, `cmd_attack_bow`
    /// `$13768`, `party_bow_reaim` `$1074A`) `BOW_SHOT_LEAD` ticks before the shot, stepping
    /// every 3rd tick. Its `83 0` draws every bow pose (frames 73–84, past the direction
    /// banks) at facing 0; the quarter is in the frame numbers. Its end turns the member to
    /// the quarter (`[face 2q+1] 0 [face 2q] 0`). Retail never writes the member's facing
    /// during a volley, so neither do we: any other facing draws those frames from another
    /// bank's pixels or past the end of the module. Shadoworlds' pistol fires through
    /// `crate::guns` instead.
    fn bow_tick(&mut self, m: usize) -> bool {
        if self.wield(m) != Wield::Bow {
            self.party[m].attack = None;
            return false;
        }
        let Some(mut a) = self.party[m].attack else {
            return false;
        };
        if let Some(i) = a.target {
            a.point = (self.level.objects[i].x, self.level.objects[i].y);
        }
        let at = a.point;
        a.next_shot = a.next_shot.saturating_sub(1);
        self.party[m].target = None;
        if a.pose.is_none() {
            if a.last || a.next_shot > BOW_SHOT_LEAD {
                // between runs: the member stands as the last run left it
                self.party[m].attack = (!a.last).then_some(a);
                return !a.last;
            }
            if !self.bow_ready(m) {
                self.party[m].attack = None;
                return false;
            }
            let mb = &self.party[m];
            let (dx, dy) = (at.0 - mb.body.x, at.1 - mb.body.y);
            self.start_member_script_at(m, BOW_SCRIPT, dir4(dx, dy) as u16 * 2);
            a.pose = Some(0);
        }
        if a.next_shot == 0 && !a.last {
            self.shoot(m, at);
            a.next_shot = self.rules.rules().bow.shot_ticks.max(1);
            a.last = a.target.is_none();
        }
        let t = a.pose.unwrap_or(0);
        a.pose = Some(t + 1);
        if t.is_multiple_of(BOW_STEP_TICKS) {
            self.member_script_step(m);
            if self.party[m].body.anim.events & 1 != 0 {
                // event 0: the run's end
                a.pose = None;
                if a.last {
                    self.party[m].attack = None;
                    return true;
                }
            }
        }
        self.party[m].attack = Some(a);
        true
    }

    /// One shot: 1–3 charges (`k ∈ {2,2,3,4}` by a draw, cost k − 1, clamped to leave the
    /// last charge), 20 XP, and an arrow of the power of the levels and cost, launched one
    /// step ahead toward `at`.
    fn shoot(&mut self, m: usize, at: (i32, i32)) {
        let Some(bow) = self.slot(m, HAND) else {
            return;
        };
        let r = self.rules.rules();
        let (min, per_shot) = (r.bow.min_charges, r.experience.combat_per_swing);
        // TODO(combat.md "Bow"): which RNG bits pick k isn't documented; the low two here
        let draw = r.bow.cost_draw.at((self.rng.next_u32() & 3) as i32);
        let charges = self.level.objects[bow].charges;
        let cost = draw.min(charges - min).max(1);
        self.level.objects[bow].charges = charges - cost;
        let Some(fires) = self
            .data
            .types
            .get(&self.level.objects[bow].type_name)
            .and_then(|t| t.fires.clone())
        else {
            return;
        };
        let sh = &self.party[m].sheet;
        let power = self
            .rules
            .arrow_power(sh.combat_level, sh.magic_level, cost);
        let mb = &mut self.party[m];
        mb.shots += 1;
        mb.sheet.combat_xp = mb.sheet.combat_xp.saturating_add(per_shot);
        let (x, y) = (mb.body.x, mb.body.y);
        let speed = self.rules.rules().bow.arrow_speed;
        let (vx, vy) = vec_toward(at.0 - x, at.1 - y, speed);
        let def = self.data.types.get(&fires);
        let mut arrow = Object {
            beh: def.map(|d| d.behaviour).unwrap_or_default(),
            type_name: fires.clone(),
            x: x + vx,
            y: y + vy,
            facing: missile_facing(vx, vy),
            flight: Some(Flight {
                vx,
                vy,
                power,
                shooter: None,
                wait: 0,
                ..Flight::default()
            }),
            by: Some(m),
            ..Object::blank()
        };
        if let Some(Some(st)) = self.data.sprites.get(&fires)
            && let Some([ex, ey]) = st.extent
        {
            arrow.extent = (ex as i32, ey as i32);
        }
        self.alloc_object(arrow);
    }

    /// An arrow's tick (`tmissile`): a step by its velocity through the object scan; blocked,
    /// it hits a creature or member with HP for its power less the armour table at its
    /// defence / 10 (only if that is above 0), and vanishes. No roll, XP or alert.
    pub(crate) fn arrow_tick(&mut self, i: usize) {
        let o = &self.level.objects[i];
        let Some(f) = o.flight else {
            return;
        };
        let (from, to) = ((o.x, o.y), (o.x + f.vx, o.y + f.vy));
        let by = o.by;
        let half = collision::half_extents(o);
        let mover = collision::Mover::Other {
            me: Some(i),
            avoids: collision::Avoids::default(),
        };
        let hit = collision::step_check(&mut self.level, &self.party, mover, to, from, half);
        let Some(b) = hit else {
            let o = &mut self.level.objects[i];
            o.x = to.0;
            o.y = to.1;
            return;
        };
        match b {
            collision::Blocker::Object(j) => {
                let defence = self.level.objects[j]
                    .monster
                    .as_ref()
                    .filter(|a| a.hp != 0)
                    .map(|a| a.defence as i32);
                if let Some(def) = defence {
                    let d = self.rules.arrow_cut(f.power, def);
                    if d > 0 {
                        self.damage_monster_by(j, d as u32, by);
                    }
                }
            }
            collision::Blocker::Member(k) => {
                if self.party[k].alive() {
                    let d = self.rules.arrow_cut(f.power, self.armour(k));
                    if d > 0 {
                        self.damage_member_by(k, d as u32, by);
                    }
                }
            }
            collision::Blocker::Wall => {}
        }
        let o = &mut self.level.objects[i];
        o.gone = true;
        o.hidden = true;
    }
}
