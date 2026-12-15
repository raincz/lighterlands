//! Pits, teleporters and weight plates reacting to touch (movement.md, Pits, teleporters,
//! floor switches; interaction.md, Teleporters), with the wizard walking onto them.

use ll_sim::{CELL, World};
use serde_json::json;

mod common;

fn at(c: f32) -> i32 {
    (c * CELL as f32) as i32
}

const ROOM: &str = "
################
#..............#
#..............#
#..............#
#..............#
################
";

/// interaction.md, Teleporters: the wizard walking onto a shown teleporter marks it; the
/// teleporter catches it (frozen, its walk on hold) and sends it the tick after, to member
/// 0's landing spot in the destination cell, hidden for a 22-tick transit on the same level.
#[test]
fn wizard_walks_onto_a_teleporter() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    w.pathfinding = false; // retail's straight walk, onto it
    let tele = w.place(
        "ttele",
        at(5.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 3.5}),
    );
    w.order_walk(0, at(8.5), at(2.5));
    // caught: the first tick its box overlaps the teleporter's (0x40 + 0x40, strict)
    let caught = common::run_until(&mut w, 100, |w| w.party[0].body.frozen).expect("caught");
    let b = &w.party[0].body;
    assert_eq!(b.x, at(5.5) - 0x60, "first lattice point inside 0x80");
    assert!(b.tele_mark && w.level.objects[tele].touched);
    w.step();
    let b = &w.party[0].body;
    assert_eq!(
        (b.x, b.y),
        (12 * CELL + 0x40, 3 * CELL + 0x40),
        "sent the next tick"
    );
    assert!(
        b.invisible && w.party[0].target.is_none(),
        "in transit, walk cancelled"
    );
    let n = common::run_until(&mut w, 40, |w| !w.party[0].body.invisible).unwrap();
    assert_eq!(n, 21, "shown again when the transit reaches 2");
    assert!(caught > 0);
    // and it can walk again
    w.order_walk(0, at(10.5), at(3.5));
    common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert_eq!(w.party[0].body.x, at(10.5));
}

/// Teleporter 10698 takes the wizard from level 6 to level 7 (movement.md, Teleporters that
/// lead to another level); the view follows it. No transit across levels.
#[test]
fn level6_teleporter_to_level7() {
    let Some(mut w) = common::wizard_on(5, 32.5, 3.5) else {
        return;
    };
    let tele = common::by_id(&w, 10698);
    let (tx, ty) = (w.level.objects[tele].x, w.level.objects[tele].y);
    let (_, dx, dy) = w.level.objects[tele].destination().unwrap();
    w.order_walk(0, tx, ty);
    common::run_until(&mut w, 200, |w| w.level.index == 6).expect("on level 7");
    let m = &w.party[0];
    assert_eq!(m.level, 6);
    assert_eq!(
        (m.body.x, m.body.y),
        ((dx & !0xff) | 0x40, (dy & !0xff) | 0x40)
    );
    assert!(!m.body.invisible && !m.body.frozen && m.body.transit == 0);
}

/// movement.md, Pit and Landing: the wizard walking onto an open pit falls (it stands at the
/// pit's position for the fall script `$10`, 5 frames), then lands at member 0's spot in the
/// destination cell and takes `rand_range(5, 20)` fall damage (combat.md, Damage sources),
/// which the invulnerable wizard only counts.
#[test]
fn wizard_falls_through_a_pit() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    w.pathfinding = false; // retail's straight walk, over it
    w.place(
        "tpit",
        at(6.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 1.5}),
    );
    w.order_walk(0, at(10.5), at(2.5));
    common::run_until(&mut w, 100, |w| w.party[0].fall.is_some()).expect("falls");
    let b = &w.party[0].body;
    assert_eq!((b.x, b.y), (at(6.5), at(2.5)), "at the pit's position");
    assert!(w.party[0].target.is_none(), "the walk ends");
    let n = common::run_until(&mut w, 20, |w| w.party[0].fall.is_none()).unwrap();
    assert_eq!(n, 6, "5 fall frames, the landing on the next tick");
    let m = &w.party[0];
    assert_eq!((m.body.x, m.body.y), (12 * CELL + 0x40, CELL + 0x40));
    assert!(
        (5..=20).contains(&m.damage_taken),
        "fall damage {}",
        m.damage_taken
    );
}

