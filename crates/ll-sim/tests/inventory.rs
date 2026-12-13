//! Between members' inventories, and the inventory's FORCE button (docs/interaction.md
//! "Containers, giving, FORCE"; deviations.md D-C16, D-C17), and the quick-start companions
//! (`World::spawn_companions`).

use ll_sim::items::{ARMOUR_SLOT, HAND};
use ll_sim::party::Member;
use ll_sim::sheet::Sheet;
use ll_sim::{CELL, World};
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

/// The kitted wizard at (5.5, 3.5) and a PRIEST at `(dx, dy)` from it, empty-handed.
fn two(dx: i32, dy: i32) -> Option<World> {
    let mut w = common::kitted_wizard_in(ROOM, 5.5, 3.5)?;
    let r = w.rules.rules();
    let t = r.party.template("PRIEST").unwrap().clone();
    let sheet = Sheet::from_template(r, &t, "PRIEST");
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    w.party.push(Member::mortal(sheet, 0, x, y, (0x40, 0x40)));
    // off the lattice on purpose: the reach is tested on exact positions
    w.party[1].body.x = x + dx;
    w.party[1].body.y = y + dy;
    Some(w)
}

/// interaction.md, Giving: within the reach, both limits inclusive. Retail's is |dx| ≤ `$C0`,
/// |dy| ≤ `$100`; ours is 3 cells both ways (D-C16), the same from either member.
#[test]
fn the_reach_is_symmetric_and_inclusive() {
    const R: i32 = 0x300;
    for (dx, dy, ok) in [
        (R, 0, true),
        (-R, 0, true),
        (R + 1, 0, false),
        (-R - 1, 0, false),
        (0, R, true),
        (0, -0x200, true),
        (0, R + 1, false),
        (R, R, true),
        (0xC1, 0x100, true), // retail refuses: D-C16
        (R, R + 1, false),
    ] {
        let Some(w) = two(dx, dy) else { return };
        assert_eq!(w.can_give(0, 1), ok, "({dx:#x}, {dy:#x})");
        assert_eq!(w.can_give(1, 0), ok, "({dx:#x}, {dy:#x}) the other way");
    }
    let Some(w) = two(0x80, 0) else { return };
    assert!(!w.can_give(0, 0), "never to oneself");
    assert_eq!(w.rules.rules().items.give_reach, [R, R]);
}

/// The corner formation (D-C19) stands its members 2 cells apart on each axis; every member
/// of a new game's party can give to every other (D-C16, user 2026-12-13).
#[test]
fn the_formation_can_trade() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let w = World::new_game(d).unwrap();
    assert_eq!(w.party.len(), 4);
    for a in 0..4 {
        for b in 0..4 {
            if a != b {
                assert!(w.can_give(a, b), "{a} to {b}");
            }
        }
    }
}

/// interaction.md, Giving: a dead member, one on another level, or one on a cell the giver
/// doesn't see takes nothing; a refused give moves nothing.
#[test]
fn giving_is_refused_to_the_dead_the_away_and_the_unseen() {
    let Some(mut w) = two(0x80, 0) else { return };
    assert!(w.can_give(0, 1));
    w.party[1].sheet.hp = 0;
    assert!(!w.can_give(0, 1), "dying");
    assert!(!w.can_give(1, 0), "nor gives");
    let sword = w.slot(0, HAND);
    assert!(!w.give(0, HAND, 1, HAND));
    assert_eq!(w.slot(0, HAND), sword, "nothing moved");

    let Some(mut w) = two(0x80, 0) else { return };
    w.party[1].level = 1;
    assert!(!w.can_give(0, 1), "away");

    // a wall on the west edge of column 6, the whole room's height: the two stand 0x40 apart
    // on either side of it
    let Some(mut w) = two(0x40, 0) else { return };
    w.party[0].body.x = 6 * CELL - 0x20;
    w.party[1].body.x = 6 * CELL + 0x20;
    assert!(w.can_give(0, 1), "seen across the open edge");
    let width = w.level.width;
    for y in 0..w.level.height {
        w.level.tiles[(y * width + 6) as usize].block_west = true;
    }
    assert!(!w.can_give(0, 1), "not across the wall");
    assert!(!w.can_give(1, 0));
}

/// Retail's give (interaction.md): the item goes into the other member's hand, swapping with
/// what it held; here the held item comes back to the slot the given one left.
#[test]
fn giving_into_the_hand_swaps() {
    let Some(mut w) = two(0x80, 0) else { return };
    let sword = w.slot(0, HAND).unwrap();
    let ration = give(&mut w, 1, "tfood", HAND, json!({"charges": 50}));
    assert!(w.give(0, HAND, 1, HAND));
    assert_eq!(w.slot(1, HAND), Some(sword));
    assert_eq!(w.slot(0, HAND), Some(ration));
    let at1 = (w.party[1].body.x, w.party[1].body.y);
    let o = &w.level.objects[sword];
    assert_eq!((o.x, o.y), at1, "at its new carrier at once");
    assert!(o.carried);
}

