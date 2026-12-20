//! The monster AI's sensing, chase, pursuit and melee loop (monsters.md, The AI: Rate,
//! Wandering, Sensing, Chase, pursuit, attacks, Reactions to the party), with the wizard as
//! the party, on synthetic levels and the Shadowlands bake.

use ll_sim::monster::{CHASE, LOOK, MELEE, PURSUE, RANGED, TURN_LEFT, WALK};
use ll_sim::{CELL, Rng, World};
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

fn ai(w: &mut World, i: usize) -> &mut ll_sim::monster::MonsterAi {
    w.level.objects[i].monster.as_mut().unwrap()
}

/// Put monster `i` in `state` (walk, chase) with `target`, playing the walk script as the
/// AI does when it enters these states.
fn force(w: &mut World, i: usize, state: u8, target: Option<usize>) {
    let a = ai(w, i);
    a.state = state;
    a.target = target;
    w.level.objects[i].anim.script = 1;
    w.level.objects[i].anim.pos = 0;
}

/// The retail record `id`'s parameters, from the Shadowlands bake.
fn retail_params(id: u16) -> Option<serde_json::Value> {
    let d = common::shadowlands()?;
    d.objects
        .iter()
        .flatten()
        .find(|o| o.id == id)
        .map(|o| o.params.clone())
}

/// A second member (a copy of the wizard) at (x, y) cells, on the current level.
fn add_member(w: &mut World, x: f32, y: f32) -> usize {
    let mut m = w.new_wizard(w.level.index, at(x), at(y));
    m.body.x = at(x);
    m.body.y = at(y);
    w.party.push(m);
    w.party.len() - 1
}

const ROOM: &str = "
########################################
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
########################################
";

/// movement.md, Monsters (retail-checks T8, `tools/retail_cases/T1_T8.py`): the AI, and
/// with it each step, runs every `+0x10 + 1` game ticks.
#[test]
fn ai_runs_every_period_plus_one_ticks() {
    for period in 0..=2u8 {
        let Some(mut w) = common::synthetic(ROOM) else {
            return;
        };
        let i = monster(&mut w, "monster7", 3.5, 3.5, 2, json!({"period": period}));
        force(&mut w, i, WALK, None);
        ai(&mut w, i).counter = 200;
        let mut moved = Vec::new();
        for t in 0..30 {
            let x = w.level.objects[i].x;
            w.step();
            if w.level.objects[i].x != x {
                moved.push(t);
            }
        }
        let gaps: Vec<i32> = moved.windows(2).map(|p| p[1] - p[0]).collect();
        assert!(
            gaps.iter().all(|&g| g == period as i32 + 1),
            "period {period}: {gaps:?}"
        );
    }
}

/// monsters.md, Wandering (D-K9): a d16 "turn" (state 1 or 2 with `+0x28` = 1) expires on
/// its first tick, so it is a one-tick pause with no turn.
#[test]
fn a_d16_turn_is_a_pause() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let i = monster(&mut w, "monster7", 10.5, 4.5, 2, json!({}));
    // a stream whose next draw rolls 8 (turn left)
    let seed = (1u32..).find(|&s| Rng(s).next_u32() & 15 == 8).unwrap();
    w.rng = Rng(seed);
    w.step(); // the decision tick: +0x28 1 → 0
    assert_eq!((ai(&mut w, i).state, ai(&mut w, i).counter), (TURN_LEFT, 1));
    w.step(); // the turn state decides at once
    assert_eq!(w.level.objects[i].facing, 2, "never turned");
    assert_eq!(w.level.objects[i].x, at(10.5), "never stepped");
}

