//! Items and the inventory (docs/party.md "Inventory", "Commands and the leader", "Torches";
//! docs/interaction.md; docs/movement.md "Thrown and dropped items"), driven through the
//! wizard's orders as a redesigned UI will drive them.

use ll_sim::World;
use ll_sim::behaviour::ItemKind;
use ll_sim::items::Place::{Content, Slot};
use ll_sim::items::{ARMOUR_SLOT, HAND};
use ll_sim::party::Member;
use ll_sim::sheet::Sheet;
use serde_json::json;

mod common;
use common::{at, by_id, give, run_order};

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

fn obj(w: &World, i: usize) -> (i32, i32) {
    (w.level.objects[i].x, w.level.objects[i].y)
}

/// party.md, Inventory (`$13B96`): a take walks to the item (on the 1/8-cell lattice) and,
/// 10 ticks after arriving (interaction.md, Arrival), takes it; the hand keeps its item and
/// the new one goes to the first free pack slot (D-C25; retail puts it in the hand, the old
/// hand item into that slot). The item is carried: at its carrier's position, not on the
/// floor.
#[test]
fn take_keeps_the_hand() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let sword = w.slot(0, HAND).unwrap();
    let ration = w.place("tfood", at(6.5), at(3.5), json!({"charges": 50}));
    assert!(w.order_take(0, ration));
    let arrive = common::run_until(&mut w, 100, |w| w.party[0].target.is_none()).unwrap();
    assert_eq!((w.party[0].body.x, w.party[0].body.y), obj(&w, ration));
    assert_eq!(w.party[0].acting.map(|a| a.1), Some(10));
    let taken = common::run_until(&mut w, 100, |w| w.slot(0, 3) == Some(ration)).unwrap();
    assert_eq!(
        taken, 10,
        "the event 10 ticks after arriving (at tick {arrive})"
    );
    assert_eq!(w.slot(0, HAND), Some(sword), "the hand keeps its item");
    assert!(w.level.objects[ration].carried);
    w.order_walk(0, at(9.5), at(3.5));
    run_order(&mut w, 0, 100);
    assert_eq!(obj(&w, ration), (at(9.5), at(3.5)), "carried along");
}

/// D-C25: an empty hand takes the item.
#[test]
fn take_into_an_empty_hand() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let ration = w.place("tfood", at(5.5), at(3.5), json!({"charges": 50}));
    w.order_take(0, ration);
    run_order(&mut w, 0, 100);
    assert_eq!(w.slot(0, HAND), Some(ration));
}

/// party.md, Inventory (`$13CA2`): putting down sends the hand item to the point; slots 1–15
/// move up, so slot 1 becomes the hand.
#[test]
fn put_down_shifts_the_ring() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let (sword, torch) = (w.slot(0, HAND).unwrap(), w.slot(0, 1).unwrap());
    assert!(w.order_put(0, at(5.5), at(3.5)));
    run_order(&mut w, 0, 100);
    let o = &w.level.objects[sword];
    assert!(!o.carried);
    assert_eq!((o.x, o.y), (at(5.5), at(3.5)));
    assert_eq!(w.slot(0, HAND), Some(torch));
    assert_eq!(w.slot(0, 15), None);
    assert_eq!(w.slot_object(0, ARMOUR_SLOT).unwrap().type_name, "shield");
}

/// interaction.md, Containers (P14): an item dropped from the inventory lands at the feet of
/// the member it came from, on the 1/8-cell lattice.
#[test]
fn drop_at_the_feet() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    w.party[0].body.x += 0x30;
    let food = w.slot(0, 2).unwrap();
    assert!(w.drop_slot(0, 2));
    assert_eq!(w.slot(0, 2), None);
    assert_eq!(obj(&w, food), (at(3.5) + 0x20, at(3.5)));
    assert!(!w.level.objects[food].carried);
}

/// party.md, Inventory: with a full pack the new item goes into the hand and the old hand
/// item is put down where the new one was (retail's swap, kept by D-C25).
#[test]
fn full_pack_take_swaps() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    for s in 0..16 {
        give(&mut w, 0, "tcoin", s, json!({"frame": 0}));
    }
    let old = w.slot(0, HAND).unwrap();
    let dagger = w.place("tdagger", at(6.25), at(3.5), json!({"charges": 50}));
    w.order_take(0, dagger);
    run_order(&mut w, 0, 100);
    assert_eq!(w.slot(0, HAND), Some(dagger));
    assert!(!w.level.objects[old].carried);
    assert_eq!(obj(&w, old), (at(6.25), at(3.5)));
}

/// interaction.md, The approach point (O11): a walk to an object stops at the first obstacle,
/// and the take is cancelled there; the item stays on the floor. With PATHFINDING off
/// (D-C3).
#[test]
fn a_blocked_take_is_cancelled() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    w.pathfinding = false;
    w.place("ttable", at(8.5), at(3.5), json!(null));
    let ration = w.place("tfood", at(11.5), at(3.5), json!({"charges": 50}));
    w.order_take(0, ration);
    run_order(&mut w, 0, 200);
    assert!(w.party[0].body.x < at(8.5));
    assert!(!w.level.objects[ration].carried);
    assert_ne!(w.slot(0, HAND), Some(ration));
}

/// D-C5: an order given while the member is busy waits, and runs when it is free.
#[test]
fn an_order_while_busy_waits() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let a = w.place("tcoin", at(5.5), at(3.5), json!({}));
    let b = w.place("tcoin", at(7.5), at(3.5), json!({}));
    w.order_take(0, a);
    common::run_until(&mut w, 100, |w| w.party[0].acting.is_some()).unwrap();
    assert!(w.order_take(0, b));
    run_order(&mut w, 0, 200);
    // the first into the empty hand, the second into the pack (D-C25)
    assert_eq!((w.slot(0, HAND), w.slot(0, 1)), (Some(a), Some(b)));
}

/// interaction.md, Containers: a chest takes anything but a chest, a book only scrolls, six
/// each; what a container holds goes where it goes, and weighs with it. A lit torch put in a
/// chest goes out at once (P3).
#[test]
fn containers() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let chest = w.place("tchest", at(5.5), at(3.5), json!(null));
    let inside = w.place(
        "tdagger",
        at(5.5),
        at(3.5),
        json!({"carried": true, "charges": 50}),
    );
    w.level.objects[chest].contents.push(Some(inside));
    // an empty hand for the chest (a take keeps a full hand, D-C25)
    w.party[0].slots[3] = w.party[0].slots[HAND].take();
    w.order_take(0, chest);
    run_order(&mut w, 0, 100);
    assert_eq!(w.slot(0, HAND), Some(chest));
    assert_eq!(w.contents(chest), [inside]);
    // chest 40 + dagger 10, the shield, the torch, the ration, the sword and the three spell
    // books with their 15 pages
    let books: i32 = (13..16)
        .map(|s| w.slot(0, s).unwrap())
        .map(|b| {
            item_weight(&w, b)
                + w.contents(b)
                    .iter()
                    .map(|&p| item_weight(&w, p))
                    .sum::<i32>()
        })
        .sum();
    assert_eq!(w.carried_weight(0), 40 + 10 + 20 + 13 + 2 + 10 + books);
    // the torch, lit, into the chest: out at once
    assert!(w.move_slot(0, 1, 4));
    let torch = w.slot(0, 4).unwrap();
    w.level.objects[torch].lit = true;
    assert!(w.slot_to_container(0, 4));
    assert!(!w.level.objects[torch].lit);
    let other = give(&mut w, 0, "tchest", 5, json!(null));
    assert!(!w.slot_to_container(0, 5), "no chest in a chest");
    // out again into a free slot; the armour slot takes only a shield
    assert!(!w.move_item((0, Content(0)), (0, Slot(ARMOUR_SLOT))));
    assert!(w.move_item((0, Content(0)), (0, Slot(6))));
    assert_eq!(w.slot(0, 6), Some(inside));
    assert_eq!(w.contents(chest), [torch]);
    assert_eq!(w.content(chest, 0), None, "the box it left stays empty");
    // the contents follow the carrier
    w.order_walk(0, at(9.5), at(3.5));
    run_order(&mut w, 0, 100);
    assert_eq!(obj(&w, torch), (at(9.5), at(3.5)));
    // a book takes scrolls only
    w.party[0].slots.swap(HAND, 5);
    assert_eq!(w.slot(0, HAND), Some(other));
    let book = give(&mut w, 0, "tbook", 7, json!(null));
    let scroll = give(&mut w, 0, "tscroll", 8, json!({"charges": 50}));
    w.party[0].slots.swap(HAND, 7);
    assert_eq!(w.slot(0, HAND), Some(book));
    assert!(!w.slot_to_container(0, 6), "a dagger isn't a page");
    assert!(w.slot_to_container(0, 8));
    assert_eq!(w.contents(book), [scroll]);
}

