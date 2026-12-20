//! Pathfinding for the party's walks (design.md, Pathfinding; D-C3): A* on the level's cells,
//! 8-way with no cutting past a wall corner, the cell path then pulled into the fewest
//! straight stretches that retail's walk (`$1028E`: turn, then one 0x20 step on each axis the
//! direction points along) gets along. Each stretch is walked by the existing walk
//! (`World::walk_tick`), so movement, collision and animation are retail's.
//!
//! What a route goes around: walls and closed doors (wall edges), solid objects that don't
//! move (furniture, stairs and exits), visible pits and teleporters; whatever lies at the goal
//! itself isn't avoided (a walk onto the stairs or into a pit on purpose). Monsters and members
//! aren't planned around (they move): a walk they block waits, then plans around them
//! (`extra`). Hidden things are never avoided, so routes give no trap away; plates never are.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::CELL;
use crate::behaviour::Touch;
use crate::collision;
use crate::party::{STEP, direction};
use crate::world::{Level, Object, World};

/// A member's route: the goal it was planned for and the straight stretches' ends on the way,
/// the next one last. Empty `points` with `found` = a straight walk gets there; `found`
/// false = no way was found, so the member walks straight (retail) until something stops it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Route {
    pub goal: (i32, i32),
    pub points: Vec<(i32, i32)>,
    pub found: bool,
    /// Where the member stood when the route was planned: it isn't planned again from the
    /// same place (the result would be the same).
    pub from: (i32, i32),
    /// The last tick the walk followed it: a route not followed on the tick before (the
    /// walk paused for a swing, an action, a fall) is planned afresh.
    pub tick: u64,
    /// How often this walk has been planned again around a creature in its way
    /// (`World::reroute`): past `MAX_BUMPS` the walk stops, as retail's does at the first.
    pub bumps: u8,
}

impl Route {
    /// Where the member walks to now: the next stretch's end, or the goal.
    pub fn aim(&self) -> (i32, i32) {
        self.points.last().copied().unwrap_or(self.goal)
    }
}

/// A box in the way: centre, half-extents (position units).
pub type BoxAt = ((i32, i32), (i32, i32));

/// What a route must keep clear of, besides the walls: boxes (centre, half-extents), each
/// listed in every cell where a member's box centred there could touch it.
pub(crate) struct Obstacles {
    boxes: Vec<BoxAt>,
    width: i32,
    height: i32,
    /// Per cell (row-major), the boxes a member centred in it could touch.
    cells: Vec<Vec<u16>>,
}

impl Obstacles {
    /// The level's obstacles for a walk to `goal` by a member with box `half`: solid objects
    /// that don't move, visible pits and teleporters, but none whose box holds `goal`; plus
    /// `extra` (members or monsters in the way: centre, half-extents).
    pub(crate) fn new(lvl: &Level, goal: (i32, i32), half: (i32, i32), extra: &[BoxAt]) -> Self {
        let mut boxes: Vec<_> = lvl
            .objects
            .iter()
            .filter(|o| avoided(o))
            .map(|o| ((o.x, o.y), collision::half_extents(o)))
            .filter(|&(c, h)| !collision::overlap(c, h, goal, (1, 1)))
            .collect();
        boxes.extend_from_slice(extra);
        let (width, height) = (lvl.width, lvl.height);
        let mut cells = vec![Vec::new(); (width * height).max(0) as usize];
        for (k, &(c, h)) in boxes.iter().enumerate() {
            // the centres from which a member's box overlaps this one
            let (x0, x1) = (c.0 - h.0 - half.0, c.0 + h.0 + half.0);
            let (y0, y1) = (c.1 - h.1 - half.1, c.1 + h.1 + half.1);
            for cy in (y0.div_euclid(CELL)).max(0)..=(y1.div_euclid(CELL)).min(height - 1) {
                for cx in (x0.div_euclid(CELL)).max(0)..=(x1.div_euclid(CELL)).min(width - 1) {
                    cells[(cy * width + cx) as usize].push(k as u16);
                }
            }
        }
        Obstacles {
            boxes,
            width,
            height,
            cells,
        }
    }

