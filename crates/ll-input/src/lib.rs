//! Input to commands, shared by the game and the editor so that both drive the same world
//! with the same controls: the cursor picker, the camera controls, and what a click on an
//! object means.

use ll_render::glam::Vec2;
use ll_render::winit::keyboard::KeyCode;
use ll_render::{Camera, DEFAULT_YAW, PITCH, S};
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
    let (w, h) = size;
    let vp = cam.view_proj(w, h);
    let px_per_unit = S * PITCH.cos();
    let mut best: Option<(usize, f32)> = None;
    for (i, o) in world.level.objects.iter().enumerate() {
        let shown = !(o.hidden || o.invisible || o.carried) || cam.show_hidden;
        if !shown || o.gone || !keep(i, o) {
            continue;
        }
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
            o.x as f32 / CELL as f32,
            mid,
            o.y as f32 / CELL as f32,
        ));
        let (sx, sy) = ((p.x + 1.0) * 0.5 * w as f32, (1.0 - p.y) * 0.5 * h as f32);
        let d = (sx - cursor.0).hypot(sy - cursor.1);
        // `<=`: a tie goes to the later object (retail's scan from the end)
        if d < 18.0 * cam.zoom && best.is_none_or(|(_, bd)| d <= bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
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
/// and that intent.
pub fn pick_intent(
    world: &World,
    cam: &Camera,
    size: (u32, u32),
    cursor: (f32, f32),
    m: usize,
    holding: Option<usize>,
) -> Option<Intent> {
    let i = pick_where(world, cam, size, cursor, |i, _| {
        intent(world, m, i, holding).is_some()
    })?;
    intent(world, m, i, holding)
}

/// The intent of member `m`'s click on object `i` while a panel button forces cursor mode
/// `mode` (party.md, Commands and the leader; interaction.md, From click to action: the
/// pickers by mode). `holding`, the item on the cursor, is judged in the hand's place, as
/// in `intent`. Unlike the normal cursor, a forced mode offers what retail's picker accepts,
/// whether or not it would do anything (a use on an altar with a sword in perfect condition):
/// forcing is the player's say.
/// - take (3): an item is taken, a lever or brick pulled;
/// - attack/use (6): a creature is attacked; an altar, or a lock, slot or fountain that
///   takes the hand item (neither weapon nor spell item), gets it used;
/// - examine (`$A`): a sign is read; a fountain, or food or a flask on the floor, examined;
/// - walk, formation, put/throw: no object; the click is a floor point.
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
        Mode::AttackUse if world.use_accepts(i, hand) => Some(Intent::Use(i)),
        Mode::Examine if world.message(i).is_some() => Some(Intent::Read(i)),
        Mode::Examine if world.can_examine(i) => Some(Intent::Drink(i)),
        _ => None,
    }
}