/// The user's call (2026-12-09; interaction.md, Containers): a chest's boxes act as slots.
/// Any box takes an item from the pack (swapping with what is there), gives its item to any
/// slot, and swaps with another box; the boxes keep their places (gaps stay). A chest never
/// goes into a chest nor into its own box, a torch put in goes out, and a box that would get
/// back an item it can't hold refuses the swap.
#[test]
fn chest_boxes_act_as_slots() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let chest = give(&mut w, 0, "tchest", HAND, json!(null));
    let key = give(&mut w, 0, "tkey", 2, json!(null));
    let food = give(&mut w, 0, "tfood", 3, json!(null));
    let torch = give(&mut w, 0, "ttorch", 4, json!({"charges": 50}));
    let other = give(&mut w, 0, "tchest", 5, json!(null));
    // into chosen boxes, gaps between them kept
    assert!(w.move_item((0, Slot(2)), (0, Content(3))));
    assert!(w.move_item((0, Slot(3)), (0, Content(1))));
    assert_eq!(
        w.level.objects[chest].contents,
        [None, Some(food), None, Some(key)]
    );
    assert_eq!(w.slot(0, 2), None);
    // box to box: onto an empty box moves, onto a full one swaps
    assert!(w.move_item((0, Content(1)), (0, Content(5))));
    assert!(w.move_item((0, Content(3)), (0, Content(5))));
    assert_eq!(
        (w.content(chest, 3), w.content(chest, 5)),
        (Some(food), Some(key))
    );
    // pack slot onto a full box: swapped
    w.level.objects[torch].lit = true;
    assert!(w.move_item((0, Slot(4)), (0, Content(3))));
    assert_eq!(
        (w.content(chest, 3), w.slot(0, 4)),
        (Some(torch), Some(food))
    );
    assert!(
        !w.level.objects[torch].lit,
        "a torch put in a chest goes out (P3)"
    );
    // out onto a full slot: swapped
    assert!(w.move_item((0, Content(5)), (0, Slot(4))));
    assert_eq!((w.slot(0, 4), w.content(chest, 5)), (Some(key), Some(food)));
    // refusals: a chest into a chest, a box past the sixth, the chest into its own box,
    // the hand (the chest) swapped into its own box, a non-shield into the armour slot
    assert!(
        !w.move_item((0, Slot(5)), (0, Content(0))),
        "no chest in a chest"
    );
    assert!(!w.move_item((0, Slot(4)), (0, Content(6))), "six boxes");
    assert!(!w.move_item((0, Slot(HAND)), (0, Content(0))));
    assert!(!w.move_item((0, Content(5)), (0, Slot(HAND))));
    assert!(!w.move_item((0, Content(5)), (0, Slot(ARMOUR_SLOT))));
    // a swap that would put the other chest into a box is refused too
    assert!(!w.move_item((0, Content(5)), (0, Slot(5))));
    assert_eq!(w.slot(0, 5), Some(other));
    // an empty box moves nothing
    assert!(!w.move_item((0, Content(0)), (0, Slot(6))));
    // without a container in the hand there are no boxes
    assert!(w.move_slot(0, HAND, 7));
    assert_eq!(w.item_at(0, Content(3)), None);
    assert!(!w.move_item((0, Slot(4)), (0, Content(0))));
}

/// Between two members the boxes move items as slots do (`World::give`, D-C17), only while
/// the two are in giving reach (`can_give`, D-C16): into the other's book a scroll only,
/// out of one's own chest into the other's pack.
#[test]
fn boxes_between_members_obey_giving() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    assert_eq!(w.spawn_companions(), 3);
    let chest = give(&mut w, 0, "tchest", HAND, json!(null));
    let key = give(&mut w, 0, "tkey", 2, json!(null));
    let book = give(&mut w, 1, "tbook", HAND, json!(null));
    let scroll = give(
        &mut w,
        0,
        "tscroll",
        3,
        json!({"spell": 1, "charges": 50, "max": 50}),
    );
    assert!(w.can_give(0, 1));
    assert!(w.move_item((0, Slot(2)), (0, Content(2))));
    assert!(
        w.move_item((0, Content(2)), (1, Slot(6))),
        "out to the other's pack"
    );
    assert_eq!((w.slot(1, 6), w.content(chest, 2)), (Some(key), None));
    assert!(
        !w.move_item((1, Slot(6)), (1, Content(0))),
        "a key isn't a page"
    );
    assert!(
        w.move_item((0, Slot(3)), (1, Content(4))),
        "into the other's book"
    );
    assert_eq!(w.content(book, 4), Some(scroll));
    assert_eq!(
        w.level.objects[book].page, 4,
        "the empty book's page found it"
    );
    assert!(
        w.move_item((1, Content(4)), (0, Content(0))),
        "book box to chest box"
    );
    assert_eq!(
        (w.content(chest, 0), w.content(book, 4)),
        (Some(scroll), None)
    );
    // out of reach (3 cells, D-C16): refused
    let far = w.party[0].body.x + 0x400;
    let (y, lvl) = (w.party[0].body.y, w.level.index);
    w.move_member_to(1, lvl, far, y);
    assert!(!w.can_give(0, 1));
    assert!(!w.move_item((0, Content(0)), (1, Content(0))));
    assert!(!w.move_item((1, Slot(6)), (0, Content(1))));
    assert_eq!(
        (w.content(chest, 0), w.slot(1, 6)),
        (Some(scroll), Some(key))
    );
}

/// combat.md, Armour: the armour slot takes only a shield, and armour is the worn shield's,
/// 10–50 by frame (D-P5: always the shield actually worn).
#[test]
fn the_armour_slot() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    assert_eq!(w.armour(0), 10);
    assert!(!w.move_slot(0, HAND, ARMOUR_SLOT), "a sword isn't worn");
    give(&mut w, 0, "shield", 5, json!({"frame": 4}));
    assert!(w.move_slot(0, 5, ARMOUR_SLOT));
    assert_eq!(w.armour(0), 50);
    assert!(w.move_slot(0, ARMOUR_SLOT, 9));
    assert_eq!(w.armour(0), 0);
}

/// party.md, Torches (P2): lighting sets the torch lit with no light, rising 16 a tick to its
/// fuel's light (36 at fuel ≥ 20); putting it out lowers it 16 a tick, then it is out.
#[test]
fn lighting_and_putting_out_a_torch() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    w.rotate_ring(0, 1);
    let torch = w.slot(0, HAND).unwrap();
    assert_eq!(w.level.objects[torch].type_name, "ttorch");
    assert!(w.toggle_torch(0));
    let light = |w: &World| {
        let o = &w.level.objects[torch];
        o.lit.then(|| o.glow.map_or(0, |g| g.intensity))
    };
    let mut seen = Vec::new();
    for _ in 0..4 {
        w.step();
        seen.push(light(&w));
    }
    assert_eq!(seen, [Some(16), Some(32), Some(36), Some(36)]);
    assert!(w.toggle_torch(0));
    let mut seen = Vec::new();
    for _ in 0..3 {
        w.step();
        seen.push(light(&w));
    }
    assert_eq!(seen, [Some(20), Some(4), None]);
}

/// D-C40, DOUSE LIGHT: the light button with no torch in hand pauses the member's LIGHT
/// spell (it fades to nothing, its time kept) and puts out the lit torches in its pack; a
/// second press relights the spell with the time it had (an accidental press costs
/// nothing). Off (retail's) it does nothing.
#[test]
fn the_light_button_douses_a_members_own_light() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let sheet = Sheet::wizard(w.rules.rules());
    w.party = vec![Member::mortal(sheet, 0, at(10.5), at(3.5), (0x40, 0x40))];
    let torch = give(&mut w, 0, "ttorch", 3, json!({"charges": 36}));
    w.rotate_ring(0, 3);
    w.toggle_torch(0);
    w.rotate_ring(0, 13);
    assert_ne!(w.slot(0, HAND), Some(torch), "the torch back in the pack");
    let long = 5000 * 60 * 12;
    w.party[0].light = Some(ll_sim::magic::SpellLight {
        intensity: 0x60,
        full: 0x60,
        hold: long,
        fading: false,
        carry: 0,
        paused: false,
    });
    for _ in 0..4 {
        w.step();
    }
    assert!(w.level.objects[torch].lit && w.gives_light(0));
    assert!(
        !w.light_button(0),
        "retail's: no torch in hand, nothing happens"
    );
    w.douse_light = true;
    assert!(w.light_button(0));
    for _ in 0..60 {
        w.step();
    }
    assert!(!w.level.objects[torch].lit, "the pack's torch went out");
    let l = w.party[0].light.expect("the spell kept");
    assert!(l.paused && l.intensity == 0 && l.hold == long - 4, "{l:?}");
    assert!(!w.gives_light(0));
    assert_eq!(w.level.light(10, 3), 0, "dark");
    assert!(
        w.light_status(0)
            .last()
            .unwrap()
            .starts_with("PAUSED MAGIC LIGHT: ABOUT")
    );
    assert!(w.light_paused(0));
    w.balance.light = ll_sim::Rate::Never;
    assert_eq!(
        w.light_status(0).last().unwrap(),
        "PAUSED MAGIC LIGHT: IT HOLDS",
        "off: no countdown to tell"
    );
    w.balance.light = ll_sim::Rate::Retail;
    // the second press relights it
    assert!(w.light_button(0));
    for _ in 0..20 {
        w.step();
    }
    let l = w.party[0].light.unwrap();
    assert!(!l.paused && l.intensity == 0x60, "{l:?}");
    assert!(w.gives_light(0) && w.level.light(10, 3) == 2, "lit again");
    assert!(!w.level.objects[torch].lit, "the torch stays out");
}