    /// Can a member with box `half` (the one the obstacles were made for) stand at `p`?
    fn free(&self, lvl: &Level, p: (i32, i32), half: (i32, i32)) -> bool {
        if !collision::wall_free(lvl, p.0, p.1, half.0, half.1) {
            return false;
        }
        let (cx, cy) = (p.0.div_euclid(CELL), p.1.div_euclid(CELL));
        if cx < 0 || cy < 0 || cx >= self.width || cy >= self.height {
            return false;
        }
        self.cells[(cy * self.width + cx) as usize]
            .iter()
            .all(|&k| {
                !collision::overlap(p, half, self.boxes[k as usize].0, self.boxes[k as usize].1)
            })
    }

    /// Does retail's walk from `from` get to `to` (`walk_reaches` in `formation.rs`, with
    /// these obstacles)?
    pub(crate) fn reaches(
        &self,
        lvl: &Level,
        from: (i32, i32),
        to: (i32, i32),
        half: (i32, i32),
    ) -> bool {
        let mut p = from;
        let far = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        for _ in 0..far / 0x20 + 2 {
            let Some(dir) = direction(to.0 - p.0, to.1 - p.1) else {
                return true;
            };
            let (sx, sy) = STEP[dir as usize];
            let clamp = |s: i32, left: i32| s.signum() * s.abs().min(left.abs());
            let next = (p.0 + clamp(sx, to.0 - p.0), p.1 + clamp(sy, to.1 - p.1));
            if !self.free(lvl, next, half) {
                return false;
            }
            p = next;
        }
        p == to
    }
}

/// Does a route go around object `o`? Solid things that stay put, and visible pits and
/// teleporters; not monsters (they move), nor anything hidden, carried or gone.
fn avoided(o: &Object) -> bool {
    !(o.hidden || o.gone || o.carried)
        && !o.beh.monster
        && !o.beh.creature
        && (o.beh.solid || matches!(o.beh.touch, Some(Touch::Drop | Touch::Send)))
}

/// The points retail's walk passes from `from` to `to`, one per 0x20 step (straight on until
/// a diagonal leads there, then the diagonal), `to` last; for drawing a route.
pub fn walk_line(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut p = from;
    while let Some(dir) = direction(to.0 - p.0, to.1 - p.1) {
        let (sx, sy) = STEP[dir as usize];
        let clamp = |s: i32, left: i32| s.signum() * s.abs().min(left.abs());
        p = (p.0 + clamp(sx, to.0 - p.0), p.1 + clamp(sy, to.1 - p.1));
        out.push(p);
    }
    out
}

/// Can a walk step from cell `c` to its neighbour `dx`, `dy` (each −1..=1) on `lvl`, by the
/// walls: an edge step through an open edge, a diagonal one only with every edge around the
/// corner open (as the planner's, without its look at where a member stands).
pub fn open_step(lvl: &Level, c: (i32, i32), dx: i32, dy: i32) -> bool {
    let east = |c: (i32, i32)| lvl.tile(c.0 + 1, c.1).is_some_and(|t| !t.block_west);
    let south = |c: (i32, i32)| lvl.tile(c.0, c.1 + 1).is_some_and(|t| !t.block_north);
    let edge = |a: (i32, i32), dx: i32, dy: i32| match (dx, dy) {
        (1, 0) => east(a),
        (-1, 0) => east((a.0 - 1, a.1)),
        (0, 1) => south(a),
        (0, -1) => south((a.0, a.1 - 1)),
        _ => false,
    };
    match (dx, dy) {
        (0, 0) => true,
        (_, 0) | (0, _) => edge(c, dx, dy),
        _ => {
            edge(c, dx, 0)
                && edge((c.0 + dx, c.1), 0, dy)
                && edge(c, 0, dy)
                && edge((c.0, c.1 + dy), dx, 0)
        }
    }
}

/// The cells of a level a walk from one cell can get to by the walls (`open_step` along the
/// cells' edges), each with a floor: a flood fill, cheap enough to make for a click. Objects
/// (closed doors, furniture, pits) aren't looked at: the route planned for the walk does
/// that.
#[derive(Debug, Clone)]
pub struct Reach {
    w: i32,
    h: i32,
    cells: Vec<bool>,
}

