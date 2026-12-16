//! The party as a whole: a new game with the quick-start party, the party following its
//! leader in the corner formation, the leader rules across levels, and the game over
//! (party.md, The template party, Formations, Commands and the leader, Levels; combat.md,
//! Game over).
//!
//! Departures (docs/deviations.md): the corner formation in map axes replaces retail's
//! presets turned by the leader's facing, and the floor click and the held keys walk the
//! leader with the party following (D-C19); leadership passes only to members still
//! standing, and the game follows them (D-P7); members block each other (D-P10, in
//! `collision`); the quick-start members have names (D-P11); a game over starts a new game
//! (D-C10, the front end's).

use crate::collision;
use crate::party::{Member, Powers, SPOT, direction, snap};
use crate::rules::TemplateMember;
use crate::sheet::{Life, Sheet};
use crate::world::World;
use crate::{CELL, behaviour::Touch, data::GameData};
use anyhow::ensure;
use std::sync::Arc;

/// Where each member stands in the formation, from its centre (D-C19): the corners of a 3×3
/// grid of cells, one empty cell between neighbours: member 0 north-west, 1 north-east,
/// 2 south-west, 3 south-east, as their panels stand in the window. In map axes: not turned
/// by the leader's facing as retail's grids are, which would swap the members around.
pub const FORMATION: [(i32, i32); 4] = [(-CELL, -CELL), (CELL, -CELL), (-CELL, CELL), (CELL, CELL)];

/// How far from its corner a member's spot may move when the corner is blocked: one cell.
const FALLBACK_REACH: i32 = CELL;

/// Ticks before a follower that stopped short of its spot is sent there again (D-C19).
pub const FOLLOW_RETRY: u64 = 16;

impl World {
    /// A new game (party.md, Loading: a new game places the party on the start cell): the
    /// bake's start level, the quick-start party on the start cell, member 0 leading. Fails
    /// for a game whose template party isn't modelled (`Rules::party.quick_start`), which
    /// then runs in wizard mode only.
    pub fn new_game(data: Arc<GameData>) -> anyhow::Result<World> {
        let level = data.start_level;
        let mut w = World::new(data, level);
        w.spawn_party()?;
        Ok(w)
    }

    /// Does this game have a quick-start party to play (`World::new_game`)?
    pub fn quick_start(&self) -> bool {
        self.rules.rules().party.quick_start.enabled
    }

    /// The quick-start party, replacing any party: the rules' templates in order as members
    /// 0–3 (`party_from_templates` `$42EA`), each with its given name, mortal, with empty
    /// slots, facing the start facing, on the start cell of the bake's start level at its
    /// quarter-cell spot (`party_place_start` `$42AC`); member 0 leads.
    pub fn spawn_party(&mut self) -> anyhow::Result<()> {
        let r = self.rules.rules().clone();
        let q = &r.party.quick_start;
        ensure!(
            q.enabled,
            "{} has no quick-start party: wizard mode only",
            self.data.game.title()
        );
        let level = self.data.start_level;
        self.enter_level(level);
        let [cx, cy] = q.cell;
        ensure!(
            self.level.tile(cx, cy).is_some(),
            "the start cell {cx},{cy} is off level {}",
            level + 1
        );
        let party: Vec<Member> = (r.party.template.iter().take(SPOT.len()).enumerate())
            .map(|(n, t)| {
                let (sx, sy) = SPOT[n];
                let mut m = self.new_member(t, level, cx * CELL + sx, cy * CELL + sy);
                m.body.facing = q.facing & 7;
                m
            })
            .collect();
        ensure!(!party.is_empty(), "no party.template");
        self.party = party;
        self.leader = 0;
        self.last_death = None;
        self.carry_sync();
        Ok(())
    }

    /// A member from template `t`: its sheet under its given name (the template's own name
    /// without one), mortal, no light of its own, nothing carried, at (x, y) on `level`.
    pub fn new_member(&self, t: &TemplateMember, level: usize, x: i32, y: i32) -> Member {
        let r = self.rules.rules();
        let name = t.given_name.as_deref().unwrap_or(&t.name);
        let mut m = self.new_wizard(level, x, y);
        m.sheet = Sheet::from_template(r, t, name);
        m.powers = Powers::NONE;
        m.body.lit = false;
        m.body.glow = None;
        m
    }

    // ----------------------------------------------------------------------------------------
    // The leader

