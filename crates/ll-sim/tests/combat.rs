//! Monster attacks, missiles, area damage, monster death and loot (combat.md, monsters.md
//! "Chase, pursuit, attacks", "Death", "Combat formulas", magic.md "The area effect"), with
//! the wizard as the party. The wizard is invulnerable: what would hurt it is counted in
//! `damage_taken`, the pending damage before FORCE soaks its share.

use ll_sim::combat::{area_cells, vec_toward, volley_spread};
use ll_sim::logic::Event;
use ll_sim::monster::{CHASE, DYING, MELEE, RANGED};
use ll_sim::rules::rand_range;
use ll_sim::{CELL, World};
use serde_json::json;

mod common;

fn at(c: f32) -> i32 {
    (c * CELL as f32) as i32
}

/// A monster of type `ty` at (x, y) cells facing `facing`, its territory the whole map.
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

/// One blow as `to_hit` `$115BE` decides it, from the RNG state the roll left (the blow is
/// the last draw of its tick here): hit iff the d100 entry is 99, or isn't 1 and is within
/// the chance; the damage `rand_range` of the class reads that same state, then the armour
/// band cut (combat.md, To-hit and damage).
fn expected_blow(w: &World, chance: i32, class: [i32; 2], cut: i32) -> Option<i32> {
    let r = w.rules.rules().to_hit.d100.get((w.rng.0 & 0xff) as usize) as i32;
    let hit = r == 99 || (r != 1 && r <= chance);
    hit.then(|| {
        let d = rand_range(&w.rng, class[0], class[1]);
        if cut > 0 { d - d / cut } else { d }
    })
}

/// Run monster `i` in melee on the wizard for `ticks`, checking every blow against
/// `expected_blow`; (blows, hits, damage).
fn melee_run(
    w: &mut World,
    i: usize,
    ticks: u32,
    chance: i32,
    class: [i32; 2],
    cut: i32,
) -> (u32, u32, u64) {
    let (mut blows, mut hits) = (0, 0);
    let start = w.party[0].damage_taken;
    for _ in 0..ticks {
        let (b, taken) = (ai(w, i).blows, w.party[0].damage_taken);
        w.step();
        if ai(w, i).blows == b {
            assert_eq!(w.party[0].damage_taken, taken, "damage only on a blow");
            continue;
        }
        blows += 1;
        let got = w.party[0].damage_taken - taken;
        match expected_blow(w, chance, class, cut) {
            Some(d) => {
                hits += 1;
                assert_eq!(
                    got, d as u64,
                    "blow {blows}: the damage reads the roll's state"
                );
            }
            None => assert_eq!(got, 0, "blow {blows}: a miss"),
        }
    }
    assert_eq!(ai(w, i).hits, hits);
    (blows, hits, w.party[0].damage_taken - start)
}

/// balance.md "Monster melee" (rats), combat.md "Rats do bite", R2_balance_2: a rat (attack
/// 0, class 0) against armour 0 hits at chance 75, 79.3 % real, for 0–2: about 0.75 per
/// bite (retail 0.75 over 160 bites). Armour 50 lowers the chance 1:1 to 25 (25.4 % real):
/// retail 0.219 per bite. Every bite's roll and damage follow the retail RNG order.
#[test]
fn rat_bites() {
    for (armour, chance, rate, per_bite) in [(0, 75, 0.793, 0.75), (50, 25, 0.254, 0.219)] {
        let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
            return;
        };
        w.party[0].sheet.armour = armour;
        let i = monster(&mut w, "trat", 6.0, 4.5, 2, json!({"period": 1}));
        let a = ai(&mut w, i);
        a.state = CHASE;
        a.target = Some(0);
        let (blows, hits, dmg) = melee_run(&mut w, i, 400 * 30, chance, [0, 2], 0);
        assert!(blows >= 395, "a bite every 30 ticks: {blows}");
        let (r, d) = (hits as f64 / blows as f64, dmg as f64 / blows as f64);
        eprintln!("armour {armour}: {blows} bites, hit rate {r:.3}, {d:.3} per bite");
        assert!((r - rate).abs() < 0.06, "armour {armour}: hit rate {r}");
        assert!((d - per_bite).abs() < 0.12, "armour {armour}: {d} per bite");
        assert_eq!(ai(&mut w, i).state, MELEE);
    }
}

