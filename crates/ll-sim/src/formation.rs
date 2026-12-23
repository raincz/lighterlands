//! The party as a whole: a new game with the quick-start party, the party following its
//! leader in formation, the leader rules across levels, and the game over
//! (party.md, The template party, Formations, Commands and the leader, Levels; combat.md,
//! Game over).
//!
//! The formation is retail's (party.md, Formations; movement.md, Formation): two 4×4 grids
//! of members from five presets, the leader's grid following it, each member at its grid
//! offset from the leader's own cell, turned by the formation's facing.
//!
//! Departures (docs/deviations.md): the formation turns with the leader's walking direction
//! only, once the leader has walked a moment facing a new way (`FORMATION_TURN_SECONDS`), so
//! a route's corners and a leader's punches don't swing it (D-C19); the editor's pawn swap never loses a member (D-C36);
//! the floor click and the held keys walk the leader with the party following (D-C19); leadership passes only to members still
//! standing, and the game follows them (D-P7); the quick-start members have names (D-P11); a game over starts a new game
//! (D-C10, the front end's).

use crate::collision;
use crate::party::{Member, Powers, SPOT, direction};
use crate::rules::TemplateMember;
use crate::sheet::{Life, Sheet};
use crate::world::World;
use crate::{CELL, behaviour::Touch, data::GameData};
use anyhow::ensure;
use std::sync::Arc;

/// The five presets, retail's shapes (party.md, Formations; `$3529A`, P13) re-laid for the
/// grids' diamond (D-C19): a cell `4 · row + column` holds member + 1 (0 empty), drawn at
/// across `c − r`, back `c + r` from the grid's top corner, the front up (`Formation::spot`):
/// single file (down the diagonal from the top corner), the block (retail's own cells: a
/// compact diamond, the leader in front, two behind it either side, one at the back; the
/// user, 2026-12-19), line abreast (across the middle), two pairs (one in each grid, so the second
/// stays), the wide block (two in front and two behind, wider apart). Retail's lie in rows
/// and columns, row 0 the front; Shadoworlds re-laid them for its own diamonds
/// (shadoworlds-ui.md), as these are for ours.
pub const PRESETS: [[[u8; 16]; 2]; 5] = [
    [[1, 0, 0, 0, 0, 2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 4], [0; 16]],
    [[0, 0, 0, 0, 0, 1, 2, 0, 0, 3, 4, 0, 0, 0, 0, 0], [0; 16]],
    [[0, 0, 0, 4, 0, 0, 3, 0, 0, 2, 0, 0, 1, 0, 0, 0], [0; 16]],
    [
        [0, 0, 0, 0, 0, 0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 4, 0, 0, 3, 0, 0, 0, 0, 0, 0],
    ],
    [[0, 0, 2, 0, 0, 0, 0, 4, 1, 0, 0, 0, 0, 3, 0, 0], [0; 16]],
];

/// The preset a new game starts with: the 2×2 block, which keeps the party close for the
/// pathfinding (the user, 2026-12-19; retail starts with single file).
pub const FIRST_PRESET: usize = 1;

/// A grid step on the ground: a cell. Retail's is half a cell (movement.md, Formation),
/// members touching; ours was widened while members were solid to each other (since
/// reverted, D-P10), where at half a cell a block jammed as its members rearranged (D-C19).
pub const GRID_STEP: f32 = CELL as f32;

/// Retail's grid step (movement.md, Formation).
pub const RETAIL_GRID_STEP: f32 = (CELL / 2) as f32;

/// How long a walking leader keeps a new facing before the formation turns with it, in
/// seconds: a route's corners and a diagonal step round a pillar don't swing the party
/// around (retail turns it with every facing change).
pub const FORMATION_TURN_SECONDS: f32 = 0.4;

/// The party's formation (retail's grids, `$35356`, and preset bank, `$3529A`): the five
/// presets, each two grids, the one in use, and the facing the formation is turned to.
/// Saved with the game.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Formation {
    pub presets: [[[u8; 16]; 2]; 5],
    pub current: usize,
    /// The facing the grids are turned by (0 north, clockwise), following the leader's.
    pub facing: u8,
    /// A walking leader's new facing and the tick it took it, until the turn.
    pub turning: Option<(u8, u64)>,
}

impl Default for Formation {
    fn default() -> Formation {
        Formation {
            presets: PRESETS,
            current: FIRST_PRESET,
            facing: 1,
            turning: None,
        }
    }
}

impl Formation {
    /// The grids in use.
    pub fn grids(&self) -> &[[u8; 16]; 2] {
        &self.presets[self.current.min(4)]
    }