/// The member falls once its box comes within the pit's 0x60 scan box (|d| < 0xA0; R2_movement_1:
/// a member at 0xA0 doesn't fall). The pit wakes at |d| < 0xC0 (its 0x80 trigger box).
#[test]
fn pit_reach() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    w.pathfinding = false; // retail's straight walk, over it
    w.place(
        "tpit",
        at(6.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 1.5}),
    );
    w.order_walk(0, at(10.5), at(2.5));
    let mut last = 0;
    common::run_until(&mut w, 100, |w| {
        if w.party[0].fall.is_none() {
            last = w.party[0].body.x;
        }
        w.party[0].fall.is_some()
    })
    .unwrap();
    assert_eq!(
        at(6.5) - last,
        0xA0,
        "0xA0 from the centre is outside; the next step (0x80) falls"
    );
}

/// Pits 10085 and 10086 lead from level 2 to level 3 (movement.md, Pits that lead to another
/// level): the wizard lands on level 3, and an item lying there falls too. The item is kept
/// with level 3's objects, there when the wizard arrives; the wizard's own items come with
/// it (party.md, Levels: the carried items follow).
#[test]
fn level2_pit_to_level3() {
    let Some(mut w) = common::wizard_on(1, 50.5, 43.5) else {
        return;
    };
    let pit = common::by_id(&w, 10085);
    let (px, py) = (w.level.objects[pit].x, w.level.objects[pit].y);
    let (dl, dx, dy) = w.level.objects[pit].destination().unwrap();
    let item = w.place("tsword", px, py, json!(null));
    w.level.objects[pit].touched = true;
    w.step();
    assert!(w.level.objects[item].gone, "left level 2");
    let on3 = w.stored[&dl].objects.last().unwrap();
    assert_eq!((on3.type_name.as_str(), on3.x, on3.y), ("tsword", dx, dy));
    let n3 = w.stored[&dl].objects.len();

    w.order_walk(0, px, py);
    common::run_until(&mut w, 200, |w| w.level.index == dl).expect("on level 3");
    let m = &w.party[0];
    assert_eq!((m.body.x >> 8, m.body.y >> 8), (dx >> 8, dy >> 8));
    assert!((5..=20).contains(&m.damage_taken));
    // its items and what they hold (the spell books' pages)
    let slots: Vec<usize> = w.party[0].slots.iter().flatten().copied().collect();
    let kit = slots.len() + slots.iter().map(|&i| w.contents(i).len()).sum::<usize>();
    assert!(kit > 0);
    assert_eq!(
        w.level.objects.len(),
        n3 + kit,
        "the wizard's items came along"
    );
    assert!(w.party[0].slots.iter().flatten().all(|&i| {
        let o = &w.level.objects[i];
        o.carried && !o.gone && (o.x, o.y) == (m.body.x, m.body.y)
    }));
    let o = &w.level.objects[n3 - 1];
    assert!(
        o.type_name == "tsword" && !o.gone && !o.hidden && !o.carried,
        "the sword is here"
    );
}

/// movement.md, Floor switch (R1_logic_1): a plate weighs what overlaps its 0x40 box, party
/// members ×4 (90 × 4 = 360). Walking north onto a plate at y 2.5 presses it at y 2.875,
/// 0x60 before the centre; walking away releases it while the member's box still touches the
/// plate's 0x80 trigger box, once it is out of the 0x40 sum box.
#[test]
fn plate_pressed_by_the_wizard_and_released() {
    let map = "
#####
#...#
#...#
#...#
#...#
#...#
#...#
#####
";
    let Some(mut w) = common::wizard_in(map, 2.5, 5.5) else {
        return;
    };
    let plate = w.place(
        "tfswitch",
        at(2.5),
        at(2.5),
        json!({"weight_min": 80, "weight_max": 3999}),
    );
    for _ in 0..5 {
        w.step();
    }
    assert!(!w.level.objects[plate].on, "nothing on it");
    w.order_walk(0, at(2.5), at(2.5));
    common::run_until(&mut w, 100, |w| w.level.objects[plate].on).expect("pressed");
    assert_eq!(
        w.party[0].body.y,
        at(2.875),
        "pressed 0x60 before the centre"
    );
    assert_eq!(
        w.level.objects[plate].frame & 1,
        1,
        "shows the pressed frame"
    );
    common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert!(w.level.objects[plate].on, "held while standing on it");
    w.order_walk(0, at(2.5), at(5.5));
    common::run_until(&mut w, 100, |w| !w.level.objects[plate].on).expect("released");
    assert_eq!(
        w.party[0].body.y,
        at(2.5) + 0x80,
        "released at 0x80 from the centre"
    );
    // a weight out of range: 360 > 300
    w.level.objects[plate].params = json!({"weight_min": 1, "weight_max": 300});
    w.order_walk(0, at(2.5), at(2.5));
    for _ in 0..40 {
        w.step();
        assert!(!w.level.objects[plate].on, "too heavy");
    }
}