/// The purse and keyring (`Member::pocket`, `Place::Pocket`; design.md, Playtest round two):
/// coins and keys go in, nothing else; they stay carried and weighed, go along to another
/// level, come out to a slot, are used straight from there (a key on a lock), and the
/// Enhancement turned off empties the pocket into free slots, the rest at the feet.
#[test]
fn coins_and_keys_go_into_the_pocket() {
    use ll_sim::items::Place::Pocket;
    let Some(mut w) = common::bare_wizard_on(4, 32.5, 47.5) else {
        return;
    };
    w.party[0].slots = Default::default();
    let coin = give(&mut w, 0, "tcoin", 1, json!({}));
    let key = give(&mut w, 0, "tkey", 2, json!({"key_code": 0}));
    let food = give(&mut w, 0, "tfood", 3, json!({"charges": 50}));
    let weight = w.carried_weight(0);
    assert!(w.move_item((0, Slot(1)), (0, Pocket(99))));
    assert!(w.move_item((0, Slot(2)), (0, Pocket(99))));
    assert!(
        !w.move_item((0, Slot(3)), (0, Pocket(99))),
        "food isn't put away"
    );
    assert_eq!(w.party[0].pocket, [coin, key]);
    assert_eq!((w.slot(0, 1), w.slot(0, 2)), (None, None));
    assert_eq!(w.carried_weight(0), weight, "weighed as before");
    assert_eq!(w.place_of(0, key), Some(Pocket(1)));
    // out again, to a slot
    assert!(w.move_item((0, Pocket(0)), (0, Slot(5))));
    assert_eq!(
        (w.slot(0, 5), w.party[0].pocket.clone()),
        (Some(coin), vec![key])
    );
    assert!(w.move_item((0, Slot(5)), (0, Pocket(99))));
    // a key straight from the keyring opens level 5's lock
    let lock = by_id(&w, 11760);
    assert!(w.order_use_with(0, lock, Some(key)));
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert!(w.level.objects[lock].on, "opened");
    assert_eq!(w.party[0].pocket, [coin], "the key spent from the keyring");
    // along to another level
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    w.move_member_to(0, 5, x, y);
    let moved = w.party[0].pocket[0];
    let lvl = w.level_ref(5).unwrap();
    assert_eq!(lvl.objects[moved].item_kind(), Some(ItemKind::Coin));
    w.move_member_to(0, 4, x, y);
    let coin = w.party[0].pocket[0];
    assert!(w.level.objects[coin].carried);
    // the Enhancement off: into a free slot; with the pack full, at the feet
    let key2 = give(&mut w, 0, "tkey", 6, json!({"key_code": 1}));
    assert!(w.move_item((0, Slot(6)), (0, Pocket(99))));
    for s in 1..16 {
        if w.slot(0, s).is_none() && s != 4 {
            give(&mut w, 0, "tfood", s, json!({"charges": 50}));
        }
    }
    let _ = food;
    assert!(w.empty_pocket(0));
    assert!(w.party[0].pocket.is_empty());
    assert_eq!(w.slot(0, 4), Some(coin), "the one free slot");
    assert!(!w.level.objects[key2].carried, "the rest at its feet");
}

/// party.md, Light: a lit torch anywhere in a member's inventory lights its cell; a member
/// has no light of its own (the wizard's light is a power: `Powers::light`).
#[test]
fn a_carried_torch_lights_its_carrier() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let sheet = Sheet::wizard(w.rules.rules());
    w.party = vec![Member::mortal(sheet, 0, at(10.5), at(3.5), (0x40, 0x40))];
    w.step();
    assert_eq!(w.level.light(10, 3), 0, "dark");
    let torch = give(&mut w, 0, "ttorch", 3, json!({"charges": 36}));
    assert!(!w.level.objects[torch].lit);
    w.rotate_ring(0, 3);
    w.toggle_torch(0);
    for _ in 0..4 {
        w.step();
    }
    let bright = w.level.light.iter().filter(|&&l| l == 2).count();
    assert_eq!(
        (w.level.light(10, 3), bright),
        (2, 21),
        "a full torch's patch"
    );
}

/// party.md, Torches (T3): a wall torch never burns; taken, a 36-fuel torch loses 1 fuel per
/// 92 ticks and goes out at fuel 1, 35 burn steps (3212–3228 ticks in the emulator) after
/// the take. Its light follows the fuel ($16 at fuel 8–15).
#[test]
fn a_taken_torch_burns_out() {
    let Some(mut w) = common::bare_wizard_on(0, 61.5, 1.5) else {
        return;
    };
    let torch = by_id(&w, 11644);
    for _ in 0..500 {
        w.step();
    }
    assert_eq!(
        w.level.objects[torch].charges, 36,
        "on its wall it never burns"
    );
    assert!(w.order_take(0, torch));
    let t0 = common::run_until(&mut w, 200, |w| w.slot(0, HAND) == Some(torch)).unwrap();
    assert!(w.level.objects[torch].lit);
    assert_eq!(
        w.level.objects[torch].frame & !3,
        8,
        "the off-the-wall frames"
    );
    let mut at13 = None;
    let out = common::run_until(&mut w, 4000, |w| {
        let o = &w.level.objects[torch];
        if o.charges == 13 && at13.is_none() {
            at13 = o.glow.map(|g| g.intensity);
        }
        !o.lit
    })
    .unwrap();
    // it burns from the tick of the take: out 35·92 ticks on, counting that tick
    assert_eq!(out, 35 * 92 - 1, "taken at tick {t0}");
    assert!((3212..=3228).contains(&out));
    assert_eq!(at13, Some(0x16));
    let o = &w.level.objects[torch];
    assert_eq!((o.charges, o.frame), (1, 14));
    w.rotate_ring(0, 0);
    assert!(!w.toggle_torch(0), "a burnt-out torch can't be lit");
}

/// A click on a wall-mounted object stands for the floor in front of its face (the cell
/// `ui_wall_click` picks), a floor object's for its own position: the cell a click needs to
/// see (`World::reach_point`, `ll_input::Sight`).
#[test]
fn reach_points() {
    let Some(mut w) = common::bare_wizard_on(1, 41.5, 6.5) else {
        return;
    };
    let lock = by_id(&w, 10052);
    let (lx, ly) = (w.level.objects[lock].x, w.level.objects[lock].y);
    assert_eq!(w.reach_point(lock), Some((at(42.5), at(6.5))));
    assert_ne!((lx, ly), (at(42.5), at(6.5)), "not its own position");
    assert!(w.point_visible(0, at(42.5), at(6.5)));
    let food = w.place("tfood", at(40.5), at(6.25), json!({}));
    assert_eq!(w.reach_point(food), Some((at(40.5), at(6.25))));
}

/// interaction.md, `tlock` (O8): a key of the lock's code is consumed and the lock is on for
/// ever; a wrong key is refused and kept, and the right key used later still works. Locks
/// are used from `$60` in front of their wall face.
#[test]
fn keys_open_locks() {
    let Some(mut w) = common::bare_wizard_on(1, 41.5, 6.5) else {
        return;
    };
    let lock = by_id(&w, 10052);
    assert_eq!(w.level.objects[lock].code, 1);
    let wrong = give(&mut w, 0, "tkey", HAND, json!({"key_code": 2}));
    assert!(w.order_use(0, lock));
    run_order(&mut w, 0, 200);
    assert_eq!(
        (w.party[0].body.x, w.party[0].body.y),
        (at(42.5), at(6.5)),
        "in front of the west-wall lock"
    );
    for _ in 0..3 {
        w.step();
    }
    assert!(!w.level.objects[lock].on);
    assert_eq!(w.slot(0, HAND), Some(wrong), "kept");
    w.drop_slot(0, HAND);
    let key = give(&mut w, 0, "tkey", HAND, json!({"key_code": 1}));
    w.order_use(0, lock);
    common::run_until(&mut w, 50, |w| w.level.objects[lock].on).expect("the lock opens");
    assert!(w.level.objects[key].gone, "consumed");
    assert_eq!(w.slot(0, HAND), None);
    assert!(!w.won);
}