impl Reach {
    /// What can be reached from cell `from` (none when it is off the map or has no floor).
    pub fn new(lvl: &Level, from: (i32, i32)) -> Reach {
        let (w, h) = (lvl.width.max(0), lvl.height.max(0));
        let mut r = Reach {
            w,
            h,
            cells: vec![false; (w * h) as usize],
        };
        let floor = |c: (i32, i32)| lvl.tile(c.0, c.1).is_some_and(|t| t.floor.is_some());
        if !r.inside(from) || !floor(from) {
            return r;
        }
        let mut todo = vec![from];
        r.cells[(from.1 * w + from.0) as usize] = true;
        while let Some(c) = todo.pop() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let d = (c.0 + dx, c.1 + dy);
                if !r.inside(d) || r.has(d) || !floor(d) || !open_step(lvl, c, dx, dy) {
                    continue;
                }
                r.cells[(d.1 * w + d.0) as usize] = true;
                todo.push(d);
            }
        }
        r
    }

    fn inside(&self, (x, y): (i32, i32)) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    /// Can cell `c` be reached?
    pub fn has(&self, c: (i32, i32)) -> bool {
        self.inside(c) && self.cells[(c.1 * self.w + c.0) as usize]
    }
}

/// Where in a cell a member's box is tried, the centre first.
const CELL_SPOTS: [(i32, i32); 9] = [
    (0x80, 0x80),
    (0x40, 0x80),
    (0xC0, 0x80),
    (0x80, 0x40),
    (0x80, 0xC0),
    (0x40, 0x40),
    (0xC0, 0x40),
    (0x40, 0xC0),
    (0xC0, 0xC0),
];

