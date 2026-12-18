//! Aiming (design.md, Aiming; D-C31): the predicted flight (`World::trace_launch`) ends where
//! the real arrow, fireball or thrown item does, and a flying spell may be cast at a point
//! out of sight.

use ll_sim::aim::{Launch, TraceEnd, snap_aim};
use ll_sim::behaviour::Effect;
use ll_sim::items::HAND;
use ll_sim::magic::CastClick;
use ll_sim::{CELL, World};
use serde_json::json;

mod common;
use common::{at, give, run_until};

const ROOM: &str = "
########################################
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
########################################
";

const FIREBALL: u64 = 0;

/// The objects of `type_name` on the level.
fn of_type(w: &World, type_name: &str) -> Vec<usize> {
    (0..w.level.objects.len())
        .filter(|&i| w.level.objects[i].type_name == type_name)
        .collect()
}

/// Run until the first object of `type_name` stops (gone, or showing a burst frame, or no
/// longer flying), returning its last position in flight.
fn last_flight_position(w: &mut World, type_name: &str, burst_frame: Option<u16>) -> (i32, i32) {
    run_until(w, 100, |w| !of_type(w, type_name).is_empty()).expect("it leaves");
    let i = of_type(w, type_name)[0];
    let mut last = (w.level.objects[i].x, w.level.objects[i].y);
    for _ in 0..2000 {
        let o = &w.level.objects[i];
        let stopped = o.gone || burst_frame.is_some_and(|b| o.frame >= b);
        if stopped {
            return last;
        }
        last = (o.x, o.y);
        w.step();
    }
    panic!("never stopped");
}

/// An arrow shot at an odd angle hits the wall where the trace says.
#[test]
fn an_arrow_ends_where_traced() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 5.5) else {
        return;
    };
    give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    let target = (at(11.3), at(7.9));
    assert_eq!(w.hand_launch(0), Some(Launch::Bow));
    let t = w.trace_launch(0, Launch::Bow, target, |_, _| true).unwrap();
    assert_eq!(t.end, TraceEnd::Wall);
    assert!(w.order_shoot(0, target.0, target.1));
    let end = last_flight_position(&mut w, "tmissile", None);
    assert_eq!(end, t.to);
}

/// A FIREBALL cast at a point far out of sight is taken (D-C31: a flying spell needs only a
/// direction), flies and bursts on the far wall where the trace says.
#[test]
fn a_fireball_out_of_sight_ends_where_traced() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 3.5) else {
        return;
    };
    w.party[0].sheet.magic_level = 4;
    let s = give(
        &mut w,
        0,
        "tscroll",
        HAND,
        json!({"spell": FIREBALL, "charges": 50, "max": 50}),
    );
    let target = (at(36.5), at(9.25));
    assert!(!w.point_visible(0, target.0, target.1));
    assert_eq!(w.hand_launch(0), Some(Launch::Spell(Effect::Fireball)));
    let t = w
        .trace_launch(0, Launch::Spell(Effect::Fireball), target, |_, _| true)
        .unwrap();
    assert_eq!(t.end, TraceEnd::Wall);
    assert!(t.to.0 > at(30.0), "flies across the room: {:?}", t.to);
    assert_eq!(
        w.cast_click(0, s, target.0, target.1, None),
        CastClick::Ordered
    );
    assert_eq!(
        w.order_cast(0, target.0, target.1, None),
        CastClick::Ordered
    );
    let end = last_flight_position(&mut w, "tfireb", Some(2));
    assert_eq!(end, t.to);
}

/// A spell that strikes the clicked point keeps retail's visible-cell rule.
#[test]
fn a_point_spell_still_needs_sight() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 3.5) else {
        return;
    };
    w.party[0].sheet.magic_level = 4;
    let s = give(
        &mut w,
        0,
        "tscroll",
        HAND,
        json!({"spell": 9, "charges": 50, "max": 50}),
    );
    assert_eq!(w.hand_launch(0), None, "LIGHTENING doesn't fly");
    assert_eq!(
        w.cast_click(0, s, at(30.5), at(3.5), None),
        CastClick::Refused
    );
}

/// A creature in the way stops the trace when counted, and not when the caller leaves it
/// out (the front end leaves out what the player can't see).
#[test]
fn only_counted_creatures_stop_the_trace() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 5.5) else {
        return;
    };
    give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    let m = w.place(
        "monster3",
        at(10.5),
        at(5.5),
        json!({"hp": 100, "home": [0, 0], "range": [64, 64]}),
    );
    let target = (at(20.5), at(5.5));
    let t = w.trace_launch(0, Launch::Bow, target, |_, _| true).unwrap();
    assert_eq!(t.end, TraceEnd::Object(m));
    let t = w
        .trace_launch(0, Launch::Bow, target, |i, _| i != m)
        .unwrap();
    assert_eq!(t.end, TraceEnd::Wall);
}

/// A throw comes down where the trace says: at the point when in range, else at its range.
#[test]
fn a_throw_lands_where_traced() {
    for target in [(7.5, 6.25), (30.5, 9.5)] {
        let Some(mut w) = common::wizard_in(ROOM, 4.5, 5.5) else {
            return;
        };
        let item = give(&mut w, 0, "tdagger", HAND, json!({}));
        let p = (at(target.0), at(target.1));
        let t = w.trace_launch(0, Launch::Throw, p, |_, _| true).unwrap();
        assert!(w.order_throw(0, p.0, p.1));
        run_until(&mut w, 100, |w| {
            let o = &w.level.objects[item];
            !o.carried && o.thrown.is_none()
        })
        .expect("it lands");
        let o = &w.level.objects[item];
        assert_eq!((o.x, o.y), t.to, "target {target:?}");
    }
}

/// The aim locks onto the eight ways within a couple of degrees, exactly: a shot along a row
/// flies dead straight.
#[test]
fn the_aim_locks_onto_the_eight_ways() {
    let from = (at(4.5), at(5.5));
    // about 1° off east, 20 cells out
    let p = snap_aim(from, (at(24.5), at(5.5) + CELL / 3));
    assert_eq!(p.1, from.1);
    // about 1° off the south-east diagonal
    let p = snap_aim(from, (at(14.5) + CELL / 6, at(15.5)));
    assert_eq!(p.0 - from.0, p.1 - from.1);
    // 10° off east stays where it is, on the 1/8-cell lattice
    let p = snap_aim(from, (at(14.5) + 3, at(7.26)));
    assert_eq!((p.0 % 0x20, p.1 % 0x20), (0, 0));
    assert_ne!(p.1, from.1);
}
