//! The character sheet and a member's life (docs/party.md "The party's records", "Food,
//! water, rest"; docs/combat.md "Damage, HP and FORCE", "Death and resurrection",
//! "Experience and levels"), with the wizard and ordinary (mortal) members.

use ll_sim::World;
use ll_sim::items::{ARMOUR_SLOT, HAND};
use ll_sim::party::Member;
use ll_sim::sheet::{Life, Sheet};
use serde_json::json;

mod common;
use common::{at, give};

const ROOM: &str = "
##########################
#........................#
#........................#
#........................#
#........................#
#........................#
#........................#
##########################
";

/// A mortal member with the template `name`'s sheet at (x, y) cells; its index.
fn mortal(w: &mut World, name: &str, x: f32, y: f32) -> usize {
    let r = w.rules.rules();
    let t = r.party.template(name).unwrap().clone();
    let sheet = Sheet::from_template(r, &t, name);
    let mut m = Member::mortal(sheet, w.level.index, at(x), at(y), (0x40, 0x40));
    m.body.weight = 90;
    w.party.push(m);
    w.party.len() - 1
}

/// The wizard's sheet starts from the quickstart WARRIOR (party.md, The template party: combat
/// 2, magic 1, strength 20, HP 20; food, water and FORCE 70, armour 0), named WIZARD, with
/// magic level 4 (a wizard power: every spell castable) and its kit: a full sword in hand, a
/// frame-0 shield worn (armour 10, balance.md Shields), a spare unlit torch, a ration, and
/// three spell books in the pack's last slots holding every spell once, at power 50.
#[test]
fn the_wizard_is_a_warrior_with_a_kit() {
    let Some(w) = common::kitted_wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    let s = &w.party[0].sheet;
    assert_eq!(s.name, "WIZARD");
    assert_eq!(
        (
            s.combat_level,
            s.magic_level,
            s.strength,
            s.max_strength,
            s.hp,
            s.max_hp
        ),
        (2, 4, 20, 20, 20, 20)
    );
    assert_eq!((s.food, s.water, s.force, s.armour), (70, 70, 70, 0));
    assert_eq!(s.countdowns, [600, 500, 700]);
    let kind = |slot| w.slot_object(0, slot).map(|o| o.type_name.as_str());
    assert_eq!(kind(HAND), Some("tsword"));
    assert_eq!(kind(ARMOUR_SLOT), Some("shield"));
    assert_eq!(kind(1), Some("ttorch"));
    assert_eq!(kind(2), Some("tfood"));
    assert_eq!(w.slot_object(0, HAND).unwrap().charges, 99);
    assert!(
        !w.slot_object(0, 1).unwrap().lit,
        "the spare torch is unlit"
    );
    assert_eq!(w.armour(0), 10, "the shield's armour");
    let magic = &w.rules.rules().magic;
    let mut spells = Vec::new();
    for slot in 13..16 {
        assert_eq!(kind(slot), Some("tbook"));
        let book = w.slot(0, slot).unwrap();
        assert!(w.contents(book).len() <= 6);
        for p in w.contents(book) {
            let o = &w.level.objects[p];
            assert_eq!((o.charges, o.max_charges, o.carried), (50, 50, true));
            let sp = o.spell().unwrap();
            assert!(magic.spells[sp].min_level <= s.magic_level);
            spells.push(sp);
        }
    }
    assert_eq!(spells, (0..magic.spells.len()).collect::<Vec<_>>());
    // sword 10 + shield 20 + torch 13 + ration 2 and the books with their pages, of a
    // capacity of (20 + 30)·4
    let books: i32 = (13..16)
        .map(|k| w.slot(0, k).unwrap())
        .flat_map(|b| std::iter::once(b).chain(w.contents(b)))
        .map(|i| w.level.objects[i].weight as i32)
        .sum();
    assert_eq!(w.carried_weight(0), 45 + books);
    assert_eq!(w.rules.rules().party.capacity(20), 200);
}

