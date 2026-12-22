//! Monster stepping and collision (movement.md, Monsters and Object scans; monsters.md,
//! Wandering), on synthetic levels and the Shadowlands bake.

use ll_sim::collision::Blocker;
use ll_sim::{CELL, World};
use serde_json::json;

mod common;

/// Position units for `c` cells.
fn at(c: f32) -> i32 {
    (c * CELL as f32) as i32
}

/// A monster of type `ty` at (x, y) cells facing `facing`, its territory the whole map,
/// with extra record `params`.
fn monster(
    w: &mut World,
    ty: &str,
    x: f32,
    y: f32,
    facing: u8,
    params: serde_json::Value,
) -> usize {
    let mut p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    if let (Some(p), serde_json::Value::Object(extra)) = (p.as_object_mut(), params) {
        p.extend(extra);
    }
    let i = w.place(ty, at(x), at(y), p);
    w.level.objects[i].facing = facing;
    i
}

/// Steps monster `i` until a step is refused; what refused it.
fn walk_until_blocked(w: &mut World, i: usize) -> Blocker {
    for _ in 0..1000 {
        if let Err(b) = w.monster_step(i) {
            return b;
        }
    }
    panic!("never blocked");
}

/// retail-checks M2 (`tools/retail_cases/M2.py`; movement.md, Consequence for big monsters):
/// a room x 8–20, y 10–24 with a one-cell corridor east at y 17. A 0x80 monster walking
/// east down the corridor's row stops centred at x 20.5: there its box's +x edge lies on the
/// cell boundary, which doesn't count as reaching cell 21, and the next 1/16 step reaches
/// the room wall beside the opening. A 0x40 monster walks straight in.
const M2_MAP: &str = "
################################
################################
################################
################################
################################
################################
################################
################################
################################
################################
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.......................#
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
################################
";

#[test]
fn m2_big_monsters_stop_at_a_corridor_mouth() {
    let Some(mut w) = common::synthetic(M2_MAP) else {
        return;
    };
    for ty in ["monster4", "monster1"] {
        let i = monster(&mut w, ty, 15.5, 17.5, 2, json!({}));
        assert_eq!(
            w.level.objects[i].extent,
            (0x80, 0x80),
            "{ty} has a full-cell box"
        );
        assert_eq!(walk_until_blocked(&mut w, i), Blocker::Wall);
        assert_eq!(
            w.level.objects[i].x,
            at(20.5),
            "{ty} stops centred at x 20.5"
        );
        w.level.objects[i].hidden = true;
    }
    let i = monster(&mut w, "monster7", 15.5, 17.5, 2, json!({}));
    assert_eq!(walk_until_blocked(&mut w, i), Blocker::Wall);
    // the corridor's far end: its box (0x40) touches the east wall at x 30.75
    assert_eq!(
        w.level.objects[i].x,
        at(30.75),
        "monster7 walks the corridor"
    );
}

/// The same in play: wandering for a long time, a 0x80 monster never gets its centre past
/// x 20.5 into the corridor (M2), whatever it rolls.
#[test]
fn m2_big_monster_never_wanders_into_the_corridor() {
    let Some(mut w) = common::synthetic(M2_MAP) else {
        return;
    };
    let i = monster(&mut w, "monster4", 18.5, 17.5, 2, json!({}));
    let mut max_x = 0;
    for _ in 0..20000 {
        w.step();
        max_x = max_x.max(w.level.objects[i].x);
    }
    assert_eq!(max_x, at(20.5), "reaches the mouth, never further");
}

/// movement.md, Object scans: party members are solid to monsters ($9942 scans objects 0–3
/// first). A 0x40 monster walking at the wizard stops with the boxes exactly touching (the
/// overlap is strict), and a wandering monster blocked by a living member targets it
/// (`monster_bumped_party` `$15586`: state 5).
#[test]
fn monsters_are_blocked_by_the_wizard() {
    let map = "
##########
#........#
#........#
#........#
##########
";
    let Some(mut w) = common::wizard_in(map, 5.5, 2.5) else {
        return;
    };
    let i = monster(&mut w, "monster7", 2.5, 2.5, 2, json!({}));
    assert_eq!(walk_until_blocked(&mut w, i), Blocker::Member(0));
    assert_eq!(
        w.level.objects[i].x,
        at(5.5) - 0x80,
        "boxes touch, don't overlap"
    );

    // the AI: walking (state 0, mid-walk) into the wizard targets it
    let ai = w.level.objects[i].monster.as_mut().unwrap();
    ai.state = 0;
    ai.counter = 5;
    w.step();
    let ai = w.level.objects[i].monster.as_ref().unwrap();
    assert_eq!((ai.state, ai.target), (5, Some(0)));
    assert_eq!(w.level.objects[i].x, at(5.5) - 0x80, "it didn't move");
}