/// monsters.md, Combat formulas, worked: a class-15 monster (100–300) with attack 90 against
/// armour 99: chance clamp(50 + 180 − 74) = 99, so only the table's two 1s miss; the band
/// cut −⌊d/5⌋ leaves 80–240. Outside its wanted light (`+0x07` bit 6) the attack is halved
/// (`lsr.b` at `$115D2`): attack 20 → 10 gives chance 1 instead of 16 against armour 99.
#[test]
fn class_and_armour_worked_examples() {
    let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
        return;
    };
    w.party[0].sheet.armour = 99;
    let i = monster(
        &mut w,
        "monster7",
        6.0,
        4.5,
        2,
        json!({"attack": 90, "damage_class": 15, "aggression": 9}),
    );
    let a = ai(&mut w, i);
    a.state = CHASE;
    a.target = Some(0);
    let (blows, hits, dmg) = melee_run(&mut w, i, 3000, 99, [100, 300], 5);
    assert!(blows > 100 && hits * 100 >= blows * 97, "{hits}/{blows}");
    let per = dmg as f64 / hits as f64;
    assert!((150.0..170.0).contains(&per), "80–240 per hit, mean {per}");

    for (dark, chance) in [(false, 16), (true, 1)] {
        let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
            return;
        };
        w.party[0].sheet.armour = 99;
        let i = monster(
            &mut w,
            "monster7",
            6.0,
            4.5,
            2,
            json!({"attack": 20, "damage_class": 4, "aggression": 9}),
        );
        let a = ai(&mut w, i);
        a.state = CHASE;
        a.target = Some(0);
        a.out_of_light = dark;
        melee_run(&mut w, i, 3000, chance, [0, 10], 5);
    }
}

/// `vec_toward` `$13844` and `volley_spread` `$14900` (monsters.md, State 8; M12): 64 per
/// tick on an axis, 60 slightly off it, 48 per axis on a diagonal; side balls (56, ±8) on an
/// axis, (52, −8) and (52, 7) from (60, 0).
#[test]
fn missile_velocities() {
    assert_eq!(vec_toward(1000, 0, 0x40), (64, 0));
    assert_eq!(vec_toward(0, -300, 0x40), (0, -64));
    assert_eq!(vec_toward(1000, 100, 0x40), (60, 4));
    assert_eq!(vec_toward(-500, 500, 0x40), (-48, 48));
    assert_eq!(vec_toward(0, 0, 0x40), (0, 64));
    assert_eq!(volley_spread(64, 0), [(56, -8), (56, 8)]);
    assert_eq!(volley_spread(60, 0), [(52, -8), (52, 7)]);
}

/// monsters.md State 5/8 and "Attacks" (`$155C2`), movement.md "Fireball", magic.md
/// "Effect objects": a monster7 (single fireball, attack 10) releases a `tfireb` of power
/// 13 at the wizard 6 cells east. It flies 64 units a tick and bursts when its next step
/// would overlap the wizard, centred on its unmoved cell, the wizard's: 13 at f0. The burst
/// shows frames 2–11 every 2nd tick and the ball is gone 20 ticks after the impact.
#[test]
fn monster_fireball_hits_the_wizard() {
    let Some(mut w) = common::wizard_in(ROOM, 10.5, 4.5) else {
        return;
    };
    let i = monster(
        &mut w,
        "monster7",
        4.5,
        4.5,
        2,
        json!({"attack": 10, "ranged": true, "aggression": 9}),
    );
    let a = ai(&mut w, i);
    a.state = RANGED;
    a.target = Some(0);
    let n = w.level.objects.len();
    common::run_until(&mut w, 200, |w| w.level.objects.len() > n).expect("a release");
    assert_eq!(ai(&mut w, i).shots, 1);
    ai(&mut w, i).ranged = false; // one shot only
    let b = n;
    let ball = &w.level.objects[b];
    assert_eq!(ball.type_name, "tfireb");
    assert!(ball.beh.missile);
    let f = ball.flight.unwrap();
    assert_eq!((f.vx, f.vy, f.power, f.shooter), (64, 0, 13, Some(i)));
    assert_eq!((ball.x, ball.y, ball.facing), (at(4.5), at(4.5), 2));
    let mut xs = vec![];
    common::run_until(&mut w, 100, |w| {
        xs.push(w.level.objects[b].x);
        w.level.objects[b].frame >= 2
    })
    .expect("a burst");
    assert!(xs.windows(2).all(|p| p[1] - p[0] == 64 || p[1] == p[0]));
    assert_eq!(
        w.level.objects[b].x,
        at(10.0),
        "unmoved, 0x80 from the wizard"
    );
    assert_eq!(w.party[0].damage_taken, 13, "f0: the full power");
    let burst = common::run_until(&mut w, 40, |w| w.level.objects[b].gone).unwrap();
    assert_eq!(burst, 20, "frames 3–11 every 2nd tick, removed at 12");
    assert_eq!(w.party[0].damage_taken, 13);
    assert_eq!(ai(&mut w, i).hp, 200, "the shooter is far from the burst");
}

