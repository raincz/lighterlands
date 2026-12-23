//! The wizard walking as a retail party member does (movement.md, Party members), over the
//! Shadowlands bake.

use ll_sim::{CELL, World, collision, data::GameData};
use std::sync::Arc;

mod common;
use common::data as data_of;

fn data() -> Option<Arc<GameData>> {
    data_of(ll_sim::Game::Shadowlands)
}

/// A spot on `level` with `cells` free cells to the east (walls and solid objects).
fn open_row(w: &World, cells: i32) -> (i32, i32) {
    for cy in 1..w.level.height - 1 {
        for cx in 1..w.level.width - cells - 1 {
            let (x, y) = (cx * CELL + 0x80, cy * CELL + 0x80);
            if (0..=cells * 8).all(|s| w.free_spot_near(x + s * 0x20, y) == Some((x + s * 0x20, y)))
            {
                return (x, y);
            }
        }
    }
    panic!("no open row");
}

/// retail-checks T8: a member takes 8 ticks per cell, plus one tick per 45° turn (a member
/// turns or steps, never both). The wizard starts facing south; east is two turns away.
#[test]
fn walks_eight_ticks_per_cell() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 0);
    let (x, y) = open_row(&w, 8);
    w.spawn_wizard(0, x, y);
    w.order_walk(0, x + 8 * CELL, y);
    let mut ticks = 0;
    while w.party[0].target.is_some() {
        w.step();
        ticks += 1;
        assert!(ticks < 200);
    }
    assert_eq!((w.party[0].body.x, w.party[0].body.y), (x + 8 * CELL, y));
    // 2 turns + 64 steps, then the arrival is noticed on the next tick
    assert_eq!(ticks, 2 + 64 + 1);
}

/// A step into a wall stops the walk (movement.md, When blocked); the box never enters it.
#[test]
fn stops_at_walls() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 2);
    let (x, y) = w.free_spot_near(20 * CELL, 20 * CELL).unwrap();
    w.spawn_wizard(2, x, y);
    // walk far east: it must stop at the first wall
    w.order_walk(0, x + 40 * CELL, y);
    for _ in 0..800 {
        w.step();
        let b = &w.party[0].body;
        assert!(collision::wall_free(&w.level, b.x, b.y, 0x40, 0x40));
    }
    assert!(w.party[0].target.is_none(), "stopped");
    assert!(w.party[0].body.x < x + 40 * CELL);
}

/// Bumping into stairs (movement.md, When blocked: Stairs): the member stands in them at
/// the stairs frame's spot (frame 3: + (0x70, 0x10)) and climbs, script `$0B` from the entry
/// for that frame (facing 6, a stand, then the climb down from the front, frames 48-53), and
/// the climb's end takes it to the destination, at its landing spot.
#[test]
fn stairs_change_level() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 0);
    let st = w.level.objects.iter().position(|o| o.id == 10029).unwrap();
    let (sx, sy) = (w.level.objects[st].x, w.level.objects[st].y);
    assert_eq!(w.level.objects[st].frame & 3, 3);
    let (dl, dx, dy) = w.level.objects[st].destination().unwrap();
    // start two cells south of the stairs and walk north into them
    let (x, y) = w.free_spot_near(sx, sy + 2 * CELL).unwrap();
    w.spawn_wizard(0, x, y);
    w.order_walk(0, sx, sy);
    let mut climbed = Vec::new();
    for _ in 0..100 {
        w.step();
        if w.level.index != 0 {
            break;
        }
        let m = &w.party[0];
        if m.climb.is_some() {
            assert_eq!(
                (m.body.x, m.body.y),
                (sx + 0x70, sy + 0x10),
                "in the stairs"
            );
            climbed.push(m.body.frame);
        }
    }
    assert_eq!(climbed, [2, 0, 48, 49, 50, 51, 52, 53], "the climb down");
    assert_eq!(w.level.index, dl);
    assert_eq!(w.party[0].level, dl);
    let b = &w.party[0].body;
    assert_eq!(
        (b.x >> 8, b.y >> 8),
        (dx >> 8, dy >> 8),
        "in the destination cell"
    );
    assert_eq!(
        (b.x & 0xff, b.y & 0xff),
        (0x40, 0x40),
        "member 0's landing spot"
    );
}

