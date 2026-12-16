//! Pathfinding (design.md, Pathfinding; D-C3): the party's walks find their way around walls,
//! furniture, visible pits and teleporters, other members and creatures, and react to what
//! changes on the way.

use ll_sim::{CELL, World};
use serde_json::json;

mod common;
use common::at;

/// Two rooms joined by a gap at the south end of the wall between them.
const TWO_ROOMS: &str = "
############
#....#.....#
#....#.....#
#....#.....#
#..........#
############
";

const ROOM: &str = "
############
#..........#
#..........#
#..........#
#..........#
############
";

fn pos(w: &World, m: usize) -> (i32, i32) {
    (w.party[m].body.x, w.party[m].body.y)
}

/// A walk to a point behind a wall goes round through the gap and arrives.
#[test]
fn around_a_wall() {
    let Some(mut w) = common::wizard_in(TWO_ROOMS, 2.5, 1.5) else {
        return;
    };
    w.order_walk(0, at(8.5), at(1.5));
    common::run_until(&mut w, 300, |w| w.party[0].target.is_none()).expect("ends");
    assert_eq!(pos(&w, 0), (at(8.5), at(1.5)));

    // without it, retail's straight walk stops at the wall
    let Some(mut w) = common::wizard_in(TWO_ROOMS, 2.5, 1.5) else {
        return;
    };
    w.pathfinding = false;
    w.order_walk(0, at(8.5), at(1.5));
    common::run_until(&mut w, 300, |w| w.party[0].target.is_none()).expect("ends");
    assert!(pos(&w, 0).0 < at(5.0));
}

/// The route preview: the member's position, the bends, the goal.
#[test]
fn preview() {
    let Some(w) = common::wizard_in(TWO_ROOMS, 2.5, 1.5) else {
        return;
    };
    let r = w.preview_route(0, at(8.5), at(1.5)).expect("a way");
    assert_eq!(r[0], pos(&w, 0));
    assert_eq!(*r.last().unwrap(), (at(8.5), at(1.5)));
    assert!(r.len() >= 3, "bends: {r:?}");
    let r = w.preview_route(0, at(3.5), at(3.5)).expect("a way");
    assert_eq!(r.len(), 2, "straight: {r:?}");
}

/// A visible pit in the way is gone around; a walk onto it falls in.
#[test]
fn around_a_pit_or_into_it() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    let pit = json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 1.5});
    w.place("tpit", at(5.5), at(2.5), pit.clone());
    w.order_walk(0, at(8.5), at(2.5));
    common::run_until(&mut w, 300, |w| {
        w.party[0].fall.is_some() || w.party[0].target.is_none()
    })
    .expect("ends");
    assert!(w.party[0].fall.is_none(), "went around");
    assert_eq!(pos(&w, 0), (at(8.5), at(2.5)));

    w.order_walk(0, at(5.5), at(2.5));
    common::run_until(&mut w, 300, |w| w.party[0].fall.is_some()).expect("falls in");
}

/// A hidden pit isn't avoided (no trap given away); one opening ahead is gone around.
#[test]
fn a_pit_opening_ahead() {
    let Some(mut w) = common::wizard_in(ROOM, 1.5, 2.5) else {
        return;
    };
    let pit = w.place(
        "tpit",
        at(6.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 1.5}),
    );
    w.level.objects[pit].hidden = true;
    w.order_walk(0, at(10.5), at(2.5));
    w.step();
    assert!(
        w.party[0]
            .route
            .as_ref()
            .is_some_and(|r| r.points.is_empty()),
        "straight over the hidden pit"
    );
    common::run_until(&mut w, 100, |w| w.party[0].body.x >= at(3.5)).unwrap();
    w.level.objects[pit].hidden = false;
    common::run_until(&mut w, 300, |w| {
        w.party[0].fall.is_some() || w.party[0].target.is_none()
    })
    .expect("ends");
    assert!(w.party[0].fall.is_none(), "went around");
    assert_eq!(pos(&w, 0), (at(10.5), at(2.5)));
}