/// combat.md, Applying it (C5): FORCE soaks min(d/2 + 1, FORCE) and the rest comes off HP:
/// 3 → 1, 4 → 1, 5 → 2, 10 → 4, 20 → 9 reach HP. The hits of one tick are soaked together.
#[test]
fn force_soaks_the_tick_s_damage() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    for (d, through) in [(1, 0), (2, 0), (3, 1), (4, 1), (5, 2), (10, 4), (20, 9)] {
        w.party.clear();
        let m = mortal(&mut w, "WARRIOR", 5.5, 3.5);
        w.party[m].sheet.hp = 100;
        w.party[m].sheet.max_hp = 100;
        w.damage_member(m, d);
        w.step();
        assert_eq!(100 - w.party[m].sheet.hp, through, "a hit of {d}");
        assert_eq!(w.party[m].damage_taken, d as u64, "counted before FORCE");
    }
    // two hits of 2 in one tick: 4 pending, 3 soaked, 1 through
    w.party.clear();
    let m = mortal(&mut w, "WARRIOR", 5.5, 3.5);
    w.damage_member(m, 2);
    w.damage_member(m, 2);
    w.step();
    assert_eq!((w.party[m].sheet.hp, w.party[m].sheet.force), (19, 67));
    // no FORCE left: everything reaches HP, which stops at 0 for a mortal
    w.party[m].sheet.force = 0;
    w.damage_member(m, 50);
    w.step();
    assert_eq!(w.party[m].sheet.hp, 0);
}

/// design.md, Wizard mode: the wizard's HP is tracked for real and goes below 0, but it never
/// dies; infinite FORCE keeps the pool full, so it soaks its share of every hit.
#[test]
fn the_wizard_never_dies() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    w.damage_member(0, 1000);
    w.step();
    let m = &w.party[0];
    // 70 soaked (all the FORCE there was), 930 through
    assert_eq!(m.sheet.hp, 20 - 930);
    assert_eq!(m.sheet.force, 70, "refilled");
    assert_eq!(m.damage_taken, 1000);
    for _ in 0..30 {
        w.step();
    }
    assert_eq!(w.party[0].life, Life::Alive);
    assert!(w.party[0].alive(), "monsters still see it");
}

/// combat.md, Death and resurrection: at HP 0 a mortal member plays its death (about 10
/// ticks, S3), then leaves bones holding its FORCE + 1 (weight 90) and its inventory laid out
/// in its cell (x low 0x60.., y 0x40.., row by row); strength back to max, armour 0. It is out
/// of play: not alive, not solid, following its bones.
#[test]
fn a_member_dies_into_bones() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let m = mortal(&mut w, "ORC", 10.5, 3.5);
    let sword = give(&mut w, m, "tsword", HAND, json!({"charges": 50}));
    let food = give(&mut w, m, "tfood", 2, json!({"charges": 50}));
    w.party[m].sheet.strength = 5;
    w.party[m].sheet.force = 30;
    w.party[m].sheet.hp = 0;
    w.step();
    assert!(matches!(w.party[m].life, Life::Dying(_)));
    assert!(!w.party[m].alive());
    // the death script 3 plays: turned to facing 0, frames 28-32 (combat.md, Party
    // animation scripts), the last held until the death event
    let mut shown = Vec::new();
    let t = common::run_until(&mut w, 30, |w| {
        let b = &w.party[m].body;
        if !b.hidden {
            shown.push((b.frame, b.facing));
        }
        w.party[m].life == Life::Dead
    })
    .unwrap()
        + 1;
    assert!((9..=11).contains(&t), "death after {t} ticks");
    for f in 28..=32 {
        assert!(shown.contains(&(f, 0)), "frame {f} at facing 0: {shown:?}");
    }
    assert_eq!(shown.last(), Some(&(32, 0)), "{shown:?}");
    let bones = w
        .level
        .objects
        .iter()
        .position(|o| o.bones_of == Some(m))
        .expect("bones");
    let b = &w.level.objects[bones];
    assert_eq!((b.x, b.y, b.charges, b.weight), (at(10.5), at(3.5), 31, 90));
    let (cx, cy) = (at(10.0), at(3.0));
    assert_eq!(
        (w.level.objects[sword].x, w.level.objects[sword].y),
        (cx + 0x60, cy + 0x40)
    );
    assert_eq!(
        (w.level.objects[food].x, w.level.objects[food].y),
        (cx + 0xA0, cy + 0x40)
    );
    assert!(!w.level.objects[sword].carried);
    let mb = &w.party[m];
    assert!(mb.slots.iter().all(Option::is_none));
    assert!(mb.body.hidden, "no scan sees it");
    assert_eq!((mb.sheet.strength, mb.sheet.armour), (17, 0));
    assert!(!w.party_dead(), "the wizard lives");
    // the dead member follows its bones
    w.level.objects[bones].x = at(12.5);
    w.step();
    assert_eq!(w.party[m].body.x, at(12.5));
}