    /// Make member `m` the leader (a click on its portrait, `$A68A`), dead or alive, as
    /// retail allows. The leader-level check follows: a leader on another level takes the
    /// game there (party.md, Levels: the leader-level check). False for no such member.
    ///
    /// A dead member whose level nobody stands on any more (its bones alone there) is
    /// refused: retail would take the game there and stay, but the leader-level check would
    /// at once take it back to the living (D-P7), so the click does nothing. Not with a
    /// wizard in the party, whose view follows any leader.
    pub fn set_leader(&mut self, m: usize) -> bool {
        let Some(level) = self.party.get(m).map(|mb| mb.level) else {
            return false;
        };
        if !self.wizard_party()
            && !self.standing(m)
            && !(0..self.party.len()).any(|o| self.party[o].level == level && self.standing(o))
        {
            return false;
        }
        if m != self.leader {
            self.follow = false;
        }
        self.leader = m;
        if level != self.level.index {
            self.enter_level(level);
        }
        true
    }

    /// Is a wizard in the party (`Powers::view_follows`: wizard mode)? Then the view follows
    /// the leader and the members don't block each other, as before the party game.
    pub fn wizard_party(&self) -> bool {
        self.party.iter().any(|mb| mb.powers.view_follows)
    }

    /// Which member's look (colours, face: the art member of the panel and the party's
    /// sprite) member `m` wears: that of the quick-start template its sheet was made from
    /// (the template of that name or given name; the wizard's is `Rules::wizard.template`'s,
    /// the WARRIOR, green), else member `m`'s own.
    pub fn member_look(&self, m: usize) -> usize {
        let r = self.rules.rules();
        let Some(mb) = self.party.get(m) else {
            return m;
        };
        let name = if mb.sheet.name.eq_ignore_ascii_case(&r.wizard.name) {
            r.wizard.template.as_str()
        } else {
            mb.sheet.name.as_str()
        };
        (r.party.template.iter())
            .position(|t| {
                t.name.eq_ignore_ascii_case(name)
                    || t.given_name
                        .as_ref()
                        .is_some_and(|g| g.eq_ignore_ascii_case(name))
            })
            .unwrap_or(m)
    }

    /// Member `m` hasn't died: alive, reviving or still dying. A dying member holds the game
    /// on its level until its bones lie there (an away member doesn't tick, so it would stay
    /// dying).
    fn standing(&self, m: usize) -> bool {
        self.party.get(m).is_some_and(|mb| mb.life != Life::Dead)
    }

    /// The leader rules at the end of a tick (party.md, Levels; D-P7):
    /// - with a wizard in the party (`World::wizard_party`), the view follows the leader
    ///   wherever it goes, whoever leads (wizard mode as before the party game);
    /// - a leader who left the level hands the lead to the lowest-numbered member still
    ///   standing here (retail: still here, dead or alive);
    /// - with nobody standing here, the game follows the leader, or, the leader dead, the
    ///   lowest-numbered member still standing, who then leads (retail stays on the level of
    ///   a dead leader until a living portrait is clicked);
    /// - a dead leader on this level stays leader while anyone stands here (D-K14).
    ///
    /// A leader change (here or by `set_leader`) stops the party following (D-C19).
    pub(crate) fn leader_check(&mut self) {
        let before = self.leader;
        self.leader_rules();
        if self.leader != before {
            self.follow = false;
        }
    }

    fn leader_rules(&mut self) {
        let n = self.party.len();
        if n == 0 {
            return;
        }
        if self.leader >= n {
            self.leader = 0;
        }
        let (here, lead) = (self.level.index, self.leader);
        if self.wizard_party() {
            let l = self.party[lead].level;
            if l != here {
                self.enter_level(l);
            }
            return;
        }
        let standing_here = (0..n).find(|&m| self.party[m].level == here && self.standing(m));
        if standing_here.is_some() {
            if self.party[lead].level != here {
                self.leader = standing_here.unwrap_or(lead);
            }
            return;
        }
        // nobody standing here: the game follows the party
        let to = if self.standing(lead) {
            lead
        } else {
            (0..n).find(|&m| self.standing(m)).unwrap_or(lead)
        };
        self.leader = to;
        let l = self.party[to].level;
        if l != here {
            self.enter_level(l);
        }
    }

    // ----------------------------------------------------------------------------------------
    // The formation: the party follows the leader (D-C19)

    /// Does member `m` walk with the party: on this level, alive (not dying, dead or
    /// reviving), awake, not falling, not in a teleporter's transit or caught by one?
    pub fn moves_with_party(&self, m: usize) -> bool {
        self.party.get(m).is_some_and(|mb| {
            mb.level == self.level.index
                && mb.life == Life::Alive
                && !mb.asleep
                && mb.fall.is_none()
                && mb.body.transit == 0
                && !mb.body.frozen
                && !mb.body.hidden
        })
    }