/// The object under window pixel `cursor` that member `m` has an intent for in cursor mode
/// `mode` (see `mode_intent`), and that intent.
pub fn pick_mode_intent(
    world: &World,
    cam: &Camera,
    (size, cursor): ((u32, u32), (f32, f32)),
    m: usize,
    mode: Mode,
    holding: Option<usize>,
) -> Option<Intent> {
    let i = pick_where(world, cam, size, cursor, |i, _| {
        mode_intent(world, m, i, mode, holding).is_some()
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

/// The free camera's keyboard controls:
///   WASD / arrows   move the focus at a constant screen speed (`boost` ×3)
///   Q / E           rotate, skipping ±10° around the right angles
///   Z / X           zoom
#[derive(Default)]
pub struct CameraControl {
    pub held: HashSet<KeyCode>,
    /// WASD / arrows move the focus (off when they walk a character instead).
    pub pan_keys: bool,
    /// Direction of the last rotation (−1 / +1); a release inside a forbidden zone keeps going.
    yaw_dir: f32,
}

impl CameraControl {
    pub fn new() -> Self {
        CameraControl {
            held: HashSet::new(),
            pan_keys: true,
            yaw_dir: 1.0,
        }
    }

    pub fn press(&mut self, code: KeyCode) {
        self.held.insert(code);
    }

    pub fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    /// Advance the camera by `dt` seconds of held keys in a window `width` pixels wide.
    pub fn update(&mut self, cam: &mut Camera, world: &World, dt: f32, width: f32, boost: bool) {
        let k = |c| self.held.contains(&c);
        // about 1.5 window widths per second (a window is width / (zoom · S) cells across)
        let cells_across = width / (cam.zoom * S);
        let speed = 1.5 * cells_across * if boost { 3.0 } else { 1.0 } * dt;
        let (r, b) = (cam.right(), cam.back());
        let mut mv = Vec2::ZERO;
        if k(KeyCode::KeyW) || k(KeyCode::ArrowUp) {
            mv -= Vec2::new(b.x, b.z);
        }
        if k(KeyCode::KeyS) || k(KeyCode::ArrowDown) {
            mv += Vec2::new(b.x, b.z);
        }
        if k(KeyCode::KeyA) || k(KeyCode::ArrowLeft) {
            mv -= Vec2::new(r.x, r.z);
        }
        if k(KeyCode::KeyD) || k(KeyCode::ArrowRight) {
            mv += Vec2::new(r.x, r.z);
        }
        if self.pan_keys {
            cam.focus += mv.normalize_or_zero() * speed;
        }
        // Q/E: free rotation, except near the four right angles (wall lines parallel to the
        // view), where the 4-facing imposters look wrong. Those zones are crossed quickly, and
        // a rotation released inside one coasts on until it is out.
        let held = (k(KeyCode::KeyE) as i32 - k(KeyCode::KeyQ) as i32) as f32;
        if held != 0.0 {
            self.yaw_dir = held;
        }
        let in_zone = forbidden_zone(cam.yaw);
        if held != 0.0 || in_zone {
            let speed = if in_zone { 12.0 } else { 1.6 };
            cam.yaw += self.yaw_dir * speed * dt;
        }
        if k(KeyCode::KeyZ) {
            cam.zoom = (cam.zoom * (1.0 + 1.5 * dt)).min(MAX_ZOOM);
        }
        if k(KeyCode::KeyX) {
            cam.zoom = (cam.zoom / (1.0 + 1.5 * dt)).max(MIN_ZOOM);
        }
        clamp_focus(cam, world);
    }
}

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 8.0;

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

/// The direction (0 north, clockwise, as `ll_sim::party::direction`) the held WASD / arrow
/// keys point on screen, in the world: up is away from the viewer. None when none are held
/// or they cancel out.
pub fn walk_direction(cam: &Camera, held: &HashSet<KeyCode>) -> Option<u8> {
    let k = |a, b| held.contains(&a) || held.contains(&b);
    let (r, b) = (cam.right(), cam.back());
    let mut mv = Vec2::ZERO;
    if k(KeyCode::KeyW, KeyCode::ArrowUp) {
        mv -= Vec2::new(b.x, b.z);
    }
    if k(KeyCode::KeyS, KeyCode::ArrowDown) {
        mv += Vec2::new(b.x, b.z);
    }
    if k(KeyCode::KeyA, KeyCode::ArrowLeft) {
        mv -= Vec2::new(r.x, r.z);
    }
    if k(KeyCode::KeyD, KeyCode::ArrowRight) {
        mv += Vec2::new(r.x, r.z);
    }
    // round to the nearest of the 8 directions (the sector binning would favour clockwise)
    let a = mv.x.atan2(-mv.y); // 0 north, clockwise
    (mv.length() > 0.1)
        .then(|| ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as u8)
}

/// The floor point (in cells) under window pixel `cursor`.
pub fn ground_point(cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Vec2 {
    let inv = cam.view_proj(size.0, size.1).inverse();
    let (nx, ny) = (
        cursor.0 / size.0 as f32 * 2.0 - 1.0,
        1.0 - cursor.1 / size.1 as f32 * 2.0,
    );
    let a = inv.project_point3(ll_render::glam::Vec3::new(nx, ny, 0.0));
    let b = inv.project_point3(ll_render::glam::Vec3::new(nx, ny, 1.0));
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
}

impl CameraFollow {
    /// Following from `at`, with the defaults (a deadzone of 1.5 cells, a halflife of 0.12 s).
    pub fn new(at: Vec2) -> Self {
        CameraFollow {
            target: at,
            deadzone: 1.5,
            halflife: 0.12,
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
        cam.focus += (self.target - cam.focus) * k;
    }
}

#[cfg(test)]
mod follow_tests {
    use super::*;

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