/// monsters.md, Sensing: the first look tick scans (`+0x2A` starts at 1). A member in the
/// territory and in sight (`n < +0x2C`: 15 cells at `$10`) is targeted: state 5, the walk
/// script restarted. Out of range, behind a wall or outside the territory it isn't, and the
/// counter reloads to `(10 − n)·4` look ticks (`$155AA`).
#[test]
fn the_scan_finds_the_wizard_in_sight() {
    let look = |w: &mut World, i: usize| {
        let a = ai(w, i);
        a.state = LOOK;
        a.counter = 10;
        a.scan = 1;
        a.target = None;
    };
    // 15 cells along the row: seen
    let Some(mut w) = common::wizard_in(ROOM, 20.5, 4.5) else {
        return;
    };
    let i = monster(&mut w, "monster7", 5.5, 4.5, 2, json!({"sight": 16}));
    look(&mut w, i);
    w.step();
    assert_eq!(
        (ai(&mut w, i).state, ai(&mut w, i).target),
        (CHASE, Some(0))
    );
    assert_eq!(w.level.objects[i].anim.script, 1);
    // 16 cells: not seen; the scan counter reloads (nibble 0: 40, nibble 9: 4)
    w.move_member_to(0, 0, at(21.5), at(4.5));
    for (nibble, reload) in [(0u8, 40u8), (9, 4)] {
        look(&mut w, i);
        ai(&mut w, i).scan_nibble = nibble;
        w.step();
        assert_eq!(ai(&mut w, i).state, LOOK, "16 cells: out of sight");
        assert_eq!(ai(&mut w, i).scan, reload);
    }
    // a wall in between
    w.move_member_to(0, 0, at(12.5), at(4.5));
    w.level.tiles[4 * 40 + 9].block_west = true;
    look(&mut w, i);
    w.step();
    assert_eq!(ai(&mut w, i).state, LOOK, "behind a wall");
    w.level.tiles[4 * 40 + 9].block_west = false;
    // outside the territory
    ai(&mut w, i).range = (10, 10);
    look(&mut w, i);
    w.step();
    assert_eq!(ai(&mut w, i).state, LOOK, "outside the box");
    ai(&mut w, i).range = (64, 64);
    look(&mut w, i);
    w.step();
    assert_eq!(ai(&mut w, i).state, CHASE, "inside again");
}

/// R2_monsters_1 and R2_balance_4 (`tools/retail_cases/R2_monsters_1.py`,
/// `R2_balance_4.py`; monsters.md, Time to engage): the free-roaming rat `$2F1F` (period 1,
/// scan nibble 0, sight 15 cells), reset to its initial AI state with a random facing and
/// RNG state, d cells east of the party in an open room. Its first look tick scans (`+0x2A`
/// = 1): in sight it acquires the party then, 3–253 game ticks after the reset (R2_monsters_1,
/// 53 acquisitions, all by scan), and walks a cell per 32 game ticks to melee. R2_balance_4
/// measured the first melee 45–108 game ticks after the reset from 2 cells and 462–692 from
/// 15 (6 trials each). At 15 cells a rat that has drifted out of range by its first look
/// waits for a later scan (40 look ticks on); those trials are left out. The party's nearest
/// member stood at (8.75, 17.25), its formation spot.
#[test]
fn rat_detection_timing() {
    let Some(rat) = retail_params(0x2F1F) else {
        return;
    };
    let mut room = String::new();
    for y in 0..26 {
        let row: String = (0..62)
            .map(|x| {
                if (4..60).contains(&x) && (10..24).contains(&y) {
                    '.'
                } else {
                    '#'
                }
            })
            .collect();
        room += &row;
        room.push('\n');
    }
    for (d, lo, hi) in [(2.0, 45, 108), (15.0, 462, 692)] {
        let mut melee = Vec::new();
        for seed in 1..=16u32 {
            let mut w = common::wizard_in(&room, 8.75, 17.25).unwrap();
            // a poked RNG state and a random facing per trial, as the case did
            let mut mix = Rng(seed.wrapping_mul(0x9E37_79B9) | 1);
            for _ in 0..40 {
                mix.next_u32();
            }
            w.rng = Rng(mix.0);
            let facing = (mix.next_u32() & 3) as u8 * 2;
            let i = monster(&mut w, "trat", 8.5 + d, 17.5, facing, rat.clone());
            let state = |w: &World| w.level.objects[i].monster.as_ref().unwrap().state;
            let acquired = common::run_until(&mut w, 253, |w| state(w) == CHASE);
            let Some(acquired) = acquired else {
                assert!(d > 10.0, "{d} cells: not acquired at the first look");
                continue;
            };
            assert!(
                acquired >= 3,
                "the first look tick comes at t3 at the earliest"
            );
            let t = common::run_until(&mut w, 1000, |w| state(w) == MELEE).expect("melee");
            melee.push(acquired + t);
        }
        melee.sort();
        assert!(melee.len() >= 8, "{d} cells: {melee:?}");
        let median = melee[melee.len() / 2];
        assert!(
            (lo..=hi).contains(&median) && melee[0] >= lo - 5,
            "{d} cells: median {median} of {melee:?}, retail {lo}–{hi}"
        );
    }
}

