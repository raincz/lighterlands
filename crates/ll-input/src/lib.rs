//! Input to commands, shared by the game and the editor so that both drive the same world
//! with the same controls: the cursor picker, the camera controls, and what a click on an
//! object means.

use ll_render::glam::Vec2;
use ll_render::winit::keyboard::KeyCode;
use ll_render::{Camera, DEFAULT_YAW, PITCH, S};
use ll_sim::magic::CastTarget;
use ll_sim::panel::Mode;
use ll_sim::{CELL, World};
use std::collections::HashSet;

/// The usable object at window pixel `cursor`: levers, switches, locks, slots, bricks, doors,
/// transports and anything with a message. Each is projected at the middle of its sprite;
/// the nearest within about a cell's width on screen wins, and of objects at the same point
/// the last in the level's list, as retail's pickers scan the object table from its end
/// (`pick_examine_target` `$B396`: level 1's stacked signs read 12068, never 10014; docs/
/// interaction.md, Stacked signs). Objects the original doesn't draw are pickable only while
/// the camera shows hidden things.
pub fn pick(world: &World, cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Option<usize> {
    pick_where(world, cam, size, cursor, |i, o| {
        o.beh.operable() || o.beh.transport || world.message(i).is_some()
    })
}

/// Any shown object at window pixel `cursor` (props, items and monsters too).
pub fn pick_any(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
) -> Option<usize> {
    pick_where(world, cam, size, cursor, |_, _| true)
}

/// The nearest shown object at window pixel `cursor` that passes `keep` (see `pick`).
pub fn pick_where(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    keep: impl Fn(usize, &ll_sim::Object) -> bool,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, o) in world.level.objects.iter().enumerate() {
        // carried items never, even with "show hidden" (they travel with their carrier)
        let shown = !o.carried && (!(o.hidden || o.invisible) || cam.show_hidden);
        if !shown || o.gone || !keep(i, o) {
            continue;
        }
        let d = screen_distance(world, cam, size, cursor, o, (o.x, o.y));
        // `<=`: a tie goes to the later object (retail's scan from the end)
        if d < 18.0 * cam.zoom && best.is_none_or(|(_, bd)| d <= bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/// How far (window pixels) window pixel `cursor` is from the middle of object `o`'s sprite
/// drawn at (x, y) (position units).
fn screen_distance(
    world: &World,
    cam: &Camera,
    (w, h): (u32, u32),
    cursor: (f32, f32),
    o: &ll_sim::Object,
    (x, y): (i32, i32),
) -> f32 {
    let vp = cam.view_proj(w, h);
    let px_per_unit = S * PITCH.cos();
    // middle of the sprite, in height above the floor
    let mid = world
        .data
        .sprites
        .get(&o.type_name)
        .and_then(|s| s.as_ref())
        .and_then(|s| s.facings.get(s.facing(o.facing as usize)))
        .and_then(|f| f.get(o.frame as usize))
        .and_then(|f| f.as_ref())
        .map_or(0.0, |f| {
            (f.h as f32 / 2.0 - f.y_off as f32).max(0.0) / px_per_unit
        });
    let p = vp.project_point3(ll_render::glam::Vec3::new(
        x as f32 / CELL as f32,
        mid,
        y as f32 / CELL as f32,
    ));
    let (sx, sy) = ((p.x + 1.0) * 0.5 * w as f32, (1.0 - p.y) * 0.5 * h as f32);
    (sx - cursor.0).hypot(sy - cursor.1)
}

/// The party member (on this level, shown, not dead) whose figure is at window pixel
/// `cursor`, drawn where the renderer draws it (`ll_render::drawn_at`).
pub fn pick_member(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (m, mb) in world.party.iter().enumerate() {
        if mb.level != world.level.index || mb.body.hidden || mb.life == ll_sim::sheet::Life::Dead {
            continue;
        }
        let at = ll_render::drawn_at(mb, cam.tick_alpha);
        let d = screen_distance(world, cam, size, cursor, &mb.body, at);
        if d < 18.0 * cam.zoom && best.is_none_or(|(_, bd)| d <= bd) {
            best = Some((m, d));
        }
    }
    best.map(|(m, _)| m)
}

/// A cast click at window pixel `cursor` (magic.md, The click): the floor point it aims at
/// and the object under the cursor (`World::cast_target_at`'s candidates: a creature, an
/// altar, fountain, lock or slot, else a party member), picked on screen as the other
/// cursors pick, so a click on a figure means it. A target's own position is the point when
/// its cell is visible from member `m` (a wall-mounted lock's may not be); else the floor
/// point under the cursor, or in front of the wall face clicked (`view_point`). Without a
/// figure under the cursor, the target is what `cast_target_at` finds at the point.
pub fn cast_aim(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    m: usize,
) -> CastAim {
    let p = view_point(world, cam, size, cursor);
    let floor = ((p.x * CELL as f32) as i32, (p.y * CELL as f32) as i32);
    let object = pick_where(world, cam, size, cursor, |_, o| {
        !o.carried && (o.beh.sentient || o.beh.uses.is_some())
    });
    let (target, at) = match object {
        Some(i) => {
            let o = &world.level.objects[i];
            (Some(CastTarget::Object(i)), Some((o.x, o.y)))
        }
        None => match pick_member(world, cam, size, cursor) {
            Some(k) => {
                let b = &world.party[k].body;
                (Some(CastTarget::Member(k)), Some((b.x, b.y)))
            }
            None => (world.cast_target_at(floor.0, floor.1), None),
        },
    };
    let point = at
        .filter(|&(x, y)| world.point_visible(m, x, y))
        .unwrap_or(floor);
    CastAim {
        point,
        target,
        on_figure: at.is_some(),
    }
}

/// Where a cast click aims (`cast_aim`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastAim {
    /// The floor point, in position units.
    pub point: (i32, i32),
    pub target: Option<CastTarget>,
    /// The target is the figure under the cursor (not one near the floor point).
    pub on_figure: bool,
}

/// The floor point (in cells) a click at window pixel `cursor` means: the floor under it, or,
/// when the cursor is on a wall face drawn in front of that floor, a point just in front of
/// the wall, in the cell on the viewer's side (retail's `ui_wall_click`: a click on a wall
/// face picks the floor cell in front of the wall; magic.md, The click). Walls the cutaway
/// hides don't count. Every wall is taken as the full wall height (`WALL_ROWS`).
pub fn view_point(world: &World, cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Vec2 {
    view_pick(world, cam, size, cursor).0
}

/// `view_point`, and whether the cursor is on a wall face (retail's `pick_floor_point`
/// returning Z, kept in `ui_wall_click` `$B098`): the walk cursor refuses such a click
/// (`ui_mode_walk` `$B03E`), a put judges it by its own rules (`$B50A`–`$B52C`).
pub fn view_pick(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
) -> (Vec2, bool) {
    match wall_hit(world, cam, size, cursor) {
        Some(hit) => (hit.front, true),
        None => (ground_point(cam, size, cursor), false),
    }
}

/// The point a torch would hang at for a click at window pixel `cursor` on a wall face (not
/// cut): on the face the pointer is on, where it points along the wall
/// (`ll_sim::items::mount_point`; retail's put on a wall face, `$B50A`, D-C32 for the faces
/// retail never shows). None off a wall face.
pub fn mount_click(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
) -> Option<(i32, i32)> {
    let hit = wall_hit(world, cam, size, cursor)?;
    let (from_low, along) = if hit.west {
        (hit.front.x < hit.at.x, hit.at.y)
    } else {
        (hit.front.y < hit.at.y, hit.at.x)
    };
    Some(ll_sim::items::mount_point(
        hit.cell,
        hit.west,
        from_low,
        (along * CELL as f32) as i32,
    ))
}

/// The first wall face (not cut) the ray through window pixel `cursor` meets (`view_pick`).
struct WallHit {
    /// Just in front of the wall, on the viewer's side (cells).
    front: Vec2,
    /// Where the ray meets the wall's line on the floor plane (cells).
    at: Vec2,
    /// The wall: the cell whose west (`west`) or north edge it stands on.
    cell: (i32, i32),
    west: bool,
}

fn wall_hit(world: &World, cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Option<WallHit> {
    let (a, b) = cursor_ray(cam, size, cursor);
    let top = ll_render::wall_height(WALL_ROWS);
    if (a.y - b.y).abs() < 1e-6 {
        return None;
    }
    // the ray from wall-top height down to the floor, in the floor plane
    let at = |hgt: f32| {
        let t = (a.y - hgt) / (a.y - b.y);
        a + (b - a) * t
    };
    let (p0, p1) = (at(top), at(0.0));
    let (d, len) = {
        let v = Vec2::new(p1.x - p0.x, p1.z - p0.z);
        (v, v.length())
    };
    if len < 1e-6 {
        return None;
    }
    // the edge crossings along it, nearest the viewer first: x = X lines (west walls) and
    // z = Z lines (north walls)
    let mut hits: Vec<(f32, bool, i32)> = Vec::new();
    for (west, from, delta) in [(true, p0.x, d.x), (false, p0.z, d.y)] {
        if delta.abs() < 1e-6 {
            continue;
        }
        let to = from + delta;
        let (lo, hi) = (from.min(to).ceil() as i32, from.max(to).floor() as i32);
        for k in lo..=hi {
            let t = (k as f32 - from) / delta;
            if (0.0..=1.0).contains(&t) {
                hits.push((t, west, k));
            }
        }
    }
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    let cut = ll_render::cut::CutMask::of(world, cam);
    for (t, west, k) in hits {
        let (x, z) = (p0.x + d.x * t, p0.z + d.y * t);
        // the cell beyond the edge holds the edge's wall (a west wall at x = k is cell k's;
        // a north wall at z = k is row k's)
        let (cx, cy) = if west {
            (k, z.floor() as i32)
        } else {
            (x.floor() as i32, k)
        };
        let wall = world.level.tile(cx, cy).is_some_and(|tl| {
            if west {
                tl.west.is_some()
            } else {
                tl.north.is_some()
            }
        });
        if !wall || cut.edge(cx, cy, west) {
            continue;
        }
        // just in front of the wall, on the side the ray comes from
        let back = if west { d.x.signum() } else { d.y.signum() } * FRONT;
        let front = if west {
            Vec2::new(x - back, z)
        } else {
            Vec2::new(x, z - back)
        };
        return Some(WallHit {
            front,
            at: Vec2::new(x, z),
            cell: (cx, cy),
            west,
        });
    }
    None
}

/// What leader `m`'s clicks take: retail's visible cells (`World::visible_cells`,
/// `visibility_flood` `$C3A4`; party.md, Visibility), and since D-C37 every cell in line of
/// sight within `ll_sim::magic::CLICK_RANGE` (`World::clickable_cells`), computed once for a
/// click and its pointer. Every cursor mode's click handler takes a click only on such a cell
/// (interaction.md, From click to action: `$B048` walk, `$B0D4` take, `$AD86`
/// attack/use/cast, `$B4BC` put/throw, `$AC46` examine); refused, it does nothing and the
/// pointer stays the sword.
pub struct Sight {
    cells: HashSet<(i32, i32)>,
}

impl Sight {
    /// What member `m` sees now.
    pub fn of(world: &World, m: usize) -> Sight {
        Sight {
            cells: world.clickable_cells(m).into_iter().collect(),
        }
    }

    /// Is floor point (x, y) (position units) in a visible cell?
    pub fn sees(&self, x: i32, y: i32) -> bool {
        self.cells
            .contains(&(x.div_euclid(CELL), y.div_euclid(CELL)))
    }

    /// Can a click take object `i`: is the point a click on it stands for visible
    /// (`World::reach_point`: its position, or in front of its wall face)?
    pub fn sees_object(&self, world: &World, i: usize) -> bool {
        world.reach_point(i).is_some_and(|(x, y)| self.sees(x, y))
    }

    /// The click at floor point `p` (cells), `wall` when it was on a wall face (`view_pick`):
    /// None when its cell isn't visible (or is off the map).
    pub fn floor(&self, p: Vec2, wall: bool) -> Option<FloorClick> {
        let point = ((p.x * CELL as f32) as i32, (p.y * CELL as f32) as i32);
        self.sees(point.0, point.1)
            .then_some(FloorClick { point, wall })
    }
}

/// A click at a floor point that retail's click handlers take (`Sight::floor`): its cell is
/// visible. What it may do depends on the mode (`walks`, `puts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloorClick {
    /// The floor point, in position units (in front of the wall face when `wall`).
    pub point: (i32, i32),
    /// The click was on a wall face (`ui_wall_click`).
    pub wall: bool,
}

impl FloorClick {
    /// A walk goes there: not a click on a wall face (`ui_mode_walk` `$B03E`).
    pub fn walks(self) -> bool {
        !self.wall
    }

    /// An item can be put down there: the floor, not a wall face (`$B50A`–`$B51A`: an item
    /// that isn't wall-mounted needs a floor click; a torch, which is, would go onto the
    /// wall, which the engine doesn't do yet, engine.md Known gaps).
    pub fn puts(self) -> bool {
        !self.wall
    }
}

/// The floor click at window pixel `cursor` (`view_pick`), if `sight` sees its cell.
pub fn floor_click(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    sight: &Sight,
) -> Option<FloorClick> {
    let (p, wall) = view_pick(world, cam, size, cursor);
    sight.floor(p, wall)
}

/// Where member `m`'s walk click goes: any floor point of the map, seen or not, lit or dark
/// (user, 2026-12-07: moving must work in the dark and towards places out of sight; D-C11).
/// A click on a wall face walks to the floor in front of it, but through the wall when `m`
/// stands beyond it (`walk_target`). None off the map, or where there is no floor (outside
/// the level, sky).
pub fn walk_click(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    m: usize,
) -> Option<(i32, i32)> {
    walk_target(world, cam, size, cursor, m).map(|t| t.point)
}

/// Where a walk click goes (`walk_target`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkTarget {
    /// The floor point, in position units.
    pub point: (i32, i32),
    /// It lies behind the wall face clicked: the click went through the wall (the front end
    /// outlines its cell before the click).
    pub through: bool,
}

/// Where member `m`'s walk click at window pixel `cursor` goes (`walk_click`): the floor under
/// it; on a wall face (no usable object picked there, `pick`: those keep their meaning) the
/// floor in front of the wall, unless `m` stands beyond the wall, on the side away from the
/// camera (`ll_render::cut::between`, the cut rule's side test: a wall the cut would take
/// down were `m` near enough; design.md, Walking through walls). Then the walk goes through:
/// to the floor under the cursor as if walls weren't there, or, where that is no floor `m`
/// can get to (rock, sky, off the map, a place walled off: `ll_sim::path::Reach`), the first
/// that is, back along the ray toward the camera; with none before the wall, in front of it
/// after all. So a click on the face of a wall `m` walks along never sends it round to the
/// other side.
pub fn walk_target(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    m: usize,
) -> Option<WalkTarget> {
    let to_point = |p: Vec2| ((p.x * CELL as f32) as i32, (p.y * CELL as f32) as i32);
    let floor = |p: (i32, i32)| {
        world
            .level
            .tile(p.0.div_euclid(CELL), p.1.div_euclid(CELL))
            .is_some_and(|t| t.floor.is_some())
    };
    let Some(hit) = wall_hit(world, cam, size, cursor) else {
        let point = to_point(ground_point(cam, size, cursor));
        return floor(point).then_some(WalkTarget {
            point,
            through: false,
        });
    };
    let front = WalkTarget {
        point: to_point(hit.front),
        through: false,
    };
    let near = floor(front.point).then_some(front);
    let Some(mb) = world
        .party
        .get(m)
        .filter(|mb| mb.level == world.level.index)
    else {
        return near;
    };
    let from = (mb.body.x.div_euclid(CELL), mb.body.y.div_euclid(CELL));
    let back = cam.back();
    // anything a click could act on under the pointer keeps it in front: operable objects,
    // transports and signs, and items and creatures (seen or not: a click by an unseen one
    // in front of the wall walks to it, not behind the wall)
    let actable = pick_where(world, cam, size, cursor, |i, o| {
        o.beh.operable()
            || o.beh.transport
            || world.message(i).is_some()
            || o.beh.item.is_some()
            || o.beh.creature
    });
    if !ll_render::cut::between(from, (back.x, back.z), hit.cell, hit.west) || actable.is_some() {
        return near;
    }
    // through the wall: from the floor under the cursor back toward the wall
    let reach = ll_sim::path::Reach::new(&world.level, from);
    let ground = ground_point(cam, size, cursor);
    let span = hit.at - ground;
    let steps = (span.length() / XRAY_STEP).ceil() as i32;
    let dir = span.normalize_or_zero();
    let cell = |p: Vec2| (p.x.floor() as i32, p.y.floor() as i32);
    for i in 0..steps {
        let p = ground + dir * (i as f32 * XRAY_STEP);
        let c = cell(p);
        if !reach.has(c) {
            continue;
        }
        // stepped back into the cell: a little further in, clear of the edge it came over
        let inner = p + dir * FRONT;
        let p = if i > 0 && cell(inner) == c { inner } else { p };
        return Some(WalkTarget {
            point: to_point(p),
            through: true,
        });
    }
    near
}

/// The step `walk_target` takes back along a ray through a wall, in cells.
const XRAY_STEP: f32 = 1.0 / 16.0;

/// A wall's height for `view_point`, in retail rows (the tallest wall image).
const WALL_ROWS: u32 = 48;
/// How far in front of a clicked wall face `view_point` puts the point: an eighth of a cell.
const FRONT: f32 = 0.125;

/// The camera ray through window pixel `cursor`: its points at the near and far planes.
fn cursor_ray(
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
) -> (ll_render::glam::Vec3, ll_render::glam::Vec3) {
    let inv = cam.view_proj(size.0, size.1).inverse();
    let (nx, ny) = (
        cursor.0 / size.0 as f32 * 2.0 - 1.0,
        1.0 - cursor.1 / size.1 as f32 * 2.0,
    );
    (
        inv.project_point3(ll_render::glam::Vec3::new(nx, ny, 0.0)),
        inv.project_point3(ll_render::glam::Vec3::new(nx, ny, 1.0)),
    )
}

/// What acting on an object means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Show the object's message (signs, plaques).
    Read(usize),
    /// Go through a transport (stairs, exit, teleporter, pit) to its destination.
    Travel { level: usize, at: Vec2 },
    /// Operate the object directly (lever, switch, door…), skipping its checks. Editor only,
    /// until the party gives orders.
    Operate(usize),
}

/// The command for using (`take` false) or taking (`take` true) object `i`: a sign is read
/// when used, a transport is taken, anything else is operated when used.
pub fn command_for(world: &World, i: usize, take: bool) -> Option<Command> {
    let o = world.level.objects.get(i)?;
    if !take && world.message(i).is_some() {
        return Some(Command::Read(i));
    }
    if o.beh.transport {
        let (level, x, y) = o.destination().filter(|_| take)?;
        return Some(Command::Travel {
            level,
            at: Vec2::new(x as f32 / CELL as f32, y as f32 / CELL as f32),
        });
    }
    (!take).then_some(Command::Operate(i))
}

/// The default command for a left click on object `i`: transports are taken, the rest used.
pub fn click_command(world: &World, i: usize) -> Option<Command> {
    let take = world.level.objects.get(i)?.beh.transport;
    command_for(world, i, take)
}

/// What a member's click on an object means with the game's normal cursor (retail's cursor
/// modes folded into one, interaction.md "From click to action"; design.md, Controls). The
/// front end turns each into the member's order (`World::order_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Show its message (signs, plaques).
    Read(usize),
    /// Attack the creature (`World::order_attack`).
    Attack(usize),
    /// Walk to the item and take it (`World::order_take`).
    Take(usize),
    /// Pull the lever or brick (`World::order_operate`).
    Operate(usize),
    /// Use the hand item on the lock, slot, fountain or altar (`World::order_use`).
    Use(usize),
    /// Drink at the fountain, or (in the examine cursor) eat or drink the food or flask on
    /// the floor (`World::order_examine`).
    Drink(usize),
}

