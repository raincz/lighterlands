//! The member panel's buttons (ui.md, Buttons; party.md, Commands and the leader, panel
//! buttons `$A800`): what a press does to the member and which cursor mode it leaves on,
//! the put/throw split, the light flag and the damage numbers the panel shows.

use ll_sim::items::HAND;
use ll_sim::panel::{Button, Mode};
use ll_sim::sheet::Life;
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
##########################
";

/// `$AA28`: every press wakes the member and cancels its walk and waiting orders.
#[test]
fn a_press_wakes_and_cancels() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    w.order_walk(0, at(12.5), at(3.5));
    w.step();
    assert!(w.party[0].target.is_some());
    assert_eq!(w.panel_press(0, Button::Walk, None), Some(Mode::Walk));
    assert_eq!(w.party[0].target, None, "the walk is cancelled");
    w.set_asleep(0, true);
    assert_eq!(
        w.panel_press(0, Button::Head, None),
        Some(Mode::Examine),
        "a sleeper's press works"
    );
    assert!(!w.party[0].asleep, "and wakes it");
}

/// The modes each button turns on, and the two that depend on the attack/use mode (`$A95C`,
/// `$A9DA`).
#[test]
fn modes_by_button() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let p = |w: &mut ll_sim::World, b, mode| w.panel_press(0, b, mode);
    assert_eq!(p(&mut w, Button::Walk, None), Some(Mode::Walk));
    assert_eq!(p(&mut w, Button::Formation, None), Some(Mode::Formation));
    assert_eq!(p(&mut w, Button::AttackUse, None), Some(Mode::AttackUse));
    // the right arm: take, or with a hand item in the attack/use mode put/throw
    let attack = Some(Mode::AttackUse);
    assert_eq!(
        p(&mut w, Button::Take, attack),
        Some(Mode::Take),
        "empty hand"
    );
    give(&mut w, 0, "tsword", HAND, json!({}));
    assert_eq!(p(&mut w, Button::Take, None), Some(Mode::Take));
    assert_eq!(p(&mut w, Button::Take, attack), Some(Mode::PutThrow));
    // the head: examine, or in the attack/use mode eat what is edible in the hand
    assert_eq!(
        p(&mut w, Button::Head, attack),
        Some(Mode::Examine),
        "a sword isn't eaten"
    );
    assert!(w.move_slot(0, HAND, 3));
    let food = give(&mut w, 0, "tfood", HAND, json!({"charges": 30}));
    w.party[0].sheet.food = 10;
    assert_eq!(p(&mut w, Button::Head, None), Some(Mode::Examine));
    assert_eq!(w.slot(0, HAND), Some(food), "examine eats nothing");
    assert_eq!(p(&mut w, Button::Head, attack), None, "eaten now, no mode");
    assert_eq!(w.party[0].sheet.food, 40);
    assert_ne!(w.slot(0, HAND), Some(food));
}

/// Buttons 0 and 1 rotate the ring one step (party.md, Inventory): forward sends the hand
/// to slot 15 and makes slot 1 the hand; they leave no mode.
#[test]
fn ring_buttons() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let a = give(&mut w, 0, "tsword", HAND, json!({}));
    let b = give(&mut w, 0, "tfood", 1, json!({}));
    let walk = Some(Mode::Walk);
    assert_eq!(w.panel_press(0, Button::RingForward, walk), None);
    assert_eq!((w.slot(0, HAND), w.slot(0, 15)), (Some(b), Some(a)));
    w.panel_press(0, Button::RingBack, None);
    assert_eq!((w.slot(0, HAND), w.slot(0, 1)), (Some(a), Some(b)));
}

/// A dead member's panel runs no button (`$A68A`: cursor mode 7).
#[test]
fn the_dead_press_nothing() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let a = give(&mut w, 0, "tsword", HAND, json!({}));
    w.party[0].life = Life::Dead;
    assert_eq!(w.panel_press(0, Button::Walk, None), None);
    assert_eq!(w.panel_press(0, Button::RingForward, None), None);
    assert_eq!(w.slot(0, HAND), Some(a), "the ring didn't turn");
}

/// Mode 5: a point near (max + min / 4 under a cell) gets the hand item put there; a farther one gets it
/// thrown (party.md, Commands: commands 2 and 5).
#[test]
fn put_or_throw() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let a = give(&mut w, 0, "tsword", HAND, json!({}));
    assert!(w.order_put_or_throw(0, at(4.25), at(3.5)));
    common::run_order(&mut w, 0, 200);
    assert_eq!(w.slot(0, HAND), None, "put down");
    let o = &w.level.objects[a];
    assert!(!o.carried && (o.x, o.y) == (at(4.25) & !0x1f, at(3.5)));
    assert!(!o.airborne(), "put, not thrown");
    let b = give(&mut w, 0, "tsword", HAND, json!({}));
    let here = w.party[0].body.x;
    assert!(w.order_put_or_throw(0, here + at(5.0), at(3.5)));
    assert_eq!(w.slot(0, HAND), None);
    assert!(w.level.objects[b].airborne(), "thrown at once");
    // the octagonal distance (`$B4E4`–`$B506`): under a cell on both axes, but
    // 240 + 100 / 4 = 265 is not near, so it is thrown
    let c = give(&mut w, 0, "tsword", HAND, json!({}));
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert!(w.put_near(0, x + 240, y + 60), "240 + 60 / 4 = 255");
    assert!(!w.put_near(0, x + 240, y + 100));
    assert!(w.order_put_or_throw(0, x + 240, y + 100));
    assert!(w.level.objects[c].airborne(), "265 throws");
    assert!(
        !w.order_put_or_throw(0, at(5.0), at(3.5)),
        "nothing in the hand"
    );
}

/// The flame (ctrl `+0x2A` bit 0): a lit torch in the ring gives light; an unlit one
/// doesn't; the wizard has its own light.
#[test]
fn gives_light() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    assert!(w.gives_light(0), "the wizard's own light");
    w.party[0].powers.light = false;
    assert!(!w.gives_light(0));
    give(&mut w, 0, "ttorch", 4, json!({"charges": 30}));
    w.step();
    let lit = w.level.objects[w.slot(0, 4).unwrap()].lit;
    assert_eq!(w.gives_light(0), lit, "follows the torch");
    assert!(w.move_slot(0, 4, HAND));
    if !lit {
        assert!(w.toggle_torch(0));
        common::run_until(&mut w, 20, |w| w.gives_light(0)).expect("lit");
    }
    assert!(w.toggle_torch(0), "put out");
    common::run_until(&mut w, 20, |w| !w.gives_light(0)).expect("out");
}

/// ui.md, Overlays (`$12274`): a hit shows in the redraw after the tick it lands in and the
/// next one, then goes; a later hit replaces it.
#[test]
fn damage_numbers_show_two_ticks() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    assert_eq!(w.party[0].damage_shown(), (None, None));
    w.step();
    w.damage_member(0, 7);
    w.damage_member(0, 5);
    assert_eq!(
        w.party[0].damage_shown().0,
        Some(12),
        "the tick's hits together"
    );
    w.step();
    assert_eq!(w.party[0].damage_shown().0, Some(12), "and the tick after");
    w.step();
    assert_eq!(w.party[0].damage_shown().0, None, "then gone");
    w.damage_member(0, 3);
    w.step();
    w.damage_member(0, 4);
    assert_eq!(w.party[0].damage_shown().0, Some(4), "the newest hit");
}
