//! A world click must land on a cell the leader sees (`ll_input::Sight`; interaction.md, From
//! click to action: every cursor mode's handler tests map_slots bit 7 first), and a click on
//! a wall face means the floor in front of it (`ui_wall_click`), which a walk or a put
//! refuses (`ui_mode_walk` `$B03E`; `$B50A`–`$B51A`).

#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use common::at;
use ll_input::{FloorClick, Intent, Sight, floor_click, pick_mode_intent, view_pick};
use ll_render::Camera;
use ll_render::glam::{Vec2, Vec3};
use ll_sim::panel::Mode;
use serde_json::json;

const SIZE: (u32, u32) = (1280, 800);

/// A 12×12 room cut in two by a wall of rock along row 5 (the wizard's side is south of it),
/// its south face (the north edge of row 6) facing the viewer.
const ROOM: &str = "
............
............
............
............
............
############
............
............
............
............
............
............
";

/// The window pixel where the camera draws world point (x, height, z).
fn pixel(cam: &Camera, p: Vec3) -> (f32, f32) {
    let q = cam.view_proj(SIZE.0, SIZE.1).project_point3(p);
    (
        (q.x + 1.0) * 0.5 * SIZE.0 as f32,
        (1.0 - q.y) * 0.5 * SIZE.1 as f32,
    )
}

/// Drawn wall faces wherever movement is blocked (the synthetic level has only the blocks).
fn faced(w: &mut ll_sim::World) {
    for t in &mut w.level.tiles {
        t.north = t.block_north.then_some(0);
        t.west = t.block_west.then_some(0);
    }
}

fn camera(focus: Vec2) -> Camera {
    let mut cam = Camera::new();
    cam.focus = focus;
    cam.cutaway = false;
    cam
}

/// Floor beyond the wall, or more than 12 cells away, isn't seen: no click goes there (walk,
/// put, throw, attack/use alike: `Sight::floor` is their one gate). Seen floor is taken: in
/// line of sight within 12 cells (D-C37; retail's visible cells reach 6).
#[test]
fn only_visible_floor_is_clicked() {
    let Some(w) = common::wizard_in(ROOM, 5.5, 8.5) else {
        return;
    };
    let sight = Sight::of(&w, 0);
    let seen = sight.floor(Vec2::new(3.5, 9.5), false);
    assert_eq!(
        seen,
        Some(FloorClick {
            point: (at(3.5), at(9.5)),
            wall: false
        })
    );
    assert!(seen.is_some_and(|f| f.walks() && f.puts()));
    assert_eq!(
        sight.floor(Vec2::new(5.5, 3.5), false),
        None,
        "behind the wall"
    );
    let Some(w) = common::wizard_in(&"................\n".repeat(16), 0.5, 0.5) else {
        return;
    };
    let sight = Sight::of(&w, 0);
    assert!(sight.floor(Vec2::new(6.5, 0.5), false).is_some(), "6 cells");
    assert!(
        sight.floor(Vec2::new(12.5, 0.5), false).is_some(),
        "12 cells"
    );
    assert!(
        sight.floor(Vec2::new(12.5, 12.5), false).is_some(),
        "12 diagonal"
    );
    assert_eq!(sight.floor(Vec2::new(13.5, 0.5), false), None, "13 cells");
    assert_eq!(
        sight.floor(Vec2::new(-0.5, 0.5), false),
        None,
        "off the map"
    );
}

/// A click on the wall's face is the floor just in front of it, a seen cell: taken, but
/// neither a walk nor a put goes there (the attack/use cursor walks up to it; a throw flies
/// at it). Bare floor is no wall click.
#[test]
fn a_wall_face_is_no_walk() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 8.5) else {
        return;
    };
    faced(&mut w);
    let cam = camera(Vec2::new(5.5, 8.5));
    let sight = Sight::of(&w, 0);
    let c = pixel(&cam, Vec3::new(6.5, 0.6, 6.0));
    let (p, wall) = view_pick(&w, &cam, SIZE, c);
    assert!(wall, "on the face");
    assert_eq!((p.x.floor(), p.y.floor()), (6.0, 6.0), "in front: {p}");
    let f = floor_click(&w, &cam, SIZE, c, &sight).expect("a seen cell");
    assert!(f.wall && !f.walks() && !f.puts());
    let c = pixel(&cam, Vec3::new(4.5, 0.0, 9.5));
    let f = floor_click(&w, &cam, SIZE, c, &sight).expect("a seen cell");
    assert!(!f.wall && f.walks());
}

/// The examine cursor takes only food it sees: the loaf beyond the wall is drawn but can't
/// be clicked; the one in sight can.
#[test]
fn examine_only_what_is_seen() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 8.5) else {
        return;
    };
    let near = w.place("tfood", at(3.5), at(9.5), json!({}));
    let far = w.place("tfood", at(3.5), at(3.5), json!({}));
    // the camera looks from the south over the wall, the far loaf in plain view
    let cam = camera(Vec2::new(4.0, 6.0));
    let pick = |x: f32, y: f32| {
        let c = pixel(&cam, Vec3::new(x, 0.1, y));
        pick_mode_intent(&w, &cam, (SIZE, c), 0, Mode::Examine, None)
    };
    assert_eq!(pick(3.5, 9.5), Some(Intent::Drink(near)));
    assert_eq!(pick(3.5, 3.5), None, "beyond the wall");
    let c = pixel(&cam, Vec3::new(3.5, 0.1, 3.5));
    assert_eq!(
        ll_input::pick_any(&w, &cam, SIZE, c),
        Some(far),
        "under the pointer"
    );
    assert!(ll_input::mode_intent(&w, 0, far, Mode::Examine, None).is_some());
}

/// A walk goes anywhere on the map (D-C11, the user's call): floor out of sight, behind a
/// wall or far away, dark or lit. Off the map nothing.
#[test]
fn walks_go_anywhere_on_the_map() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 8.5) else {
        return;
    };
    faced(&mut w);
    let cam = camera(Vec2::new(5.5, 8.5));
    // floor south-east, in no wall's way
    let far = pixel(&cam, Vec3::new(10.5, 0.0, 11.5));
    let walk = ll_input::walk_click(&w, &cam, SIZE, far, 0).expect("far floor walks");
    assert_eq!(walk.0.div_euclid(ll_sim::CELL), 10);
    assert_eq!(walk.1.div_euclid(ll_sim::CELL), 11);
    // floor the leader doesn't see (behind the wall row, cutaway off: the click lands on
    // the wall face, i.e. the floor in front of it) still walks
    let behind = pixel(&cam, Vec3::new(5.5, 0.0, 3.5));
    assert!(ll_input::walk_click(&w, &cam, SIZE, behind, 0).is_some());
    // off the map: nothing
    let off = pixel(&cam, Vec3::new(30.5, 0.0, 30.5));
    assert_eq!(ll_input::walk_click(&w, &cam, SIZE, off, 0), None);
}