/// retail-checks M2 with a chase (`tools/retail_cases/M2.py`; movement.md, Consequence for
/// big monsters; D-K1, D-K2): a full-cell `monster4` chasing the wizard into a one-cell
/// corridor is stopped by the wall at the mouth (x 20.5), gives up and looks, finds the
/// wizard again at a later scan and is stopped again; it never gets in. A `monster7` follows
/// it in and reaches melee, its box touching the wizard's.
#[test]
fn m2_a_chasing_big_monster_gives_up_at_the_corridor_mouth() {
    let map = "
################################
########.............###########
########.............###########
########.............###########
########.............###########
########.............###########
########.......................#
########.............###########
########.............###########
########.............###########
################################
";
    let Some(mut w) = common::wizard_in(map, 26.5, 6.5) else {
        return;
    };
    let p = json!({"scan_nibble": 9, "aggression": 5, "period": 0});
    let big = monster(&mut w, "monster4", 14.5, 6.5, 2, p.clone());
    ai(&mut w, big).state = LOOK;
    ai(&mut w, big).counter = 10;
    let (mut max_x, mut chases, mut give_ups, mut last) = (0, 0, 0, LOOK);
    for _ in 0..3000 {
        w.step();
        let o = &w.level.objects[big];
        let s = o.monster.as_ref().unwrap().state;
        max_x = max_x.max(o.x);
        if s != last {
            chases += (s == CHASE) as u32;
            give_ups += (last == CHASE && s == LOOK) as u32;
            assert_ne!(s, MELEE);
        }
        last = s;
    }
    assert_eq!(max_x, at(20.5), "stopped at the mouth");
    assert!(
        chases >= 5 && give_ups >= 5,
        "{chases} chases, {give_ups} give-ups"
    );

    w.level.objects[big].hidden = true;
    let small = monster(&mut w, "monster7", 14.5, 6.5, 2, p);
    force(&mut w, small, CHASE, Some(0));
    common::run_until(&mut w, 600, |w| {
        w.level.objects[small].monster.as_ref().unwrap().state == MELEE
    })
    .expect("reaches melee");
    assert_eq!(w.level.objects[small].x, at(26.5) - 0x80, "boxes touch");
}

/// retail-checks M3 (`tools/retail_cases/M3.py`) and R1_movement_8 (D-K2, D-K13): a chase
/// blocked by a column gives up at once (state 3, `+0x28` = 3, the scan reloaded); a later
/// scan finds the wizard again and the next step is blocked again. Blocked by a living
/// member instead, the monster targets that member and goes to melee.
#[test]
fn a_blocked_chase_gives_up_and_rescans() {
    let Some(mut w) = common::wizard_in(ROOM, 15.5, 4.5) else {
        return;
    };
    w.place("tcolumn", at(10.5), at(4.5), json!(null));
    let i = monster(
        &mut w,
        "monster7",
        5.5,
        4.5,
        2,
        json!({"scan_nibble": 9, "aggression": 5, "period": 1}),
    );
    force(&mut w, i, CHASE, Some(0));
    common::run_until(&mut w, 400, |w| {
        w.level.objects[i].monster.as_ref().unwrap().state != CHASE
    })
    .unwrap();
    let a = ai(&mut w, i).clone();
    assert_eq!((a.state, a.counter, a.scan), (LOOK, 3, 4), "gave up");
    assert_eq!(w.level.objects[i].x, at(10.5) - 0x80, "touching the column");
    // looking around (and perhaps wandering off the line), it finds the wizard again
    let mut again = 0;
    for _ in 0..3000 {
        let before = ai(&mut w, i).state;
        w.step();
        let now = ai(&mut w, i).state;
        if before == LOOK && now == CHASE {
            again += 1;
        }
    }
    assert!(again >= 2, "re-acquired by scans: {again}");

    // the control: a living member in the way is targeted, then melee
    let Some(mut w) = common::wizard_in(ROOM, 15.5, 4.5) else {
        return;
    };
    let blocker = add_member(&mut w, 10.5, 4.5);
    let i = monster(&mut w, "monster7", 5.5, 4.5, 2, json!({"period": 1}));
    force(&mut w, i, CHASE, Some(0));
    common::run_until(&mut w, 400, |w| {
        w.level.objects[i].monster.as_ref().unwrap().state != CHASE
    })
    .unwrap();
    assert_eq!(
        (ai(&mut w, i).state, ai(&mut w, i).target),
        (MELEE, Some(blocker))
    );
}

