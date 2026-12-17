//! Damage marks (`ll_sim::damage`; engine.md, Damage marks): every damage source marks its
//! hits with the target, the amount the panels would show and the party member who dealt
//! it, and `World::take_marks` drains them. Melee, the bow, a thrown item, a FIREBALL's
//! burst and LIGHTNING's area effect, a monster's blow and its fireball on a member, a pit
//! fall and starvation in Shadowlands; a gun's direct shot (friendly fire too) and an area
//! projectile in Shadoworlds.

use ll_sim::damage::{Mark, Struck};
use ll_sim::items::HAND;
use ll_sim::magic::CastClick;
use ll_sim::monster::{CHASE, RANGED};
use ll_sim::world::{Level, Tile};
use ll_sim::{Game, World};
use serde_json::{Value, json};

mod common;
use common::{at, give};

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
########################################
";

/// A frozen creature of type `ty` at (x, y) cells with `hp`, its territory the whole map.
fn creature(w: &mut World, ty: &str, x: f32, y: f32, params: Value) -> usize {
    let mut p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    if let (Some(p), Value::Object(extra)) = (p.as_object_mut(), params) {
        p.extend(extra);
    }
    let i = w.place(ty, at(x), at(y), p);
    w.level.objects[i].facing = 6;
    w.level.objects[i].frozen = true;
    i
}

fn hp(w: &World, i: usize) -> u16 {
    w.level.objects[i].monster.as_ref().unwrap().hp
}

/// Steps up to `max` ticks, collecting the marks each step leaves (drained as a front end
/// drains them).
fn marks_over(w: &mut World, max: u32) -> Vec<Mark> {
    let mut out = Vec::new();
    for _ in 0..max {
        w.step();
        out.extend(w.take_marks());
    }
    out
}

/// The marks on creature `i`, checked against its id.
fn on(w: &World, marks: &[Mark], i: usize) -> Vec<Mark> {
    let id = w.level.objects[i].id;
    marks
        .iter()
        .copied()
        .filter(|k| k.struck == Struck::Object { index: i, id })
        .collect()
}

/// A party melee blow marks the creature with the damage that came off its HP, dealt by
/// the striker; the marks are drained by `take_marks`.
#[test]
fn melee() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = creature(&mut w, "monster5", 7.5, 4.5, json!({"hp": 3000}));
    assert!(w.order_attack(0, i));
    let marks = marks_over(&mut w, 16 * 10);
    let hits = on(&w, &marks, i);
    assert!(!hits.is_empty(), "a blow landed");
    let total: u32 = hits.iter().map(|k| k.amount).sum();
    assert_eq!(total, 3000 - hp(&w, i) as u32);
    assert!(hits.iter().all(|k| k.by == Some(0) && k.amount > 0));
    assert!(hits.iter().all(|k| k.level == w.level.index));
    assert!(w.take_marks().is_empty(), "drained");
}

/// An arrow marks what it hits, dealt by the archer.
#[test]
fn bow() {
    let Some(mut w) = common::wizard_in(ROOM, 13.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tbow", HAND, json!({"charges": 15, "max": 15}));
    let i = creature(&mut w, "monster4", 20.5, 4.5, json!({"hp": 999}));
    assert!(w.order_attack(0, i));
    let marks = marks_over(&mut w, 60);
    let hits = on(&w, &marks, i);
    assert!(!hits.is_empty(), "an arrow hit");
    let total: u32 = hits.iter().map(|k| k.amount).sum();
    assert_eq!(total, 999 - hp(&w, i) as u32);
    assert!(hits.iter().all(|k| k.by == Some(0)));
}

/// A thrown item marks the creature it hits, dealt by the thrower.
#[test]
fn thrown() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = creature(&mut w, "monster5", 7.5, 4.5, json!({"hp": 100}));
    assert!(w.order_throw(0, at(7.5), at(4.5)));
    let marks = marks_over(&mut w, 40);
    let hits = on(&w, &marks, i);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].amount, 100 - hp(&w, i) as u32);
    assert_eq!(hits[0].by, Some(0));
}

/// A power-50 scroll of `spell` in the wizard's hand.
fn scroll(w: &mut World, spell: u64) -> usize {
    give(
        w,
        0,
        "tscroll",
        HAND,
        json!({"spell": spell, "charges": 50, "max": 50}),
    )
}

/// The wizard casts the hand's scroll at (x, y) cells.
fn cast_at(w: &mut World, x: f32, y: f32) -> CastClick {
    let t = w.cast_target_at(at(x), at(y));
    w.order_cast(0, at(x), at(y), t)
}