/// party.md, Food, water, rest (T4): food drops every 600 ticks and water every 500; every
/// 700 ticks a fed member regains 3 strength, or, at full strength, 3 HP (up to max).
#[test]
fn metabolism_awake() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    w.party[0].sheet.hp = 10;
    let mut food_drops = Vec::new();
    let mut water_drops = Vec::new();
    let mut hp_rises = Vec::new();
    let (mut f, mut wa, mut hp) = (70, 70, 10);
    for t in 1..=2100u32 {
        w.step();
        let s = &w.party[0].sheet;
        if s.food != f {
            food_drops.push(t);
            f = s.food;
        }
        if s.water != wa {
            water_drops.push(t);
            wa = s.water;
        }
        if s.hp != hp {
            hp_rises.push((t, s.hp - hp));
            hp = s.hp;
        }
    }
    assert_eq!(food_drops, [600, 1200, 1800]);
    assert_eq!(water_drops, [500, 1000, 1500, 2000]);
    assert_eq!(hp_rises, [(700, 3), (1400, 3), (2100, 3)]);
    // strength below max is regained first
    w.party[0].sheet.strength = 15;
    for _ in 0..700 {
        w.step();
    }
    assert_eq!((w.party[0].sheet.strength, w.party[0].sheet.hp), (18, 19));
}

/// party.md, Sleep (P4): asleep, food drops every 60 ticks, water every 50, and a hurt member
/// at full strength regains 3 HP every 100. Damage that gets past FORCE wakes it.
#[test]
fn metabolism_asleep() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let m = mortal(&mut w, "WARRIOR", 5.5, 3.5);
    w.party[m].sheet.hp = 5;
    w.set_asleep(m, true);
    for _ in 0..500 {
        w.step();
    }
    let s = &w.party[m].sheet;
    assert_eq!(s.hp, 20, "5 → 20 in about 500 ticks");
    assert_eq!((s.food, s.water), (70 - 8, 70 - 10));
    // a hit FORCE soaks whole doesn't wake it; one that gets through does
    w.damage_member(m, 2);
    w.step();
    assert!(w.party[m].asleep);
    w.damage_member(m, 10);
    w.step();
    assert!(!w.party[m].asleep);
}

/// party.md, Starvation: with food or water at 0 the regeneration tick takes strength (−1,
/// −3 with both empty) down to 1; at strength 1 the same amount becomes damage.
#[test]
fn starvation() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let m = mortal(&mut w, "WARRIOR", 5.5, 3.5);
    w.party[m].sheet.food = 0;
    w.party[m].sheet.countdowns = [10_000, 10_000, 1];
    w.step();
    assert_eq!(w.party[m].sheet.strength, 19);
    w.party[m].sheet.water = 0;
    w.party[m].sheet.countdowns[2] = 1;
    w.step();
    assert_eq!(w.party[m].sheet.strength, 16);
    w.party[m].sheet.strength = 1;
    w.party[m].sheet.countdowns[2] = 1;
    w.step();
    assert_eq!(w.party[m].damage_taken, 3, "starving at strength 1 hurts");
}

/// combat.md, Experience and levels: the XP must exceed the threshold (800 from combat level
/// 2), which is subtracted; the maxima rise (strength +4..8, HP +5..12), current values don't.
#[test]
fn level_up() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    w.party[0].sheet.combat_xp = 800;
    w.step();
    assert_eq!(w.party[0].sheet.combat_level, 2, "800 isn't over 800");
    w.party[0].sheet.combat_xp = 801;
    w.party[0].sheet.magic_xp = 401;
    w.step();
    let s = &w.party[0].sheet;
    assert_eq!((s.combat_level, s.combat_xp), (3, 1));
    assert_eq!((s.magic_level, s.magic_xp), (2, 1));
    assert!((24..=28).contains(&s.max_strength), "{}", s.max_strength);
    // +5..12 for combat and +3..10 for magic
    assert!((28..=42).contains(&s.max_hp), "{}", s.max_hp);
    assert_eq!((s.strength, s.hp), (20, 20));
}