/// party.md, Winning: the code-14 key on the code-14 lock (level 13, lock 12419) ends the
/// game.
#[test]
fn the_ending_lock() {
    let Some(mut w) = common::bare_wizard_on(12, 40.5, 33.5) else {
        return;
    };
    let lock = by_id(&w, 12419);
    give(&mut w, 0, "tkey", HAND, json!({"key_code": 14}));
    w.order_use(0, lock);
    common::run_until(&mut w, 200, |w| w.won).expect("won");
}

/// interaction.md, `tslot` (O9): a slot counts coins per type by the coin's frame (0 gold, 1
/// silver, 2 copper), each matching coin consumed, and is on when every counter is 0. Level
/// 4's "BREAD - 2 COPPER" slot 10328 takes 3 copper (data as retail, D-G7 parked): two do
/// nothing visible, the third shows the two rations 10334 and 10337. A coin the slot doesn't
/// want is refused and kept.
#[test]
fn coins_per_type() {
    let Some(mut w) = common::bare_wizard_on(3, 29.5, 13.5) else {
        return;
    };
    let slot = by_id(&w, 10328);
    assert_eq!(w.level.objects[slot].coins, [0, 0, 3]);
    let gold = give(&mut w, 0, "tcoin", HAND, json!({"frame": 0}));
    w.order_use(0, slot);
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert_eq!(w.slot(0, HAND), Some(gold), "gold refused");
    w.drop_slot(0, HAND);
    let food = [by_id(&w, 10334), by_id(&w, 10337)];
    for n in 1..=3 {
        let c = give(&mut w, 0, "tcoin", HAND, json!({"frame": 2}));
        w.order_use(0, slot);
        common::run_until(&mut w, 200, |w| w.level.objects[c].gone).expect("paid");
        assert_eq!(w.level.objects[slot].coins, [0, 0, 3 - n]);
        assert_eq!(w.level.objects[slot].on, n == 3);
    }
    assert!(food.iter().all(|&f| w.level.objects[f].hidden));
    common::run_until(&mut w, 100, |w| {
        food.iter().all(|&f| !w.level.objects[f].hidden)
    })
    .expect("the bread appears");
}

/// interaction.md, Altars (O10): one charge restores a worn sword to its maximum, then the
/// altar is dark (frame 3) and ignores the next.
#[test]
fn an_altar_restores_once() {
    let Some(mut w) = common::bare_wizard_on(2, 50.5, 38.5) else {
        return;
    };
    let altar = by_id(&w, 10208);
    assert_eq!(w.level.objects[altar].charges, 1);
    let sword = give(&mut w, 0, "tsword", HAND, json!({"charges": 10, "max": 99}));
    assert!(w.order_use(0, altar));
    run_order(&mut w, 0, 200);
    assert_eq!(
        (w.party[0].body.x, w.party[0].body.y),
        (at(51.125), at(38.5)),
        "$C0 in front of the altar"
    );
    w.step();
    w.step();
    assert_eq!(w.level.objects[sword].charges, 99);
    assert_eq!(w.level.objects[altar].charges, 0);
    assert_eq!(w.level.objects[altar].frame & 3, 3);
    w.drop_slot(0, HAND);
    let second = give(&mut w, 0, "tsword", HAND, json!({"charges": 10, "max": 99}));
    w.order_use(0, altar);
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert_eq!(w.level.objects[second].charges, 10);
}

/// interaction.md, Altars: a book on an altar gets every page that holds a scroll back to
/// full, a charge each; the empty slots between them (D-S8) cost nothing.
#[test]
fn an_altar_recharges_a_book_with_gaps() {
    let Some(mut w) = common::bare_wizard_on(2, 50.5, 38.5) else {
        return;
    };
    let altar = by_id(&w, 10208);
    w.level.objects[altar].charges = 5;
    let book = give(&mut w, 0, "tbook", HAND, json!(null));
    let spent = json!({"spell": 1, "charges": 1, "max": 50});
    let a = give(&mut w, 0, "tscroll", 3, spent.clone());
    let b = give(&mut w, 0, "tscroll", 4, spent);
    assert!(w.move_item((0, Slot(3)), (0, Content(1))));
    assert!(w.move_item((0, Slot(4)), (0, Content(4))));
    assert_eq!(
        w.level.objects[book].contents,
        [None, Some(a), None, None, Some(b)]
    );
    assert!(w.order_use(0, altar));
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert_eq!(
        (w.level.objects[a].charges, w.level.objects[b].charges),
        (50, 50)
    );
    assert_eq!(w.level.objects[altar].charges, 3);
}

/// interaction.md, `tlock`: once on, on for ever, and an open lock takes no more keys
/// (`tlock+$C2` skips the request while on): the key is kept. Level 5's three code-0 locks
/// open portcullis 11759 together; four keys exist, and a second key tried on an open lock
/// is no longer swallowed (the user, 2026-12-21).
#[test]
fn an_open_lock_takes_no_more_keys() {
    let Some(mut w) = common::bare_wizard_on(4, 32.5, 47.5) else {
        return;
    };
    let locks: Vec<usize> = [11760, 11761, 11762].map(|id| by_id(&w, id)).to_vec();
    let gate = by_id(&w, 11759);
    let use_key = |w: &mut World, lock: usize| -> usize {
        let key = give(w, 0, "tkey", HAND, json!({"key_code": 0}));
        assert!(w.order_use(0, lock));
        run_order(w, 0, 200);
        w.step();
        w.step();
        key
    };
    let first = use_key(&mut w, locks[0]);
    assert!(w.level.objects[first].gone, "the first key is taken");
    assert!(w.level.objects[locks[0]].on);
    let key = give(&mut w, 0, "tkey", HAND, json!({"key_code": 0}));
    assert!(
        !w.use_would_act(locks[0], Some(key)),
        "not offered at an open lock"
    );
    w.order_use(0, locks[0]);
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert!(
        !w.level.objects[key].gone,
        "a second key on the open lock is kept"
    );
    assert_eq!(w.slot(0, HAND), Some(key));
    w.drop_slot(0, HAND);
    for &l in &locks[1..] {
        use_key(&mut w, l);
    }
    for _ in 0..100 {
        w.step();
    }
    assert!(locks.iter().all(|&l| w.level.objects[l].on));
    assert!(
        w.level.objects[gate].on,
        "the portcullis opens with all three"
    );
}

/// D-O14: an altar spends its charge only on what it changes: a sword at its maximum or a
/// full torch costs nothing and the altar stays lit (retail darkens it for nothing); a
/// book's full pages are passed over and its spent one recharged with the single charge.
#[test]
fn an_altar_ignores_what_it_cant_restore() {
    let Some(mut w) = common::bare_wizard_on(2, 50.5, 38.5) else {
        return;
    };
    let altar = by_id(&w, 10208);
    let use_hand = |w: &mut World| {
        assert!(w.order_use(0, altar));
        run_order(w, 0, 200);
        w.step();
        w.step();
    };
    let sword = give(&mut w, 0, "tsword", HAND, json!({"charges": 50, "max": 50}));
    use_hand(&mut w);
    assert_eq!(w.level.objects[sword].charges, 50);
    w.drop_slot(0, HAND);
    give(
        &mut w,
        0,
        "ttorch",
        HAND,
        json!({"fuel": 36, "max_fuel": 36}),
    );
    use_hand(&mut w);
    assert_eq!(w.level.objects[altar].charges, 1, "still its charge");
    assert_ne!(w.level.objects[altar].frame & 3, 3, "still lit");
    w.drop_slot(0, HAND);
    // a book, its first page full, its second spent
    let book = give(&mut w, 0, "tbook", HAND, json!(null));
    let full = give(
        &mut w,
        0,
        "tscroll",
        3,
        json!({"spell": 1, "charges": 50, "max": 50}),
    );
    let spent = give(
        &mut w,
        0,
        "tscroll",
        4,
        json!({"spell": 2, "charges": 1, "max": 50}),
    );
    assert!(w.move_item((0, Slot(3)), (0, Content(0))));
    assert!(w.move_item((0, Slot(4)), (0, Content(1))));
    assert_eq!(
        w.level.objects[book].contents[..2],
        [Some(full), Some(spent)]
    );
    use_hand(&mut w);
    assert_eq!(
        w.level.objects[spent].charges, 50,
        "the spent page recharged"
    );
    assert_eq!(w.level.objects[altar].charges, 0);
    assert_eq!(w.level.objects[altar].frame & 3, 3, "dark");
}