/// retail-checks M5 (`tools/retail_cases/M5.py`; D-K4): a chasing monster that loses sight
/// faces the target (`dir4`) and walks straight on for exactly 127 steps, then looks
/// (`+0x28` = aggr/2 + 1). With aggression ≥ 8 and the module's bit, it thinks a tick faster
/// meanwhile (`$15554`), undone when the pursuit ends.
#[test]
fn m5_pursuit_walks_straight_127_steps() {
    let map = "
##################################
#................................#
##################################
#................................#
##################################
";
    let Some(mut w) = common::wizard_in(map, 30.5, 1.5) else {
        return;
    };
    let i = monster(
        &mut w,
        "monster7",
        3.5,
        3.5,
        0,
        json!({"aggression": 9, "period": 1}),
    );
    assert!(w.level.objects[i].beh.pursuit_speedup);
    force(&mut w, i, CHASE, Some(0));
    w.step();
    let a = ai(&mut w, i).clone();
    assert_eq!(
        (a.state, a.counter, a.period, a.sped_up),
        (PURSUE, 0x80, 0, true)
    );
    assert_eq!(
        w.level.objects[i].facing, 2,
        "faces east, toward the wizard"
    );
    let t = common::run_until(&mut w, 400, |w| {
        w.level.objects[i].monster.as_ref().unwrap().state != PURSUE
    })
    .unwrap();
    assert_eq!(t, 128, "one step per tick, sped up");
    assert_eq!(w.level.objects[i].x, at(3.5) + 127 * 16, "127 steps");
    let a = ai(&mut w, i).clone();
    assert_eq!(
        (a.state, a.counter, a.period, a.sped_up),
        (LOOK, 5, 1, false)
    );
}

/// retail-checks M4 (`tools/retail_cases/M4.py`; D-K6): a target that leaves the territory
/// is dropped at once (look, `+0x28` = aggr/2 + 1), and a scan never takes a member outside
/// it; the monster never leaves its box.
#[test]
fn m4_a_target_leaving_the_territory_is_dropped() {
    let Some(mut w) = common::wizard_in(ROOM, 8.5, 4.5) else {
        return;
    };
    let i = monster(
        &mut w,
        "monster7",
        2.5,
        4.5,
        2,
        json!({"range": [10, 8], "aggression": 6, "scan_nibble": 9}),
    );
    force(&mut w, i, CHASE, Some(0));
    w.step();
    assert_eq!(ai(&mut w, i).state, CHASE);
    w.move_member_to(0, 0, at(12.5), at(4.5));
    w.step();
    assert_eq!((ai(&mut w, i).state, ai(&mut w, i).counter), (LOOK, 4));
    for _ in 0..3000 {
        w.step();
        assert!(!matches!(ai(&mut w, i).state, CHASE | PURSUE | MELEE));
        assert!(w.level.objects[i].x < at(10.0));
    }
}