/// movement.md, Encumbrance: over `(strength + 30)·4` the member walks at half step (0x10);
/// bones weigh ×4, so carrying a member's bones (360) overloads a strength-20 member.
#[test]
fn overloaded_walks_at_half_step() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    w.party[0].body.facing = 2;
    w.order_walk(0, at(5.5), at(3.5));
    let light = common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    give(&mut w, 0, "tbones", HAND, json!(null));
    assert_eq!(w.carried_weight(0), 360);
    w.order_walk(0, at(7.5), at(3.5));
    let heavy = common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert!(w.party[0].overloaded);
    assert_eq!((light, heavy), (17, 33));
}

/// party.md, Eating and drinking: a flask's frame is its potion (power 50): strength +12 for
/// 1300 ticks, armour +12 for 1200, then each boost takes away only its own amount (D-F3);
/// drinking leaves an empty flask. Food adds its nourishment and is gone.
#[test]
fn potions_and_food() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    let flask = give(&mut w, 0, "tflask", 3, json!({"charges": 50, "frame": 3}));
    assert!(w.consume(0, 3));
    assert_eq!(w.party[0].sheet.strength, 32);
    assert_eq!(w.level.objects[flask].frame, 0, "an empty flask");
    assert!(!w.consume(0, 3), "nothing left to drink");
    give(&mut w, 0, "tflask", 4, json!({"charges": 50, "frame": 4}));
    assert!(w.consume(0, 4));
    assert_eq!(w.armour(0), 22, "shield 10 + 12");
    for _ in 0..1199 {
        w.step();
    }
    assert_eq!(w.armour(0), 22);
    w.step();
    assert_eq!(w.armour(0), 10, "the armour boost ran out after 1200 ticks");
    assert_eq!(w.party[0].sheet.strength, 32);
    for _ in 0..100 {
        w.step();
    }
    assert_eq!(w.party[0].sheet.strength, 20, "and strength after 1300");
    // the ration (slot 2): food + 50, capped at 70
    w.party[0].sheet.food = 30;
    let ration = w.slot(0, 2).unwrap();
    assert!(w.consume(0, 2));
    assert_eq!(w.party[0].sheet.food, 70);
    assert!(w.level.objects[ration].gone);
    assert_eq!(w.slot(0, 2), None);
    // water and heal
    w.party[0].sheet.water = 3;
    w.party[0].sheet.hp = 1;
    give(&mut w, 0, "tflask", 5, json!({"charges": 50, "frame": 1}));
    give(&mut w, 0, "tflask", 6, json!({"charges": 50, "frame": 5}));
    assert!(w.consume(0, 5) && w.consume(0, 6));
    assert_eq!((w.party[0].sheet.water, w.party[0].sheet.hp), (70, 20));
}

/// BALANCING (`World::balance`): FOOD and WATER set their periods (1 per 1200 and 1000
/// ticks, or 300 and 250); regeneration keeps retail's 700. A countdown already running
/// finishes first when the period grows (a new member's starts at retail's), and is cut
/// short at once when it shrinks. OFF: nothing is lost, regeneration goes on.
#[test]
fn food_and_water_rates() {
    use ll_sim::Rate::{Every, Never};
    for (rates, food, water) in [
        ((1200, 1000), [600, 1800], [500, 1500]),
        ((300, 250), [300, 600], [250, 500]),
    ] {
        let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
            return;
        };
        w.balance.food = Every(rates.0);
        w.balance.water = Every(rates.1);
        w.party[0].sheet.hp = 10;
        let (mut food_drops, mut water_drops, mut hp_rises) = (Vec::new(), Vec::new(), Vec::new());
        let (mut f, mut wa, mut hp) = (70, 70, 10);
        for t in 1..=2400u32 {
            w.step();
            let s = &w.party[0].sheet;
            if s.food != f {
                food_drops.push(t);
                f = s.food;
            }
            if s.water != wa {
                water_drops.push(t);
                wa = s.water;
            }
            if s.hp != hp {
                hp_rises.push(t);
                hp = s.hp;
            }
        }
        assert_eq!(food_drops[..2], food, "{rates:?}");
        assert_eq!(water_drops[..2], water, "{rates:?}");
        assert_eq!(
            hp_rises[..2],
            [700, 1400],
            "regeneration unchanged at {rates:?}"
        );
    }
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    w.balance.food = Never;
    w.balance.water = Never;
    w.party[0].sheet.hp = 10;
    for _ in 0..3000 {
        w.step();
    }
    let s = &w.party[0].sheet;
    assert_eq!((s.food, s.water), (70, 70), "off: nothing lost");
    assert!(s.hp > 10, "regeneration goes on");
}