/// The intent of member `m`'s click on object `i`. `holding`: the item (an object of the
/// current level) on the cursor, to be put into the hand first; then only a use is meant,
/// on what that item would do something with. Without it: read, attack, take, operate, use
/// the hand item (when the use would do something: `World::use_would_act`, so a casual
/// click never spends an altar on a sword in perfect condition), or drink, in that order.
/// Visibility isn't judged here: the picker (`pick_intent`) keeps to what `Sight` sees.
pub fn intent(world: &World, m: usize, i: usize, holding: Option<usize>) -> Option<Intent> {
    let o = world.level.objects.get(i)?;
    if o.gone || o.hidden {
        return None;
    }
    if let Some(item) = holding {
        return world.use_would_act(i, Some(item)).then_some(Intent::Use(i));
    }
    if world.message(i).is_some() {
        Some(Intent::Read(i))
    } else if o.attackable() {
        Some(Intent::Attack(i))
    } else if world.can_take(i) {
        Some(Intent::Take(i))
    } else if world.can_operate(i) {
        Some(Intent::Operate(i))
    } else if world.use_would_act(i, world.slot(m, ll_sim::items::HAND)) {
        Some(Intent::Use(i))
    } else if world.can_examine(i) && o.beh.uses.is_some() {
        Some(Intent::Drink(i))
    } else {
        None
    }
}