/// Any slot of the other member (D-C17): into an empty pack slot the giver's slot empties.
/// Within one member, a give is a `move_slot`.
#[test]
fn giving_into_a_pack_slot() {
    let Some(mut w) = two(0x80, 0) else { return };
    let torch = w.slot(0, 1).unwrap();
    let before = (w.carried_weight(0), w.carried_weight(1));
    assert!(w.give(0, 1, 1, 7));
    assert_eq!(w.slot(1, 7), Some(torch));
    assert_eq!(w.slot(0, 1), None);
    let moved = w.level.objects[torch].weight as i32;
    assert_eq!(
        (w.carried_weight(0), w.carried_weight(1)),
        (before.0 - moved, before.1 + moved)
    );
    assert!(!w.give(0, 1, 1, 8), "nothing in the slot to give");
    let ration = w.slot(0, 2).unwrap();
    assert!(w.give(0, 2, 0, 9), "to oneself: a move");
    assert_eq!(w.slot(0, 9), Some(ration));
}

/// interaction.md, Shields: the armour slot takes only a shield, given or swapped back.
#[test]
fn the_armour_slot_takes_only_a_shield() {
    let Some(mut w) = two(0x80, 0) else { return };
    let shield = w.slot(0, ARMOUR_SLOT).unwrap();
    assert!(!w.give(0, HAND, 1, ARMOUR_SLOT), "a sword isn't worn");
    let ration = give(&mut w, 1, "tfood", 3, json!({"charges": 50}));
    assert!(
        !w.give(0, ARMOUR_SLOT, 1, 3),
        "the ration would come back into the armour slot"
    );
    assert_eq!(w.slot(1, 3), Some(ration));
    assert!(w.give(0, ARMOUR_SLOT, 1, ARMOUR_SLOT));
    assert_eq!(w.slot(1, ARMOUR_SLOT), Some(shield));
    assert_eq!((w.armour(0), w.armour(1)), (0, 10));
    assert!(w.give(1, ARMOUR_SLOT, 0, 4), "out into a pack slot");
    assert_eq!(w.slot(0, 4), Some(shield));
}

/// A container goes with what it holds: a spell book's pages follow their new carrier.
#[test]
fn a_given_container_takes_its_contents() {
    let Some(mut w) = two(0x80, 0) else { return };
    let book = w.slot(0, 13).unwrap();
    let pages = w.contents(book).to_vec();
    assert_eq!(pages.len(), 6);
    assert!(w.give(0, 13, 1, HAND));
    assert_eq!(w.contents(book), pages);
    w.order_walk(1, at(9.5), at(3.5));
    common::run_order(&mut w, 1, 200);
    for p in pages {
        let o = &w.level.objects[p];
        assert_eq!((o.x, o.y), (at(9.5), at(3.5)), "page {p}");
    }
}

/// The FORCE button's per-step function, as `$EBA6` runs once a frame while held (P15): a
/// worn sword with a magician (magic level 2) gives condition −1 and FORCE +2 a step, and
/// stops at FORCE 70 (37/26 → 15/70).
#[test]
fn the_force_button_drains_equipment() {
    let Some(mut w) = two(0x80, 0) else { return };
    let r = w.rules.rules();
    let t = r.party.template("MAGICIAN").unwrap().clone();
    w.party[1].sheet = Sheet::from_template(r, &t, "MAGICIAN");
    w.party[1].sheet.force = 26;
    let sword = give(&mut w, 1, "tsword", HAND, json!({"charges": 37, "max": 99}));
    let steps = (0..100).take_while(|_| w.force_button(1)).count();
    assert_eq!(steps, 22);
    assert_eq!(
        (w.level.objects[sword].charges, w.party[1].sheet.force),
        (15, 70)
    );
    // capped at 70 from 69
    w.party[1].sheet.force = 69;
    assert!(w.force_button(1));
    assert_eq!(
        (w.level.objects[sword].charges, w.party[1].sheet.force),
        (14, 70)
    );
    // nothing below 1
    w.party[1].sheet.force = 10;
    w.level.objects[sword].charges = 1;
    assert!(!w.force_button(1));
    assert_eq!(w.party[1].sheet.force, 10);
    // the gain by magic level (table $ECB1)
    for (level, gain) in [(1, 1), (2, 2), (4, 2), (5, 3), (9, 3), (10, 4), (40, 4)] {
        w.level.objects[sword].charges = 50;
        w.party[1].sheet.force = 10;
        w.party[1].sheet.magic_level = level;
        assert!(w.force_button(1));
        assert_eq!(w.party[1].sheet.force, 10 + gain, "magic level {level}");
    }
    // a shield has no condition to drain (module +0x36 bit 0)
    give(&mut w, 1, "shield", 5, json!(null));
    w.party[1].slots.swap(HAND, 5);
    assert!(!w.force_button(1));
    // an empty hand does nothing
    w.party[1].slots[HAND] = None;
    assert!(!w.force_button(1));
}