/// Plan a walk on `lvl` from `from` to `goal` for a member with box `half`: the ends of the
/// straight stretches after the first, in walking order, the goal last; None when no way
/// is found. A straight walk that gets there gives just the goal.
pub(crate) fn plan(
    lvl: &Level,
    from: (i32, i32),
    goal: (i32, i32),
    half: (i32, i32),
    extra: &[BoxAt],
) -> Option<Vec<(i32, i32)>> {
    let obs = Obstacles::new(lvl, goal, half, extra);
    if obs.reaches(lvl, from, goal, half) {
        return Some(vec![goal]);
    }
    let (w, h) = (lvl.width, lvl.height);
    let cell = |p: (i32, i32)| (p.0.div_euclid(CELL), p.1.div_euclid(CELL));
    let (start, end) = (cell(from), cell(goal));
    let inside = |c: (i32, i32)| c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h;
    if !inside(start) || !inside(end) {
        return None;
    }
    let idx = |c: (i32, i32)| (c.1 * w + c.0) as usize;
    // where a member stands in each cell (lazily: None = not looked at yet)
    let mut spots: Vec<Option<Option<(i32, i32)>>> = vec![None; (w * h) as usize];
    spots[idx(start)] = Some(Some(from));
    spots[idx(end)] = Some(Some(goal));
    let mut spot = |c: (i32, i32)| -> Option<(i32, i32)> {
        *spots[idx(c)].get_or_insert_with(|| {
            CELL_SPOTS
                .iter()
                .map(|&(x, y)| (c.0 * CELL + x, c.1 * CELL + y))
                .find(|&p| obs.free(lvl, p, half))
        })
    };
    // the start and the goal may be anywhere in their cells: one by a wall's corner may not
    // walk straight into the next cell where the cell's own spot would (a member pressed
    // to a doorway's frame, a hair off its line). Then the walk goes by that spot first, or
    // last into the goal: the start cell's spot the start reaches, the goal cell's spot
    // that reaches the goal
    let in_cell = |c: (i32, i32)| {
        CELL_SPOTS
            .iter()
            .map(move |&(x, y)| (c.0 * CELL + x, c.1 * CELL + y))
    };
    let start_spot = in_cell(start)
        .find(|&p| p != from && obs.free(lvl, p, half) && obs.reaches(lvl, from, p, half));
    let end_spot = in_cell(end)
        .find(|&p| p != goal && obs.free(lvl, p, half) && obs.reaches(lvl, p, goal, half));
    // per cell, how the step into it was made: by the start cell's spot (bit 0), into the
    // goal by its cell's spot (bit 1)
    const BY_START: u8 = 1;
    const BY_END: u8 = 2;
    // A*: 10 a straight cell, 14 a diagonal one; octile distance to go
    let hcost = |c: (i32, i32)| {
        let (dx, dy) = ((c.0 - end.0).abs(), (c.1 - end.1).abs());
        10 * dx.max(dy) + 4 * dx.min(dy)
    };
    let n = (w * h) as usize;
    let mut cost = vec![i32::MAX; n];
    let mut came: Vec<Option<(i32, i32)>> = vec![None; n];
    let mut by = vec![0u8; n];
    let mut heap = BinaryHeap::new();
    cost[idx(start)] = 0;
    heap.push(Reverse((hcost(start), 0, start.1, start.0)));
    let mut found = false;
    while let Some(Reverse((_, g, y, x))) = heap.pop() {
        let c = (x, y);
        if g > cost[idx(c)] {
            continue;
        }
        if c == end {
            found = true;
            break;
        }
        for (dx, dy) in [
            (0, -1),
            (1, 0),
            (0, 1),
            (-1, 0),
            (1, -1),
            (1, 1),
            (-1, 1),
            (-1, -1),
        ] {
            let d = (c.0 + dx, c.1 + dy);
            if !inside(d) {
                continue;
            }
            // no cutting past a corner: every edge around it is open (`open_step`) and both
            // cells beside the diagonal can be stood on
            let ok = open_step(lvl, c, dx, dy)
                && (dx == 0 || dy == 0 || spot((d.0, c.1)).is_some() && spot((c.0, d.1)).is_some());
            // and the walk from this cell's spot to the next one's gets there (the start's
            // spot is the member's position, which may be anywhere in its cell)
            if !ok {
                continue;
            }
            let (Some(p), Some(q)) = (spot(c), spot(d)) else {
                continue;
            };
            // straight, else by the start cell's spot and / or into the goal by its cell's
            let ps = [(Some(p), 0), (start_spot.filter(|_| c == start), BY_START)];
            let qs = [(Some(q), 0), (end_spot.filter(|_| d == end), BY_END)];
            let way = ps.iter().find_map(|&(p, bp)| {
                qs.iter().find_map(|&(q, bq)| {
                    let (p, q) = (p?, q?);
                    obs.reaches(lvl, p, q, half).then_some(bp | bq)
                })
            });
            let Some(way) = way else {
                continue;
            };
            let ng = g + if dx == 0 || dy == 0 { 10 } else { 14 };
            if ng < cost[idx(d)] {
                cost[idx(d)] = ng;
                came[idx(d)] = Some(c);
                by[idx(d)] = way;
                heap.push(Reverse((ng + hcost(d), ng, d.1, d.0)));
            }
        }
    }
    if !found {
        return None;
    }
    let mut cells = vec![end];
    while let Some(p) = came[idx(*cells.last().unwrap())] {
        cells.push(p);
    }
    cells.reverse();
    let mut pts: Vec<(i32, i32)> = cells.iter().map(|&c| spot(c).unwrap()).collect();
    pts[0] = from;
    if let Some(e) = end_spot.filter(|_| cells.len() > 1 && by[idx(end)] & BY_END != 0) {
        pts.insert(pts.len() - 1, e);
    }
    // (start and goal in one cell: no step between, nothing to go by)
    if let Some(s) =
        start_spot.filter(|_| cells.get(1).is_some_and(|&c| by[idx(c)] & BY_START != 0))
    {
        pts.insert(1, s);
    }
    // pull the string: from each stretch's start, the farthest point a straight walk reaches
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < pts.len() {
        let mut j = i + 1;
        while j + 1 < pts.len() && obs.reaches(lvl, pts[i], pts[j + 1], half) {
            j += 1;
        }
        out.push(pts[j]);
        i = j;
    }
    Some(out)
}

/// How far past touching a creature's box is "beside" a member, for planning around it
/// (position units: a quarter cell).
const NEAR: i32 = 0x40;

/// How often one walk is planned again around a creature before it stops.
const MAX_BUMPS: u8 = 3;

impl World {
    /// A route for member `m` from where it stands to `goal`, around `extra` too.
    /// Creatures go unplanned (they move), but those beside member `m` (within `NEAR` of its
    /// box, such as one it fights) are planned around from the start, but for the one it
    /// attacks and any standing on the goal.
    fn make_route(&self, m: usize, goal: (i32, i32), extra: &[BoxAt]) -> Route {
        let mb = &self.party[m];
        let from = (mb.body.x, mb.body.y);
        let half = collision::half_extents(&mb.body);
        let attacked = mb.attack.and_then(|a| a.target);
        let mut around = extra.to_vec();
        around.extend(
            (self.level.objects.iter().enumerate())
                .filter(|&(i, o)| {
                    o.beh.monster && o.beh.solid && !o.hidden && !o.gone && Some(i) != attacked
                })
                .map(|(_, o)| ((o.x, o.y), collision::half_extents(o)))
                .filter(|&(c, h)| {
                    (c.0 - from.0).abs() < h.0 + half.0 + NEAR
                        && (c.1 - from.1).abs() < h.1 + half.1 + NEAR
                        && !collision::overlap(c, h, goal, (1, 1))
                }),
        );
        let (points, found) = match plan(&self.level, from, goal, half, &around) {
            Some(mut p) => {
                p.pop(); // the goal
                p.reverse();
                (p, true)
            }
            None => (Vec::new(), false),
        };
        Route {
            goal,
            points,
            found,
            from,
            tick: self.tick,
            bumps: 0,
        }
    }