/// The object under window pixel `cursor` that member `m` has an intent for (see `intent`),
/// and that intent. Only an object `m` sees counts (`Sight::sees_object`): retail takes no
/// click off the visible cells.
pub fn pick_intent(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    m: usize,
    holding: Option<usize>,
) -> Option<Intent> {
    let sight = Sight::of(world, m);
    let i = pick_where(world, cam, size, cursor, |i, _| {
        sight.sees_object(world, i) && intent(world, m, i, holding).is_some()
    })?;
    intent(world, m, i, holding)
}

/// The intent of member `m`'s click on object `i` while a panel button forces cursor mode
/// `mode` (party.md, Commands and the leader; interaction.md, From click to action: the
/// pickers by mode). `holding`, the item on the cursor, is judged in the hand's place, as
/// in `intent`. Unlike the normal cursor, a forced mode offers what retail's picker accepts,
/// whether or not it would do anything (a key in a lock it doesn't fit): forcing is the
/// player's say. Except at an altar (D-O14): its single charge is offered only for what it
/// would restore (`World::use_would_act`), as by the normal cursor.
/// - take (3): an item is taken, a lever or brick pulled;
/// - attack/use (6): a creature is attacked; an altar that would restore the hand item, or
///   a lock, slot or fountain that takes the hand item (neither weapon nor spell item),
///   gets it used;
/// - examine (`$A`): a sign is read; a fountain, or food or a flask on the floor, examined;
/// - walk, formation, put/throw: no object; the click is a floor point (`floor_click`).
///
/// Visibility isn't judged here: the pickers (`pick_mode_intent`) keep to what `Sight` sees.
pub fn mode_intent(
    world: &World,
    m: usize,
    i: usize,
    mode: Mode,
    holding: Option<usize>,
) -> Option<Intent> {
    let o = world.level.objects.get(i)?;
    if o.gone || o.hidden || o.carried {
        return None;
    }
    let hand = holding.or_else(|| world.slot(m, ll_sim::items::HAND));
    match mode {
        Mode::Take if world.can_take(i) => Some(Intent::Take(i)),
        Mode::Take if world.can_operate(i) => Some(Intent::Operate(i)),
        Mode::AttackUse if o.attackable() => Some(Intent::Attack(i)),
        Mode::AttackUse
            if world.use_accepts(i, hand)
                && (o.beh.uses != Some(ll_sim::behaviour::UseOn::Altar)
                    || world.use_would_act(i, hand)) =>
        {
            Some(Intent::Use(i))
        }
        Mode::Examine if world.message(i).is_some() => Some(Intent::Read(i)),
        Mode::Examine if world.can_examine(i) => Some(Intent::Drink(i)),
        _ => None,
    }
}