/// The FORCE button recharges (P15): a spent scroll with a warrior, +1 charge and −1 FORCE a
/// step, stopping at the scroll's maximum (4/57 → 50/11); a book recharges each page that
/// isn't full, one charge a step, until FORCE runs out.
#[test]
fn the_force_button_recharges_scrolls() {
    let Some(mut w) = two(0x80, 0) else { return };
    let r = w.rules.rules();
    let t = r.party.template("WARRIOR").unwrap().clone();
    w.party[1].sheet = Sheet::from_template(r, &t, "WARRIOR");
    w.party[1].sheet.force = 57;
    let scroll = give(
        &mut w,
        1,
        "tscroll",
        HAND,
        json!({"spell": 0, "charges": 4, "max": 50}),
    );
    let steps = (0..100).take_while(|_| w.force_button(1)).count();
    assert_eq!(steps, 46);
    assert_eq!(
        (w.level.objects[scroll].charges, w.party[1].sheet.force),
        (50, 11)
    );

    // the wizard's first book: six full pages; wear two of them
    let book = w.slot(0, 13).unwrap();
    let pages = w.contents(book).to_vec();
    w.level.objects[pages[1]].charges = 10;
    w.level.objects[pages[4]].charges = 49;
    w.party[0].slots.swap(HAND, 13);
    w.party[0].sheet.force = 3;
    assert!(w.force_button(0));
    assert_eq!(w.level.objects[pages[1]].charges, 11);
    assert_eq!(w.level.objects[pages[4]].charges, 50);
    assert_eq!(w.party[0].sheet.force, 1);
    assert!(w.force_button(0));
    assert_eq!(
        (w.level.objects[pages[1]].charges, w.party[0].sheet.force),
        (12, 0)
    );
    assert!(!w.force_button(0), "FORCE ran out");
}

/// `World::spawn_companions`: the quick-start members other than the wizard's template join
/// beside the wizard, alive, mortal and empty-handed, on free spots of their own; left alone
/// they stand, and they are in giving reach of the wizard.
#[test]
fn companions_join_and_stand() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    assert_eq!(w.spawn_companions(), 3);
    let names: Vec<&str> = w.party.iter().map(|m| m.sheet.name.as_str()).collect();
    assert_eq!(names, ["WIZARD", "MAGICIAN", "ORC", "PRIEST"]);
    for m in 1..4 {
        let mb = &w.party[m];
        assert!(mb.alive() && !mb.powers.invulnerable && mb.body.glow.is_none());
        assert!(mb.slots.iter().all(Option::is_none));
        for (n, other) in w.party[..m].iter().enumerate() {
            let o = &other.body;
            assert!(
                (o.x - mb.body.x).abs() >= 0x80 || (o.y - mb.body.y).abs() >= 0x80,
                "{m} and {n} overlap"
            );
        }
        assert!(w.can_give(0, m), "member {m} in reach");
    }
    let at: Vec<_> = w.party.iter().map(|m| (m.body.x, m.body.y)).collect();
    for _ in 0..200 {
        w.step();
    }
    let now: Vec<_> = w.party.iter().map(|m| (m.body.x, m.body.y)).collect();
    assert_eq!(at, now, "they stand");
    assert!(w.party.iter().all(|m| m.alive()));
}

/// The view follows the leader (`World::leader`), not member 0, to another level: picking a
/// member on another level takes the game there (party.md, Levels: the leader-level check).
#[test]
fn the_view_follows_the_leader() {
    let Some(mut w) = common::bare_wizard_on(0, 20.5, 20.5) else {
        return;
    };
    assert_eq!(w.spawn_companions(), 3);
    w.party[2].level = 1;
    w.step();
    assert_eq!(w.level.index, 0, "member 2 isn't the leader");
    assert!(w.set_leader(2));
    assert_eq!(w.level.index, 1, "at once");
    w.step();
    assert_eq!((w.level.index, w.leader), (1, 2));
}