/// monsters.md "Attacks" bit 2 (`$1569C`): the Anubis' volley is three fireballs in one
/// tick, the side ones spread by `volley_spread`. A spent ball's slot is reused.
#[test]
fn anubis_volley() {
    let Some(mut w) = common::wizard_in(ROOM, 30.5, 4.5) else {
        return;
    };
    let i = monster(
        &mut w,
        "tanubis",
        4.5,
        4.5,
        2,
        json!({"attack": 30, "ranged": true, "aggression": 9}),
    );
    let a = ai(&mut w, i);
    a.state = RANGED;
    a.target = Some(0);
    let n = w.level.objects.len();
    common::run_until(&mut w, 200, |w| w.level.objects.len() > n).expect("a volley");
    assert_eq!(w.level.objects.len(), n + 3, "three in one tick");
    ai(&mut w, i).ranged = false;
    let v: Vec<(i32, i32, i32)> = w.level.objects[n..]
        .iter()
        .map(|o| {
            let f = o.flight.unwrap();
            (f.vx, f.vy, f.power)
        })
        .collect();
    assert_eq!(v, [(64, 0, 33), (56, -8, 33), (56, 8, 33)]);
    // the middle one bursts on the wizard, the side ones on walls; a new volley reuses
    // their slots
    common::run_until(&mut w, 300, |w| w.level.objects[n..].iter().all(|o| o.gone))
        .expect("all burst");
    assert!(w.party[0].damage_taken >= 33);
    let a = ai(&mut w, i);
    a.ranged = true;
    a.state = RANGED;
    w.level.objects[i].anim.script = 1;
    common::run_until(&mut w, 200, |w| ai_shots(w, i) == 2).expect("a second volley");
    assert_eq!(w.level.objects.len(), n + 3, "slots reused");
}

fn ai_shots(w: &World, i: usize) -> u32 {
    w.level.objects[i].monster.as_ref().unwrap().shots
}

/// magic.md, The area effect: the 13-cell diamond with falloff f, a straight line cut by
/// the first wall on it, a diagonal kept while either L path is open; e = d − (d/4)·f, so a
/// fireball's 57 does 57 / 43 / 29 / 15 at f = 0..3. Members and creatures with HP take it;
/// rats (not creatures) don't.
#[test]
fn area_damage_falloff_and_walls() {
    let Some(mut w) = common::wizard_in(ROOM, 10.5, 4.5) else {
        return;
    };
    let cells = area_cells(&w.level, (10, 4));
    assert_eq!(cells.len(), 13);
    let ring = |f| cells.iter().filter(|c| c.1 == f).count();
    assert_eq!((ring(0), ring(1), ring(2), ring(3)), (1, 4, 4, 4));
    let m1 = monster(&mut w, "monster7", 11.5, 4.5, 0, json!({}));
    let m2 = monster(&mut w, "monster7", 11.5, 5.5, 0, json!({}));
    let m3 = monster(&mut w, "monster7", 10.5, 6.5, 0, json!({}));
    let rat = monster(&mut w, "trat", 9.5, 4.5, 0, json!({}));
    w.area_damage((10, 4), 57);
    assert_eq!(w.party[0].damage_taken, 57);
    let hp = |w: &mut World, i| ai(w, i).hp;
    assert_eq!(
        (
            hp(&mut w, m1),
            hp(&mut w, m2),
            hp(&mut w, m3),
            hp(&mut w, rat)
        ),
        (200 - 43, 200 - 29, 200 - 15, 200)
    );
    // a wall east of the centre cuts (11,4) and (12,4); (11,5) stays by the south path
    let e = 4 * 40 + 11;
    w.level.tiles[e].block_west = true;
    let cells = area_cells(&w.level, (10, 4));
    let has = |p| cells.iter().any(|c| c.0 == p);
    assert!(!has((11, 4)) && !has((12, 4)) && has((11, 5)) && has((11, 3)));
    // and with the south path closed too, (11,5) goes
    w.level.tiles[5 * 40 + 11].block_west = true;
    w.level.tiles[5 * 40 + 10].block_north = true;
    let cells = area_cells(&w.level, (10, 4));
    assert!(!cells.iter().any(|c| c.0 == (11, 5)));
}

