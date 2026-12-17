//! A walk click through a wall (`ll_input::walk_target`; design.md, Walking through walls):
//! on the face of a wall the walker stands beyond, the walk goes to the floor under the
//! cursor as if the wall weren't there, stepping back toward the camera out of rock and
//! places walled off; on the face of a wall the walker stands in front of, to the floor in
//! front of it as before, so a stray click never sends it round the wall.

#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use ll_input::{WalkTarget, ground_point, walk_target};
use ll_render::Camera;
use ll_render::glam::{Vec2, Vec3};
use ll_sim::CELL;

const SIZE: (u32, u32) = (1280, 800);

/// A rock wall along row 5, its south face (the north edge of row 6) toward the default
/// view's camera (+y/−x); north of it rock in the north-east, and a closed pocket at (6, 3).
const MAP: &str = "
..........######
..........######
......#...######
.....#.#..######
......#.........
################
................
................
................
................
................
................
";

/// The window pixel where the camera draws world point (x, height, z).
fn pixel(cam: &Camera, p: Vec3) -> (f32, f32) {
    let q = cam.view_proj(SIZE.0, SIZE.1).project_point3(p);
    (
        (q.x + 1.0) * 0.5 * SIZE.0 as f32,
        (1.0 - q.y) * 0.5 * SIZE.1 as f32,
    )
}

/// The wizard at (x, y) in cells on `MAP`, walls drawn wherever movement is blocked; the
/// default view over it, without the cutaway (the side test doesn't need the cut).
fn setup(x: f32, y: f32) -> Option<(ll_sim::World, Camera)> {
    let mut w = common::wizard_in(MAP, x, y)?;
    for t in &mut w.level.tiles {
        t.north = t.block_north.then_some(0);
        t.west = t.block_west.then_some(0);
    }
    let mut cam = Camera::new();
    cam.focus = Vec2::new(6.0, 6.0);
    cam.cutaway = false;
    Some((w, cam))
}

/// The pointer high on the wall's south face, at column `x`.
fn on_face(cam: &Camera, x: f32) -> (f32, f32) {
    pixel(cam, Vec3::new(x, 0.9 * ll_render::wall_height(48), 6.0))
}

fn cell(t: WalkTarget) -> (i32, i32) {
    (t.point.0.div_euclid(CELL), t.point.1.div_euclid(CELL))
}

/// The wizard beyond the wall: the walk goes to the floor under the cursor, behind it.
#[test]
fn beyond_the_wall_the_walk_goes_through() {
    let Some((w, cam)) = setup(2.5, 2.5) else {
        return;
    };
    let c = on_face(&cam, 1.5);
    let t = walk_target(&w, &cam, SIZE, c, 0).expect("a walk");
    let g = ground_point(&cam, SIZE, c);
    assert!(t.through, "{t:?}");
    assert_eq!(cell(t), (g.x.floor() as i32, g.y.floor() as i32));
    assert!(cell(t).1 < 5, "behind the wall: {t:?}");
}

/// The wizard in front of the wall (walking along its face): the floor in front of the
/// face, never round the wall.
#[test]
fn in_front_of_the_wall_the_walk_stays() {
    let Some((w, cam)) = setup(2.5, 8.5) else {
        return;
    };
    let t = walk_target(&w, &cam, SIZE, on_face(&cam, 3.5), 0).expect("a walk");
    assert!(!t.through);
    assert_eq!(cell(t).1, 6, "in front of the face: {t:?}");
}

/// Rock under the cursor: back along the ray to the first floor the wizard can get to.
#[test]
fn rock_steps_back_to_floor() {
    let Some((w, cam)) = setup(2.5, 2.5) else {
        return;
    };
    let c = on_face(&cam, 8.5);
    let g = ground_point(&cam, SIZE, c);
    assert!(g.x >= 10.0 && g.y < 4.0, "the cursor over the rock: {g}");
    let t = walk_target(&w, &cam, SIZE, c, 0).expect("a walk");
    assert!(t.through);
    assert_eq!(cell(t).1, 4, "the floor row in front of the rock: {t:?}");
    let tile = w.level.tile(cell(t).0, cell(t).1).unwrap();
    assert!(tile.floor.is_some());
}

/// A pocket of floor the wizard can't get to is passed over too.
#[test]
fn a_walled_off_cell_is_skipped() {
    let Some((w, cam)) = setup(2.5, 2.5) else {
        return;
    };
    // the pointer whose floor point lies in the pocket at (6, 3)
    let c = (0..400)
        .map(|i| on_face(&cam, 2.0 + i as f32 * 0.01))
        .find(|&c| {
            let g = ground_point(&cam, SIZE, c);
            (g.x.floor() as i32, g.y.floor() as i32) == (6, 3)
        })
        .expect("a pointer over the pocket");
    let t = walk_target(&w, &cam, SIZE, c, 0).expect("a walk");
    assert!(t.through);
    assert_ne!(cell(t), (6, 3), "not into the pocket");
    assert_eq!(cell(t).1, 4, "the floor before the pocket's rock: {t:?}");
}

/// The default cutaway takes the wall down near the wizard, so the click lands on the floor
/// beyond as it always did; further off, the wall stands and the click goes through.
#[test]
fn a_cut_wall_is_floor_anyway() {
    let Some((w, mut cam)) = setup(2.5, 2.5) else {
        return;
    };
    cam.cutaway = true;
    cam.cut_from = Some((2, 2));
    let near = walk_target(&w, &cam, SIZE, on_face(&cam, 1.5), 0).expect("a walk");
    assert!(
        !near.through && cell(near).1 < 5,
        "cut: the floor beyond: {near:?}"
    );
    let far = walk_target(&w, &cam, SIZE, on_face(&cam, 9.5), 0).expect("a walk");
    assert!(far.through && cell(far).1 < 5, "standing: through: {far:?}");
}
