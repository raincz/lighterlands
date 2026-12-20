//! The monster AI (`monster_ai` `$14CCE`, docs/monsters.md, The AI): retail's states with
//! retail stepping and collision, light zones, sensing, chase and pursuit. The members of
//! `World::party` on the current level are the possible targets.
//!
//! States (`+0x29`, jump table `$14D24`): 0 walk (`$14E26`), 1/2 turn left/right
//! (`$14E60`/`$14E72`), 3 look around and scan (`$14E86`), 4 dying (`$154B4`), 5 chase
//! (`$14F26`), 6 pursue unseen (`$1505C`), 7 melee (`$150C6`), 8 ranged (`$14D48`). Melee
//! blows and ranged releases are in `crate::combat` (`World::monster_blow`,
//! `World::monster_fire`).
//!
//! Departures (docs/deviations.md): an alert resets a leftover script (D-M5) and undoes the
//! pursuit speed-up (D-M8); melee keeps its target while it is in reach (D-M3); reach is the
//! party's own, symmetric test, not retail's front slab, and a chase blocked by anything with
//! its target in reach starts melee (D-F5); a wall between means nobody is in reach (D-M4); a
//! target in reach is fought even outside the territory (D-M11).

use crate::collision::{self, Avoids, Blocker, Mover};
use crate::data::Scripts;
use crate::light::line_of_sight;
use crate::sound::Sound;
use crate::world::{Object, World};
use crate::{CELL, Rng};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MonsterAi {
    /// Hit points (`+0x20`).
    pub hp: u16,
    /// Its hit points when placed: the cap of healing (retail has none: the UNDEAD bolt heals
    /// without a cap, deviations.md D-S7).
    pub max_hp: u16,
    /// Attack skill (`+0x24`): to-hit, and its missiles' power (attack + 3).
    pub attack: u8,
    /// Defence (`+0x22`): the party's to-hit and damage cut against it.
    pub defence: u8,
    /// Melee damage class (`+0x23`, the rules' `monsters.damage_class`).
    pub damage_class: u8,
    /// The object it carries and drops at its death (`+0x16`), an index on its level.
    pub carries: Option<usize>,
    /// `+0x25` high nibble n: the party scan comes every `(10 − n)·4` look ticks.
    pub scan_nibble: u8,
    /// `+0x25` low nibble.
    pub aggression: u8,
    /// Territory corner and size in cells (`+0x1E/+0x1F`, `+0x12/+0x13`).
    pub home: (i32, i32),
    pub range: (i32, i32),
    /// AI tick period and countdown (`+0x10`/`+0x11`): the AI runs every `period + 1` ticks.
    pub period: u8,
    pub countdown: u8,
    /// `+0x29`.
    pub state: u8,
    /// State countdown `+0x28`.
    pub counter: u8,
    /// Scan countdown `+0x2A`, in look ticks.
    pub scan: u8,
    /// Sight range `+0x2C`: the line of sight reaches `sight − 1` cells.
    pub sight: u8,
    /// Targeted party member (`+0x2B`).
    pub target: Option<usize>,
    /// Triggers its steps refuse (record `+0x14` bits 1 and 4, `+0x07` bit 1).
    pub avoids: Avoids,
    /// The light-zone step applies (`+0x07` bit 5), wanting light (bit 2) or dark.
    pub light_bound: bool,
    pub wants_light: bool,
    /// Outside its wanted light at its last step (`+0x07` bit 6): halves its attack.
    pub out_of_light: bool,
    /// May attack at range (`+0x07` bit 7), and the ranged roll's cooldown (`+0x2F`).
    pub ranged: bool,
    pub ranged_cooldown: u8,
    /// The pursuit speed-up is active (`+0x07` bit 4).
    pub sped_up: bool,
    /// Attacks made so far: melee blows that found their target in reach, those that hit,
    /// and ranged releases.
    pub blows: u32,
    pub hits: u32,
    pub shots: u32,
    /// The low byte of HP its last AI tick saw (`+0x2E`, 0 at start): a change plays the
    /// hurt sound half the time.
    pub seen_hp: u8,
}