/// A FIREBALL's burst (the area effect) marks the creature it hits with the caster as the
/// dealer: retail's panels show nothing for it.
#[test]
fn fireball() {
    let Some(mut w) = common::wizard_in(ROOM, 10.5, 7.5) else {
        return;
    };
    w.party[0].sheet.magic_level = 4;
    scroll(&mut w, 0);
    let i = creature(&mut w, "monster3", 14.5, 7.5, json!({"hp": 300}));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    let marks = marks_over(&mut w, 80);
    let hits = on(&w, &marks, i);
    assert_eq!(hits.len(), 1, "{marks:?}");
    assert_eq!(hits[0].amount, 300 - hp(&w, i) as u32);
    assert_eq!(hits[0].by, Some(0));
    assert!(
        marks.iter().all(|k| k.struck != Struck::Member(0)),
        "the caster is far from the burst"
    );
}

/// LIGHTNING strikes with the fire callback at its cell: the creature there is marked, the
/// caster the dealer.
#[test]
fn lightning() {
    let Some(mut w) = common::wizard_in(ROOM, 6.5, 5.5) else {
        return;
    };
    w.party[0].sheet.magic_level = 4;
    scroll(&mut w, 9);
    let i = creature(&mut w, "monster3", 12.5, 5.5, json!({"hp": 300}));
    assert_eq!(cast_at(&mut w, 12.5, 5.5), CastClick::Ordered);
    let marks = marks_over(&mut w, 80);
    let hits = on(&w, &marks, i);
    assert_eq!(hits.len(), 1, "{marks:?}");
    assert_eq!(hits[0].amount, 300 - hp(&w, i) as u32);
    assert_eq!(hits[0].by, Some(0));
}

/// A monster's blow and its fireball mark the member with the whole hit (before FORCE),
/// dealt by nobody in the party; a blow of 0 marks nothing.
#[test]
fn monsters_hit_a_member() {
    let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
        return;
    };
    let i = creature(
        &mut w,
        "monster5",
        6.0,
        4.5,
        json!({"attack": 90, "period": 1}),
    );
    w.level.objects[i].frozen = false;
    let a = w.level.objects[i].monster.as_mut().unwrap();
    a.state = CHASE;
    a.target = Some(0);
    let mut marks = Vec::new();
    for _ in 0..400 {
        w.step();
        marks.extend(w.take_marks());
        if w.party[0].damage_taken > 0 {
            break;
        }
    }
    assert!(w.party[0].damage_taken > 0, "a blow lands");
    let mine: Vec<&Mark> = marks
        .iter()
        .filter(|k| k.struck == Struck::Member(0))
        .collect();
    assert!(!mine.is_empty());
    let total: u64 = mine.iter().map(|k| k.amount as u64).sum();
    assert_eq!(
        total, w.party[0].damage_taken,
        "the whole hit, before FORCE"
    );
    assert!(mine.iter().all(|k| k.by.is_none() && k.amount > 0));

    // a fireball from afar
    let Some(mut w) = common::wizard_in(ROOM, 10.5, 4.5) else {
        return;
    };
    let i = creature(
        &mut w,
        "monster7",
        4.5,
        4.5,
        json!({"attack": 10, "ranged": true, "aggression": 9}),
    );
    w.level.objects[i].frozen = false;
    w.level.objects[i].facing = 2;
    let a = w.level.objects[i].monster.as_mut().unwrap();
    a.state = RANGED;
    a.target = Some(0);
    let marks = marks_over(&mut w, 200);
    let mine: Vec<&Mark> = marks
        .iter()
        .filter(|k| k.struck == Struck::Member(0))
        .collect();
    assert_eq!(mine.first().map(|k| (k.amount, k.by)), Some((13, None)));

    // nothing for 0, nor for a dead member
    let Some(mut w) = common::wizard_in(ROOM, 6.5, 4.5) else {
        return;
    };
    w.damage_member(0, 0);
    assert!(w.take_marks().is_empty());
    w.party[0].life = ll_sim::sheet::Life::Dead;
    w.damage_member(0, 5);
    assert!(w.take_marks().is_empty());
}