/// The object under window pixel `cursor` that member `m` has an intent for in cursor mode
/// `mode` (see `mode_intent`), and that intent. Only an object `m` sees counts
/// (`Sight::sees_object`; every mode's handler tests the visible bit before its picker).
pub fn pick_mode_intent(
    world: &World,
    cam: &Camera,
    (size, cursor): ((u32, u32), (f32, f32)),
    m: usize,
    mode: Mode,
    holding: Option<usize>,
) -> Option<Intent> {
    let sight = Sight::of(world, m);
    let i = pick_where(world, cam, size, cursor, |i, _| {
        sight.sees_object(world, i) && mode_intent(world, m, i, mode, holding).is_some()
    })?;
    mode_intent(world, m, i, mode, holding)
}

impl Intent {
    /// The object it acts on.
    pub fn object(self) -> usize {
        match self {
            Intent::Read(i)
            | Intent::Attack(i)
            | Intent::Take(i)
            | Intent::Operate(i)
            | Intent::Use(i)
            | Intent::Drink(i) => i,
        }
    }
}

/// Keep the view's centre over the level proper: columns 1 to w−2, rows 0 to h−2 (the cells
/// around them are the edge ring, which the original draws but never lets anyone enter).
pub fn clamp_focus(cam: &mut Camera, world: &World) {
    let (w, h) = (world.level.width as f32, world.level.height as f32);
    cam.focus.x = cam.focus.x.clamp(1.0, (w - 1.0).max(1.0));
    cam.focus.y = cam.focus.y.clamp(0.0, (h - 1.0).max(0.0));
}