/// AI states (`+0x29`).
pub const WALK: u8 = 0;
pub const TURN_LEFT: u8 = 1;
pub const TURN_RIGHT: u8 = 2;
pub const LOOK: u8 = 3;
pub const DYING: u8 = 4;
pub const CHASE: u8 = 5;
pub const PURSUE: u8 = 6;
pub const MELEE: u8 = 7;
pub const RANGED: u8 = 8;

/// Animation scripts (monsters.md, Animation scripts).
const IDLE_SCRIPT: u8 = 0;
const WALK_SCRIPT: u8 = 1;
const MELEE_SCRIPT: u8 = 2;
const DEATH_SCRIPT: u8 = 3;
const RANGED_SCRIPT: u8 = 6;

/// Decision tables at `$1522A`/`$1523A`/`$1523E`: d16 roll → state; per-state duration and script.
/// Walking (state 0) uses script 1, the walk cycle; looking around (state 3) uses script 0.
const DECIDE_STATE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 3, 3];
const STATE_DURATION: [u8; 4] = [8, 1, 1, 4];
const STATE_SCRIPT: [u8; 4] = [WALK_SCRIPT, IDLE_SCRIPT, IDLE_SCRIPT, IDLE_SCRIPT];
/// Walk step per facing (`$152F4`), position units.
pub const STEP: [(i32, i32); 8] = [
    (0, -16),
    (16, -16),
    (16, 0),
    (16, 16),
    (0, 16),
    (-16, 16),
    (-16, 0),
    (-16, -16),
];
/// A pursuit lasts at most 127 steps (`+0x28` = `$80`).
const PURSUIT: u8 = 0x80;
/// Melee starts within half a cell on both axes, between centres (`$14FB0`).
const MELEE_RANGE: i32 = 0x80;
/// The ranged roll needs the target at least this many cells away (`$14F4C`).
const RANGED_MIN_CELLS: u32 = 4;

/// The cardinal facing toward (dx, dy) (`dir4_toward` `$13B2C`). Ties: SE → south, NE →
/// north, SW → west, NW → north; (0, 0) → south.
pub fn dir4(dx: i32, dy: i32) -> u8 {
    match (dx >= 0, dy >= 0) {
        (true, true) if dy >= dx => 4,
        (true, true) => 2,
        (true, false) if -dy >= dx => 0,
        (true, false) => 2,
        (false, true) if dy <= -dx => 6,
        (false, true) => 4,
        (false, false) if -dy >= -dx => 0,
        (false, false) => 6,
    }
}