/// combat.md, Resurrection (C12): bones used on an altar revive their member with HP 1 and
/// the FORCE it had, standing where the bones are: in the cell of whoever carried them; the
/// bones vanish and the altar's charge is spent.
#[test]
fn an_altar_revives_from_bones() {
    let Some(mut w) = common::bare_wizard_on(2, 50.5, 38.5) else {
        return;
    };
    let altar = by_id(&w, 10208);
    let r = w.rules.rules();
    let t = r.party.template("PRIEST").unwrap().clone();
    let sheet = Sheet::from_template(r, &t, "PRIEST");
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    w.party
        .push(Member::mortal(sheet, 2, x + 0x100, y, (0x40, 0x40)));
    w.party[1].sheet.force = 40;
    w.party[1].sheet.hp = 0;
    common::run_until(&mut w, 30, |w| w.party[1].life == ll_sim::sheet::Life::Dead).unwrap();
    let bones = w
        .level
        .objects
        .iter()
        .position(|o| o.bones_of == Some(1) && !o.gone)
        .unwrap();
    w.order_take(0, bones);
    run_order(&mut w, 0, 200);
    assert_eq!(w.slot(0, HAND), Some(bones));
    w.order_use(0, altar);
    common::run_until(&mut w, 200, |w| w.party[1].alive()).expect("revived");
    let (m, c) = (&w.party[1], &w.party[0]);
    assert_eq!((m.sheet.hp, m.sheet.force), (1, 40));
    assert_eq!(
        (m.body.x >> 8, m.body.y >> 8),
        (c.body.x >> 8, c.body.y >> 8)
    );
    assert!(w.level.objects[bones].gone);
    assert_eq!(w.slot(0, HAND), None);
    assert_eq!(w.level.objects[altar].charges, 0);
}

/// interaction.md, Fountains: examining one fills the member's water; an empty flask used on
/// it becomes a water flask.
#[test]
fn fountains() {
    let Some(mut w) = common::bare_wizard_on(1, 3.5, 20.5) else {
        return;
    };
    let f = by_id(&w, 10044);
    w.party[0].sheet.water = 10;
    assert!(w.order_examine(0, f));
    run_order(&mut w, 0, 200);
    assert_eq!(w.party[0].sheet.water, 70);
    let flask = give(
        &mut w,
        0,
        "tflask",
        HAND,
        json!({"frame": 0, "charges": 50}),
    );
    assert!(w.order_use(0, f));
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert_eq!(w.level.objects[flask].frame, 1);
}

/// movement.md, Throw (O1, strength 20): a ration thrown 2.9 cells east flies
/// `octlen(d) >> 6` = 11 ticks plus the landing at 0x40 a tick. Crossing teleporter 10737 it
/// is caught, sent to (2.5, 11.5), reappears after the transit and flies on with what was
/// left of its flight, landing at x 3.25.
#[test]
fn a_thrown_ration_through_a_teleporter() {
    let Some(mut w) = common::bare_wizard_on(5, 16.0, 11.5) else {
        return;
    };
    w.party[0].body.x = at(16.0);
    w.party[0].body.y = at(11.5);
    let r = give(&mut w, 0, "tfood", HAND, json!({"charges": 50}));
    assert!(w.order_throw(0, (18.9 * 256.0) as i32, at(11.5)));
    assert_eq!(w.slot(0, HAND), None);
    let t = w.level.objects[r].thrown.unwrap();
    assert_eq!((t.vx, t.vy, t.ticks), (64, 0, 11));
    assert_eq!(w.party[0].body.facing, 2);
    let caught = common::run_until(&mut w, 20, |w| w.level.objects[r].frozen).unwrap();
    assert_eq!((caught, obj(&w, r).0), (9, at(18.25)));
    w.step();
    assert_eq!(obj(&w, r), (at(2.5), at(11.5)), "sent at once");
    common::run_until(&mut w, 60, |w| w.level.objects[r].thrown.is_none()).unwrap();
    assert_eq!(obj(&w, r), (at(3.25), at(11.5)));
    assert!(!w.level.objects[r].carried && !w.level.objects[r].invisible);
}

/// movement.md, A party member in the throw line (R1_movement_2): a member 0x80–0xBF ahead
/// blocks the first step and takes the throw's damage, 1 for an item under 1 kg; the item
/// falls at the thrower's feet.
#[test]
fn a_throw_hits_a_member_in_the_line() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    let sheet = Sheet::wizard(w.rules.rules());
    w.party.push(Member::mortal(
        sheet,
        0,
        at(5.5) + 0xA0,
        at(3.5),
        (0x40, 0x40),
    ));
    let r = give(&mut w, 0, "tfood", HAND, json!({"charges": 50}));
    w.order_throw(0, at(12.5), at(3.5));
    common::run_until(&mut w, 40, |w| w.level.objects[r].thrown.is_none()).unwrap();
    assert_eq!(w.party[1].damage_taken, 1);
    assert_eq!(obj(&w, r), (at(5.5), at(3.5)));
}

/// movement.md, Throw (O2): a thrown item flies over a pit (here level 2's 10085) and lands
/// beyond it; a strength-20 member throws a ration at most 15 + 1 ticks.
#[test]
fn a_thrown_item_flies_over_a_pit() {
    let Some(mut w) = common::bare_wizard_on(1, 48.5, 41.5) else {
        return;
    };
    let pit = by_id(&w, 10085);
    let (px, py) = obj(&w, pit);
    w.party[0].body.x = px - 0x200;
    w.party[0].body.y = py;
    let r = give(&mut w, 0, "tfood", HAND, json!({"charges": 50}));
    w.order_throw(0, px + 0x800, py);
    assert_eq!(w.level.objects[r].thrown.unwrap().ticks, 15);
    common::run_until(&mut w, 40, |w| w.level.objects[r].thrown.is_none()).unwrap();
    for _ in 0..5 {
        w.step();
    }
    let o = &w.level.objects[r];
    assert!(!o.gone, "not taken by the pit");
    assert!(o.x > px + 0x100, "beyond it: {:#x}", o.x - px);
}

/// interaction.md, `tfswitch` (O15): an item taken off a plate by a member who doesn't
/// touch it leaves the plate pressed (it rescans only after a touch; D-O8 open). The taker
/// stops on the item's position floored to 1/8 cell, exactly 0x80 from the plate's centre.
#[test]
fn a_plate_stays_pressed_when_an_item_is_lifted_off() {
    let Some(mut w) = common::wizard_in(ROOM, 11.5, 3.5) else {
        return;
    };
    let plate = w.place(
        "tfswitch",
        at(16.5),
        at(3.5),
        json!({"weight_min": 2, "weight_max": 2}),
    );
    let ration = w.place("tfood", at(16.5) - 0x7D, at(3.5), json!({"charges": 50}));
    w.step();
    assert!(w.level.objects[plate].on, "the ration presses it");
    w.order_take(0, ration);
    run_order(&mut w, 0, 200);
    assert_eq!(w.party[0].body.x, at(16.0));
    assert_eq!(w.slot(0, HAND), Some(ration));
    for _ in 0..20 {
        w.step();
    }
    assert!(w.level.objects[plate].on, "still pressed");
}

/// interaction.md, Level 8 "STAND THE SACRIFICE HERE" (O7): plates weigh a member ×4 (360)
/// plus what it carries; one coin is too much for a plate that wants exactly 360.
#[test]
fn plates_weigh_carried_items() {
    let Some(mut w) = common::wizard_in(ROOM, 5.5, 3.5) else {
        return;
    };
    let plate = w.place(
        "tfswitch",
        at(8.5),
        at(3.5),
        json!({"weight_min": 360, "weight_max": 360}),
    );
    w.order_walk(0, at(8.5), at(3.5));
    run_order(&mut w, 0, 100);
    w.step();
    assert!(w.level.objects[plate].on, "an empty-handed member: 360");
    w.order_walk(0, at(5.5), at(3.5));
    run_order(&mut w, 0, 100);
    give(&mut w, 0, "tcoin", HAND, json!({"frame": 1}));
    w.order_walk(0, at(8.5), at(3.5));
    run_order(&mut w, 0, 100);
    w.step();
    assert!(!w.level.objects[plate].on, "carrying a coin: 361");
}

/// party.md, Levels: a member's items, and what their containers hold, go with it to
/// another level, still carried.
#[test]
fn items_go_with_their_member() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let chest = give(&mut w, 0, "tchest", 5, json!(null));
    let coin = w.place("tcoin", at(3.5), at(3.5), json!({"carried": true}));
    w.level.objects[chest].contents.push(Some(coin));
    let before = w.party[0].slots.iter().flatten().count();
    w.move_member_to(0, 1, at(10.5), at(10.5));
    assert_eq!(w.level.index, 1);
    assert_eq!(w.party[0].slots.iter().flatten().count(), before);
    let chest = w.slot(0, 5).unwrap();
    let inside = w.contents(chest)[0];
    let o = &w.level.objects[inside];
    assert!(o.carried && !o.gone && o.type_name == "tcoin");
    assert_eq!((o.x, o.y), (w.party[0].body.x, w.party[0].body.y));
    assert!(w.stored[&0].objects[coin].gone, "left behind as gone");
}