/// monsters.md, State 0: a walk blocked by a wall sets `+0x28` = 2 and state 1 or 2, so the
/// monster really turns 90° on the next tick and decides again on the one after; a d16
/// "turn" (`+0x28` = 1) never turns (D-K9).
#[test]
fn blocked_walk_turns_once() {
    let map = "
#####
#...#
#####
";
    let Some(mut w) = common::synthetic(map) else {
        return;
    };
    // facing north with its box touching the wall: the next step reaches it
    let i = monster(&mut w, "monster7", 2.5, 1.25, 0, json!({}));
    let ai = w.level.objects[i].monster.as_mut().unwrap();
    ai.counter = 5;
    w.step();
    let ai = w.level.objects[i].monster.as_ref().unwrap();
    assert!(matches!(ai.state, 1 | 2), "blocked: a turn state");
    assert_eq!(ai.counter, 2);
    let turned = if ai.state == 1 { 6 } else { 2 };
    w.step();
    assert_eq!(w.level.objects[i].facing, turned, "one 90° turn");
    // a turn state with +0x28 = 1 (from the d16 table) doesn't turn
    let ai = w.level.objects[i].monster.as_mut().unwrap();
    ai.state = 1;
    ai.counter = 1;
    let facing = w.level.objects[i].facing;
    w.step();
    assert_eq!(w.level.objects[i].facing, facing, "a d16 turn is a pause");
}

/// Two monsters: solids block each other, unless they already overlap at the mover's old
/// position (movement.md, Monster vs monster), so overlapping ones can separate.
#[test]
fn monsters_block_each_other_but_overlapping_ones_separate() {
    let map = "
##########
#........#
##########
";
    let Some(mut w) = common::synthetic(map) else {
        return;
    };
    let a = monster(&mut w, "monster7", 2.5, 1.5, 2, json!({}));
    let _b = monster(&mut w, "monster7", 5.5, 1.5, 6, json!({}));
    assert_eq!(walk_until_blocked(&mut w, a), Blocker::Object(1));
    assert_eq!(w.level.objects[a].x, at(5.5) - 0x80);
    // put them overlapping: both can step through and apart
    w.level.objects[a].x = at(5.25);
    assert!(w.monster_step(a).is_ok(), "already overlapping: exempt");
}

/// movement.md, Object scans (R4_monsters_2, `m2_L10a`): the overlap is strict. A monster
/// that avoids teleporters, standing exactly 0x80 from a shown teleporter's centre (boxes
/// 0x40 + 0x40), is neither caught nor blocked from there; one more step east is refused.
/// A monster that doesn't avoid them walks on and wakes it.
#[test]
fn exact_touch_is_not_overlap() {
    let map = "
##########
#........#
#........#
##########
";
    let Some(mut w) = common::synthetic(map) else {
        return;
    };
    let tele = w.place(
        "ttele",
        at(5.5),
        at(1.5),
        json!({"dest_level": 1, "dest_x": 8.5, "dest_y": 2.5}),
    );
    let i = monster(
        &mut w,
        "monster2",
        5.0,
        1.5,
        2,
        json!({"avoid_teleporters": true}),
    );
    // looking around (no steps) for a while next to it: never caught
    let ai = w.level.objects[i].monster.as_mut().unwrap();
    ai.state = 3;
    ai.counter = 200;
    for _ in 0..100 {
        w.step();
    }
    let o = &w.level.objects[i];
    assert_eq!((o.x, o.y), (at(5.0), at(1.5)), "not teleported");
    assert!(!o.tele_mark && !o.frozen);
    // steps along y keep the exact touch: not blocked
    w.level.objects[i].facing = 4;
    assert!(w.monster_step(i).is_ok());
    w.level.objects[i].facing = 0;
    assert!(w.monster_step(i).is_ok());
    // a step east overlaps: refused by its avoid bit, the teleporter woken
    w.level.objects[tele].touched = false;
    w.level.objects[i].facing = 2;
    assert_eq!(w.monster_step(i), Err(Blocker::Object(tele)));
    assert!(w.level.objects[tele].touched, "marked even when blocking");
    // without the avoid bit it walks on
    w.level.objects[i]
        .monster
        .as_mut()
        .unwrap()
        .avoids
        .teleporters = false;
    assert!(w.monster_step(i).is_ok());
}