    /// Member `m`'s grid and cell in the preset in use.
    pub fn place_of(&self, m: usize) -> Option<(usize, usize)> {
        let want = (m + 1) as u8;
        let g = self.grids();
        (0..2).find_map(|k| g[k].iter().position(|&v| v == want).map(|c| (k, c)))
    }

    /// Move the pawn in `from` (grid, cell) to `to`, swapping with a pawn there (retail's
    /// editor without its swap bug: D-C36). Whether a pawn moved.
    pub fn move_pawn(&mut self, from: (usize, usize), to: (usize, usize)) -> bool {
        let p = &mut self.presets[self.current.min(4)];
        if from.0 > 1 || to.0 > 1 || from.1 > 15 || to.1 > 15 || from == to {
            return false;
        }
        let a = p[from.0][from.1];
        if a == 0 {
            return false;
        }
        p[from.0][from.1] = p[to.0][to.1];
        p[to.0][to.1] = a;
        true
    }

    /// Where member `m` stands for a leader at `lead` (position units) in cell `lc` of the
    /// same grid, `m` in cell `mc`: its grid offset from the leader, half a cell a step,
    /// turned by the formation's facing, on the walking lattice (`& $FFE0`; movement.md).
    pub fn spot(&self, lead: (i32, i32), lc: usize, mc: usize) -> (i32, i32) {
        self.spot_at(lead, lc, mc, GRID_STEP)
    }

    /// `spot` with a grid step of `step` position units (retail's: half a cell).
    pub fn spot_at(&self, lead: (i32, i32), lc: usize, mc: usize, step: f32) -> (i32, i32) {
        let (dc, dr) = (
            (mc % 4) as f32 - (lc % 4) as f32,
            (mc / 4) as f32 - (lc / 4) as f32,
        );
        // the diamond as drawn, the front up: on the map a column step is south and a row step
        // west when the formation faces north-east, which in the default view is up the
        // screen (map x up-right, y down-right), so the party walking up the screen stands
        // as the panel draws it (the user, 2026-12-19); turned clockwise by 45° a facing from
        // there
        //
        // facing a map axis (a screen diagonal) the grid turns a further 45° and spreads by
        // √2, so every spot is still a whole floor cell (a plain 45° turn puts members on
        // fractions, 0.7 cells apart, where they jam): a column step is then a step on each
        // axis
        let (mut x, mut y) = (-dr, dc);
        let rot = (self.facing as i32 + 7) & 7;
        if rot % 2 == 1 {
            (x, y) = (x - y, x + y);
        }
        for _ in 0..rot / 2 {
            (x, y) = (-y, x);
        }
        let at = |p: i32, d: f32| ((p as f32 + d * step).floor() as i32) & !0x1f;
        (at(lead.0, x), at(lead.1, y))
    }
}

/// How far from its corner a member's spot may move when the corner is blocked: one cell.
const FALLBACK_REACH: i32 = CELL;