/// A teleport during an action drops it: the take was aimed at an object where the member
/// was, and must not fire wherever it lands (review of the item stage; retail clears the
/// command queue at a level change, party.md, Level entry).
#[test]
fn a_teleport_drops_the_action_under_way() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let coin = w.place("tcoin", at(5.5), at(3.5), json!({}));
    w.order_take(0, coin);
    common::run_until(&mut w, 100, |w| w.party[0].acting.is_some()).unwrap();
    w.move_member_to(0, w.level.index, at(9.5), at(5.5));
    for _ in 0..30 {
        w.step();
    }
    assert_eq!(w.slot(0, HAND), None, "nothing taken from afar");
    assert!(!w.level.objects[coin].carried);
}

/// D-C5: the newest order wins. A walk given while a take waits behind an action replaces
/// it; the waiting take must not come back when the action ends.
#[test]
fn a_walk_replaces_a_waiting_order() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let a = w.place("tcoin", at(5.5), at(3.5), json!({}));
    let b = w.place("tcoin", at(5.5), at(1.5), json!({}));
    w.order_take(0, a);
    common::run_until(&mut w, 100, |w| w.party[0].acting.is_some()).unwrap();
    assert!(w.order_take(0, b), "waits behind the take under way");
    w.order_walk(0, at(8.5), at(5.5));
    run_order(&mut w, 0, 300);
    assert!(!w.level.objects[b].carried, "the waiting take was replaced");
    let p = &w.party[0].body;
    assert_eq!((p.x, p.y), (at(8.5), at(5.5)), "the walk went through");
}

/// objects.md, Inventory icons: the bake's rules pick retail's icons (checked against the
/// emulator, `tools/retail_cases/ICONS.py`): a scroll by its spell, blank when spent or
/// beyond its holder's magic level; a torch lit, burnt out or unlit; a key by frame & 7; a
/// chest open only in the shown member's hand.
#[test]
fn inventory_icons() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let mut slot = 5;
    let mut item = |w: &mut World, t: &str, p: serde_json::Value| {
        slot += 1;
        give(w, 0, t, slot, p)
    };
    let fireball = item(
        &mut w,
        "tscroll",
        json!({"charges": 50, "max": 50, "spell": 0}),
    );
    let freeze = item(
        &mut w,
        "tscroll",
        json!({"charges": 50, "max": 50, "spell": 4}),
    );
    let spent = item(
        &mut w,
        "tscroll",
        json!({"charges": 1, "max": 50, "spell": 1}),
    );
    let key = item(&mut w, "tkey", json!({"key_code": 3}));
    let torch = item(&mut w, "ttorch", json!({"fuel": 1, "max_fuel": 36}));
    w.level.objects[key].frame = 15;
    w.party[0].sheet.magic_level = 2;
    let icon = |w: &World, i| w.item_icon(i, None);
    assert_eq!(icon(&w, fireball), Some(3));
    assert_eq!(icon(&w, freeze), Some(0));
    assert_eq!(icon(&w, spent), Some(0));
    assert_eq!(icon(&w, key), Some(7));
    assert_eq!(icon(&w, torch), Some(1));
    w.level.objects[torch].lit = true;
    assert_eq!(icon(&w, torch), Some(0));
    w.party[0].sheet.magic_level = 4;
    assert_eq!(icon(&w, freeze), Some(2));
    // a chest shows open in the hand of the member whose inventory is shown
    w.party[0].slots[HAND] = None;
    let chest = give(&mut w, 0, "tchest", HAND, json!(null));
    assert_eq!(w.item_icon(chest, None), Some(0));
    assert_eq!(w.item_icon(chest, Some(0)), Some(1));
    // types without icons have none
    let lever = w.place("tlever", at(5.0), at(5.0), json!(null));
    assert_eq!(w.item_icon(lever, Some(0)), None);
}

/// Taking from the floor plays the item script 9 (`party_arrive_action` `$104BE`): facing
/// south, then the reach frames 5–7 in image set 7, the item taken at its event 1, 10
/// ticks after arriving.
#[test]
fn taking_plays_the_pickup_script() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let ration = w.place("tfood", at(6.5), at(3.5), json!({"charges": 50}));
    assert!(w.order_take(0, ration));
    common::run_until(&mut w, 100, |w| w.party[0].acting.is_some()).unwrap();
    let mut seen = Vec::new();
    for _ in 0..12 {
        w.step();
        let b = &w.party[0].body;
        seen.push((b.facing, b.frame));
    }
    assert!(
        seen.iter().any(|&(f, fr)| f == 7 && (5..=7).contains(&fr)),
        "the reach frames: {seen:?}"
    );
    assert!(w.level.objects[ration].carried);
}

/// An item's own weight (record `+0x1A`).
fn item_weight(w: &World, i: usize) -> i32 {
    w.level.objects[i].weight as i32
}

/// Reading a sign is an order (command 7 on a sign): the member walks to the point in front
/// of it first, and the message is for the front end only once it got there
/// (`World::take_read`).
#[test]
fn reading_walks_to_the_sign_first() {
    // level 1's sign 12068, the wizard a few cells away
    let Some(mut w) = common::bare_wizard_on(0, 22.5, 17.5) else {
        return;
    };
    let s = common::by_id(&w, 12068);
    assert!(w.message(s).is_some());
    let at = w.reach_point(s).unwrap();
    assert!(w.order_read(0, s));
    assert_eq!(w.take_read(), None, "not before the walk");
    let mut read = None;
    let mut arrived = None;
    for t in 0..200 {
        w.step();
        let b = &w.party[0].body;
        if arrived.is_none() && (b.x, b.y) == at {
            arrived = Some(t);
        }
        if arrived.is_some() {
            // no item script: retail's examine plays none for a sign (`$104C2`)
            assert!(b.frame <= 4, "frame {} while reading", b.frame);
        }
        if let Some(r) = w.take_read() {
            read = Some((r, t));
            break;
        }
    }
    let (r, t) = read.expect("read");
    assert_eq!(r, s);
    // the arrival is taken the tick after the last step (as for every order), and the
    // read comes on the second tick after it (`$10882`)
    assert_eq!(t - arrived.unwrap(), 3);
    assert_eq!(
        (w.party[0].body.x, w.party[0].body.y),
        at,
        "read where it stood"
    );
    let north = w.level.objects[s].frame & 4 == 0;
    let facing = w.party[0].body.facing;
    assert_eq!(facing, if north { 0 } else { 2 }, "turned to the wall");
    let lever = w
        .level
        .objects
        .iter()
        .position(|o| o.beh.operable())
        .unwrap();
    assert!(!w.order_read(0, lever), "not a sign");
}

/// Examining food on the floor (eating it where it lies) plays the take's floor pose,
/// script 9 (`party_arrive_action` `$104D2`–`$104FE`), not a wall script.
#[test]
fn eating_from_the_floor_bends_down() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    let f = w.place(
        "tfood",
        common::at(6.5),
        common::at(3.5),
        json!({"charges": 10}),
    );
    assert!(w.order_examine(0, f));
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..80 {
        w.step();
        frames.insert(w.party[0].body.frame);
    }
    assert!(w.level.objects[f].gone, "eaten");
    assert!(frames.iter().any(|f| (5..=7).contains(f)), "{frames:?}");
    assert!(!frames.iter().any(|f| (8..=11).contains(f)), "{frames:?}");
}