/// A pit fall's damage marks the member at the landing, dealt by nobody; so does
/// starvation once strength is down to 1.
#[test]
fn falls_and_starvation() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    w.pathfinding = false;
    w.place(
        "tpit",
        at(6.5),
        at(2.5),
        json!({"dest_level": 1, "dest_x": 12.5, "dest_y": 1.5}),
    );
    w.order_walk(0, at(10.5), at(2.5));
    let marks = marks_over(&mut w, 120);
    let fall: Vec<&Mark> = marks
        .iter()
        .filter(|k| k.struck == Struck::Member(0))
        .collect();
    assert_eq!(fall.len(), 1, "{marks:?}");
    assert_eq!(fall[0].amount as u64, w.party[0].damage_taken);
    assert!((5..=20).contains(&fall[0].amount));
    assert_eq!(fall[0].by, None);

    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    let sh = &mut w.party[0].sheet;
    (sh.food, sh.water, sh.strength) = (0, 0, 1);
    let marks = marks_over(&mut w, 3000);
    assert!(
        marks
            .iter()
            .any(|k| k.struck == Struck::Member(0) && k.by.is_none()),
        "starving hurts"
    );
}

/// One Shadoworlds member (the SOLDIER) at `me` in an open synthetic room of w × h cells.
fn sw_room(w: i32, h: i32, me: (f32, f32)) -> Option<World> {
    let d = common::data(Game::Shadoworlds)?;
    let tiles = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            Tile {
                floor: Some(0),
                north: None,
                west: None,
                block_west: x == 0,
                block_north: y == 0,
            }
        })
        .collect();
    let mut wd = World::with_level(d, Level::test_level(w, h, tiles));
    let t = wd.rules.rules().party.template[1].clone();
    wd.party = vec![wd.new_member(&t, 0, at(me.0), at(me.1))];
    Some(wd)
}

/// A gun body of `body` frame in member 0's hand, a barrel of `barrel` frame in slot 1.
fn gun(w: &mut World, body: u16, barrel: u16) {
    let stock = json!({"frame": body, "charges": 50, "max": 50});
    give(w, 0, "tstock", HAND, stock);
    give(w, 0, "tbarrel", 1, json!({"frame": barrel}));
}

/// A gun's direct shots mark the creature with the shooter as the dealer; a member in the
/// line of fire is marked too, the shooter its dealer (friendly fire).
#[test]
fn gun_shots() {
    let Some(mut w) = sw_room(16, 12, (4.25, 5.25)) else {
        return;
    };
    gun(&mut w, 1, 0);
    let i = creature(
        &mut w,
        "monster6",
        8.25,
        5.25,
        json!({"hp": 999, "defence": 0}),
    );
    assert!(w.order_attack(0, i));
    let marks = marks_over(&mut w, 30);
    let hits = on(&w, &marks, i);
    assert!(!hits.is_empty());
    let total: u32 = hits.iter().map(|k| k.amount).sum();
    assert_eq!(total, 999 - hp(&w, i) as u32);
    assert!(hits.iter().all(|k| k.by == Some(0)));

    let Some(mut w) = sw_room(16, 12, (5.75, 5.25)) else {
        return;
    };
    let t = w.rules.rules().party.template[0].clone();
    let front = w.new_member(&t, 0, at(5.25), at(5.25));
    w.party.push(front);
    w.party[1].sheet.hp = 999;
    w.party[1].sheet.max_hp = 999;
    gun(&mut w, 1, 0);
    let i = creature(
        &mut w,
        "monster6",
        2.25,
        5.25,
        json!({"hp": 999, "defence": 0}),
    );
    assert!(w.order_attack(0, i));
    let marks = marks_over(&mut w, 12);
    let friendly: Vec<&Mark> = marks
        .iter()
        .filter(|k| k.struck == Struck::Member(1))
        .collect();
    assert_eq!(friendly.len(), 2, "{marks:?}");
    assert!(friendly.iter().all(|k| k.amount == 6 && k.by == Some(0)));
}

/// An area projectile's burst marks the creature and the shooter close to it, both dealt
/// by the shooter.
#[test]
fn gun_area() {
    let Some(mut w) = sw_room(16, 12, (4.25, 5.5)) else {
        return;
    };
    w.party[0].sheet.hp = 999;
    w.party[0].sheet.max_hp = 999;
    gun(&mut w, 1, 2);
    let i = creature(
        &mut w,
        "monster6",
        5.75,
        5.5,
        json!({"hp": 999, "defence": 0}),
    );
    assert!(w.order_attack(0, i));
    let marks = marks_over(&mut w, 20);
    let hits = on(&w, &marks, i);
    assert!(!hits.is_empty());
    assert_eq!(
        hits.iter().map(|k| k.amount).sum::<u32>(),
        999 - hp(&w, i) as u32
    );
    assert!(hits.iter().all(|k| k.by == Some(0)));
    assert!(
        marks
            .iter()
            .any(|k| k.struck == Struck::Member(0) && k.by == Some(0)),
        "the blast reaches the shooter"
    );
}