/// movement.md, Light-zone step (D-K5; M1, R1_monsters_2): a light-bound monster standing in
/// light refuses a step into the dark; chasing (or pursuing) it gets through when the low 3
/// bits of the RNG state are 0, about 1 in 8; wandering, never. In the dark it steps freely,
/// marked out of its wanted light (`+0x07` bit 6).
#[test]
fn light_zone_steps() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    // a torch at fuel 36 (light $24) lights cells x 7..13 on its row (bright 8..12)
    w.place(
        "ttorch",
        at(10.5),
        at(4.5),
        json!({"glow": {"intensity": 36}}),
    );
    assert_eq!(
        (7..=14).map(|x| w.level.light(x, 4)).collect::<Vec<_>>(),
        [1, 2, 2, 2, 2, 2, 1, 0]
    );
    let p = json!({"light_bound": true, "wants_light": true});
    // at the east edge of the last lit cell, facing the dark
    let edge = at(14.0) - 8;
    let i = monster(&mut w, "monster7", 13.5, 4.5, 2, p);
    let (mut passed, mut tries) = (0, 0);
    for _ in 0..4000 {
        w.level.objects[i].x = edge;
        assert!(w.monster_step_zone(i, false).is_err(), "wandering: never");
        // the AI draws at least 3 times between two attempts (movement.md)
        for _ in 0..3 {
            w.rng.next_u32();
        }
        tries += 1;
        passed += w.monster_step_zone(i, true).is_ok() as u32;
        assert!(!ai(&mut w, i).out_of_light);
    }
    let rate = passed as f32 / tries as f32;
    assert!((0.09..0.16).contains(&rate), "bypass rate {rate}");
    // in the dark it walks freely, out of its light
    w.level.objects[i].x = at(16.5);
    assert!(w.monster_step_zone(i, false).is_ok());
    assert!(ai(&mut w, i).out_of_light);
}

/// R3_monsters_1 (`tools/retail_cases/R3_monsters_1.py`; monsters.md, Light-bound rats): on
/// level 2 the light-bound rat `$2F22` (1×8 box at (44,39)) drifts into the cells lit by
/// wall torch 10087 (x 48–51; retail after 210–290 game ticks over 8 RNG streams) and never
/// steps back into the dark.
#[test]
fn r3_level2_rat_is_held_by_the_torch() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new(d, 1);
    let lit: Vec<u8> = (44..52).map(|x| w.level.light(x, 39)).collect();
    assert_eq!(
        lit,
        [0, 0, 0, 0, 1, 2, 2, 2],
        "the torch's patch in the box"
    );
    let rat = common::by_id(&w, 0x2F22);
    let mut arrived = None;
    for t in 0..6000 {
        w.step();
        let (cx, _) = w.level.objects[rat].cell();
        if arrived.is_none() && cx >= 48 {
            arrived = Some(t);
        }
        if arrived.is_some() {
            assert!((48..=51).contains(&cx), "left the light at t{t}");
        }
    }
    let t = arrived.expect("reaches the light");
    assert!(t < 1500, "reached the light at t{t}");
}

/// monsters.md, Reactions to the party (`party_bump_creature` `$10CB4`, `monster_alert`
/// `$1527A`): the wizard walking into a creature alerts it: target, chase, its leftover
/// script reset to the walk (D-M5), the wizard untouched (D-F1). A monster in melee isn't
/// alerted; a pursuing one loses its speed-up (D-M8). Rats (not creatures, not solid) are
/// walked through and never alerted.
#[test]
fn walking_into_a_monster_alerts_it() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 4.5) else {
        return;
    };
    w.pathfinding = false; // retail's walk stops at it
    let i = monster(&mut w, "monster7", 6.5, 4.5, 4, json!({"aggression": 9}));
    let hold = |w: &mut World, state| {
        let a = ai(w, i);
        a.state = state;
        a.counter = 200;
        a.scan = 200;
        a.target = None;
    };
    hold(&mut w, LOOK);
    w.level.objects[i].anim.script = 6; // a leftover ranged script
    w.order_walk(0, at(9.5), at(4.5));
    common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert_eq!(w.party[0].body.x, at(6.5) - 0x80, "stopped by it");
    // alerted (state 5), and in the same tick its AI found the wizard in melee range
    let a = ai(&mut w, i).clone();
    assert_eq!((a.state, a.target), (MELEE, Some(0)));
    assert_eq!(w.level.objects[i].anim.script, 1, "script reset");
    hold(&mut w, LOOK);
    w.monster_alert(i, 0);
    assert_eq!(
        (ai(&mut w, i).state, ai(&mut w, i).target),
        (CHASE, Some(0))
    );

    hold(&mut w, MELEE);
    w.monster_alert(i, 0);
    assert_eq!(ai(&mut w, i).state, MELEE, "in melee: no alert");

    hold(&mut w, PURSUE);
    let a = ai(&mut w, i);
    a.period = 0;
    a.sped_up = true;
    w.monster_alert(i, 0);
    let a = ai(&mut w, i).clone();
    assert_eq!((a.state, a.period, a.sped_up), (CHASE, 1, false));

    let rat = monster(&mut w, "trat", 3.5, 6.5, 0, json!({}));
    assert!(!w.level.objects[rat].beh.sentient && !w.level.objects[rat].beh.solid);
    hold(&mut w, LOOK);
    let r = ai(&mut w, rat);
    r.state = LOOK;
    r.counter = 200;
    r.scan = 200;
    w.move_member_to(0, 0, at(3.5), at(5.5));
    w.order_walk(0, at(3.5), at(7.5));
    common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert_eq!(w.party[0].body.y, at(7.5), "walked through the rat");
    assert_eq!(ai(&mut w, rat).state, LOOK);
}