/// The sheets' storage (the Enhancement CHEST STORAGE): `Place::In(c, k)` is box k of any
/// chest or book a member carries, in a pack slot or (a book) inside a carried chest, with
/// the boxes' rules (a chest takes anything but a chest, a book only scrolls, nothing into
/// its own box); between members only in giving reach. `place_of` finds an item wherever
/// the member holds it.
#[test]
fn storage_boxes_of_every_carried_container() {
    use ll_sim::items::Place::In;
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 3.5) else {
        return;
    };
    assert_eq!(w.spawn_companions(), 3);
    let (a, b) = (
        give(&mut w, 0, "tchest", 5, json!(null)),
        give(&mut w, 0, "tchest", 6, json!(null)),
    );
    let key = give(&mut w, 0, "tkey", 2, json!(null));
    let food = give(&mut w, 0, "tfood", 3, json!({"charges": 50}));
    // a chest in the pack, not the hand: its boxes take and give
    assert!(w.move_item((0, Slot(2)), (0, In(a, 0))));
    assert_eq!(
        (w.content(a, 0), w.item_at(0, In(a, 0))),
        (Some(key), Some(key))
    );
    assert_eq!(w.place_of(0, key), Some(In(a, 0)));
    // from one chest to another, and swapped with a full box
    assert!(w.move_item((0, In(a, 0)), (0, In(b, 3))));
    assert!(w.move_item((0, Slot(3)), (0, In(b, 3))));
    assert_eq!((w.content(b, 3), w.slot(0, 3)), (Some(food), Some(key)));
    // a book inside a chest: its boxes take scrolls only
    let book = give(&mut w, 0, "tbook", 7, json!(null));
    assert!(w.move_item((0, Slot(7)), (0, In(a, 1))));
    assert_eq!(w.carried_container(0, book), Some(book));
    let scroll = give(&mut w, 0, "tscroll", 8, json!({"spell": 1, "charges": 50}));
    assert!(
        !w.move_item((0, Slot(3)), (0, In(book, 0))),
        "a key isn't a page"
    );
    assert!(w.move_item((0, Slot(8)), (0, In(book, 0))));
    assert_eq!(w.place_of(0, scroll), Some(In(book, 0)));
    // refusals: a chest into a chest, a container into its own box, a box's item swapped
    // with its own container, a container nobody here carries
    assert!(
        !w.move_item((0, Slot(6)), (0, In(a, 2))),
        "no chest in a chest"
    );
    assert!(
        !w.move_item((0, In(a, 1)), (0, In(book, 1))),
        "the book into itself"
    );
    assert!(
        !w.move_item((0, In(b, 3)), (0, Slot(6))),
        "into the chest it came from"
    );
    let loose = w.place("tchest", at(6.5), at(3.5), json!(null));
    assert!(!w.move_item((0, Slot(3)), (0, In(loose, 0))), "not carried");
    // into another member's chest, in giving reach
    let theirs = give(&mut w, 1, "tchest", 4, json!(null));
    assert!(w.move_item((0, Slot(3)), (1, In(theirs, 0))));
    assert_eq!(w.content(theirs, 0), Some(key));
    assert!(!w.move_item((0, In(b, 3)), (1, In(a, 0))), "not theirs");
}

/// interaction.md, Put or throw (`$B50A`, `$13B62`, `$13CA2`); D-C32: a torch hangs on any
/// wall face, at the point given: the member walks `$60` in front of it and mounts it, lit;
/// there it never burns, and a take gets it back. Retail's two faces (south, west) and the
/// two the turning view adds (north, east), each drawn with its wall's frames. Nothing hangs
/// where a wall object already hangs, off a wall, or if it isn't a torch.
#[test]
fn a_torch_hangs_on_any_wall_face() {
    use ll_sim::items::{WallFace, mount_point};
    let faces = [
        // the room's north wall seen from the south, its south wall from the north, its west
        // wall from the east, its east wall from the west
        (
            mount_point((5, 1), false, false, at(5.5)),
            WallFace::South,
            0,
        ),
        (
            mount_point((7, 7), false, true, at(7.25)),
            WallFace::North,
            0,
        ),
        (mount_point((1, 3), true, false, at(3.5)), WallFace::East, 4),
        (
            mount_point((25, 4), true, true, at(4.75)),
            WallFace::West,
            4,
        ),
    ];
    for (p, face, frames) in faces {
        let Some(mut w) = common::kitted_wizard_in(ROOM, 12.5, 3.5) else {
            return;
        };
        w.rotate_ring(0, 1);
        let torch = w.slot(0, HAND).unwrap();
        assert!(w.toggle_torch(0));
        assert_eq!(WallFace::of(p.0, p.1), Some(face), "{face:?}");
        assert!(w.order_mount(0, p.0, p.1), "{face:?}");
        run_order(&mut w, 0, 400);
        let o = &w.level.objects[torch];
        assert!(!o.carried && o.on_wall(), "{face:?}: hung");
        assert_eq!(obj(&w, torch), p);
        assert!(o.lit);
        assert_eq!(o.frame & !3, frames, "{face:?}: its wall's frames");
        assert_ne!(w.slot(0, HAND), Some(torch));
        let fuel = o.charges;
        for _ in 0..1000 {
            w.step();
        }
        assert_eq!(
            w.level.objects[torch].charges, fuel,
            "{face:?}: never burns"
        );
        // the cell in front is lit by it (the light field: party.md, Light)
        let c = (p.0 >> 8, p.1 >> 8);
        assert!(w.level.light(c.0, c.1) > 0, "{face:?}: lights its cell");
        // another torch can't hang at the same point; a take gets it back
        let spare = give(&mut w, 0, "ttorch", 5, json!({"charges": 30}));
        assert!(!w.can_mount(spare, p.0, p.1));
        assert!(w.order_take(0, torch));
        run_order(&mut w, 0, 400);
        assert!(w.level.objects[torch].carried, "{face:?}: taken back");
    }
    let Some(mut w) = common::kitted_wizard_in(ROOM, 12.5, 3.5) else {
        return;
    };
    let scroll = give(&mut w, 0, "tscroll", 6, json!({"spell": 0, "charges": 50}));
    let p = mount_point((5, 1), false, false, at(5.5));
    assert!(!w.can_mount(scroll, p.0, p.1), "a scroll doesn't hang");
    let torch = give(&mut w, 0, "ttorch", 7, json!({"charges": 30}));
    let mid = mount_point((9, 4), false, false, at(9.5));
    assert!(!w.can_mount(torch, mid.0, mid.1), "no wall in mid-room");
    // the point keeps off the corners
    let q = mount_point((5, 1), false, false, at(5.99));
    assert_eq!(q.0 & 0xff, 0xc0);
}

/// BALANCING (`World::balance`): LIGHT at 1 fuel per 184 ticks burns a taken torch out
/// twice as late as retail's (`a_taken_torch_burns_out`); OFF, it never burns down.
#[test]
fn the_light_rate_sets_a_torch_s_burn() {
    for rate in [ll_sim::Rate::Every(184), ll_sim::Rate::Never] {
        let Some(mut w) = common::bare_wizard_on(0, 61.5, 1.5) else {
            return;
        };
        w.balance.light = rate;
        let torch = by_id(&w, 11644);
        assert!(w.order_take(0, torch));
        common::run_until(&mut w, 200, |w| w.slot(0, HAND) == Some(torch)).unwrap();
        let out = common::run_until(&mut w, 8000, |w| !w.level.objects[torch].lit);
        if rate == ll_sim::Rate::Never {
            assert_eq!(out, None, "off: still lit");
            assert_eq!(w.level.objects[torch].charges, 36, "no fuel burnt");
        } else {
            assert_eq!(out, Some(35 * 184 - 1));
        }
    }
}

/// BALANCING: the LIGHT rate runs a LIGHT spell's hold down in step with a torch's fuel,
/// read every tick, so a change applies to a spell already running, and the flame's
/// estimate follows it (the user, 2026-12-21: a faster rate changed neither).
#[test]
fn the_light_rate_applies_to_a_running_spell() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let sheet = Sheet::wizard(w.rules.rules());
    w.party = vec![Member::mortal(sheet, 0, at(10.5), at(3.5), (0x40, 0x40))];
    let burn = w.rules.rules().torch.burn_ticks;
    w.party[0].light = Some(ll_sim::magic::SpellLight {
        intensity: 0x20,
        full: 0x20,
        hold: 100 * burn,
        fading: false,
        carry: 0,
        paused: false,
    });
    let hold = |w: &World| w.party[0].light.unwrap().hold;
    let estimate = |w: &World| w.light_status(0).last().unwrap().clone();
    w.step();
    assert_eq!(hold(&w), 100 * burn - 1, "retail's: a tick a tick");
    let slow = estimate(&w);
    // four times as fast: four of retail's ticks a tick
    w.balance.light = ll_sim::Rate::Every(burn / 4);
    assert_ne!(estimate(&w), slow, "the estimate follows the rate");
    w.step();
    assert_eq!(hold(&w), 100 * burn - 5);
    // off: it holds
    w.balance.light = ll_sim::Rate::Never;
    w.step();
    assert_eq!(hold(&w), 100 * burn - 5);
    // a period that doesn't divide the burn keeps its remainder: 2.5 ticks a tick
    w.balance.light = ll_sim::Rate::Every(burn * 2 / 5);
    for _ in 0..4 {
        w.step();
    }
    assert_eq!(hold(&w), 100 * burn - 15);
}

