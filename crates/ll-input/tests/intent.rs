//! What a click with the game's normal cursor means (`ll_input::intent`): retail's cursor
//! modes folded into one (interaction.md "From click to action"; deviations.md D-C11), over
//! the sim's own checks, so the cursor only offers what the order would accept.

#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use common::{at, by_id, give};
use ll_input::{Intent, intent};
use ll_sim::items::HAND;
use serde_json::json;

/// interaction.md, Mode 6: a lock takes a key, not a weapon and not an empty hand; an item on
/// the cursor is judged instead of the hand's.
#[test]
fn a_lock_takes_the_key() {
    let Some(mut w) = common::bare_wizard_on(1, 41.5, 6.5) else {
        return;
    };
    let lock = by_id(&w, 10052);
    assert_eq!(intent(&w, 0, lock, None), None, "empty hand");
    let sword = give(&mut w, 0, "tsword", HAND, json!({}));
    assert_eq!(intent(&w, 0, lock, None), None, "a weapon");
    let key = give(&mut w, 0, "tkey", 1, json!({"key_code": 1}));
    assert_eq!(
        intent(&w, 0, lock, Some(key)),
        Some(Intent::Use(lock)),
        "key on the cursor"
    );
    assert_eq!(
        intent(&w, 0, lock, Some(sword)),
        None,
        "sword on the cursor"
    );
    assert!(w.move_slot(0, 1, HAND));
    assert_eq!(
        intent(&w, 0, lock, None),
        Some(Intent::Use(lock)),
        "key in the hand"
    );
}

/// Creatures are attacked, except rats (combat.md, C4); items are taken; nothing but a use
/// is meant with an item on the cursor.
#[test]
fn monsters_and_items() {
    let Some(mut w) = common::wizard_in("......\n......\n......", 0.5, 0.5) else {
        return;
    };
    let p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    let m = w.place("monster5", at(3.5), at(1.5), p.clone());
    let rat = w.place("trat", at(4.5), at(1.5), p);
    let food = w.place("tfood", at(2.5), at(2.5), json!({}));
    assert_eq!(intent(&w, 0, m, None), Some(Intent::Attack(m)));
    assert_eq!(intent(&w, 0, rat, None), None, "rats can't be attacked");
    assert_eq!(intent(&w, 0, food, None), Some(Intent::Take(food)));
    let key = give(&mut w, 0, "tkey", 1, json!({}));
    assert_eq!(intent(&w, 0, food, Some(key)), None);
    assert_eq!(intent(&w, 0, m, Some(key)), None);
}

/// A fountain fills the empty flask in the hand (use), else gives a drink (examine). An
/// altar is offered only for what its charge would restore (`use_would_act`, D-C11): not
/// for an empty hand or a sword in perfect condition, which retail would take and waste the
/// altar's single charge on; a worn sword, yes.
#[test]
fn fountains_and_altars() {
    let Some(mut w) = common::wizard_in("......\n......\n......", 0.5, 0.5) else {
        return;
    };
    let f = w.place("fountain", at(3.0), at(1.0), json!({}));
    let a = w.place("altar", at(5.0), at(1.0), json!({}));
    w.level.objects[a].charges = 1; // every retail altar has one use (interaction.md)
    assert_eq!(intent(&w, 0, f, None), Some(Intent::Drink(f)));
    assert_eq!(intent(&w, 0, a, None), None, "nothing in hand to restore");
    give(&mut w, 0, "tflask", HAND, json!({}));
    assert_eq!(intent(&w, 0, f, None), Some(Intent::Use(f)));
    let sword = give(&mut w, 0, "tsword", 1, json!({}));
    let full = w.level.objects[sword].max_charges;
    w.level.objects[sword].charges = full;
    assert_eq!(intent(&w, 0, a, Some(sword)), None, "a perfect sword");
    w.level.objects[sword].charges = full - 10;
    assert_eq!(
        intent(&w, 0, a, Some(sword)),
        Some(Intent::Use(a)),
        "a worn one"
    );
}