/// monsters.md Facings, "Death poses in one set only": the Lyncher's death script turns it
/// to facing 7 (`83 7`) and shows frames 7-9, its dissolving spirit, which only the 4th
/// direction pair's frame table holds (objects.md, Type modules). Whatever its facing when
/// killed, it dies through all three, and the image set drawn has them.
#[test]
fn the_lyncher_dissolves() {
    let Some(mut w) = common::wizard_on(12, 10.5, 10.5) else {
        return;
    };
    let i = w
        .level
        .objects
        .iter()
        .position(|o| o.type_name == "tlyncher")
        .expect("the Lyncher on level 13");
    w.level.objects[i].facing = 2;
    w.kill_monster(i);
    let mut shown = Vec::new();
    common::run_until(&mut w, 100, |w| {
        let o = &w.level.objects[i];
        if o.anim.script == 3 && !o.gone {
            shown.push((o.frame, o.facing));
        }
        o.gone
    })
    .expect("freed");
    for f in 7..=9 {
        assert!(shown.contains(&(f, 7)), "frame {f} at facing 7: {shown:?}");
    }
    let st = w.data.sprites["tlyncher"].as_ref().unwrap();
    let set = &st.facings[st.facing(7)];
    for f in 7..=9 {
        let fr = set
            .get(f)
            .and_then(|f| f.as_ref())
            .expect("baked death frame");
        assert!(fr.fixed, "frame {f}: a pose for one facing only");
    }
    assert!(
        st.facings[st.facing(2)].get(7).is_none(),
        "not in the other sets"
    );
}

/// monsters.md Death (`$154B4`), movement.md "Dropped items" (`api_8a` `$113AC`), combat.md
/// "Killing": retail level 2's monster7 11687 (HP 85) carries dagger 11996, which isn't
/// drawn and follows it. The wizard's DAMAGE tool takes 25 a click: 4 clicks. At HP 0 it
/// starts its death on its next AI tick (state 4, script 3, every 2nd tick); the death's
/// event bit 2 frees the record, which stays in place gone, and drops the dagger at its
/// position snapped to 1/8 cell. Shift+click (`kill_monster`) kills outright.
#[test]
fn killed_monster_dies_and_drops_its_loot() {
    let Some(mut w) = common::wizard_on(1, 10.5, 10.5) else {
        return;
    };
    let i = common::by_id(&w, 11687);
    let d = common::by_id(&w, 11996);
    assert_eq!(ai(&mut w, i).carries, Some(d));
    assert!(
        w.level.objects[d].carried,
        "carried: not drawn, not pickable"
    );
    for _ in 0..200 {
        w.step();
        let (o, it) = (&w.level.objects[i], &w.level.objects[d]);
        assert_eq!((it.x, it.y), (o.x, o.y), "the dagger follows");
    }
    let mut clicks = 0;
    while !w.damage_monster(i, 25) {
        clicks += 1;
    }
    assert_eq!(clicks + 1, 4, "85 HP: four clicks of 25");
    assert!(!w.damage_monster(i, 25), "nothing left to damage");
    let t = common::run_until(&mut w, 3, |w| {
        w.level.objects[i].monster.as_ref().unwrap().state == DYING
    })
    .expect("dying on its next AI tick");
    assert!(t <= 2);
    assert_eq!(w.level.objects[i].anim.script, 3, "the death script");
    let (x, y) = (w.level.objects[i].x, w.level.objects[i].y);
    let freed = common::run_until(&mut w, 200, |w| w.level.objects[i].gone).expect("freed");
    // retail-checks M6: a monster7 entering the death state is freed 21 ticks later (its
    // death script at +0x10 = 1, +0x11 = 0: every 2nd game tick; monsters.md, Freeze)
    assert_eq!(w.level.objects[i].type_name, "monster7");
    assert_eq!(freed, 21, "M6: freed 21 ticks after the death starts");
    assert!(w.level.objects[i].hidden);
    let it = &w.level.objects[d];
    assert!(!it.carried && !it.gone);
    // snapped to 1/8 cell; the nudge moves it only off a wall, and there is none here
    assert_eq!((it.x, it.y), (x & !0x1f, y & !0x1f));
    assert_eq!(ai(&mut w, i).carries, None);

    // Shift+click
    let Some(mut w) = common::wizard_on(1, 10.5, 10.5) else {
        return;
    };
    let j = common::by_id(&w, 10065);
    w.kill_monster(j);
    common::run_until(&mut w, 200, |w| w.level.objects[j].gone).expect("freed");
    assert!(
        !w.level.objects[common::by_id(&w, 11842)].carried,
        "the shield dropped"
    );
}