    /// Does member `m` take its corner this tick while the party follows the leader
    /// (`formation_follow` `$10F46`–`$10F8E`; party.md, Formations)? It walks with the party
    /// (`moves_with_party`: retail skips the away, the asleep, `+0x09`), its cell is in
    /// `seen`, the leader's sight (`$10F6A`), and it has nothing else under way: no order
    /// walking to its object or waiting (retail: a take or put-down pending, `+0x14` bits 4,
    /// 6), no action, cast or attack (ours; retail's `+0x14` bit 0, `+0x15` bit 6 are
    /// undecoded).
    fn follows(&self, m: usize, seen: &[(i32, i32)]) -> bool {
        self.moves_with_party(m) && {
            let mb = &self.party[m];
            seen.contains(&mb.body.cell())
                && mb.order.is_none()
                && mb.next.is_none()
                && mb.acting.is_none()
                && mb.cast.is_none()
                && mb.attack.is_none()
        }
    }

    /// Where the others go around member `lead` while the party follows it (and when the
    /// left leg is pressed): the formation whose corner for `lead` is where `lead` stands
    /// (its centre: `lead`'s position, on the walking lattice, minus its corner offset;
    /// `FORMATION`, in map axes), each member that follows this tick (`follows`, `lead`'s
    /// sight) to its corner. A corner where the member can't stand (a wall, off the map,
    /// furniture, a creature, a pit or teleporter, `lead`'s box or another member's spot)
    /// or that a straight walk from `lead` doesn't reach (a wall between: no pathfinding,
    /// D-C3) gives way to the nearest spot within a cell of it that it can, nearest `lead`
    /// among equals; failing that, the corner itself, which the member walks toward until
    /// something stops it. Every spot is clear of the others, and members left out keep
    /// their places, which the others avoid. Empty when `lead` doesn't walk with the party
    /// (asleep counts: retail's leader runs the formation asleep).
    pub fn follow_targets(&self, lead: usize) -> Vec<(usize, (i32, i32))> {
        let leads = self.moves_with_party(lead)
            || self.party.get(lead).is_some_and(|mb| {
                mb.asleep && mb.life == Life::Alive && mb.level == self.level.index
            });
        if !leads {
            return Vec::new();
        }
        let seen = self.visible_cells(lead);
        let movers: Vec<usize> = (0..self.party.len())
            .filter(|&m| m != lead && self.follows(m, &seen))
            .collect();
        let Some(&first) = movers.first() else {
            return Vec::new();
        };
        let half = collision::half_extents(&self.party[first].body);
        let here = self.level.index;
        let mut taken: Vec<(i32, i32)> = (self.party.iter().enumerate())
            .filter(|&(m, mb)| !movers.contains(&m) && mb.level == here && !mb.body.hidden)
            .map(|(_, mb)| (mb.body.x, mb.body.y))
            .collect();
        let body = &self.party[lead].body;
        let at = (body.x, body.y);
        let (ox, oy) = FORMATION[lead % FORMATION.len()];
        let c = (snap(at.0) - ox, snap(at.1) - oy);
        let mut out = Vec::new();
        for m in movers {
            let (ox, oy) = FORMATION[m % FORMATION.len()];
            let corner = (c.0 + ox, c.1 + oy);
            let t = self
                .nearest_spot(corner, Some(at), half, &taken)
                .unwrap_or(corner);
            taken.push(t);
            out.push((m, t));
        }
        out
    }

    /// Start the party following member `lead`, now: the left leg's press (retail's
    /// formation bit, `$A9B4`), with `lead` the leader. `lead` keeps its place and the
    /// others take their corners around it at once (`follow_tick`). The spots given.
    pub fn order_assemble(&mut self, lead: usize) -> Vec<(usize, (i32, i32))> {
        self.follow = true;
        for mb in &mut self.party {
            mb.follow_walk = None;
        }
        self.follow_walks(lead)
    }

    /// The leader walks to (x, y) with the party following it (the left leg's cursor, the
    /// context cursor's floor click; D-C19): the others take their corners around the
    /// leader wherever it goes and wherever it stops (`follow_tick`).
    pub fn order_lead_walk(&mut self, x: i32, y: i32) {
        self.follow = true;
        self.order_walk(self.leader, x, y);
    }