/// Signs are read and levers pulled, on a retail level: every object's intent agrees with the
/// sim's checks, in the cursor's order.
#[test]
fn every_object_on_level_3() {
    let Some(w) = common::bare_wizard_on(2, 22.5, 49.5) else {
        return;
    };
    let (mut read, mut operate) = (0, 0);
    for (i, o) in w.level.objects.iter().enumerate() {
        let want = if o.gone || o.hidden {
            None
        } else if w.message(i).is_some() {
            read += 1;
            Some(Intent::Read(i))
        } else if o.attackable() {
            Some(Intent::Attack(i))
        } else if w.can_take(i) {
            Some(Intent::Take(i))
        } else if w.can_operate(i) {
            operate += 1;
            Some(Intent::Operate(i))
        } else if w.use_would_act(i, None) {
            Some(Intent::Use(i))
        } else if w.can_examine(i) && o.beh.uses.is_some() {
            Some(Intent::Drink(i))
        } else {
            None
        };
        assert_eq!(intent(&w, 0, i, None), want, "object {i} ({})", o.type_name);
    }
    assert!(
        read > 0 && operate > 0,
        "level 3 has signs ({read}) and levers ({operate})"
    );
}

/// A panel button forces a cursor mode (party.md, Commands and the leader; interaction.md,
/// the pickers by mode): each mode offers only its own targets, and what retail's picker
/// accepts even when the normal cursor holds back (D-C11), but at an altar only what its
/// charge would restore (D-O14: not a perfect sword, a worn one yes).
#[test]
fn forced_modes() {
    use ll_input::mode_intent;
    use ll_sim::panel::Mode;
    let Some(mut w) = common::wizard_in("........\n........\n........", 0.5, 0.5) else {
        return;
    };
    let p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    let mon = w.place("monster5", at(3.5), at(1.5), p);
    let food = w.place("tfood", at(2.5), at(2.5), json!({}));
    let f = w.place("fountain", at(3.0), at(1.0), json!({}));
    let a = w.place("altar", at(5.0), at(1.0), json!({}));
    w.level.objects[a].charges = 1;
    let sword = give(&mut w, 0, "tsword", HAND, json!({}));
    let full = w.level.objects[sword].max_charges;
    w.level.objects[sword].charges = full;
    let mi = |w: &ll_sim::World, i, mode| mode_intent(w, 0, i, mode, None);
    // take: items only
    assert_eq!(mi(&w, food, Mode::Take), Some(Intent::Take(food)));
    assert_eq!(mi(&w, mon, Mode::Take), None);
    // attack/use: creatures, and an altar with what it would restore
    assert_eq!(mi(&w, mon, Mode::AttackUse), Some(Intent::Attack(mon)));
    assert_eq!(mi(&w, food, Mode::AttackUse), None);
    assert_eq!(intent(&w, 0, a, None), None, "the normal cursor holds back");
    assert_eq!(mi(&w, a, Mode::AttackUse), None, "forced: a perfect sword");
    w.level.objects[sword].charges = full - 10;
    assert_eq!(
        mi(&w, a, Mode::AttackUse),
        Some(Intent::Use(a)),
        "a worn one"
    );
    assert_eq!(
        mi(&w, f, Mode::AttackUse),
        None,
        "a fountain refuses a sword"
    );
    // examine: the fountain and food on the floor
    assert_eq!(mi(&w, f, Mode::Examine), Some(Intent::Drink(f)));
    assert_eq!(mi(&w, food, Mode::Examine), Some(Intent::Drink(food)));
    assert_eq!(mi(&w, mon, Mode::Examine), None);
    // walking and putting are floor clicks
    for m in [Mode::Walk, Mode::Formation, Mode::PutThrow] {
        assert_eq!(mi(&w, food, m), None);
        assert_eq!(mi(&w, mon, m), None);
    }
}

/// Level 1's two signs stacked at (25.875, 17.5): retail's examine picker scans the object
/// table from its end, so a click there always reads the later one, 12068 "THE SHADOWLANDS",
/// never 10014 (`pick_examine_target` `$B396`; confirmed in the emulator, SIGN.py click-2).
#[test]
fn stacked_signs_read_the_later_one() {
    let Some(w) = common::bare_wizard_on(0, 23.5, 17.5) else {
        return;
    };
    let (a, b) = (by_id(&w, 10014), by_id(&w, 12068));
    assert!(a < b);
    let mut cam = ll_render::Camera::new();
    cam.focus = ll_render::glam::Vec2::new(25.875, 17.5);
    let size = (1280, 800);
    let mut hits = std::collections::HashSet::new();
    for dy in (-20..=20).step_by(4) {
        for dx in (-20..=20).step_by(4) {
            let c = (640.0 + dx as f32, 400.0 + dy as f32 - 10.0);
            if let Some(i) = ll_input::pick(&w, &cam, size, c) {
                hits.insert(i);
            }
        }
    }
    assert!(hits.contains(&b), "{hits:?}");
    assert!(!hits.contains(&a), "{hits:?}");
}