/// movement.md "Dropped items": the drop nudges the item 0x20 off a wall that a thin probe
/// finds on any side (`$9860`). A monster dying against an east wall leaves its loot 0x20
/// west of its snapped position.
#[test]
fn loot_is_nudged_off_walls() {
    let Some(mut w) = common::wizard_in(ROOM, 30.5, 4.5) else {
        return;
    };
    let item = w.place("tdagger", 0, 0, json!({"carried": true}));
    let i = monster(&mut w, "monster7", 38.75, 4.5, 0, json!({"carries": item}));
    w.level.objects[item].x = at(38.75);
    w.level.objects[item].y = at(4.5);
    w.kill_monster(i);
    common::run_until(&mut w, 200, |w| w.level.objects[i].gone).expect("freed");
    let it = &w.level.objects[item];
    assert!(!it.carried);
    assert_eq!((it.x, it.y), (at(38.75) - 0x20, at(4.5)));
}

/// deviations.md D-G1 (logic.md, Target lookup; monsters.md Death): retail events aimed at a
/// freed record still find it, and a show revives a dead monster7 into a crash (R2_logic_2).
/// Ours skips every action type on a freed record.
#[test]
fn events_on_a_freed_record_are_skipped() {
    let Some(mut w) = common::wizard_in(ROOM, 30.5, 4.5) else {
        return;
    };
    let i = monster(&mut w, "monster7", 10.5, 4.5, 0, json!({"hp": 30}));
    w.damage_monster(i, 30);
    common::run_until(&mut w, 200, |w| w.level.objects[i].gone).expect("freed");
    let before = (w.level.objects[i].x, w.level.objects[i].frame);
    for action in 0..8u16 {
        w.level.events.push(Event {
            remaining: 0,
            target: i,
            action,
            gate: None,
            retry: false,
        });
    }
    for _ in 0..20 {
        w.step();
    }
    let o = &w.level.objects[i];
    assert!(o.gone && o.hidden, "not revived");
    assert!(!o.change_requested && !o.on);
    assert_eq!((o.x, o.frame), before);
    assert_eq!(o.monster.as_ref().unwrap().state, DYING);
}

/// combat.md "Damage sources" with the wizard's powers: every hit is counted whole, before
/// FORCE (a pit's 5–20 and a monster's blow alike), and nothing else changes.
#[test]
fn damage_is_counted_before_force() {
    let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
        return;
    };
    w.damage_member(0, 20);
    w.damage_member(0, 1);
    assert_eq!(w.party[0].damage_taken, 21, "not 9 + 0 after FORCE");
    assert!(w.party[0].alive());
    // a dead monster is no target for damage
    let i = monster(&mut w, "monster7", 10.5, 4.5, 0, json!({"hp": 10}));
    assert!(w.damage_monster(i, 25));
    assert!(!w.damage_monster(usize::MAX, 25));
}

/// The wizard carries a light, a full torch's (`$24`), and play sees it: the cells around it
/// are lit in the sim's light field as a torch lights them (party.md, Spreading: 21 bright
/// and 16 dim cells at `$24`), so light-bound monsters (most level-2 skeletons) aren't held
/// back from it by the light-zone step (movement.md). Without it the wizard stands in the
/// dark of an unlit room.
#[test]
fn the_wizard_carries_a_light() {
    for light in [true, false] {
        let Some(mut w) = common::wizard_in(ROOM, 10.5, 4.5) else {
            return;
        };
        if !light {
            w.party[0].body.glow = None;
        }
        w.step();
        let count = |l: u8| {
            (0..w.level.height)
                .flat_map(|y| (0..w.level.width).map(move |x| (x, y)))
                .filter(|&(x, y)| w.level.light(x, y) == l)
                .count()
        };
        if light {
            assert_eq!(w.level.light(10, 4), 2, "bright where it stands");
            assert_eq!((count(2), count(1)), (21, 16), "a full torch's spread");
        } else {
            assert_eq!(count(2) + count(1), 0, "dark");
        }
    }
}