    /// The held keys (D-C19): the leader walks in direction `dir` (0 north, clockwise;
    /// `order_heading`) with the party following it; None stops the held walk. No other
    /// member keeps a held direction.
    pub fn order_party_heading(&mut self, dir: Option<u8>) {
        if dir.is_some() {
            self.follow = true;
        }
        let lead = self.leader;
        for m in 0..self.party.len() {
            if dir.is_none() {
                // the keys came up: a transport's hold ends (`Member::heading_hold`)
                self.party[m].heading_hold = false;
            }
            if m == lead {
                if dir.is_some() || self.party[m].heading.is_some() {
                    self.order_heading(m, dir);
                }
            } else if self.party[m].heading.is_some() {
                self.order_heading(m, None);
            }
        }
    }

    /// Stop the party following the leader (the right leg, retail's walk button clearing
    /// the formation bit): the others stay where their walks end.
    pub fn stop_follow(&mut self) {
        self.follow = false;
    }

    /// Every tick at the start of the members' tick while the party follows the leader
    /// (`formation_issue` `$10D3E` from the leader's tick `$100F6`): each member that follows
    /// this tick gets a walk to its spot around the leader's current position
    /// (`follow_targets`). A leader no longer alive ends the following (retail's dead leader
    /// runs no formation; ours doesn't resume on a revival).
    pub(crate) fn follow_tick(&mut self) {
        if !self.follow {
            return;
        }
        let lead = self.leader;
        if self.party.get(lead).is_none_or(|mb| mb.life != Life::Alive) {
            self.follow = false;
            return;
        }
        self.follow_walks(lead);
    }

    /// Retail's tick step 11 (party.md, The game tick) has followers that have stopped copy
    /// the formation leader's facing every tick, so they turn with every facing op of the
    /// leader's scripts too (a swing shows facing 7, a punch facing 0). Ours (D-C20): a
    /// member the follow walked (`Member::face_leader`) takes the leader's facing once,
    /// when it stands still (no walk, no held heading, nothing under way) and the leader is
    /// at rest (no walk, heading, attack, item action or cast). An attack, item action or
    /// cast of the leader's cancels that: the followers keep their own facing.
    pub(crate) fn follow_face(&mut self) {
        let lead = self.leader;
        let Some(l) = self.party.get(lead).filter(|mb| mb.life == Life::Alive) else {
            return;
        };
        let acting = l.attack.is_some() || l.acting.is_some() || l.cast.is_some();
        let resting = !acting && l.target.is_none() && l.heading.is_none();
        let facing = l.body.facing;
        for m in 0..self.party.len() {
            let mb = &mut self.party[m];
            if m == lead || !mb.face_leader {
                continue;
            }
            if acting || !self.follow {
                mb.face_leader = false;
                continue;
            }
            if resting && mb.target.is_none() && mb.heading.is_none() && !mb.busy() {
                mb.body.facing = facing;
                mb.face_leader = false;
            }
        }
    }

    /// Walk each member that follows `lead` this tick toward its spot (`follow_targets`):
    /// straight there, or, where a straight walk doesn't get there (a corner of the walls
    /// between: no pathfinding, D-C3), first to the bend of an L-shaped way that does
    /// (`follow_waypoint`). No walk is given to a member walking there already or standing
    /// there; one that stopped short of where it was sent (something in the way) is sent
    /// again only after `FOLLOW_RETRY` ticks, so it doesn't press into the obstacle every
    /// tick. The spots.
    fn follow_walks(&mut self, lead: usize) -> Vec<(usize, (i32, i32))> {
        let targets = self.follow_targets(lead);
        let tick = self.tick;
        for &(m, spot) in &targets {
            let mb = &self.party[m];
            let at = (mb.body.x, mb.body.y);
            let want = self.follow_waypoint(at, spot, collision::half_extents(&mb.body));
            let fresh = match mb.follow_walk {
                Some((w, t)) => w != want || tick >= t + FOLLOW_RETRY,
                None => true,
            };
            if at != want && mb.target != Some(want) && fresh {
                self.order_walk(m, want.0, want.1);
                self.party[m].follow_walk = Some((want, tick));
                self.party[m].face_leader = true;
            }
        }
        targets
    }

    /// Where a member at `from` walks first on its way to `spot`: `spot` when a straight
    /// walk gets there (`walk_reaches`), else the bend of an L-shaped way (one axis, then the
    /// other) whose legs both do, else `spot` (it walks until something stops it).
    /// With PATHFINDING on the walk finds its own way: `spot`.
    fn follow_waypoint(&self, from: (i32, i32), spot: (i32, i32), half: (i32, i32)) -> (i32, i32) {
        if self.pathfinding || self.walk_reaches(from, spot, half) {
            return spot;
        }
        [(spot.0, from.1), (from.0, spot.1)]
            .into_iter()
            .find(|&b| {
                b != from && self.walk_reaches(from, b, half) && self.walk_reaches(b, spot, half)
            })
            .unwrap_or(spot)
    }