/// The steps by which a formation spot beyond a wall is drawn back toward the leader
/// (`World::reachable_spot`): a quarter cell.
const RETREAT_STEP: i32 = CELL / 4;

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
        // never a dead member (its bones): the lead and the view belong to the living (the
        // user, 2026-12-19; retail lets a dead portrait be clicked)
        if !self.wizard_party() && !self.standing(m) {
            return false;
        }
        if m != self.leader {
            self.stop_follow();
        }
        self.leader = m;
        if level != self.level.index {
            self.enter_level(level);
        }
        true
    }

    /// Is a wizard in the party (`Powers::view_follows`: wizard mode)? Then the view follows
    /// the leader, as before the party game.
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
    /// - a leader still standing who left the level takes the game with it (retail: the
    ///   lowest-numbered member still here leads, dead or alive);
    /// - with nobody standing here, the game follows the leader, or, the leader dead, the
    ///   lowest-numbered member still standing, who then leads (retail stays on the level of
    ///   a dead leader until a living portrait is clicked);
    /// - a leader dying or dead on this level hands the lead to the lowest-numbered member
    ///   alive here (D-K14); with none alive here, it keeps it while anyone stands here.
    ///
    /// A leader change (here or by `set_leader`) stops the party following (D-C19).
    pub(crate) fn leader_check(&mut self) {
        let before = self.leader;
        self.leader_rules();
        if self.leader != before {
            self.stop_follow();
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
        // a leader still standing who left the level takes the game with it (the user,
        // 2026-12-19; retail hands the lead to a member still here, P7), once nobody here is
        // still walking (only the level shown runs: the others following it down the
        // stairs would stop where they are)
        if self.standing(lead) && self.party[lead].level != here {
            let walking = (0..n).any(|m| {
                let mb = &self.party[m];
                mb.level == here
                    && self.standing(m)
                    && (mb.target.is_some()
                        || mb.heading.is_some()
                        || mb.order.is_some()
                        || mb.climb.is_some())
            });
            if !walking {
                let l = self.party[lead].level;
                self.enter_level(l);
            }
            return;
        }
        // a leader dying or dead here hands the lead to the lowest-numbered member alive here
        // (D-K14: the user, 2026-12-23; retail keeps the dead leader until another portrait
        // is clicked)
        if self.party[lead].level == here
            && matches!(self.party[lead].life, Life::Dying(_) | Life::Dead)
            && let Some(k) = (0..n).find(|&m| self.party[m].level == here && self.party[m].alive())
        {
            self.leader = k;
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
                && !mb.passing()
                && mb.body.transit == 0
                && !mb.body.frozen
                && !mb.body.hidden
        })
    }

    /// Does member `m` take its corner this tick while the party follows the leader
    /// (`formation_follow` `$10F46`–`$10F8E`; party.md, Formations)? It walks with the party
    /// (`moves_with_party`: retail skips the away, the asleep, `+0x09`), its cell is in
    /// `seen`, the leader's sight (`$10F6A`), or with PATHFINDING it followed last tick
    /// (`Member::trailing`: once following it keeps up out of sight, where retail's would
    /// stop behind a doorway's corner; D-C19), and it has nothing else under way: no order
    /// walking to its object or waiting (retail: a take or put-down pending, `+0x14` bits 4,
    /// 6), no action, cast or attack (ours; retail's `+0x14` bit 0, `+0x15` bit 6 are
    /// undecoded).
    fn follows(&self, m: usize, seen: &[(i32, i32)]) -> bool {
        self.moves_with_party(m) && {
            let mb = &self.party[m];
            (seen.contains(&mb.body.cell()) || self.pathfinding && mb.trailing)
                && mb.order.is_none()
                && mb.next.is_none()
                && mb.acting.is_none()
                && mb.cast.is_none()
                && mb.attack.is_none()
        }
    }

    /// Where the others go around member `lead` while the party follows it (and when the
    /// left leg is pressed): each member of `lead`'s grid that follows this tick (`follows`,
    /// `lead`'s sight) to its spot in the formation (`Formation::spot`: its grid offset from
    /// `lead`'s cell, turned by the formation's facing). Members of the other grid stay. A
    /// spot where the member can't stand (a wall, off the map, furniture, a creature, a pit
    /// or teleporter, `lead`'s box or another member's spot) gives way to the nearest spot
    /// within a cell of it that it can, nearest `lead` among equals; failing that (the spot
    /// beyond a wall, as a narrow corridor's side), one nearer `lead` (`reachable_spot`), so
    /// the member keeps to `lead`'s side of the walls. Every spot is clear
    /// of the others, and members left out keep their places, which the others avoid. Empty
    /// when `lead` doesn't walk with the party (asleep counts: retail's leader runs the
    /// formation asleep) or stands in no grid.
    pub fn follow_targets(&self, lead: usize) -> Vec<(usize, (i32, i32))> {
        let leads = self.moves_with_party(lead)
            || self.party.get(lead).is_some_and(|mb| {
                mb.asleep && mb.life == Life::Alive && mb.level == self.level.index
            });
        let Some((grid, lc)) = self.formation.place_of(lead).filter(|_| leads) else {
            return Vec::new();
        };
        let seen = self.visible_cells(lead);
        let movers: Vec<(usize, usize)> = (0..self.party.len())
            .filter(|&m| m != lead && self.follows(m, &seen))
            .filter_map(|m| match self.formation.place_of(m) {
                Some((g, c)) if g == grid => Some((m, c)),
                _ => None,
            })
            .collect();
        let Some(&(first, _)) = movers.first() else {
            return Vec::new();
        };
        let half = collision::half_extents(&self.party[first].body);
        let here = self.level.index;
        let mut taken: Vec<(i32, i32)> = (self.party.iter().enumerate())
            .filter(|&(m, mb)| {
                !movers.iter().any(|&(k, _)| k == m) && mb.level == here && !mb.body.hidden
            })
            .map(|(_, mb)| (mb.body.x, mb.body.y))
            .collect();
        let body = &self.party[lead].body;
        let at = (body.x, body.y);
        let mut out = Vec::new();
        for (m, mc) in movers {
            let want = self.formation.spot(at, lc, mc);
            let t = self.reachable_spot(want, at, half, &taken);
            taken.push(t);
            out.push((m, t));
        }
        out
    }

    /// Does member `m` stand in the same grid as member `lead` (a follower of its, when the
    /// party follows `lead`)?
    pub fn same_grid(&self, lead: usize, m: usize) -> bool {
        match (self.formation.place_of(lead), self.formation.place_of(m)) {
            (Some((a, _)), Some((b, _))) => a == b,
            _ => false,
        }
    }

    /// Choose preset `n` (0–4; F1–F5, the formation panel): retail's `formation_select`
    /// (`$E048`), its edits kept per preset as retail writes the grids back.
    pub fn select_formation(&mut self, n: usize) {
        if n < self.formation.presets.len() {
            self.formation.current = n;
        }
    }

    /// The formation's facing follows the leader `l`'s walking direction: once the leader has
    /// walked `FORMATION_TURN_SECONDS` facing a new way. A leader turning on the spot, or
    /// fighting, doesn't turn it (retail turns it with every facing change, so the party
    /// shuffled round a leader's every punch); the formation leg takes the leader's facing
    /// at once (`order_assemble`).
    fn formation_turn(&mut self, l: usize) {
        let Some(mb) = self.party.get(l) else { return };
        let f = mb.body.facing & 7;
        let walking = mb.target.is_some() || mb.heading.is_some();
        let wait = (FORMATION_TURN_SECONDS * self.rules.rules().ticks_per_second).round() as u64;
        let tick = self.tick;
        let form = &mut self.formation;
        if f == form.facing || !walking {
            form.turning = None;
            return;
        }
        match form.turning {
            Some((g, t)) if g == f => {
                if tick >= t + wait {
                    form.facing = f;
                    form.turning = None;
                }
            }
            _ => form.turning = Some((f, tick)),
        }
    }

    /// Start the party following member `lead`, now: the left leg's press (retail's
    /// formation bit, `$A9B4`), with `lead` the leader. `lead` keeps its place and the
    /// others take their corners around it at once (`follow_tick`). The spots given.
    pub fn order_assemble(&mut self, lead: usize) -> Vec<(usize, (i32, i32))> {
        self.start_follow();
        if let Some(mb) = self.party.get(lead) {
            self.formation.facing = mb.body.facing & 7;
            self.formation.turning = None;
        }
        for mb in &mut self.party {
            mb.follow_walk = None;
        }
        self.follow_walks(lead)
    }

    /// The leader walks to (x, y) with the party following it (the left leg's cursor, the
    /// context cursor's floor click; D-C19): the others take their corners around the
    /// leader wherever it goes and wherever it stops (`follow_tick`).
    pub fn order_lead_walk(&mut self, x: i32, y: i32) {
        self.start_follow();
        self.order_walk(self.leader, x, y);
    }

    /// The held keys (D-C19): the leader walks in direction `dir` (0 north, clockwise;
    /// `order_heading`) with the party following it; None stops the held walk. No other
    /// member keeps a held direction.
    pub fn order_party_heading(&mut self, dir: Option<u8>) {
        if dir.is_some() {
            self.start_follow();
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

    /// The party starts following the leader: a following already under way goes on, else
    /// nobody trails out of sight yet (`Member::trailing`: only those the leader sees join).
    fn start_follow(&mut self) {
        if !self.follow {
            for mb in &mut self.party {
                mb.trailing = false;
            }
        }
        self.follow = true;
    }

    /// Stop the party following the leader (the right leg, retail's walk button clearing
    /// the formation bit): the others stay where their walks end.
    pub fn stop_follow(&mut self) {
        self.follow = false;
        for mb in &mut self.party {
            mb.trailing = false;
        }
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
            self.stop_follow();
            return;
        }
        self.formation_turn(lead);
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
        for (m, mb) in self.party.iter_mut().enumerate() {
            mb.trailing = targets.iter().any(|&(k, _)| k == m);
        }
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
            if k != m && self.same_grid(m, k) && self.follows(k, &seen) {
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

    /// Where a member goes for formation spot `want` around a leader at `lead`: the nearest
    /// spot within a cell of `want` that the leader reaches straight (`nearest_spot`); when
    /// there is none (`want` lies beyond a wall, as the side spots of a narrow corridor), the
    /// first such spot along the way from `want` back to `lead`, so the member closes in on
    /// the leader's side of the walls instead of walking round to the other (D-C19; the
    /// user, 2026-12-21: a member turned back mid-walk into a parallel corridor). Failing
    /// everything, the leader's own position (members pass through each other).
    fn reachable_spot(
        &self,
        want: (i32, i32),
        lead: (i32, i32),
        half: (i32, i32),
        taken: &[(i32, i32)],
    ) -> (i32, i32) {
        let (dx, dy) = (lead.0 - want.0, lead.1 - want.1);
        let steps = (dx.abs().max(dy.abs()) / RETREAT_STEP).max(1);
        (0..=steps)
            .find_map(|k| {
                let p = (want.0 + dx * k / steps, want.1 + dy * k / steps);
                self.nearest_spot((p.0 & !0x1f, p.1 & !0x1f), Some(lead), half, taken)
            })
            .unwrap_or(lead)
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
    use super::*;

    /// The panel's picture is the party walking up the screen (facing north-east): single
    /// file straight behind the leader (south-west on the map), the block two abreast; and
    /// facing east the file trails west. Spots on the walking lattice.
    #[test]
    fn the_diamond_is_the_party_walking_up() {
        let mut f = Formation {
            current: 0,
            ..Formation::default()
        };
        f.facing = 1;
        let lead = (0x1000, 0x1000);
        let lc = f.place_of(0).unwrap().1;
        let file: Vec<(i32, i32)> = (1..4)
            .map(|m| f.spot(lead, lc, f.place_of(m).unwrap().1))
            .collect();
        assert_eq!(
            file,
            [(0xf00, 0x1100), (0xe00, 0x1200), (0xd00, 0x1300)],
            "{file:x?}"
        );
        // facing east (a map axis): straight behind, west, spread by √2 (a diagonal step
        // becomes two cells along the axis); facing north, south of the leader
        f.facing = 2;
        let p = f.spot(lead, lc, f.place_of(1).unwrap().1);
        assert_eq!(p, (0xe00, 0x1000), "straight behind, west: {p:x?}");
        f.facing = 0;
        let p = f.spot(lead, lc, f.place_of(1).unwrap().1);
        assert_eq!(p, (0x1000, 0x1200), "straight behind, south: {p:x?}");
        // the block, facing north-east: a diamond behind the leader, member 1 back right
        // (south on the map), 2 back left (west), 3 straight behind (south-west)
        f.current = 1;
        f.facing = 1;
        let lc = f.place_of(0).unwrap().1;
        let spots: Vec<(i32, i32)> = (1..4)
            .map(|m| f.spot(lead, lc, f.place_of(m).unwrap().1))
            .collect();
        assert_eq!(
            spots,
            [(0x1000, 0x1100), (0xf00, 0x1000), (0xf00, 0x1100)],
            "{spots:x?}"
        );
    }

    /// Retail's rotation and lattice (FORM, party.md Formations): at retail's half-cell step
    /// in retail's frame (row 0 the front facing north), single file behind a leader at
    /// (15.5, 18.5) facing south-east stands at −0.375, −0.75 and −1.125 cells on both axes:
    /// the same flooring onto the lattice as ours.
    #[test]
    fn retail_lattice_flooring() {
        let at = |p: i32, d: f32| ((p as f32 + d * RETAIL_GRID_STEP).floor() as i32) & !0x1f;
        let a = 3.0 * std::f32::consts::FRAC_PI_4;
        let (sn, cs) = a.sin_cos();
        let got: Vec<(i32, i32)> = (1..4)
            .map(|k| {
                let dr = k as f32;
                (at(0xf80, -dr * sn), at(0x1280, dr * cs))
            })
            .collect();
        assert_eq!(
            got,
            [(0xf20, 0x1220), (0xec0, 0x11c0), (0xe60, 0x1160)],
            "{got:x?}"
        );
    }

    /// A swap keeps every member in a grid (retail's bug loses one: D-C36); presets keep
    /// their own edits.
    #[test]
    fn pawns_swap_and_presets_keep_edits() {
        let mut f = Formation::default();
        let (a, b) = (f.place_of(0).unwrap(), f.place_of(3).unwrap());
        assert!(f.move_pawn(a, b));
        assert_eq!((f.place_of(0), f.place_of(3)), (Some(b), Some(a)));
        assert!(f.move_pawn(b, (1, 0)), "onto an empty cell of grid 2");
        assert_eq!(f.place_of(0), Some((1, 0)));
        assert!(!f.move_pawn((0, 0), (0, 1)), "an empty cell holds no pawn");
        let edited = *f.grids();
        f.current = 2;
        assert_eq!(f.grids(), &PRESETS[2]);
        f.current = FIRST_PRESET;
        assert_eq!(f.grids(), &edited);
    }
}