    /// Where member `m`'s walk to its target heads this tick (`World::walk_tick`): with
    /// PATHFINDING off the target; on, the end of the stretch it walks along. The route is
    /// planned when the target is new; a target that moved (an attacked creature, an object
    /// followed) only moves the last stretch's end while a straight walk still gets there.
    /// Each tick the rest of the route is checked against what can be seen now: a pit opened
    /// or a door closed on it plans the route again, and with no way left the walk stops
    /// (None).
    pub(crate) fn steer(&mut self, m: usize) -> Option<(i32, i32)> {
        let mb = &self.party[m];
        let goal = mb.target?;
        if !self.pathfinding {
            return Some(goal);
        }
        let pos = (mb.body.x, mb.body.y);
        let half = collision::half_extents(&mb.body);
        let lvl = &self.level;
        let mut route = match mb.route.clone() {
            Some(r) if r.tick + 1 < self.tick => None,
            Some(r) if r.goal == goal => Some(r),
            Some(mut r)
                if r.found
                    && !r.points.is_empty()
                    && Obstacles::new(lvl, goal, half, &[]).reaches(
                        lvl,
                        r.points[0],
                        goal,
                        half,
                    ) =>
            {
                r.goal = goal;
                Some(r)
            }
            _ => None,
        }
        .unwrap_or_else(|| self.make_route(m, goal, &[]));
        // at a stretch's end: on to the next
        while route.points.last() == Some(&pos) {
            route.points.pop();
        }
        if route.found && route.from != pos && !self.route_clear(&route, pos, half) {
            route = self.make_route(m, goal, &[]);
            if !route.found {
                let mb = &mut self.party[m];
                mb.target = None;
                mb.route = None;
                return None;
            }
        }
        route.tick = self.tick;
        let aim = route.aim();
        self.party[m].route = Some(route);
        Some(aim)
    }

    /// Is the rest of `route`, from `pos` on, still walkable as far as can be seen?
    fn route_clear(&self, route: &Route, pos: (i32, i32), half: (i32, i32)) -> bool {
        let lvl = &self.level;
        let obs = Obstacles::new(lvl, route.goal, half, &[]);
        let mut p = pos;
        for &q in route.points.iter().rev().chain([&route.goal]) {
            if !obs.reaches(lvl, p, q, half) {
                return false;
            }
            p = q;
        }
        true
    }

    /// Member `m`'s walk was blocked where its route led: plan the way again from here,
    /// around `extra` (a member or a creature in the way); with no way, or already planned
    /// from here, the walk stops. False when it stopped.
    pub(crate) fn reroute(&mut self, m: usize, extra: &[BoxAt]) -> bool {
        let mb = &self.party[m];
        let pos = (mb.body.x, mb.body.y);
        let Some(goal) = mb.target else { return false };
        let again = mb.route.as_ref().is_some_and(|r| r.from == pos) && extra.is_empty();
        // a creature in the way once more: past `MAX_BUMPS` the walk gives up
        let bumps = mb.route.as_ref().map_or(0, |r| r.bumps) + u8::from(!extra.is_empty());
        let mut route = self.make_route(m, goal, extra);
        route.bumps = bumps;
        let mb = &mut self.party[m];
        if again || !route.found || bumps > MAX_BUMPS {
            mb.target = None;
            mb.route = None;
            return false;
        }
        mb.route = Some(route);
        true
    }