    /// Leader `m`, the party following it, runs into transport object `i` (stairs, an
    /// exit): every member that follows this tick walks to it, to take it too (retail's
    /// stairs bump, `party_stairs_bump` `$10C28` → `$10D14`: the followers' walks go to the
    /// stairs' position; movement.md, Formation).
    pub(crate) fn follow_to_transport(&mut self, m: usize, i: usize) {
        if !self.follow || m != self.leader {
            return;
        }
        let seen = self.visible_cells(m);
        let (x, y) = (self.level.objects[i].x, self.level.objects[i].y);
        for k in 0..self.party.len() {
            if k != m && self.follows(k, &seen) {
                self.order_walk(k, x, y);
                self.party[k].follow_walk = None;
            }
        }
    }

    /// Can a member with box `half` stand at `p`: inside the walls, clear of solid objects,
    /// pits and teleporters, and of member boxes centred at `taken`?
    fn spot_free(&self, p: (i32, i32), half: (i32, i32), taken: &[(i32, i32)]) -> bool {
        collision::wall_free(&self.level, p.0, p.1, half.0, half.1)
            && taken.iter().all(|&t| !collision::overlap(p, half, t, half))
            && self.level.objects.iter().all(|o| {
                o.hidden
                    || o.gone
                    || o.carried
                    || !(o.beh.solid || matches!(o.beh.touch, Some(Touch::Drop | Touch::Send)))
                    || !collision::overlap(p, half, (o.x, o.y), collision::half_extents(o))
            })
    }

    /// The nearest lattice point within `FALLBACK_REACH` of `want` where a member can stand
    /// (`spot_free`) and, given `from`, which a straight walk from `from` reaches
    /// (`walk_reaches`); nearest to `from` among equals.
    fn nearest_spot(
        &self,
        want: (i32, i32),
        from: Option<(i32, i32)>,
        half: (i32, i32),
        taken: &[(i32, i32)],
    ) -> Option<(i32, i32)> {
        let r = FALLBACK_REACH / 0x20;
        let d2 = |a: (i32, i32), b: (i32, i32)| {
            let (dx, dy) = ((a.0 - b.0) as i64, (a.1 - b.1) as i64);
            dx * dx + dy * dy
        };
        let mut spots: Vec<(i32, i32)> = (-r..=r)
            .flat_map(|dy| (-r..=r).map(move |dx| (want.0 + dx * 0x20, want.1 + dy * 0x20)))
            .filter(|&p| self.spot_free(p, half, taken))
            .collect();
        spots.sort_by_key(|&p| (d2(p, want), from.map_or(0, |f| d2(p, f)), p.1, p.0));
        spots
            .into_iter()
            .find(|&p| from.is_none_or(|f| self.walk_reaches(f, p, half)))
    }

    /// Does a member's retail walk (`$1028E`: one 0x20 step per tick on each axis the
    /// direction points along) from `from` reach `to` past walls, solid objects, pits and
    /// teleporters? Other members aren't in the way here.
    fn walk_reaches(&self, from: (i32, i32), to: (i32, i32), half: (i32, i32)) -> bool {
        let mut p = from;
        let far = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        for _ in 0..far / 0x20 + 2 {
            let Some(dir) = direction(to.0 - p.0, to.1 - p.1) else {
                return true;
            };
            let (sx, sy) = crate::party::STEP[dir as usize];
            let clamp = |s: i32, left: i32| s.signum() * s.abs().min(left.abs());
            let next = (p.0 + clamp(sx, to.0 - p.0), p.1 + clamp(sy, to.1 - p.1));
            if !self.spot_free(next, half, &[]) {
                return false;
            }
            p = next;
        }
        p == to
    }

    // ----------------------------------------------------------------------------------------
    // Game over

    /// The game is lost (combat.md, Game over, `$17DFA`): every member is dead, and the
    /// rules' `party.game_over_ticks` (retail 39) have passed since the last death. The
    /// front end then shows "YOU HAVE FAILED IN YOUR QUEST" and stops ticking.
    pub fn game_over(&self) -> bool {
        let wait = self.rules.rules().party.game_over_ticks;
        self.party_dead() && self.last_death.is_some_and(|t| self.tick >= t + wait)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn corners_match_the_panels() {
        // member 0 top left, 1 top right, 2 bottom left, 3 bottom right
        let f = super::FORMATION;
        assert!(f[0].0 < 0 && f[0].1 < 0 && f[1].0 > 0 && f[1].1 < 0);
        assert!(f[2].0 < 0 && f[2].1 > 0 && f[3].0 > 0 && f[3].1 > 0);
    }
}