/// A move of the camera or of a walk, bound to keys (`CamKeys`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CamKey {
    Up,
    Down,
    Left,
    Right,
    TurnLeft,
    TurnRight,
    ZoomIn,
    ZoomOut,
}

/// The physical keys of each `CamKey` (in its order), up to two each. The game fills it
/// from the player's bindings; the default is the editor's (and the game's default).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CamKeys(pub [[Option<KeyCode>; 2]; 8]);

impl Default for CamKeys {
    fn default() -> Self {
        let k = |a, b: Option<KeyCode>| [Some(a), b];
        CamKeys([
            k(KeyCode::KeyW, Some(KeyCode::ArrowUp)),
            k(KeyCode::KeyS, Some(KeyCode::ArrowDown)),
            k(KeyCode::KeyA, Some(KeyCode::ArrowLeft)),
            k(KeyCode::KeyD, Some(KeyCode::ArrowRight)),
            k(KeyCode::KeyQ, None),
            k(KeyCode::KeyE, None),
            k(KeyCode::KeyZ, None),
            k(KeyCode::KeyX, None),
        ])
    }
}

impl CamKeys {
    /// Is a key of `k` among `held`?
    pub fn held(&self, k: CamKey, held: &HashSet<KeyCode>) -> bool {
        self.0[k as usize]
            .iter()
            .flatten()
            .any(|c| held.contains(c))
    }

    /// The direction on screen the held move keys point (x right, y down), unnormalized.
    fn screen_move(&self, held: &HashSet<KeyCode>) -> (f32, f32) {
        let k = |c| self.held(c, held) as i32 as f32;
        (
            k(CamKey::Right) - k(CamKey::Left),
            k(CamKey::Down) - k(CamKey::Up),
        )
    }
}

/// The free camera's keyboard controls (the keys `keys`; by default):
///   WASD / arrows   move the focus at a constant screen speed (`boost` ×3)
///   Q / E           rotate, skipping ±10° around the right angles
///   Z / X           zoom
#[derive(Default)]
pub struct CameraControl {
    pub held: HashSet<KeyCode>,
    /// The keys of the moves.
    pub keys: CamKeys,
    /// WASD / arrows move the focus (off when they walk a character instead).
    pub pan_keys: bool,
    /// Direction of the last rotation (−1 / +1); a release inside a forbidden zone keeps going.
    yaw_dir: f32,
    /// The game's view (`game_view`): a press of Q / E turns it a quarter, to the next of the
    /// four diagonal views (retail's and its three turns), easing there; held on past that, it
    /// turns on freely, never stopping where walls are parallel to the view (`forbidden_zone`);
    /// the zoom kept within `limit_zoom`. Off (the editor): free rotation and zoom.
    pub game_view: bool,
    /// A quarter turn under way (from, to, seconds in), and the Q / E state last frame (one
    /// turn per press).
    turn_to: Option<(f32, f32, f32)>,
    turn_was: i32,
}

impl CameraControl {
    pub fn new() -> Self {
        CameraControl {
            held: HashSet::new(),
            keys: CamKeys::default(),
            pan_keys: true,
            yaw_dir: 1.0,
            game_view: false,
            turn_to: None,
            turn_was: 0,
        }
    }

    /// The game view's turning (`game_view`): `turn` the Q / E state (−1, 0, +1), a quarter
    /// turn per press, from the quarter view the last turn aims at (or the nearest one),
    /// eased there over `dt` seconds.
    fn quarter_turn(&mut self, cam: &mut Camera, turn: i32, dt: f32) {
        if turn != 0 && turn != self.turn_was {
            // a press during a turn goes on from where the view is to one quarter past the
            // turn's end; from anywhere else, to the next quarter view that way
            let to = self.turn_to.map_or_else(
                || next_quarter(cam.yaw, turn as f32),
                |(_, to, _)| to + turn as f32 * std::f32::consts::FRAC_PI_2,
            );
            self.turn_to = Some((cam.yaw, to, 0.0));
        }
        self.turn_was = turn;
        if let Some((from, to, t)) = self.turn_to {
            let t = t + dt;
            if t >= TURN_TIME {
                cam.yaw = to;
                self.turn_to = None;
            } else {
                let u = t / TURN_TIME;
                cam.yaw = from + (to - from) * u * u * (3.0 - 2.0 * u);
                self.turn_to = Some((from, to, t));
            }
        }
    }