/// movement.md, Consequence for big monsters: a member's 0x40 box fits a one-cell corridor
/// when centred (it fits at xl 0x41..0xC0), so it walks straight through; two lattice steps
/// off the centre line towards the low-x wall (xl 0x40) its box touches that wall, which
/// counts as crossing it, so it stops at the corridor's mouth (retail's straight walk:
/// PATHFINDING off). With PATHFINDING the walk goes by the cell's centre and on through.
#[test]
fn one_cell_corridor() {
    let map = "
        #####
        #...#
        ##.##
        ##.##
        ##.##
        #...#
        #####";
    let Some(mut w) = common::wizard_in(map, 2.5, 5.5) else {
        return;
    };
    w.order_walk(0, 2 * CELL + 0x80, CELL + 0x80);
    common::run_until(&mut w, 200, |w| w.party[0].target.is_none()).unwrap();
    assert_eq!(
        w.party[0].body.y >> 8,
        1,
        "through the corridor into the far room"
    );

    for pathfinding in [false, true] {
        let Some(mut w) = common::wizard_in(map, 2.25, 5.5) else {
            return;
        };
        w.pathfinding = pathfinding;
        w.order_walk(0, 2 * CELL + 0x40, CELL + 0x80);
        common::run_until(&mut w, 200, |w| w.party[0].target.is_none()).unwrap();
        if pathfinding {
            let b = &w.party[0].body;
            assert_eq!(
                (b.x, b.y),
                (2 * CELL + 0x40, CELL + 0x80),
                "by the centre, through"
            );
        } else {
            assert_eq!(
                w.party[0].body.y >> 8,
                5,
                "xl 0x40 touches the corridor's west wall"
            );
        }
    }
}

/// The wizard's step size: twice retail's step walks a cell in 4 ticks; a step that doesn't
/// divide the distance ends exactly on the target (the last step is clamped).
#[test]
fn wizard_step_size() {
    let map = "
        ############
        #..........#
        ############";
    for (step, ticks) in [(0x40, 2 + 32 + 1), (0x26, 2 + 54 + 1)] {
        let Some(mut w) = common::wizard_in(map, 1.5, 1.5) else {
            return;
        };
        w.party[0].step = step;
        w.order_walk(0, 9 * CELL + 0x80, CELL + 0x80);
        let n = common::run_until(&mut w, 300, |w| w.party[0].target.is_none()).unwrap();
        assert_eq!(
            (w.party[0].body.x, w.party[0].body.y),
            (9 * CELL + 0x80, CELL + 0x80)
        );
        assert_eq!(n, ticks, "step {step:#x}");
    }
}

/// A held direction (keyboard walking) walks straight that way at any step size: no
/// lattice, no target (the old one-cell-ahead target, snapped to the 1/8-cell lattice,
/// skewed off-lattice walkers into the neighbouring direction). Each step moves `step` on
/// every axis the direction points along.
#[test]
fn held_direction_walks_straight_at_any_step() {
    let map = "
        ##########
        #........#
        #........#
        #........#
        #........#
        #........#
        ##########";
    for step in [0x20, 0x52, 0x66] {
        for dir in 0..8u8 {
            let Some(mut w) = common::wizard_in(map, 4.5, 3.5) else {
                return;
            };
            w.party[0].step = step;
            w.party[0].body.facing = dir;
            w.order_heading(0, Some(dir));
            let (x0, y0) = (w.party[0].body.x, w.party[0].body.y);
            w.step();
            w.step();
            let (dx, dy) = (w.party[0].body.x - x0, w.party[0].body.y - y0);
            let (sx, sy) = ll_sim::party::STEP[dir as usize];
            assert_eq!(
                (dx, dy),
                (2 * sx.signum() * step, 2 * sy.signum() * step),
                "step {step:#x} dir {dir}"
            );
        }
    }
}

/// A step longer than retail's goes in retail-sized parts, each tested: a wizard's long step
/// can't jump over a wall edge into the rock beyond (its box at the end of the step clear of
/// every edge, the old test passed it).
#[test]
fn long_step_does_not_jump_walls() {
    let map = "
        #####
        #.#.#
        #####";
    for step in [0x40, 0x60, 0x80] {
        let Some(mut w) = common::wizard_in(map, 3.25, 1.5) else {
            return;
        };
        w.party[0].step = step;
        w.party[0].body.facing = 6;
        for _ in 0..4 {
            w.order_heading(0, Some(6));
            w.step();
        }
        let b = &w.party[0].body;
        assert_eq!(b.x >> 8, 3, "step {step:#x}: still in its cell");
    }
}