impl MonsterAi {
    pub fn from_params(p: &serde_json::Value) -> Self {
        let g = |k: &str, d: u64| p.get(k).and_then(|v| v.as_u64()).unwrap_or(d);
        let b = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        let pair = |k: &str| {
            p.get(k)
                .and_then(|v| v.as_array())
                .map(|a| {
                    (
                        a[0].as_i64().unwrap_or(0) as i32,
                        a[1].as_i64().unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((0, 0))
        };
        // all retail records start in state 0 with +0x28 = 1 and +0x2A = 1 (monsters.md,
        // Initial values); a record without AI fields thinks every tick and sees 63 cells
        MonsterAi {
            hp: g("hp", 0) as u16,
            max_hp: g("hp", 0) as u16,
            attack: g("attack", 0) as u8,
            defence: g("defence", 0) as u8,
            damage_class: g("damage_class", 0) as u8,
            carries: p
                .get("carries")
                .and_then(|v| v.as_u64())
                .map(|c| c as usize),
            scan_nibble: g("scan_nibble", 0) as u8,
            aggression: g("aggression", 0) as u8,
            home: pair("home"),
            range: pair("range"),
            period: g("period", 0) as u8,
            countdown: g("countdown", 0) as u8,
            state: WALK,
            counter: g("counter", 1) as u8,
            scan: g("scan", 1) as u8,
            sight: g("sight", 0x40) as u8,
            target: None,
            avoids: Avoids {
                pits: b("avoid_pits"),
                teleporters: b("avoid_teleporters"),
                plates: b("avoid_plates"),
            },
            light_bound: b("light_bound"),
            wants_light: b("wants_light"),
            out_of_light: false,
            ranged: b("ranged"),
            ranged_cooldown: 0,
            sped_up: false,
            blows: 0,
            hits: 0,
            shots: 0,
            seen_hp: 0,
        }
    }

    /// Territory box: [home, home + range) in cells (`$15474`).
    pub fn in_territory(&self, x: i32, y: i32) -> bool {
        let (hx, hy) = (self.home.0 * CELL, self.home.1 * CELL);
        x >= hx && x < hx + self.range.0 * CELL && y >= hy && y < hy + self.range.1 * CELL
    }

    /// Landing from a teleporter outside its territory: a new 8×8 box at (cell − 4), clamped
    /// at 0 (`api_3a` `$FC72`; monsters.md, Territory).
    pub fn land_at(&mut self, x: i32, y: i32) {
        if !self.in_territory(x, y) {
            self.home = ((x / CELL - 4).max(0), (y / CELL - 4).max(0));
            self.range = (8, 8);
        }
    }

    /// `monster_decide` `$151F8`: count down; at 0 roll the next state (true: the decision
    /// tick, which does nothing else).
    fn decide(&mut self, anim: &mut crate::anim::AnimState, rng: &mut Rng) -> bool {
        self.counter = self.counter.wrapping_sub(1);
        if self.counter != 0 {
            return false;
        }
        let r = (rng.next_u32() & 15) as usize;
        self.state = DECIDE_STATE[r];
        self.counter = STATE_DURATION[self.state as usize];
        anim.start(STATE_SCRIPT[self.state as usize]);
        true
    }

    /// `monster_scan_reload` `$155AA`: `+0x2A = (10 − n)·4`.
    fn reload_scan(&mut self) {
        self.scan = (10u8.wrapping_sub(self.scan_nibble)).wrapping_mul(4);
    }

    /// Back to looking around with a countdown of `aggr/2 + 1` (`$15040`, `$150AA`).
    fn drop_target(&mut self) {
        self.counter = self.aggression / 2 + 1;
        self.state = LOOK;
        self.reload_scan();
    }

    /// `monster_pursuit_speedup` `$15554`: on entering the pursuit, an aggressive monster
    /// whose module allows it thinks one tick faster.
    fn speed_up(&mut self, allowed: bool) {
        if self.aggression >= 8 && allowed && self.period != 0 {
            self.period -= 1;
            self.countdown = self.period;
            self.sped_up = true;
        }
    }

    /// Undo the speed-up (`$1508A`, `$1509E`).
    fn slow_down(&mut self) {
        if std::mem::take(&mut self.sped_up) {
            self.period += 1;
        }
    }
}

/// Run the monster's current script one step (`anim_script_run`): frame, facing and turns.
fn run_script(o: &mut Object, scripts: Option<&Scripts>, rng: &mut Rng) {
    let Some(s) = scripts else { return };
    let out = o.anim.step(s, rng);
    if let Some(f) = out.frame {
        o.frame = f as u16;
    }
    if let Some(f) = out.facing {
        o.facing = f;
    }
    o.facing = (o.facing as i8 + out.turn).rem_euclid(8) as u8;
}

/// Restart script `s` from its start (`move.w #s00, +0x1C`).
fn restart(o: &mut Object, s: u8) {
    o.anim.script = s;
    o.anim.pos = 0;
}

fn ai(o: &mut Object) -> &mut MonsterAi {
    o.monster.as_mut().expect("a monster")
}

/// `monster_decide` for object `o`: true on the decision tick.
fn decide(o: &mut Object, rng: &mut Rng) -> bool {
    let a = o.monster.as_mut().expect("a monster");
    a.decide(&mut o.anim, rng)
}

impl World {
    /// One AI tick of monster `i` (`$14CCE`), when its rate allows (`World::update_objects`).
    pub(crate) fn monster_tick(&mut self, i: usize, scripts: Option<&Scripts>) {
        // hurt (`$14CD6..$14D06`): HP's low byte changed since the last tick; with a hurt
        // sound, a roll (stepping the generator) plays it half the time. The first tick
        // counts as a change (`+0x2E` starts at 0)
        let o = &mut self.level.objects[i];
        let (at, sounds) = ((o.x, o.y), o.beh.sounds);
        let a = o.monster.as_mut().expect("a monster");
        let low = a.hp as u8;
        if a.hp != 0 && low != a.seen_hp {
            a.seen_hp = low;
            if sounds.hurt.is_some() && self.rng.next_u32() & 1 == 0 {
                self.sound_effect(Sound::MonsterHurt, sounds.hurt, at);
            }
        }
        let o = &mut self.level.objects[i];
        let a = o.monster.as_mut().expect("a monster");
        // death (`$154B4`): HP 0 starts the death script, at one AI tick per 2 game ticks;
        // its event bit 2 frees the record
        if a.state == DYING {
            run_script(o, scripts, &mut self.rng);
            if scripts.is_none() || o.anim.events & 4 != 0 {
                self.free_monster(i);
            }
            return;
        }
        if a.hp == 0 {
            a.state = DYING;
            a.period = 1;
            a.countdown = 0;
            restart(o, DEATH_SCRIPT);
            self.sound_effect(Sound::MonsterDeath, sounds.death, at); // `$15514`
            return;
        }
        match a.state {
            WALK => self.monster_walk(i, scripts),
            TURN_LEFT | TURN_RIGHT => {
                // turns happen only while the countdown runs: a d16 "turn" is a pause
                let turn = if a.state == TURN_LEFT { 6 } else { 2 };
                if !decide(o, &mut self.rng) {
                    o.facing = (o.facing + turn) & 7;
                }
            }
            LOOK => self.monster_look(i, scripts),
            CHASE => self.monster_chase(i, scripts),
            PURSUE => self.monster_pursue(i, scripts),
            MELEE => self.monster_melee(i, scripts),
            RANGED => self.monster_ranged(i, scripts),
            _ => {}
        }
    }

    /// State 0 (`$14E26`): a step on the facing, then the walk script. Blocked by a living
    /// member: target it and chase. Blocked otherwise: `+0x28` = 2 and turn left or right,
    /// so one real 90° turn next tick, then a new decision.
    fn monster_walk(&mut self, i: usize, scripts: Option<&Scripts>) {
        let o = &mut self.level.objects[i];
        if decide(o, &mut self.rng) {
            return;
        }
        match self.monster_step_zone(i, false) {
            Ok(()) => run_script(&mut self.level.objects[i], scripts, &mut self.rng),
            Err(b) => {
                if self.bumped_member(i, b) {
                    return;
                }
                let r = self.rng.next_u32();
                let a = ai(&mut self.level.objects[i]);
                a.counter = 2;
                a.state = if r & 1 != 0 { TURN_RIGHT } else { TURN_LEFT };
            }
        }
    }

    /// `monster_bumped_party` `$15586`: a step blocked by a living member targets it (state
    /// 5). Whether it was.
    fn bumped_member(&mut self, i: usize, b: Blocker) -> bool {
        let Blocker::Member(m) = b else { return false };
        if !self.party[m].alive() {
            return false;
        }
        let a = ai(&mut self.level.objects[i]);
        a.target = Some(m);
        a.state = CHASE;
        true
    }

    /// State 3 (`$14E86`): the look script, and every `(10 − n)·4` look ticks a scan for the
    /// party (`$14E92`, monsters.md, Sensing). The scan needs a living member on this level
    /// inside the territory; then (after the alert sound's 1/4 roll) it takes, from a random
    /// member on, the first such member in sight: target, chase.
    fn monster_look(&mut self, i: usize, scripts: Option<&Scripts>) {
        let o = &mut self.level.objects[i];
        if decide(o, &mut self.rng) {
            return;
        }
        run_script(o, scripts, &mut self.rng);
        let a = ai(&mut self.level.objects[i]);
        a.scan = a.scan.wrapping_sub(1);
        if a.scan != 0 {
            return;
        }
        a.reload_scan();
        let candidates: Vec<usize> = (0..self.party.len().min(4))
            .filter(|&m| self.member_in_territory(i, m))
            .collect();
        if candidates.is_empty() {
            return;
        }
        // the alert sound (module `+0x39`, `$14EC4`), before any sight test
        if self.rng.next_u32() & 3 == 0 {
            let o = &self.level.objects[i];
            let (at, alert) = ((o.x, o.y), o.beh.sounds.alert);
            self.sound_effect(Sound::MonsterAlert, alert, at);
        }
        let start = (self.rng.next_u32() & 3) as usize;
        for k in 0..4 {
            let m = (start + k) & 3;
            if candidates.contains(&m) && self.monster_sees(i, m).is_some() {
                let o = &mut self.level.objects[i];
                let a = ai(o);
                a.target = Some(m);
                a.state = CHASE;
                restart(o, WALK_SCRIPT);
                return;
            }
        }
    }

    /// State 5 (`$14F26`): chase a target in sight. Lost from sight: face it and pursue.
    /// With the ranged flag, a target 4+ cells away gets a ranged roll when its cooldown has
    /// run out. Within half a cell: melee. Otherwise a greedy cardinal step, along x until
    /// within a quarter cell, then along y; a step blocked by a living member targets it for
    /// melee, any other block gives up (D-K2), unless the target is in reach: melee (D-F5).
    fn monster_chase(&mut self, i: usize, scripts: Option<&Scripts>) {
        let Some(m) = self.valid_target(i) else {
            // a target in reach is fought wherever it stands: the territory bounds where the
            // monster goes, not whom it strikes (D-M11; retail drops a target outside it,
            // so a member just past the edge hits it unanswered)
            let target = ai(&mut self.level.objects[i]).target;
            if target.is_some_and(|m| m < self.party.len() && self.in_reach(i, m)) {
                self.enter_melee(i);
            } else {
                ai(&mut self.level.objects[i]).drop_target();
            }
            return;
        };
        let (tx, ty) = (self.party[m].body.x, self.party[m].body.y);
        let Some(n) = self.monster_sees(i, m) else {
            let speedup = self.level.objects[i].beh.pursuit_speedup;
            let o = &mut self.level.objects[i];
            o.facing = dir4(tx - o.x, ty - o.y);
            let a = ai(o);
            a.counter = PURSUIT;
            a.state = PURSUE;
            a.speed_up(speedup);
            return;
        };
        let a = ai(&mut self.level.objects[i]);
        if a.ranged {
            if n >= RANGED_MIN_CELLS && a.ranged_cooldown == 0 {
                let t = ((10u8.wrapping_sub(a.aggression + 1)).wrapping_mul(8)).wrapping_add(0x14);
                a.ranged_cooldown = t;
                if self.rng.byte() > t {
                    a.state = RANGED;
                    return;
                }
            }
            // signed: a value of $81 or more is cleared at once
            a.ranged_cooldown = a.ranged_cooldown.wrapping_sub(1);
            if a.ranged_cooldown & 0x80 != 0 {
                a.ranged_cooldown = 0;
            }
        }
        let o = &mut self.level.objects[i];
        let (dx, dy) = (tx - o.x, ty - o.y);
        if dx.abs() <= MELEE_RANGE && dy.abs() <= MELEE_RANGE {
            self.enter_melee(i);
            return;
        }
        o.facing = if dx.abs() <= 0x40 {
            if dy >= 0 { 4 } else { 0 }
        } else if dx >= 0 {
            2
        } else {
            6
        };
        match self.monster_step_zone(i, true) {
            Ok(()) => run_script(&mut self.level.objects[i], scripts, &mut self.rng),
            Err(b) => {
                if self.bumped_member(i, b) || self.in_reach(i, m) {
                    // blocked by a member (retail), or by anything with the target in reach,
                    // beside or diagonal, which a step along one axis might never bump (D-F5)
                    self.enter_melee(i);
                } else {
                    let a = ai(&mut self.level.objects[i]);
                    a.state = LOOK;
                    a.counter = 3;
                    a.reload_scan();
                }
            }
        }
    }

    /// State 7 with no cooldown (`$1500A`).
    fn enter_melee(&mut self, i: usize) {
        let a = ai(&mut self.level.objects[i]);
        a.state = MELEE;
        a.counter = 0;
    }

    /// State 6 (`$1505C`): walk straight on, unseen, for at most 127 steps. Back to the
    /// chase when the target is seen again; dropped (to look) when the time runs out, the
    /// target becomes invalid or a step is blocked, a block by a living member retargeting
    /// it (D-K4).
    fn monster_pursue(&mut self, i: usize, scripts: Option<&Scripts>) {
        let a = ai(&mut self.level.objects[i]);
        a.counter = a.counter.wrapping_sub(1);
        if a.counter == 0 {
            a.slow_down();
            a.drop_target();
            return;
        }
        let Some(m) = self.valid_target(i) else {
            let a = ai(&mut self.level.objects[i]);
            a.slow_down();
            a.drop_target();
            return;
        };
        if self.monster_sees(i, m).is_some() {
            let a = ai(&mut self.level.objects[i]);
            a.slow_down();
            a.state = CHASE;
            return;
        }
        match self.monster_step_zone(i, true) {
            Ok(()) => run_script(&mut self.level.objects[i], scripts, &mut self.rng),
            Err(b) => {
                let a = ai(&mut self.level.objects[i]);
                a.slow_down();
                a.drop_target();
                self.bumped_member(i, b);
            }
        }
    }

    /// State 7 (`$150C6`): after its cooldown (frame 0), face the target (a turn costs a
    /// tick), then search reach: a member in reach is targeted and the melee script starts;
    /// nobody in reach goes back to the chase. The script's event 1 is the blow, if the
    /// target is still in reach; event 0 ends the swing with a cooldown of `10 − aggr`.
    fn monster_melee(&mut self, i: usize, scripts: Option<&Scripts>) {
        let o = &mut self.level.objects[i];
        let a = o.monster.as_mut().expect("a monster");
        if a.counter != 0 {
            a.counter -= 1;
            o.frame = 0;
            if a.counter != 0 {
                return;
            }
        }
        if o.anim.script == MELEE_SCRIPT {
            run_script(o, scripts, &mut self.rng);
            let (events, target) = (o.anim.events, ai(o).target);
            if events & 2 != 0 {
                if let Some(m) = target
                    && self.in_reach(i, m)
                {
                    self.monster_blow(i, m);
                }
            } else if events & 1 != 0 || scripts.is_none() {
                restart(o, WALK_SCRIPT);
                o.frame = 0;
                let a = ai(o);
                a.counter = 10u8.wrapping_sub(a.aggression);
            }
            return;
        }
        let Some(m) = ai(o).target.filter(|&m| m < self.party.len()) else {
            let a = ai(o);
            a.state = CHASE;
            restart(o, WALK_SCRIPT);
            return;
        };
        let b = &self.party[m].body;
        let face = dir4(b.x - o.x, b.y - o.y);
        if face != o.facing {
            o.facing = face;
            return;
        }
        match self.reach_search(i) {
            Some(m) => {
                let o = &mut self.level.objects[i];
                ai(o).target = Some(m);
                restart(o, MELEE_SCRIPT);
            }
            None => {
                let o = &mut self.level.objects[i];
                ai(o).state = CHASE;
                restart(o, WALK_SCRIPT);
            }
        }
    }

    /// State 8 (`$14D48`): face the target (a tick per turn), play script 6, release on its
    /// event 1, back to the chase on event 0.
    fn monster_ranged(&mut self, i: usize, scripts: Option<&Scripts>) {
        let o = &mut self.level.objects[i];
        if o.anim.script != RANGED_SCRIPT {
            if let Some(m) = ai(o).target.filter(|&m| m < self.party.len()) {
                let b = &self.party[m].body;
                let face = dir4(b.x - o.x, b.y - o.y);
                if face != o.facing {
                    o.facing = face;
                    return;
                }
            }
            restart(o, RANGED_SCRIPT);
            return;
        }
        run_script(o, scripts, &mut self.rng);
        let (events, target) = (o.anim.events, ai(o).target);
        if events & 2 != 0 {
            if let Some(m) = target {
                self.monster_fire(i, m);
            }
        } else if events & 1 != 0 || scripts.is_none() {
            ai(o).state = CHASE;
            restart(o, WALK_SCRIPT);
        }
    }

    /// `monster_alert` `$1527A`: member `m` walked into (or hit) monster `i`. Unless it is
    /// in melee (or dying), it targets the member and chases. Its leftover script is reset
    /// to the walk (D-M5) and a pursuit speed-up undone (D-M8); the member is left alone
    /// (D-F1).
    pub fn monster_alert(&mut self, i: usize, m: usize) {
        let o = &mut self.level.objects[i];
        let Some(a) = o.monster.as_mut() else { return };
        if matches!(a.state, MELEE | DYING) {
            return;
        }
        a.slow_down();
        a.target = Some(m);
        a.state = CHASE;
        o.anim.start(WALK_SCRIPT);
    }

    /// Is member `m` on this level, alive and inside monster `i`'s territory? (`$1543E`)
    fn member_in_territory(&self, i: usize, m: usize) -> bool {
        let Some(mb) = self.party.get(m) else {
            return false;
        };
        let a = self.level.objects[i].monster.as_ref().expect("a monster");
        mb.level == self.level.index && mb.alive() && a.in_territory(mb.body.x, mb.body.y)
    }

    /// `monster_target_valid` `$15242`: the target, if still valid.
    fn valid_target(&self, i: usize) -> Option<usize> {
        let a = self.level.objects[i].monster.as_ref()?;
        a.target.filter(|&m| self.member_in_territory(i, m))
    }

    /// Can monster `i` see member `m`? `monster_los` `$15746`: the cell line of sight within
    /// its sight range; the number of cells when it can.
    pub fn monster_sees(&self, i: usize, m: usize) -> Option<u32> {
        let o = &self.level.objects[i];
        let b = &self.party.get(m)?.body;
        line_of_sight(&self.level, o.cell(), b.cell(), o.monster.as_ref()?.sight)
    }

    /// Is member `m` in monster `i`'s melee reach? Retail probes a 1-unit slab just outside
    /// the front face (`melee_reach` `$11514`); ours is the party's own test,
    /// `bodies_in_reach`, so a member that reaches the monster is reached by it (D-F5), with
    /// no reach through a wall (D-M4). Dying and hidden members, and members elsewhere,
    /// aren't.
    pub fn in_reach(&self, i: usize, m: usize) -> bool {
        let o = &self.level.objects[i];
        let Some(mb) = self.party.get(m) else {
            return false;
        };
        let b = &mb.body;
        mb.level == self.level.index
            && mb.alive()
            && !b.hidden
            && crate::attack::bodies_in_reach(
                &self.level,
                (o.x, o.y),
                collision::half_extents(o),
                (b.x, b.y),
                collision::half_extents(b),
            )
    }

    /// The melee reach search (`melee_reach_party` `$1150C`): retail takes the lowest-index
    /// member in reach of its front slab; ours keeps the target while it is in reach (D-M3),
    /// else takes the lowest-index member in reach in front (the way it faces, `dir4`).
    fn reach_search(&self, i: usize) -> Option<usize> {
        let o = &self.level.objects[i];
        let target = o.monster.as_ref()?.target;
        let in_front = |m: usize| {
            let b = &self.party[m].body;
            dir4(b.x - o.x, b.y - o.y) == o.facing & 6
        };
        target
            .filter(|&m| self.in_reach(i, m))
            .or_else(|| (0..self.party.len().min(4)).find(|&m| self.in_reach(i, m) && in_front(m)))
    }

    /// One AI step of monster `i` (`monster_step_zone` `$15316`): for a light-bound monster
    /// standing in its wanted light, a step into the other zone is refused, unless it is
    /// chasing or pursuing and the low 3 bits of the RNG state (`$35379`, read without a
    /// draw) are 0 (D-K5). Outside its wanted light it steps freely and is marked so
    /// (`+0x07` bit 6). Then the plain step.
    pub fn monster_step_zone(&mut self, i: usize, chasing: bool) -> Result<(), Blocker> {
        let o = &self.level.objects[i];
        let Some(a) = &o.monster else {
            return Err(Blocker::Wall);
        };
        if a.light_bound {
            let (cx, cy) = o.cell();
            let here = self.level.light(cx, cy) != 0;
            let wants = a.wants_light;
            let (dx, dy) = STEP[o.facing as usize & 7];
            let to = ((o.x + dx).div_euclid(CELL), (o.y + dy).div_euclid(CELL));
            let there = self.level.light(to.0, to.1) != 0;
            let bypass = chasing && self.rng.0 & 7 == 0;
            let a = ai(&mut self.level.objects[i]);
            a.out_of_light = here != wants;
            if here == wants && there != wants && !bypass {
                return Err(Blocker::Wall); // a1 = −1, as for walls
            }
        }
        self.monster_step(i)
    }

    /// One 16-unit step of monster `i` on its facing (`monster_step` `$15296`): the
    /// destination centre must be in its territory, then walls and the object scan
    /// (`$9942`) with its box, swapped by facing bit 1. Party members block it. Only the new
    /// position is tested against walls, so a monster placed overlapping a wall can move only
    /// where its box comes clear.
    pub fn monster_step(&mut self, i: usize) -> Result<(), Blocker> {
        let o = &self.level.objects[i];
        let Some(ai) = &o.monster else {
            return Err(Blocker::Wall);
        };
        let (dx, dy) = STEP[o.facing as usize & 7];
        let from = (o.x, o.y);
        let to = (o.x + dx, o.y + dy);
        if !ai.in_territory(to.0, to.1) {
            return Err(Blocker::Wall); // a1 = −1, as for walls
        }
        let mover = Mover::Other {
            me: Some(i),
            avoids: ai.avoids,
        };
        let half = collision::half_extents(o);
        if let Some(b) = collision::step_check(&mut self.level, &self.party, mover, to, from, half)
        {
            return Err(b);
        }
        let o = &mut self.level.objects[i];
        o.x = to.0;
        o.y = to.1;
        self.carry_follow(i);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::dir4;

    /// monsters.md, Facings: `dir4_toward` ties.
    #[test]
    fn dir4_ties() {
        assert_eq!(dir4(5, 5), 4, "SE → south");
        assert_eq!(dir4(5, -5), 0, "NE → north");
        assert_eq!(dir4(-5, 5), 6, "SW → west");
        assert_eq!(dir4(-5, -5), 0, "NW → north");
        assert_eq!(dir4(0, 0), 4);
        assert_eq!((dir4(9, 1), dir4(-9, 1), dir4(1, -9)), (2, 6, 0));
    }
}