/// R1_monsters_1 and R2_monsters_2 (monsters.md, Rats still bite): in melee a rat
/// (aggression 0) bites every 15 AI ticks: a cooldown of 10 and 5 ticks of script 2, with
/// the blow on its event 1. That is every 30 game ticks at period 1 and 45 at period 2.
#[test]
fn melee_cadence() {
    for (period, gap) in [(1u8, 30u64), (2, 45)] {
        let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
            return;
        };
        let i = monster(&mut w, "trat", 6.0, 4.5, 2, json!({"period": period}));
        force(&mut w, i, CHASE, Some(0));
        let mut blows = Vec::new();
        for _ in 0..400 {
            let n = ai(&mut w, i).blows;
            w.step();
            if ai(&mut w, i).blows != n {
                blows.push(w.tick);
            }
            assert_eq!(w.level.objects[i].x, at(6.0), "stays put");
        }
        assert!(blows.len() >= 8);
        assert!(
            blows.windows(2).all(|p| p[1] - p[0] == gap),
            "period {period}: {blows:?}"
        );
        assert_eq!(ai(&mut w, i).state, MELEE);
    }
}

/// monsters.md, State 7 reach probe (`$11514`) with D-M3, D-M4 and D-F5: retail's probe is a
/// 1-unit slab outside the monster's front face; ours is the party's reach (boxes less than
/// 0x20 apart), so both members touching the front are in reach. The monster keeps its
/// target while it is in reach (retail re-picks the lowest index), and a wall between means
/// nobody is in reach (retail's stale-reach quirk).
#[test]
fn reach_keeps_the_target_and_stops_at_walls() {
    let Some(mut w) = common::wizard_in(ROOM, 6.0, 4.25) else {
        return;
    };
    let other = add_member(&mut w, 6.0, 4.75);
    let i = monster(&mut w, "monster7", 5.5, 4.5, 2, json!({}));
    assert!(
        w.in_reach(i, 0) && w.in_reach(i, other),
        "both touch its front"
    );
    let a = ai(&mut w, i);
    a.state = MELEE;
    a.counter = 0;
    a.target = Some(other);
    w.step();
    assert_eq!(ai(&mut w, i).target, Some(other), "kept its target");
    assert_eq!(w.level.objects[i].anim.script, 2, "swinging");
    w.party.truncate(1);

    // a wall on the east edge of the monster's cell, between it and the member
    w.level.objects[i].x = at(5.75);
    w.move_member_to(0, 0, at(6.25), at(4.5));
    assert!(w.in_reach(i, 0), "no wall: in reach");
    w.level.tiles[4 * 40 + 6].block_west = true;
    assert!(!w.in_reach(i, 0), "a wall between: nobody in reach");
}