    /// The view's turning for a frame of `dt` seconds, `turn` the Q / E state (−1, 0, +1).
    fn turn_view(&mut self, cam: &mut Camera, turn: i32, dt: f32) {
        // The game's view: a press turns a quarter (eased); held on past it, the view turns on
        // freely as the editor's does (the user, 2026-12-26: with the floor's pictures for the
        // turned views, every angle looks right); released, it stays, or coasts out of a
        // forbidden zone. Every picture that changes with the view (the floor's, a pit's,
        // stairs') changes at an axis-aligned angle, inside a zone, so never while standing.
        if self.game_view {
            self.quarter_turn(cam, turn, dt);
        }
        let held = if self.game_view {
            // free turning once the press's quarter turn is done and the key still held
            if self.turn_to.is_none() {
                turn as f32
            } else {
                0.0
            }
        } else {
            turn as f32
        };
        if held != 0.0 {
            self.yaw_dir = held;
        }
        let in_zone = self.turn_to.is_none() && forbidden_zone(cam.yaw);
        if held != 0.0 || in_zone {
            let speed = if in_zone { 12.0 } else { 1.6 };
            cam.yaw += self.yaw_dir * speed * dt;
        }
    }

    /// The view's reset (R, `reset_view`), dropping a quarter turn under way.
    pub fn reset(&mut self, cam: &mut Camera) {
        self.turn_to = None;
        reset_view(cam);
    }

    pub fn press(&mut self, code: KeyCode) {
        self.held.insert(code);
    }

    pub fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    /// Advance the camera by `dt` seconds of held keys in a window `width` pixels wide.
    pub fn update(&mut self, cam: &mut Camera, world: &World, dt: f32, width: f32, boost: bool) {
        let held_now = |c| self.keys.held(c, &self.held);
        let turn = held_now(CamKey::TurnRight) as i32 - held_now(CamKey::TurnLeft) as i32;
        let zoom = (held_now(CamKey::ZoomIn), held_now(CamKey::ZoomOut));
        // about 1.5 window widths per second (a window is width / (zoom · S) cells across)
        let cells_across = width / (cam.zoom * S);
        let speed = 1.5 * cells_across * if boost { 3.0 } else { 1.0 } * dt;
        let (r, b) = (cam.right(), cam.back());
        let (sx, sy) = self.keys.screen_move(&self.held);
        let mv = Vec2::new(r.x, r.z) * sx + Vec2::new(b.x, b.z) * sy;
        if self.pan_keys {
            cam.focus += mv.normalize_or_zero() * speed;
        }
        // Q/E: free rotation, except near the four right angles (wall lines parallel to the
        // view), where the 4-facing imposters look wrong. Those zones are crossed quickly, and
        // a rotation released inside one coasts on until it is out.
        self.turn_view(cam, turn, dt);
        if zoom.0 {
            cam.zoom = (cam.zoom * (1.0 + 1.5 * dt)).min(MAX_ZOOM);
        }
        if zoom.1 {
            cam.zoom = (cam.zoom / (1.0 + 1.5 * dt)).max(MIN_ZOOM);
        }
        clamp_focus(cam, world);
    }
}

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 8.0;

/// A quarter turn's length, eased in and out (smoothstep).
const TURN_TIME: f32 = 0.3;

/// The next quarter view from `yaw` turning in direction `dir` (±1): the nearest one strictly
/// ahead (a view already at a quarter goes on to the next).
fn next_quarter(yaw: f32, dir: f32) -> f32 {
    let q = std::f32::consts::FRAC_PI_2;
    let k = (yaw - DEFAULT_YAW) / q;
    let n = if dir > 0.0 {
        (k + 1e-3).floor() + 1.0
    } else {
        (k - 1e-3).ceil() - 1.0
    };
    DEFAULT_YAW + n * q
}

/// The quarter view nearest `yaw`: retail's (`DEFAULT_YAW`) turned by a whole number of
/// right angles.
pub fn nearest_quarter(yaw: f32) -> f32 {
    let q = std::f32::consts::FRAC_PI_2;
    DEFAULT_YAW + ((yaw - DEFAULT_YAW) / q).round() * q
}

/// The game's view, in retail rows (original pixels) across the window's height: the nearest
/// zoom, the farthest and the default (R). Retail's whole screen is 200 rows; the farthest
/// sees well past it but never a whole map (a map's diamond is 1024 rows tall); the default
/// is zoom 2 at 720 rows (the user, 2026-12-19).
pub const VIEW_ROWS_NEAR: f32 = 90.0;
pub const VIEW_ROWS_FAR: f32 = 480.0;
pub const VIEW_ROWS_DEFAULT: f32 = 360.0;

/// The game's zoom kept between `VIEW_ROWS_NEAR` and `VIEW_ROWS_FAR` for a window `height`
/// pixels tall.
pub fn limit_zoom(cam: &mut Camera, height: f32) {
    let h = height.max(1.0);
    cam.zoom = cam.zoom.clamp(h / VIEW_ROWS_FAR, h / VIEW_ROWS_NEAR);
}

/// The game's default zoom for a window `height` pixels tall.
pub fn default_zoom(height: f32) -> f32 {
    height.max(1.0) / VIEW_ROWS_DEFAULT
}

/// Mouse wheel zoom by `lines` notches.
pub fn wheel_zoom(cam: &mut Camera, lines: f32) {
    cam.zoom = (cam.zoom * 1.15f32.powf(lines)).clamp(MIN_ZOOM, MAX_ZOOM);
}

/// The view's reset (R): original yaw, zoom 2.
pub fn reset_view(cam: &mut Camera) {
    cam.yaw = DEFAULT_YAW;
    cam.zoom = 2.0;
}

/// Half-width of the no-stop zone around each right angle (wall lines parallel to the view).
const FORBIDDEN_HALF_WIDTH: f32 = 10.0 * std::f32::consts::PI / 180.0;