/// The only way closing on the route (a door shutting): the walk stops at once.
#[test]
fn the_way_closing_stops_the_walk() {
    let Some(mut w) = common::wizard_in(TWO_ROOMS, 2.5, 1.5) else {
        return;
    };
    w.order_walk(0, at(8.5), at(1.5));
    common::run_until(&mut w, 10, |_| false);
    assert!(w.party[0].target.is_some());
    // close the gap: the west edge of cell (5, 4)
    let i = (4 * w.level.width + 5) as usize;
    w.level.tiles[i].block_west = true;
    w.step();
    assert!(w.party[0].target.is_none(), "stopped");
    assert!(pos(&w, 0).0 < at(5.0));
}

/// A take of an item behind a table walks round the table (O11 cancels it without
/// PATHFINDING: `items.rs` `a_blocked_take_is_cancelled`).
#[test]
fn a_take_goes_round_a_table() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    w.place("ttable", at(5.5), at(2.5), json!(null));
    let ration = w.place("tfood", at(8.5), at(2.5), json!({"charges": 50}));
    w.order_take(0, ration);
    common::run_order(&mut w, 0, 300);
    assert!(w.level.objects[ration].carried, "taken");
}

/// A member standing in the way is gone around (D-P10 with PATHFINDING).
#[test]
fn a_standing_member_is_gone_around() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 2.5) else {
        return;
    };
    // the wizard's companions pass through it; a mortal party doesn't
    let r = w.rules.rules().clone();
    let t = &r.party.template;
    w.party = vec![
        w.new_member(&t[0], 0, at(5.5), at(2.5)),
        w.new_member(&t[1], 0, at(8.5), at(2.5)),
    ];
    w.order_walk(1, at(2.5), at(2.5));
    common::run_until(&mut w, 300, |w| w.party[1].target.is_none()).expect("ends");
    assert_eq!(pos(&w, 1), (at(2.5), at(2.5)));
    assert_eq!(pos(&w, 0), (at(5.5), at(2.5)), "member 0 untouched");
}

/// Where an order would walk to, for the route preview: a take to the item's point, a put
/// to the floor point, a throw nowhere.
#[test]
fn walk_goals() {
    use ll_sim::items::Act;
    let Some(mut w) = common::kitted_wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    let food = w.place("tfood", at(8.5), at(2.5), json!({"charges": 50}));
    assert_eq!(w.walk_goal(0, Act::Take(food)), Some((at(8.5), at(2.5))));
    assert_eq!(
        w.walk_goal(0, Act::Put(at(6.5), at(3.5))),
        Some((at(6.5), at(3.5)))
    );
    assert_eq!(w.walk_goal(0, Act::Throw(at(6.5), at(3.5))), None);
}

/// A held direction into a wall: the member stands (no walk on the spot), and walks again
/// when the direction is free.
#[test]
fn a_held_direction_into_a_wall_stands() {
    let Some(mut w) = common::wizard_in(ROOM, 1.5, 2.5) else {
        return;
    };
    w.order_heading(0, Some(6)); // west, into the wall
    for _ in 0..10 {
        w.step();
    }
    assert!(w.party[0].stalled);
    assert_eq!(w.party[0].body.anim.script, 0, "standing");
    w.order_heading(0, Some(2)); // east, free
    for _ in 0..6 {
        w.step();
    }
    assert!(!w.party[0].stalled);
    assert_eq!(w.party[0].body.anim.script, 1, "walking");
}