/// movement.md, Floor switch: an object delivered without a scan doesn't press a plate; the
/// plate weighs it only when something wakes it (a mover's touch, a gate show/hide, a level
/// entry), and keeps its state between scans (D-O8 open).
#[test]
fn plate_weighs_only_when_woken() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let plate = w.place(
        "tfswitch",
        at(5.5),
        at(2.5),
        json!({"weight_min": 1, "weight_max": 3}),
    );
    for _ in 0..10 {
        w.step();
    }
    let item = w.place("tsword", at(5.5), at(2.5), json!(null));
    w.level.objects[item].weight = 2;
    for _ in 0..10 {
        w.step();
    }
    assert!(!w.level.objects[plate].on, "lying there unnoticed");
    w.level.objects[plate].touched = true;
    w.step();
    assert!(w.level.objects[plate].on, "pressed when woken");
    // it weighs for 4 ticks after the touch, then keeps its state
    for _ in 0..3 {
        w.step();
    }
    w.level.objects[item].hidden = true; // taken away, nothing touching the plate
    for _ in 0..10 {
        w.step();
    }
    assert!(
        w.level.objects[plate].on,
        "stays pressed with nothing on it"
    );
}

/// A teleporter catches a
/// monster that doesn't avoid it, sends it, and gives it a new 8×8 territory around the
/// landing point when that lies outside its own (`api_3a`; monsters.md, Territory).
#[test]
fn monsters_and_teleporters() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let tele = w.place(
        "ttele",
        at(5.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 13.5, "dest_y": 3.5}),
    );
    let m = w.place(
        "monster7",
        at(5.5),
        at(2.5),
        json!({"hp": 30, "home": [1, 1], "range": [8, 4]}),
    );
    let mut caught_at = None;
    for t in 0..5 {
        w.step();
        if caught_at.is_none() && w.level.objects[m].frozen {
            caught_at = Some(t);
        }
    }
    // woken by its INIT on placing, it caught the monster on its first tick, sent it on the
    // second
    assert_eq!(caught_at, Some(0));
    let o = &w.level.objects[m];
    assert_eq!((o.x, o.y), (at(13.5), at(3.5)));
    assert!(o.invisible && o.transit > 0);
    let ai = o.monster.as_ref().unwrap();
    assert_eq!((ai.home, ai.range), ((9, 0), (8, 8)), "a new territory");
    assert!(!w.level.objects[tele].hidden);
}

/// interaction.md, Teleporters (deferred hide): a gate hide leaves a teleporter shown one more
/// tick; that tick hides it and sends what it had already caught, catching nothing new.
#[test]
fn teleporter_hide_is_deferred() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let tele = w.place(
        "ttele",
        at(5.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 13.5, "dest_y": 3.5}),
    );
    assert!(w.level.objects[tele].beh.defers_hide);
    let item = w.place("tsword", at(5.5), at(2.5), json!(null));
    w.step();
    assert!(w.level.objects[item].tele_mark, "caught");
    w.level.objects[tele].hide_pending = true; // a gate hide (`evt_hide`)
    w.step();
    assert!(w.level.objects[tele].hidden);
    assert_eq!(w.level.objects[item].x, at(13.5), "sent as it hid");
}

/// World::send_object to a level never visited builds that level and appends the object;
/// gate object indices of both levels stay as they were.
#[test]
fn objects_move_between_levels() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new(d, 0);
    let n0 = w.level.objects.len();
    let i = w.place("tsword", at(5.5), at(5.5), json!(null));
    w.send_object(i, 4, at(7.5), at(8.5));
    assert_eq!(w.level.objects.len(), n0 + 1, "the record stays, gone");
    assert!(w.level.objects[i].gone);
    let l5 = &w.stored[&4];
    let o = l5.objects.last().unwrap();
    assert_eq!((o.x, o.y, o.gone), (at(7.5), at(8.5), false));
    let gates = l5.gates.len();
    w.enter_level(4);
    assert_eq!(w.level.gates.len(), gates);
    assert!(
        w.level
            .objects
            .iter()
            .any(|o| o.type_name == "tsword" && o.x == at(7.5))
    );
}