/// The retail setting of R4_monsters_2: level 10's `monster2`s 11387 and 11388 avoid
/// teleporters and share their box with teleporter 11385. Wandering, they are never caught
/// and their boxes never overlap it.
#[test]
fn level10_monsters_avoid_their_teleporter() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new(d, 9);
    let tele = common::by_id(&w, 11385);
    let ids = [11387, 11388].map(|id| common::by_id(&w, id));
    let (tx, ty) = (w.level.objects[tele].x, w.level.objects[tele].y);
    for _ in 0..6000 {
        w.step();
        for &i in &ids {
            let o = &w.level.objects[i];
            assert!(!o.gone && !o.tele_mark && o.transit == 0, "never caught");
            assert!(
                (o.x - tx).abs() >= 0x80 || (o.y - ty).abs() >= 0x80,
                "never overlapping"
            );
        }
    }
}

/// interaction.md, Pits (M10): pits pass `monster4` by (module `+0x27` bit 3), while a
/// `monster7` that doesn't avoid pits falls in: it is moved to the destination with HP 0,
/// dies there and is freed. One that avoids pits is refused the step.
#[test]
fn monsters_and_pits() {
    let map = "
############
#..........#
#..........#
#..........#
############
";
    let Some(mut w) = common::synthetic(map) else {
        return;
    };
    let pit = w.place(
        "tpit",
        at(5.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 10.5, "dest_y": 1.5}),
    );
    assert!(w.level.objects[pit].beh.trigger);
    let big = monster(&mut w, "monster4", 3.5, 2.5, 2, json!({}));
    assert!(w.level.objects[big].beh.pit_proof);
    for _ in 0..32 {
        hold(&mut w, big, 2);
        assert!(w.monster_step(big).is_ok());
        w.step();
    }
    assert_eq!(w.level.objects[big].x, at(5.5), "walked across the pit");
    assert_eq!(w.level.objects[big].monster.as_ref().unwrap().hp, 200);
    w.level.objects[big].hidden = true;

    let wary = monster(&mut w, "monster7", 3.5, 2.5, 2, json!({"avoid_pits": true}));
    assert_eq!(walk_until_blocked(&mut w, wary), Blocker::Object(pit));
    assert_eq!(
        w.level.objects[wary].x,
        at(5.5) - 0xC0,
        "stops at the pit's box"
    );
    w.level.objects[wary].hidden = true;

    let m = monster(&mut w, "monster7", 3.5, 2.5, 2, json!({}));
    for _ in 0..40 {
        if w.level.objects[m].monster.as_ref().unwrap().hp == 0 {
            break;
        }
        hold(&mut w, m, 2);
        assert!(w.monster_step(m).is_ok());
        w.step();
    }
    let o = &w.level.objects[m];
    assert_eq!(
        (o.x, o.y),
        (at(10.5), at(1.5)),
        "dropped to the destination"
    );
    assert_eq!(o.monster.as_ref().unwrap().hp, 0);
    common::run_until(&mut w, 200, |w| w.level.objects[m].gone).expect("dies and is freed");
}

/// Keep monster `i` from walking by itself (looking around for a long while), facing `facing`.
fn hold(w: &mut World, i: usize, facing: u8) {
    let o = &mut w.level.objects[i];
    o.facing = facing;
    let ai = o.monster.as_mut().unwrap();
    ai.state = 3;
    ai.counter = 255;
}

/// Danger signs (`World::danger`; design.md, Playtest round two, 5): each scale a fraction
/// of the game's most dangerous value. Level 13's minotaurs come apart: 12260 hits as hard
/// as anything (melee 1, no fire), 12261 at a sixth of that (50 of 300) and can be fought,
/// 12262 throws fireballs too; the Lyncher is all but unkillable.
#[test]
fn danger_is_relative_to_the_game() {
    let Some(w) = common::wizard_on(12, 26.5, 29.5) else {
        return;
    };
    let d = |id: u16| w.danger(common::by_id(&w, id)).expect("a monster");
    let (brute, weak, thrower, lyncher) = (d(12260), d(12261), d(12262), d(12263));
    assert_eq!((brute.melee, brute.fire), (1.0, 0.0));
    assert!((weak.melee - 50.0 / 300.0).abs() < 1e-4, "{weak:?}");
    assert!(thrower.fire > 0.0 && thrower.melee == 1.0, "{thrower:?}");
    assert_eq!(lyncher.toughness, 1.0);
    assert!(brute.toughness < 0.5, "a minotaur is no 999");
}