/// Every walk the planner finds a way for gets there, on retail level 1: the planner and the
/// walk agree (each stretch is walkable as planned).
#[test]
fn level1_walks_arrive() {
    let Some(mut w) = common::wizard_on(0, 12.5, 17.5) else {
        return;
    };
    let start = pos(&w, 0);
    let mut rng = 0x1234_5678u32;
    let mut tried = 0;
    let mut arrived = 0;
    while tried < 40 {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let (cx, cy) = ((rng % 40) as i32, ((rng >> 8) % 40) as i32);
        let goal = (cx * CELL + 0x80, cy * CELL + 0x80);
        if w.free_spot_near(goal.0, goal.1) != Some(goal) {
            continue;
        }
        w.move_member_to(0, 0, start.0, start.1);
        if w.preview_route(0, goal.0, goal.1).is_none() {
            continue;
        }
        tried += 1;
        w.order_walk(0, goal.0, goal.1);
        if common::run_until(&mut w, 2000, |w| w.party[0].target.is_none()).is_none() {
            panic!(
                "from {start:?} to {goal:?} still walking at {:?}: {:?}",
                pos(&w, 0),
                w.party[0].route
            );
        }
        if pos(&w, 0) == goal {
            arrived += 1;
        } else {
            eprintln!("from {start:?} to {goal:?} stopped at {:?}", pos(&w, 0));
        }
    }
    // monsters wander into the way now and then
    assert!(arrived >= 36, "{arrived} of {tried} arrived");
}

/// Plans to every cell of level 1 from the start, timed (`cargo test --release -p ll-sim
/// --test path bench_plans -- --ignored --nocapture`).
#[test]
#[ignore]
fn bench_plans() {
    let Some(w) = common::wizard_on(0, 12.5, 17.5) else {
        return;
    };
    let t = std::time::Instant::now();
    let mut n = 0;
    let mut worst = std::time::Duration::ZERO;
    for cy in 0..w.level.height {
        for cx in 0..w.level.width {
            let s = std::time::Instant::now();
            if w.preview_route(0, cx * CELL + 0x80, cy * CELL + 0x80)
                .is_some()
            {
                n += 1;
            }
            worst = worst.max(s.elapsed());
        }
    }
    eprintln!(
        "{} plans ({n} found) in {:?}, worst {:?}, level {}x{}",
        w.level.width * w.level.height,
        t.elapsed(),
        worst,
        w.level.width,
        w.level.height
    );
}

/// A whole world tick on level 1 while the wizard walks a route, with PATHFINDING and
/// without (`cargo test --release -p ll-sim --test path bench_ticks -- --ignored
/// --nocapture`).
#[test]
#[ignore]
fn bench_ticks() {
    let Some(mut w) = common::wizard_on(0, 12.5, 17.5) else {
        return;
    };
    let start = pos(&w, 0);
    let goal = (21 * CELL + 0x80, 11 * CELL + 0x80);
    let (mut on, mut off) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for pf in [true, false] {
        w.pathfinding = pf;
        for _ in 0..50 {
            w.move_member_to(0, 0, start.0, start.1);
            w.order_walk(0, goal.0, goal.1);
            let t = std::time::Instant::now();
            for _ in 0..120 {
                w.step();
            }
            if pf {
                on += t.elapsed()
            } else {
                off += t.elapsed()
            }
        }
    }
    eprintln!("per tick: with {:?}, without {:?}", on / 6000, off / 6000);
}

/// A goal where the member's box would touch a wall (a click in the outer quarter of a cell
/// beside it, behind another wall) moves to the nearest point clear of walls: the walk finds
/// its way there and arrives, instead of failing to plan and stopping at the first wall.
#[test]
fn a_goal_against_a_wall_is_reached() {
    let Some(mut w) = common::wizard_in(TWO_ROOMS, 2.5, 1.5) else {
        return;
    };
    // cell (10, 1) in its north-east corner: x 0xE0 and y 0x10 touch its walls
    w.order_walk(0, at(10.875), at(1.0625));
    let goal = w.party[0].target.expect("walks");
    assert!(ll_sim::collision::wall_free(
        &w.level, goal.0, goal.1, 0x40, 0x40
    ));
    assert_eq!((goal.0 >> 8, goal.1 >> 8), (10, 1), "in the cell clicked");
    common::run_until(&mut w, 400, |w| w.party[0].target.is_none()).expect("ends");
    assert_eq!(pos(&w, 0), goal, "arrives");
}