/// Stairs taken while a direction is held: the member stands where it landed until the keys
/// come up (the client renews the held direction every frame); then they walk it again.
#[test]
fn held_direction_stops_at_the_landing() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 0);
    let st = w.level.objects.iter().position(|o| o.id == 10029).unwrap();
    let (sx, sy) = (w.level.objects[st].x, w.level.objects[st].y);
    let (dl, _, _) = w.level.objects[st].destination().unwrap();
    let (x, y) = w.free_spot_near(sx, sy + 2 * CELL).unwrap();
    w.spawn_wizard(0, x, y);
    w.party[0].body.facing = 0;
    for _ in 0..100 {
        w.order_heading(0, Some(0));
        w.step();
        if w.level.index != 0 {
            break;
        }
    }
    assert_eq!(w.level.index, dl);
    let landed = (w.party[0].body.x, w.party[0].body.y);
    for _ in 0..10 {
        w.order_heading(0, Some(4));
        w.step();
    }
    assert_eq!(
        (w.party[0].body.x, w.party[0].body.y),
        landed,
        "held keys ignored"
    );
    w.order_heading(0, None);
    for _ in 0..10 {
        w.order_heading(0, Some(4));
        w.step();
    }
    assert_ne!(
        (w.party[0].body.x, w.party[0].body.y),
        landed,
        "walks after a release"
    );
}

/// D-P12: the stairs from level 2 to 3 land in a cell against level 3's west wall, where
/// member 0's retail spot (0x40 from the west edge) has its box touching the wall, which
/// counts as crossing it. It lands on the nearest clear spot instead and walks along the
/// wall both ways.
#[test]
fn landing_clear_of_walls() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 1);
    let st = w.level.objects.iter().position(|o| o.id == 10089).unwrap();
    let (dl, dx, dy) = w.level.objects[st].destination().unwrap();
    let (x, y) = w
        .free_spot_near(w.level.objects[st].x, w.level.objects[st].y + CELL)
        .unwrap();
    w.spawn_wizard(1, x, y);
    w.move_member(0, dl, dx, dy);
    let b = &w.party[0].body;
    assert_eq!(
        (b.x >> 8, b.y >> 8),
        (dx >> 8, dy >> 8),
        "in the destination cell"
    );
    assert!(collision::wall_free(&w.level, b.x, b.y, 0x40, 0x40));
    for dir in [0u8, 4] {
        let (x0, y0) = (w.party[0].body.x, w.party[0].body.y);
        w.party[0].body.facing = dir;
        w.order_heading(0, Some(dir));
        w.step();
        w.order_heading(0, None);
        assert_ne!(
            (w.party[0].body.x, w.party[0].body.y),
            (x0, y0),
            "walks dir {dir}"
        );
    }
}

/// Sleep shows retail's pose (combat.md, Sleep: script `$13`): asleep at facing 0 in the
/// sleep frames (Shadowlands 101–102, collapsed; Shadoworlds 74, sitting), stepping every 35
/// ticks; woken it plays the rest of the script and stands, then walks again.
#[test]
fn sleep_pose_and_wake() {
    for (game, sleep_frames) in [
        (ll_sim::Game::Shadowlands, &[101u16, 102][..]),
        (ll_sim::Game::Shadoworlds, &[74][..]),
    ] {
        let Some(d) = common::data(game) else {
            continue;
        };
        let level = d.start_level;
        let mut w = World::new(d, level);
        let (x, y) = open_row(&w, 2);
        w.spawn_wizard(level, x, y);
        w.set_asleep(0, true);
        for _ in 0..80 {
            w.step();
            let b = &w.party[0].body;
            assert!(
                sleep_frames.contains(&b.frame),
                "{game:?}: frame {}",
                b.frame
            );
            assert_eq!(b.facing, 0, "{game:?}");
        }
        w.set_asleep(0, false);
        common::run_until(&mut w, 40, |w| !w.party[0].waking).expect("wakes");
        assert_eq!(w.party[0].body.frame, 0, "{game:?}: stands");
        w.order_walk(0, x + 2 * CELL, y);
        common::run_until(&mut w, 60, |w| w.party[0].body.x != x).expect("walks again");
    }
}