    /// The route member `m` would walk to (x, y) on the current level: the points its walk
    /// passes through, its position first, the goal last; just the two when a straight walk
    /// gets there, None when no way is found (or the member isn't here). For the front end's
    /// route preview; with PATHFINDING off a straight line.
    pub fn preview_route(&self, m: usize, x: i32, y: i32) -> Option<Vec<(i32, i32)>> {
        let mb = self
            .party
            .get(m)
            .filter(|mb| mb.level == self.level.index)?;
        let from = (mb.body.x, mb.body.y);
        let goal = (crate::party::snap(x), crate::party::snap(y));
        let half = collision::half_extents(&mb.body);
        let mut pts = vec![from];
        if self.pathfinding {
            pts.extend(plan(&self.level, from, goal, half, &[])?);
        } else {
            pts.push(goal);
        }
        Some(pts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Tile;

    /// A level from rows of text: `#` a solid cell (walled on every side), `.` floor.
    fn level(rows: &[&str]) -> Level {
        let (w, h) = (rows[0].len() as i32, rows.len() as i32);
        let mut tiles = vec![Tile::default(); (w * h) as usize];
        let solid = |x: i32, y: i32| {
            x < 0 || y < 0 || x >= w || y >= h || rows[y as usize].as_bytes()[x as usize] == b'#'
        };
        for y in 0..h {
            for x in 0..w {
                let t = &mut tiles[(y * w + x) as usize];
                t.block_west = solid(x, y) != solid(x - 1, y) || x == 0;
                t.block_north = solid(x, y) != solid(x, y - 1) || y == 0;
            }
        }
        Level::test_level(w, h, tiles)
    }

    const HALF: (i32, i32) = (0x40, 0x40);

    fn at(cx: i32, cy: i32) -> (i32, i32) {
        (cx * CELL + 0x80, cy * CELL + 0x80)
    }

    /// `Reach`: the cells a walk gets to by the walls, with a floor: not past a wall, not
    /// into a walled-off pocket.
    #[test]
    fn reach_floods_by_the_walls() {
        let rows = ["..#..", "..#.#", "..###", "....."];
        let mut lvl = level(&rows);
        // floor wherever the map isn't rock, but none in the bottom-right cell (sky)
        for (y, r) in rows.iter().enumerate() {
            for (x, ch) in r.bytes().enumerate() {
                lvl.tiles[y * 5 + x].floor = (ch == b'.' && (x, y) != (4, 3)).then_some(0);
            }
        }
        let r = Reach::new(&lvl, (0, 0));
        assert!(r.has((1, 2)) && r.has((3, 3)));
        assert!(!r.has((2, 0)), "rock");
        assert!(!r.has((3, 0)) && !r.has((3, 1)), "beyond the rock");
        assert!(!r.has((4, 3)), "no floor");
        assert!(!r.has((-1, 0)), "off the map");
        assert!(!Reach::new(&lvl, (2, 0)).has((2, 0)), "from rock: nothing");
    }

    #[test]
    fn straight_when_clear() {
        let lvl = level(&["....", "....", "...."]);
        assert_eq!(
            plan(&lvl, at(0, 0), at(3, 2), HALF, &[]),
            Some(vec![at(3, 2)])
        );
    }

    #[test]
    fn around_a_wall() {
        // a wall across the middle with a gap at the right end
        let lvl = level(&[".....", "####.", "....."]);
        let r = plan(&lvl, at(0, 0), at(0, 2), HALF, &[]).expect("a way");
        assert_eq!(*r.last().unwrap(), at(0, 2));
        assert!(r.len() >= 2, "{r:?}");
        // every stretch is walkable
        let obs = Obstacles::new(&lvl, at(0, 2), HALF, &[]);
        let mut p = at(0, 0);
        for &q in &r {
            assert!(obs.reaches(&lvl, p, q, HALF), "{p:?} -> {q:?}");
            p = q;
        }
    }

    #[test]
    fn no_corner_cutting() {
        // diagonal neighbours past a wall corner: (0,0) to (1,1) with (1,0) solid
        let lvl = level(&[".#", ".."]);
        let r = plan(&lvl, at(0, 0), at(1, 1), HALF, &[]).expect("a way");
        assert_eq!(r, vec![at(0, 1), at(1, 1)]);
    }

    #[test]
    fn no_way() {
        let lvl = level(&["..#..", "..#..", "..#.."]);
        assert_eq!(plan(&lvl, at(0, 1), at(4, 1), HALF, &[]), None);
    }

    #[test]
    fn around_an_extra_box() {
        // a 3-wide room, a member standing in the middle of the way
        let lvl = level(&["...", "...", "..."]);
        let r = plan(&lvl, at(1, 0), at(1, 2), HALF, &[(at(1, 1), HALF)]).expect("a way");
        assert!(r.len() >= 2, "{r:?}");
    }
}