/// FIXED INVENTORY ORDER (`World::fixed_ring`, the user, 2026-12-20): the carried things
/// are 16 cells in a fixed order and the hand a pointer to one of them; the pack shows the
/// others in order. Right, the pointer moves to the next carried item (empty cells passed),
/// the hand item showing in the slot it passes; from the last cell it goes round to the
/// first and every item is back in the slot it started in: no drift, however often it goes
/// round. Left is the inverse. Spending the hand item moves the pointer on, its cell left
/// empty. Any mouse handling of the hand makes it the first cell again, nothing moving.
/// Nothing is reserved: 16 places, as retail's.
#[test]
fn a_fixed_inventory_never_shifts() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.fixed_ring = true;
    w.party[0].slots = Default::default();
    let a = give(&mut w, 0, "tfood", HAND, json!({"charges": 50}));
    let b = give(&mut w, 0, "tfood", 1, json!({"charges": 50}));
    let c = give(&mut w, 0, "tfood", 2, json!({"charges": 50}));
    let d = give(&mut w, 0, "tfood", 15, json!({"charges": 50}));
    let all = |w: &World| w.party[0].slots[..16].to_vec();
    let slots = |w: &World| -> Vec<Option<usize>> {
        [HAND, 1, 2, 3, 15]
            .iter()
            .map(|&s| w.party[0].slots[s])
            .collect()
    };
    let start = all(&w);
    // the user's example: [A] B C -> A [B] C -> A B [C]
    assert_eq!(
        w.ring_gap(0),
        Some((None, Some(1))),
        "the hand at the first cell"
    );
    w.rotate_ring(0, 1);
    assert_eq!(slots(&w), [Some(b), Some(a), Some(c), None, Some(d)]);
    assert_eq!(w.ring_gap(0), Some((Some(1), Some(2))));
    w.rotate_ring(0, 1);
    assert_eq!(slots(&w), [Some(c), Some(a), Some(b), None, Some(d)]);
    // right again: past the empty cells to d, the last
    w.rotate_ring(0, 1);
    assert_eq!(slots(&w), [Some(d), Some(a), Some(b), Some(c), None]);
    assert_eq!(
        w.ring_gap(0),
        Some((Some(15), None)),
        "the hand at the last cell"
    );
    // and round to the first: everything back where it started
    w.rotate_ring(0, 1);
    assert_eq!(all(&w), start, "a full round: no drift");
    for _ in 0..12 {
        w.rotate_ring(0, 1);
    }
    assert_eq!(all(&w), start, "three more rounds: still none");
    // left: the inverse, round the other way
    w.rotate_ring(0, -1);
    assert_eq!(slots(&w), [Some(d), Some(a), Some(b), Some(c), None]);
    w.rotate_ring(0, 1);
    assert_eq!(all(&w), start);
    // put a down (spent): the pointer moves on to b, a's cell showing empty
    w.order_put(0, at(5.5), at(4.5));
    run_order(&mut w, 0, 200);
    assert!(!w.level.objects[a].carried, "a put down");
    assert_eq!(slots(&w), [Some(b), None, Some(c), None, Some(d)]);
    // a new item while b is in the hand: into the first free slot, nothing reserved
    let e = w.place("tfood", at(4.5), at(5.5), json!({"charges": 50}));
    w.order_take(0, e);
    run_order(&mut w, 0, 200);
    assert_eq!(slots(&w), [Some(b), Some(e), Some(c), None, Some(d)]);
    // mouse handling of the hand (a swap with slot 2): the first cell again, nothing moves
    let before = all(&w);
    assert!(w.move_slot(0, 2, HAND));
    assert_eq!(w.ring_gap(0), Some((None, Some(1))), "reset by the mouse");
    let after = all(&w);
    assert_eq!(
        (after[HAND], after[2]),
        (before[2], before[HAND]),
        "only the swap itself"
    );
    // retail, for comparison: the whole ring turns, every item moving a slot
    w.fixed_ring = false;
    let next = w.party[0].slots[1];
    w.rotate_ring(0, 1);
    assert_eq!(
        w.party[0].slots[HAND], next,
        "retail: slot 1 to the hand, all shifted"
    );
}

/// FIXED INVENTORY ORDER in Shadoworlds: slot 1 is the off-hand (a gun's barrel goes
/// there), so the arrows leave it alone and start at slot 2.
#[test]
fn a_fixed_inventory_leaves_shadoworlds_off_hand() {
    let Some(data) = common::data(ll_sim::Game::Shadoworlds) else {
        return;
    };
    let Some(base) = common::synthetic(ROOM) else {
        return;
    };
    let mut w = World::with_level(data, base.level);
    let r = w.rules.rules().clone();
    w.party = vec![w.new_member(&r.party.template[0], 0, at(4.5), at(4.5))];
    w.fixed_ring = true;
    w.party[0].slots = Default::default();
    let off = give(&mut w, 0, "tfood", 1, json!({"charges": 50}));
    let next = give(&mut w, 0, "tfood", 2, json!({"charges": 50}));
    w.rotate_ring(0, 1);
    assert_eq!(w.party[0].slots[HAND], Some(next));
    assert_eq!(w.party[0].slots[1], Some(off), "the off-hand stays");
}

/// The use straight from the cursor (design.md, Playtest round two; `items::With`): an item
/// carried in the pack is put down, thrown, used on a lock or cast from where it is, and
/// spending it empties only its own slot: the hand and every other slot stay as they were.
#[test]
fn items_are_used_where_they_are() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.fixed_ring = true;
    w.party[0].slots = Default::default();
    let sword = give(&mut w, 0, "tsword", HAND, json!({"charges": 50}));
    let a = give(&mut w, 0, "tfood", 2, json!({"charges": 50}));
    let b = give(&mut w, 0, "tfood", 5, json!({"charges": 50}));
    let other = give(&mut w, 0, "tfood", 7, json!({"charges": 50}));
    // put down from slot 2
    assert!(w.order_put_with(0, at(5.5), at(4.5), Some(a)));
    run_order(&mut w, 0, 200);
    let s = &w.party[0].slots;
    assert_eq!(
        (s[HAND], s[2], s[5], s[7]),
        (Some(sword), None, Some(b), Some(other))
    );
    assert!(!w.level.objects[a].carried, "put down");
    // thrown from slot 5
    assert!(w.order_throw_with(0, at(8.5), at(4.5), Some(b)));
    for _ in 0..60 {
        w.step();
    }
    let s = &w.party[0].slots;
    assert_eq!((s[HAND], s[5], s[7]), (Some(sword), None, Some(other)));
    assert!(!w.level.objects[b].carried, "thrown");
    // cast from a scroll in slot 9: LIGHT on itself
    let light = w.rules.rules().magic.spell_id("LIGHT").unwrap();
    let scroll = give(
        &mut w,
        0,
        "tscroll",
        9,
        json!({"spell": light, "charges": 50}),
    );
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    let target = Some(ll_sim::magic::CastTarget::Member(0));
    assert_eq!(
        w.order_cast_with(0, x, y, target, Some(scroll)),
        ll_sim::magic::CastClick::Ordered
    );
    for _ in 0..80 {
        w.step();
    }
    assert!(w.party[0].light.is_some(), "the LIGHT spell runs");
    assert!(w.level.objects[scroll].spent(), "the scroll is spent");
    assert_eq!(
        w.party[0].slots[HAND],
        Some(sword),
        "the sword stays in hand"
    );
    assert_eq!(w.party[0].slots[9], Some(scroll));
}

/// A key straight from the pack opens level 5's lock; the hand keeps its weapon.
#[test]
fn a_key_is_used_from_the_pack() {
    let Some(mut w) = common::bare_wizard_on(4, 32.5, 47.5) else {
        return;
    };
    w.fixed_ring = true;
    w.party[0].slots = Default::default();
    let lock = by_id(&w, 11760);
    let sword = give(&mut w, 0, "tsword", HAND, json!({"charges": 50}));
    let key = give(&mut w, 0, "tkey", 4, json!({"key_code": 0}));
    assert!(w.order_use_with(0, lock, Some(key)));
    run_order(&mut w, 0, 200);
    w.step();
    w.step();
    assert!(w.level.objects[lock].on, "opened");
    assert!(w.level.objects[key].gone, "the key is taken");
    let s = &w.party[0].slots;
    assert_eq!((s[HAND], s[4]), (Some(sword), None));
}

/// An order given with an item the member no longer carries when it gets there (dropped on
/// the way) is dropped: nothing is put down where it was sent.
#[test]
fn an_order_without_its_item_is_dropped() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.party[0].slots = Default::default();
    let food = give(&mut w, 0, "tfood", 3, json!({"charges": 50}));
    assert!(w.order_put_with(0, at(12.5), at(4.5), Some(food)));
    for _ in 0..5 {
        w.step();
    }
    assert!(w.drop_slot(0, 3));
    let dropped = (w.level.objects[food].x, w.level.objects[food].y);
    for _ in 0..200 {
        w.step();
    }
    assert!(w.party[0].order.is_none(), "the order is dropped");
    assert_eq!(
        (w.level.objects[food].x, w.level.objects[food].y),
        dropped,
        "it stays where it was dropped"
    );
}