/// Is the yaw within the forbidden zone around 0°/90°/180°/270°?
fn forbidden_zone(yaw: f32) -> bool {
    let q = std::f32::consts::FRAC_PI_2;
    let d = yaw - (yaw / q).round() * q;
    d.abs() < FORBIDDEN_HALF_WIDTH
}

/// The direction (0 north, clockwise, as `ll_sim::party::direction`) the held move keys
/// (`keys`; WASD / arrows by default) point on screen, in the world: up is away from the
/// viewer. None when none are held or they cancel out.
pub fn walk_direction(cam: &Camera, held: &HashSet<KeyCode>, keys: &CamKeys) -> Option<u8> {
    let (r, b) = (cam.right(), cam.back());
    let (sx, sy) = keys.screen_move(held);
    let mv = Vec2::new(r.x, r.z) * sx + Vec2::new(b.x, b.z) * sy;
    // round to the nearest of the 8 directions (the sector binning would favour clockwise)
    let a = mv.x.atan2(-mv.y); // 0 north, clockwise
    (mv.length() > 0.1)
        .then(|| ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as u8)
}

/// The floor point (in cells) under window pixel `cursor`.
pub fn ground_point(cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Vec2 {
    let (a, b) = cursor_ray(cam, size, cursor);
    let t = a.y / (a.y - b.y);
    let p = a + (b - a) * t;
    Vec2::new(p.x, p.z)
}

/// A camera that follows a subject (the controlled character) smoothly, every frame:
/// - a **deadzone**: the subject may move within `deadzone` cells of the view's target
///   without moving it, so the view isn't nailed to the character; past it the target is
///   dragged along;
/// - a **glide**: the camera's focus approaches the target exponentially (half the remaining
///   way every `halflife` seconds), fast at first and settling gently. A jump of the target
///   (another character, a teleport) is one long glide.
#[derive(Clone, Copy, Debug)]
pub struct CameraFollow {
    pub target: Vec2,
    pub deadzone: f32,
    pub halflife: f32,
    /// The edge panning's offset from the target (world units): the view looks at
    /// `target + pan`, kept so the subject stays inside the window's middle
    /// (`CameraFollow::keep`).
    pub pan: Vec2,
}

/// Edge panning (design.md, The game's view): the pointer within `EDGE_PX` window pixels of
/// an edge moves the view that way at `EDGE_SPEED` window heights a second; the subject (the
/// leader) always stays at least `KEEP` of the window's width and height from its edges, so
/// panning reaches only so far, and a leader walking toward an edge drags the view along.
pub const EDGE_PX: f32 = 6.0;
pub const EDGE_SPEED: f32 = 0.9;
pub const KEEP: f32 = 0.2;

/// The screen offset (window pixels, y down) of a ground displacement `d` (world units) in
/// `cam`'s view, and back.
fn to_screen(cam: &Camera, d: Vec2) -> Vec2 {
    let (r, b) = (cam.right(), cam.back());
    let k = cam.zoom * S;
    Vec2::new(
        (d.x * r.x + d.y * r.z) * k,
        (d.x * b.x + d.y * b.z) * k * PITCH.sin(),
    )
}

fn from_screen(cam: &Camera, s: Vec2) -> Vec2 {
    let (r, b) = (cam.right(), cam.back());
    let k = cam.zoom * S;
    let (u, v) = (s.x / k, s.y / (k * PITCH.sin()));
    // right and back are orthonormal on the ground
    Vec2::new(u * r.x + v * b.x, u * r.z + v * b.z)
}

/// The edge panning direction for a pointer at `p` in a window of `size`: −1, 0 or +1 on
/// each screen axis (x right, y down); none off the window.
pub fn edge_direction(p: (f32, f32), (w, h): (u32, u32)) -> Option<Vec2> {
    let (w, h) = (w as f32, h as f32);
    if p.0 < 0.0 || p.1 < 0.0 || p.0 >= w || p.1 >= h {
        return None;
    }
    let axis = |v: f32, len: f32| {
        if v < EDGE_PX {
            -1.0
        } else if v >= len - EDGE_PX {
            1.0
        } else {
            0.0
        }
    };
    let d = Vec2::new(axis(p.0, w), axis(p.1, h));
    (d != Vec2::ZERO).then_some(d)
}

impl CameraFollow {
    /// Following from `at`, with the defaults (a deadzone of 1.5 cells, a halflife of 0.12 s).
    pub fn new(at: Vec2) -> Self {
        CameraFollow {
            target: at,
            deadzone: 1.5,
            halflife: 0.12,
            pan: Vec2::ZERO,
        }
    }

    /// Pan the view `dt` seconds toward screen direction `dir` (an edge's, `edge_direction`)
    /// in a window `height` pixels tall.
    pub fn edge_pan(&mut self, cam: &Camera, dir: Vec2, height: f32, dt: f32) {
        let px = dir.normalize_or_zero() * EDGE_SPEED * height * dt;
        self.pan += from_screen(cam, px);
    }

    /// Keep the subject at `p` inside the window's middle (`KEEP` of its width and height
    /// from each edge) when the view looks at `target + pan`: the pan gives way.
    pub fn keep(&mut self, cam: &Camera, p: Vec2, (w, h): (u32, u32)) {
        let s = to_screen(cam, p - self.target - self.pan);
        let (hx, hy) = (w as f32 * (0.5 - KEEP), h as f32 * (0.5 - KEEP));
        let c = Vec2::new(s.x.clamp(-hx, hx), s.y.clamp(-hy, hy));
        if c != s {
            self.pan = p - self.target - from_screen(cam, c);
        }
    }

    /// Keep the subject at `p` within the deadzone of the target.
    pub fn track(&mut self, p: Vec2) {
        let d = p - self.target;
        let len = d.length();
        if len > self.deadzone {
            self.target += d * (1.0 - self.deadzone / len);
        }
    }

    /// Look at `p` (the view glides there).
    pub fn look_at(&mut self, p: Vec2) {
        self.target = p;
    }

    /// Move the camera's focus `dt` seconds of the way toward the target.
    pub fn update(&self, cam: &mut Camera, dt: f32) {
        let k = 1.0 - 0.5f32.powf(dt / self.halflife.max(1e-3));
        cam.focus += (self.target + self.pan - cam.focus) * k;
    }
}

#[cfg(test)]
mod follow_tests {
    use super::*;

    /// The edges give their directions (corners both); panning moves the view, never so far
    /// that the subject leaves the window's middle; screen and ground offsets convert back.
    #[test]
    fn edge_panning_keeps_the_subject_in_the_middle() {
        let size = (1280, 720);
        assert_eq!(
            edge_direction((2.0, 360.0), size),
            Some(Vec2::new(-1.0, 0.0))
        );
        assert_eq!(
            edge_direction((1279.0, 0.0), size),
            Some(Vec2::new(1.0, -1.0))
        );
        assert_eq!(edge_direction((640.0, 360.0), size), None);
        let mut cam = Camera::new();
        let d = Vec2::new(3.0, -1.0);
        assert!((from_screen(&cam, to_screen(&cam, d)) - d).length() < 1e-4);
        let mut f = CameraFollow::new(Vec2::ZERO);
        // a long pan right: the subject ends KEEP from the left edge
        for _ in 0..600 {
            f.edge_pan(&cam, Vec2::new(1.0, 0.0), 720.0, 1.0 / 60.0);
            f.keep(&cam, Vec2::ZERO, size);
        }
        let s = to_screen(&cam, -f.pan);
        assert!((s.x + 1280.0 * (0.5 - KEEP)).abs() < 0.5, "{s:?}");
        assert!(s.y.abs() < 0.5);
        f.update(&mut cam, 10.0);
        assert!(
            (cam.focus - f.pan).length() < 1e-3,
            "the view looks at target + pan"
        );
    }

    /// The game's view: a press of Q / E turns a quarter, held on past it the view turns on
    /// freely, released it never stays where walls are parallel to the view, and a tap from
    /// anywhere goes to the next quarter view that way.
    #[test]
    fn held_turns_on_and_taps_go_to_the_next_quarter() {
        use std::f32::consts::FRAC_PI_2;
        let mut c = CameraControl::new();
        c.game_view = true;
        let mut cam = Camera::new();
        for _ in 0..60 {
            c.turn_view(&mut cam, 1, 1.0 / 60.0);
        }
        assert!(
            cam.yaw > DEFAULT_YAW + FRAC_PI_2 + 0.5,
            "held past the quarter: turning on"
        );
        for _ in 0..60 {
            c.turn_view(&mut cam, 0, 1.0 / 60.0);
        }
        assert!(
            !forbidden_zone(cam.yaw),
            "never left where walls are parallel to the view"
        );
        let stopped = cam.yaw;
        // a tap from there: the next quarter view that way, not one past it
        let next = next_quarter(stopped, 1.0);
        assert!(next > stopped && next - stopped <= FRAC_PI_2 + 1e-4);
        assert_eq!(next_quarter(DEFAULT_YAW, 1.0), DEFAULT_YAW + FRAC_PI_2);
        assert_eq!(next_quarter(DEFAULT_YAW, -1.0), DEFAULT_YAW - FRAC_PI_2);
    }

    /// The game's view turns a quarter per press of Q / E, easing in about 0.3 s, from
    /// wherever it stands to the next quarter view; its zoom stays within the rows for the
    /// window's height.
    #[test]
    fn quarter_turns_and_zoom_limits() {
        use std::f32::consts::FRAC_PI_2;
        let mut c = CameraControl::new();
        c.game_view = true;
        let mut cam = Camera::new();
        let run = |c: &mut CameraControl, cam: &mut Camera, turn: i32, secs: f32| {
            for _ in 0..(secs * 60.0) as i32 {
                c.quarter_turn(cam, turn, 1.0 / 60.0);
            }
        };
        run(&mut c, &mut cam, 1, 0.4);
        assert_eq!(
            cam.yaw,
            DEFAULT_YAW + FRAC_PI_2,
            "one turn, settled, though held"
        );
        run(&mut c, &mut cam, 0, 0.1);
        // two quick presses of Q: two quarters back
        run(&mut c, &mut cam, -1, 0.05);
        run(&mut c, &mut cam, 0, 0.02);
        run(&mut c, &mut cam, -1, 0.05);
        run(&mut c, &mut cam, 0, 0.5);
        assert!(
            (cam.yaw - (DEFAULT_YAW - FRAC_PI_2)).abs() < 1e-6,
            "{}",
            cam.yaw
        );
        // from a free yaw, the next quarter view
        cam.yaw = DEFAULT_YAW + 0.3;
        run(&mut c, &mut cam, 1, 0.5);
        assert!((cam.yaw - (DEFAULT_YAW + FRAC_PI_2)).abs() < 1e-6);
        // zoom
        cam.zoom = 0.5;
        limit_zoom(&mut cam, 720.0);
        assert_eq!(cam.zoom, 720.0 / VIEW_ROWS_FAR);
        cam.zoom = 100.0;
        limit_zoom(&mut cam, 2160.0);
        assert_eq!(cam.zoom, 2160.0 / VIEW_ROWS_NEAR);
        assert_eq!(default_zoom(720.0), 2.0);
    }

    #[test]
    fn deadzone_and_glide() {
        let mut f = CameraFollow::new(Vec2::ZERO);
        f.track(Vec2::new(1.0, 0.0));
        assert_eq!(f.target, Vec2::ZERO, "inside the deadzone: the view stays");
        f.track(Vec2::new(3.0, 0.0));
        assert!(
            (f.target.x - 1.5).abs() < 1e-5,
            "dragged to keep it at the edge"
        );
        let mut cam = Camera::new();
        cam.focus = Vec2::ZERO;
        f.look_at(Vec2::new(10.0, 0.0));
        f.update(&mut cam, 0.12);
        assert!(
            (cam.focus.x - 5.0).abs() < 1e-3,
            "half the way in one halflife"
        );
        f.update(&mut cam, 0.12);
        assert!((cam.focus.x - 7.5).abs() < 1e-3);
    }
}
