//! A cast click's aim (`ll_input::cast_aim`, `view_point`): magic.md, The click. A click on a
//! wall face means the floor in front of the wall (`ui_wall_click`), and a click on a figure
//! means that figure.

#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use common::at;
use ll_input::{cast_aim, ground_point, view_point};
use ll_render::Camera;
use ll_render::glam::{Vec2, Vec3};
use ll_sim::magic::CastTarget;
use serde_json::json;

const SIZE: (u32, u32) = (1280, 800);

/// A 12×12 room with a rock block on row 5, columns 5–8: its south face (the north edge of
/// row 6) faces the viewer.
const ROOM: &str = "
............
............
............
............
............
.....####...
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

/// The room with drawn wall faces wherever movement is blocked (the synthetic level has only
/// the blocks).
fn faced(w: &mut ll_sim::World) {
    for t in &mut w.level.tiles {
        t.north = t.block_north.then_some(0);
        t.west = t.block_west.then_some(0);
    }
}

fn camera(focus: Vec2, cutaway: bool) -> Camera {
    let mut cam = Camera::new();
    cam.focus = focus;
    cam.cutaway = cutaway;
    cam
}

/// A click on the face of a wall picks a point just in front of it, in the cell on the
/// viewer's side; the plain floor point lies behind the wall, inside the rock. Away from walls
/// the two agree. A wall the cutaway hides isn't clicked.
#[test]
fn a_wall_face_means_the_floor_in_front() {
    let Some(mut w) = common::wizard_in(ROOM, 1.5, 10.5) else {
        return;
    };
    faced(&mut w);
    let cam = camera(Vec2::new(3.0, 9.0), false);
    let c = pixel(&cam, Vec3::new(6.5, 0.6, 6.0));
    let floor = ground_point(&cam, SIZE, c);
    assert!(floor.y < 6.0, "the floor point is behind the wall: {floor}");
    let p = view_point(&w, &cam, SIZE, c);
    assert_eq!((p.x.floor(), p.y.floor()), (6.0, 6.0), "in front: {p}");
    assert!((p.y - 6.125).abs() < 1e-3, "an eighth of a cell out: {p}");
    // the open floor
    let c = pixel(&cam, Vec3::new(3.5, 0.0, 8.5));
    assert!((view_point(&w, &cam, SIZE, c) - Vec2::new(3.5, 8.5)).length() < 1e-3);
    // the same wall, cut away with the view's focus (the cut's cell) just behind it
    let cam = camera(Vec2::new(6.5, 5.0), true);
    assert!(ll_render::cut::CutMask::of(&w, &cam).north(6, 6));
    let c = pixel(&cam, Vec3::new(6.5, 0.6, 6.0));
    let p = view_point(&w, &cam, SIZE, c);
    assert_eq!(p, ground_point(&cam, SIZE, c));
}

/// A click on a creature's figure aims at the creature, at its own position; one on the
/// wizard's figure at the wizard; one on bare floor at the floor point, with what
/// `cast_target_at` finds there.
#[test]
fn a_figure_is_the_target() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 9.5) else {
        return;
    };
    let p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    let m = w.place("monster5", at(4.5), at(8.5), p);
    let cam = camera(Vec2::new(3.0, 9.0), false);
    let (mx, my) = (w.level.objects[m].x, w.level.objects[m].y);
    // the middle of its figure, half a cell above the floor
    let c = pixel(&cam, Vec3::new(4.5, 0.5, 8.5));
    let aim = cast_aim(&w, &cam, SIZE, c, 0);
    assert_eq!(aim.target, Some(CastTarget::Object(m)));
    assert_eq!(aim.point, (mx, my), "its own position");
    assert!(aim.on_figure);
    let c = pixel(&cam, Vec3::new(2.5, 0.5, 9.5));
    let aim = cast_aim(&w, &cam, SIZE, c, 0);
    assert_eq!(aim.target, Some(CastTarget::Member(0)));
    assert!(aim.on_figure);
    let c = pixel(&cam, Vec3::new(2.5, 0.0, 6.5));
    let aim = cast_aim(&w, &cam, SIZE, c, 0);
    assert_eq!((aim.target, aim.on_figure), (None, false));
    let near = |(x, y): (i32, i32), (u, v): (i32, i32)| (x - u).abs() <= 1 && (y - v).abs() <= 1;
    assert!(near(aim.point, (at(2.5), at(6.5))), "{:?}", aim.point);
}