/// monsters.md, State 5 and State 8: a monster with the ranged flag rolls when the target
/// is 4+ cells away in sight and its cooldown has run out; a successful roll plays script 6,
/// releases on event 1 (the hook) and goes back to the chase on event 0. Never closer than
/// 4 cells.
#[test]
fn ranged_attacks_from_four_cells() {
    let Some(mut w) = common::wizard_in(ROOM, 20.5, 4.5) else {
        return;
    };
    let i = monster(
        &mut w,
        "monster7",
        5.5,
        4.5,
        2,
        json!({"ranged": true, "aggression": 9, "period": 1}),
    );
    force(&mut w, i, CHASE, Some(0));
    let mut states = Vec::new();
    for _ in 0..1200 {
        w.step();
        let s = ai(&mut w, i).state;
        if states.last() != Some(&s) {
            states.push(s);
        }
        if s == RANGED {
            let o = &w.level.objects[i];
            let d = (w.party[0].body.x - o.x)
                .abs()
                .max((w.party[0].body.y - o.y).abs());
            assert!(d >= 3 * CELL, "fires only from afar");
        }
    }
    let shots = ai(&mut w, i).shots;
    assert!(shots >= 2, "{shots} shots, states {states:?}");
    assert!(states.windows(2).any(|p| p == [CHASE, RANGED]));
    assert!(states.windows(2).any(|p| p == [RANGED, CHASE]));
    assert_eq!(*states.last().unwrap(), MELEE, "then comes close");
}

/// D-M6: a script never runs past its end; a rat held looking around plays its idle script
/// (`trat` s0: frames 2 2 2) over and over, where retail would run on into its walk script.
#[test]
fn scripts_wrap_at_their_end() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let i = monster(&mut w, "trat", 5.5, 4.5, 2, json!({}));
    let a = ai(&mut w, i);
    a.state = LOOK;
    a.counter = 200;
    w.level.objects[i].anim.script = 0;
    for _ in 0..50 {
        w.step();
        assert_eq!(w.level.objects[i].frame, 2);
    }
}

/// A walking monster with `+0x28` running keeps walking (state 0) between decisions.
#[test]
fn walking_counts_down() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let i = monster(&mut w, "monster7", 5.5, 4.5, 2, json!({}));
    force(&mut w, i, WALK, None);
    ai(&mut w, i).counter = 8;
    for _ in 0..7 {
        w.step();
    }
    assert_eq!(w.level.objects[i].x, at(5.5) + 7 * 16, "7 step attempts");
}

/// D-M11: a monster at its territory's edge, attacked by a member standing just outside it
/// (in reach), fights back: the territory bounds where it goes, not whom it strikes. Retail
/// drops the target outside its territory at every alert, so the member hits it unanswered
/// (the user's level-2 skeleton, 11687, at the west edge of its territory, 2026-12-20).
#[test]
fn a_monster_fights_back_from_its_territory_s_edge() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let r = w.rules.rules().clone();
    w.party = vec![w.new_member(&r.party.template[1], 0, at(3.5), at(4.5))];
    w.party[0].sheet.hp = 999;
    // its territory starts at x = 5; it stands a quarter cell in, so the member touching it
    // from the west stands at 4.75, just outside
    let i = monster(
        &mut w,
        "monster7",
        5.25,
        4.5,
        6,
        json!({"home": [5, 0], "range": [6, 64], "attack": 90, "aggression": 5}),
    );
    w.level.objects[i].monster.as_mut().unwrap().hp = 3000;
    assert!(w.order_attack(0, i));
    let mut swings = 0;
    let mut prev = 0;
    for _ in 0..400 {
        w.step();
        let o = &w.level.objects[i];
        if o.anim.script == 2 && prev != 2 {
            swings += 1;
        }
        prev = o.anim.script;
    }
    let o = &w.level.objects[i];
    assert!(
        w.party[0].body.x < 5 * CELL,
        "the member stayed outside: {:?}, monster {:?}",
        (w.party[0].body.x, w.party[0].body.y),
        (o.x, o.y)
    );
    assert!(w.party[0].blows > 0, "the member fought");
    assert!(swings >= 5, "the monster fought back: {swings} swings");
    assert_eq!(w.level.objects[i].monster.as_ref().unwrap().state, MELEE);
}