/// The swing script has four directional entries (`83 07 84 d` each) and is entered at
/// `+0x1D` = (facing & 6)·2 (`$10560`): a member swinging at a monster due east plays the
/// east entry, frames 16–19, in image set 7, never the north entry's 12–15 (which would
/// look like a swing to the north-west).
#[test]
fn a_swing_plays_its_directions_entry() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 6.5, 4.5) else {
        return;
    };
    let i = monster(&mut w, "monster7", 7.0, 4.5, 6, json!({"period": 1}));
    assert!(w.order_attack(0, i));
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..40 {
        w.step();
        let b = &w.party[0].body;
        if b.facing == 7 {
            frames.insert(b.frame);
        }
    }
    assert!(
        frames.iter().any(|f| (16..=19).contains(f)),
        "east entry: {frames:?}"
    );
    assert!(
        !frames.iter().any(|f| (12..=15).contains(f)),
        "not the north entry: {frames:?}"
    );
    // the bake reads those poses as retail draws them (bank 7 + the frame's offset): fixed
    // poses of the image set 7 shows, anchored as the module's frame table says
    let Some(Some(st)) = w.data.sprites.get("tplayer") else {
        return;
    };
    let set = &st.facings[st.facing(7)];
    for &f in &frames {
        let fi = set[f as usize].as_ref().expect("an image");
        assert!(fi.fixed, "frame {f} is a fixed pose");
        assert_eq!((fi.w, fi.x_off, fi.y_off), (16, -8, 1), "frame {f}");
    }
}

/// D-M4 as decided: only a wall *between* monster and member puts the member out of reach.
/// A monster alongside a wall, its box touching the wall (so its reach slab touches it too),
/// still bites the wizard beside it along the wall (the user's stuck skeleton: the first
/// implementation refused any slab touching a wall).
#[test]
fn a_wall_alongside_doesnt_block_the_reach() {
    let Some(mut w) = common::wizard_in(ROOM, 5.0 + 0.5, 1.2) else {
        return;
    };
    // at y 1.2 the monster's box (0x40) reaches row 1's north wall, and so does its reach
    // slab (retail's wall test, `collision::wall_free`); the wizard is 0x80 east
    let i = monster(&mut w, "monster7", 5.0, 1.2, 2, json!({"period": 1}));
    let (x, y) = (w.level.objects[i].x, w.level.objects[i].y);
    assert!(
        !ll_sim::collision::wall_free(&w.level, x + 0x40, y, 1, 0x40),
        "the slab touches the wall"
    );
    let a = ai(&mut w, i);
    a.state = ll_sim::monster::CHASE;
    a.target = Some(0);
    common::run_until(&mut w, 200, |w| {
        w.level.objects[i].monster.as_ref().unwrap().blows > 0
    })
    .expect("it bites along the wall");
}

/// D-M10, D-F5: a member off retail's lattice (the wizard at a step of 32.4 %: 83 units)
/// used to leave a chasing monster blocked a few units short of contact, out of its reach
/// slab, so it went melee → nobody in reach → chase → blocked, for ever. A blocked monster is
/// now in reach (the boxes less than 0x20 apart), and bites from every side.
#[test]
fn off_lattice_members_get_bitten() {
    let mut stuck = Vec::new();
    for (dx, dy) in [
        (-0x30, -0x175),
        (0x165, 0x2b),
        (0x5b, 0x185),
        (-0x18b, -0x6e),
        (0x93, -0x93),
        (-0xa1, 0xb7),
    ] {
        let Some(mut w) = common::wizard_in(ROOM, 10.5, 4.5) else {
            return;
        };
        let (mx, my) = (at(10.5), at(4.5));
        w.party[0].body.x = mx + dx;
        w.party[0].body.y = my + dy;
        let i = monster(
            &mut w,
            "monster7",
            10.5,
            4.5,
            0,
            json!({"period": 1, "aggression": 5}),
        );
        let a = ai(&mut w, i);
        a.state = ll_sim::monster::CHASE;
        a.target = Some(0);
        if common::run_until(&mut w, 300, |w| {
            w.level.objects[i].monster.as_ref().unwrap().blows > 0
        })
        .is_none()
        {
            stuck.push((dx, dy));
        }
    }
    assert!(stuck.is_empty(), "never bitten from {stuck:?}");
}
