//! Magic (magic.md): the click, command 8 and the cast scripts, the release, every spell and
//! its effect object, the area effect's callbacks, books and the member light. Pins the
//! retail timings and numbers (retail-checks S1, S2, S4, S5, S7, S8, S9, S11, S12, T1, T2, T6,
//! R1_magic_1) and the departures (deviations.md D-C5, D-F3, D-F4, D-S1, D-S5..D-S8, D-T7).
//!
//! Ticks: an order given between ticks is taken by the next `step` (the command's tick), so a
//! release at script tick n comes on step n + 1 after the order, retail's "measured from the
//! command entering the queue".

use ll_sim::magic::{CastClick, CastTarget};
use ll_sim::party::Member;
use ll_sim::sheet::Life;
use ll_sim::{Game, World};
use serde_json::json;

mod common;
use common::{at, run_until};

const FIREBALL: u64 = 0;
const LIGHT: u64 = 1;
const ARMOUR: u64 = 2;
const MINE: u64 = 3;
const FREEZE: u64 = 4;
const HEAL: u64 = 5;
const STRENGTH: u64 = 6;
const WATERBALL: u64 = 7;
const DARKNESS: u64 = 8;
const LIGHTENING: u64 = 9;
const POISON_CLOUD: u64 = 10;
const MULTI_FIREBALL: u64 = 11;
const UNLOCK: u64 = 13;
const UNDEAD: u64 = 14;
#[allow(dead_code)]
const MULTI_WATERBALL: u64 = 12;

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
#......................................#
#......................................#
#......................................#
########################################
";

/// The wizard at (x, y) cells in `ROOM`, empty-handed, at magic level `level`.
fn caster(x: f32, y: f32, level: i32) -> Option<World> {
    let mut w = common::wizard_in(ROOM, x, y)?;
    w.party[0].sheet.magic_level = level;
    Some(w)
}

/// A power-50 scroll of `spell` in member `m`'s slot `slot`.
fn scroll(w: &mut World, m: usize, slot: usize, spell: u64) -> usize {
    common::give(
        w,
        m,
        "tscroll",
        slot,
        json!({"spell": spell, "charges": 50, "max": 50}),
    )
}

/// A creature of type `ty` at (x, y) cells with `hp`, its AI held off for 255 ticks.
fn creature(w: &mut World, ty: &str, x: f32, y: f32, hp: u16) -> usize {
    let i = w.place(
        ty,
        at(x),
        at(y),
        json!({"hp": hp, "home": [0, 0], "range": [64, 64]}),
    );
    let a = w.level.objects[i].monster.as_mut().unwrap();
    a.period = 255;
    a.countdown = 255;
    i
}

fn hp(w: &World, i: usize) -> u16 {
    w.level.objects[i].monster.as_ref().unwrap().hp
}

/// Cast at (x, y) cells with the hand item, at what is under the cursor.
fn cast_at(w: &mut World, x: f32, y: f32) -> CastClick {
    let t = w.cast_target_at(at(x), at(y));
    w.order_cast(0, at(x), at(y), t)
}

/// The spell objects of `type_name` on the level, not gone.
fn effects(w: &World, type_name: &str) -> Vec<usize> {
    (0..w.level.objects.len())
        .filter(|&i| {
            let o = &w.level.objects[i];
            o.type_name == type_name && !o.gone
        })
        .collect()
}

/// A mortal second member at (x, y) in position units.
fn add_member(w: &mut World, x: i32, y: i32) -> usize {
    let mb = w.new_wizard(0, x, y);
    let mut m = Member::mortal(mb.sheet, 0, x, y, mb.body.extent);
    m.body.x = x;
    m.body.y = y;
    w.party.push(m);
    w.party.len() - 1
}

// ----------------------------------------------------------------------------------------
// Visibility and the click

/// party.md Visibility, `visibility_flood` `$C3A4`: 113 cells in open ground, rows
/// 1-7-9-11-11-11-13-11-11-11-9-7-1, the same in the dark (R1_magic_1); walls cut it.
#[test]
fn visibility_is_retails_tree() {
    let Some(mut w) = caster(20.5, 7.5, 4) else {
        return;
    };
    let cells = w.visible_cells(0);
    assert_eq!(cells.len(), 113);
    let rows: Vec<usize> = (-6..=6)
        .map(|dy| cells.iter().filter(|c| c.1 == 7 + dy).count())
        .collect();
    assert_eq!(rows, [1, 7, 9, 11, 11, 11, 13, 11, 11, 11, 9, 7, 1]);
    assert!(cells.contains(&(26, 7)) && !cells.contains(&(27, 7)));
    assert!(w.level.light.iter().all(|&l| l == 0) || w.level.light.is_empty());
    // a wall west of x = 18 cuts everything behind it on that row
    w.level.tiles[(7 * w.level.width + 18) as usize].block_west = true;
    let cells = w.visible_cells(0);
    assert!(cells.contains(&(18, 7)));
    assert!(!cells.contains(&(17, 7)) && !cells.contains(&(16, 7)));
    assert!(cells.contains(&(17, 6)), "round the wall's end, diagonally");
}

/// magic.md The click, R1_magic_1 and S9: a click on a cell a member's clicks don't take
/// casts nothing and spends nothing. Retail's visible cells reach 6; ours, in line of sight,
/// 12 (D-C37): 6 and 12 cells east are cast at in the dark, 13 isn't, nor behind a wall.
#[test]
fn only_visible_cells_are_cast_at() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, LIGHTENING);
    assert_eq!(
        cast_at(&mut w, 23.5, 7.5),
        CastClick::Refused,
        "13 cells east"
    );
    assert!(!w.casting(0));
    assert_eq!(w.level.objects[s].charges, 50);
    // behind a wall (S9)
    w.level.tiles[(7 * w.level.width + 13) as usize].block_west = true;
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Refused);
    w.level.tiles[(7 * w.level.width + 13) as usize].block_west = false;
    assert_eq!(
        cast_at(&mut w, 22.5, 7.5),
        CastClick::Ordered,
        "12 cells east"
    );
    assert!(w.casting(0));
}

/// magic.md Summary, `$13E2C`, retail-checks S1: FIREBALL and LIGHT need magic level 0, the
/// rest 4. A FREEZE at level 2 is refused with nothing spent; at level 4 it is cast.
#[test]
fn the_level_requirement() {
    let Some(mut w) = caster(10.5, 7.5, 2) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, FREEZE);
    assert_eq!(w.hand_spell(0), Some((s, false)));
    for _ in 0..3 {
        assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Refused);
    }
    assert_eq!(w.level.objects[s].charges, 50);
    w.party[0].sheet.magic_level = 4;
    assert_eq!(w.hand_spell(0), Some((s, true)));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    let w2 = caster(10.5, 7.5, 0);
    let Some(mut w2) = w2 else { return };
    scroll(&mut w2, 0, 0, FIREBALL);
    assert_eq!(cast_at(&mut w2, 14.5, 7.5), CastClick::Ordered, "level 0");
}

/// No spell item, no cast; Shadoworlds has no magic (D-W2): a scroll there casts nothing.
#[test]
fn nothing_without_a_spell_item_or_magic() {
    let Some(mut w) = caster(10.5, 7.5, 9) else {
        return;
    };
    assert_eq!(cast_at(&mut w, 12.5, 7.5), CastClick::Refused);
    common::give(&mut w, 0, "tsword", 0, json!({"charges": 99, "max": 99}));
    assert_eq!(cast_at(&mut w, 12.5, 7.5), CastClick::Refused);
    let Some(data) = common::data(Game::Shadoworlds) else {
        return;
    };
    let mut w = World::new(data, 11);
    let (x, y) = w.free_spot_near(at(5.5), at(5.5)).unwrap();
    w.party = vec![w.new_wizard(11, x, y)];
    w.party[0].sheet.magic_level = 9;
    let s = scroll(&mut w, 0, 0, FIREBALL);
    assert_eq!(w.order_cast(0, x, y, None), CastClick::Refused);
    assert_eq!(w.level.objects[s].charges, 50);
}

// ----------------------------------------------------------------------------------------
// Command 8, the scripts, the release

/// retail-checks T6, S11; magic.md Cast scripts, The spells: a FIREBALL at level 4 (D + 30 =
/// 84) appears 19 ticks after the order (script `$0D`, release 18 after the taking tick), at
/// the caster, flying `vec_toward(…, $40)`; the scroll is spent (power 1) and the caster gets
/// magic XP 50 + 20. The cast ends 31 ticks after the order, facing the cast direction's
/// cardinal (east: 2). A creature 4 cells east takes 84 at f0 (S8).
#[test]
fn fireball() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, FIREBALL);
    let m = creature(&mut w, "monster3", 14.5, 7.5, 300);
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| !effects(w, "tfireb").is_empty()).unwrap();
    assert_eq!(n, 19);
    let b = effects(&w, "tfireb")[0];
    let f = w.level.objects[b].flight.unwrap();
    assert_eq!((f.vx, f.vy, f.power), (64, 0, 84));
    assert_eq!(
        (w.level.objects[b].x, w.level.objects[b].y),
        (at(10.5), at(7.5))
    );
    assert_eq!(w.level.objects[s].charges, 1, "spent");
    assert_eq!(w.party[0].sheet.magic_xp, 70);
    let end = run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!(n + end, 31);
    assert_eq!(w.party[0].body.facing, 2, "east");
    run_until(&mut w, 60, |w| hp(w, m) != 300).expect("a hit");
    assert_eq!(hp(&w, m), 300 - 84);
    assert_eq!(w.party[0].damage_taken, 0);
}

/// magic.md Command 8: a click on the caster's own spot gives velocity (0, `$40`): the ball
/// flies south, and the caster ends facing south. A north-west cast ends facing north (S11:
/// `dir4_toward` ties go north).
#[test]
fn own_spot_flies_south() {
    let Some(mut w) = caster(10.5, 4.5, 0) else {
        return;
    };
    scroll(&mut w, 0, 0, FIREBALL);
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert_eq!(w.order_cast(0, x, y, None), CastClick::Ordered);
    run_until(&mut w, 40, |w| !effects(w, "tfireb").is_empty()).unwrap();
    let f = w.level.objects[effects(&w, "tfireb")[0]].flight.unwrap();
    assert_eq!((f.vx, f.vy), (0, 64));
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!(w.party[0].body.facing, 4);
    let Some(mut w) = caster(10.5, 7.5, 0) else {
        return;
    };
    scroll(&mut w, 0, 0, FIREBALL);
    assert_eq!(cast_at(&mut w, 7.5, 4.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!(w.party[0].body.facing, 0);
}

/// retail-checks S2, magic.md Friendly fire (kept, D-B1 parked): member 1 stands east of the
/// caster in its cell (the quickstart spots); a FIREBALL cast east is blocked by it on its
/// first step and bursts on the caster's own cell 20 ticks after the order: 57 to both at
/// level 0.
#[test]
fn a_fireball_blocked_by_a_member_beside() {
    let Some(mut w) = caster(10.25, 7.25, 0) else {
        return;
    };
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert_eq!((x & 0xff, y & 0xff), (0x40, 0x40));
    let k = add_member(&mut w, x + 0x80, y);
    scroll(&mut w, 0, 0, FIREBALL);
    assert_eq!(cast_at(&mut w, 15.5, 7.25), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| w.party[k].damage_taken != 0).unwrap();
    assert_eq!(n, 20);
    assert_eq!(w.party[0].damage_taken, 57);
    assert_eq!(w.party[k].damage_taken, 57);
}

/// retail-checks S4, magic.md Release, D-S5: the hand emptied mid-cast casts nothing, spends
/// nothing, gives no XP; another scroll swapped into the hand doesn't cast the named one
/// either (retail casts the named FIREBALL and spends it; ours casts only the scroll the order
/// named, still in the hand), and the swapped-in LIGHT is untouched.
#[test]
fn the_release_needs_the_scroll_in_hand() {
    for swap in [false, true] {
        let Some(mut w) = caster(10.5, 7.5, 4) else {
            return;
        };
        let s = scroll(&mut w, 0, 0, FIREBALL);
        let l = scroll(&mut w, 0, 5, LIGHT);
        assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
        for _ in 0..3 {
            w.step();
        }
        if swap {
            assert!(w.move_slot(0, 0, 5));
            assert_eq!(w.slot(0, 0), Some(l));
        } else {
            assert!(w.move_slot(0, 0, 3));
            assert_eq!(w.slot(0, 0), None);
        }
        run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
        assert!(effects(&w, "tfireb").is_empty());
        assert_eq!(w.level.objects[s].charges, 50);
        assert_eq!(w.level.objects[l].charges, 50);
        assert_eq!(w.party[0].sheet.magic_xp, 0);
        assert!(w.party[0].light.is_none());
    }
}

/// D-C5 for casts (retail drops a command for a busy member): a click during the cast's
/// follow-through waits and is cast when the first ends. A book of two LIGHTENINGs: the first
/// release turns to the second page, a click then orders it, and it starts on the tick the
/// first cast ends (16 after its order) and is released 12 ticks later. A waiting cast whose
/// scroll is spent by then is dropped.
#[test]
fn a_cast_while_casting_waits() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let book = common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    let a = scroll(&mut w, 0, 1, LIGHTENING);
    let b = scroll(&mut w, 0, 2, LIGHTENING);
    assert!(w.slot_to_container(0, 1) && w.slot_to_container(0, 2));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    // a click before the release orders the same page again: it waits, and is dropped at
    // the end because that scroll is spent by then
    w.step();
    assert_eq!(cast_at(&mut w, 14.5, 9.5), CastClick::Ordered);
    for _ in 1..13 {
        w.step();
    }
    assert_eq!(w.level.objects[a].charges, 1, "released on the 13th tick");
    assert_eq!(w.book_page(book), Some(b));
    for _ in 13..16 {
        w.step();
    }
    assert!(
        !w.casting(0),
        "ended; the waiting cast of the spent page dropped"
    );
    assert_eq!(effects(&w, "tlightin").len(), 1);
    // a fresh book: a click after the release orders the next page; it starts on the tick
    // the first cast ends (16 after its order) and is released 13 ticks later
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    scroll(&mut w, 0, 1, LIGHTENING);
    let b = scroll(&mut w, 0, 2, LIGHTENING);
    assert!(w.slot_to_container(0, 1) && w.slot_to_container(0, 2));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    for _ in 0..14 {
        w.step();
    }
    assert_eq!(cast_at(&mut w, 14.5, 9.5), CastClick::Ordered, "waits");
    let n = run_until(&mut w, 40, |w| w.level.objects[b].charges == 1).unwrap();
    assert_eq!(14 + n, 16 + 13);
    assert_eq!(effects(&w, "tlightin").len(), 2);
}

// ----------------------------------------------------------------------------------------
// Books

/// magic.md Casting, Casting items and the altar: a book casts its current page and turns
/// the page at the release; a click on an unusable page (spent, above the level) only turns
/// the page. The page skips empty slots (D-S8: retail turns onto them too).
#[test]
fn books_turn_their_pages() {
    let Some(mut w) = caster(10.5, 7.5, 2) else {
        return;
    };
    let book = common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    let light = scroll(&mut w, 0, 1, LIGHT);
    let freeze = scroll(&mut w, 0, 2, FREEZE);
    assert!(w.slot_to_container(0, 1));
    assert!(w.slot_to_container(0, 2));
    assert_eq!(w.book_page(book), Some(light));
    assert_eq!(w.hand_spell(0), Some((light, true)));
    let me = CastTarget::Member(0);
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert_eq!(w.order_cast(0, x, y, Some(me)), CastClick::Ordered);
    assert_eq!(w.level.objects[book].page, 0, "turned at the release");
    run_until(&mut w, 40, |w| w.party[0].light.is_some()).unwrap();
    assert_eq!(w.level.objects[book].page, 1);
    assert_eq!(w.level.objects[light].charges, 1);
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    // FREEZE at level 2, then (past the four empty slots) the spent LIGHT: page turns only
    for page in [0, 1, 0, 1] {
        assert_eq!(w.order_cast(0, x, y, Some(me)), CastClick::PageTurned);
        assert_eq!(w.level.objects[book].page, page);
    }
    assert!(!w.casting(0));
    assert_eq!(w.level.objects[freeze].charges, 50);
}

/// D-S8 (the user's call, 2026-12-09): a book's six slots stay put, gaps and all. A scroll
/// taken out leaves its slot empty; one put in goes into the slot it is dropped on; two
/// slots swap. The page skips empty slots when a cast turns it and when an unusable page is
/// clicked; a page whose scroll is taken out turns to the next one; an empty book does
/// nothing.
#[test]
fn book_slots_keep_their_gaps() {
    use ll_sim::items::Place::{Content, Slot};
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let book = common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    let a = scroll(&mut w, 0, 1, LIGHT);
    let b = scroll(&mut w, 0, 2, LIGHT);
    let c = scroll(&mut w, 0, 3, ARMOUR);
    let freeze = scroll(&mut w, 0, 4, FREEZE);
    // into chosen slots: 1, 3 and 5 (0, 2 and 4 empty)
    assert!(w.move_item((0, Slot(1)), (0, Content(1))));
    assert_eq!(
        w.level.objects[book].page, 1,
        "an empty book's page finds its first scroll"
    );
    assert!(w.move_item((0, Slot(2)), (0, Content(3))));
    assert!(w.move_item((0, Slot(3)), (0, Content(5))));
    let slots = |w: &World| w.level.objects[book].contents.clone();
    assert_eq!(slots(&w), [None, Some(a), None, Some(b), None, Some(c)]);
    // casting turns past the gaps: 1 → 3 → 5 → 1
    let me = CastTarget::Member(0);
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    for (cast, next) in [(a, 3), (b, 5)] {
        assert_eq!(w.order_cast(0, x, y, Some(me)), CastClick::Ordered);
        run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
        assert_eq!(w.level.objects[cast].charges, 1);
        assert_eq!(w.level.objects[book].page, next);
    }
    // an unusable page turns past the gaps too: 5 → 1 (spent) → 3 (spent) → 5
    w.party[0].sheet.magic_level = 1;
    for page in [1, 3, 5] {
        assert_eq!(w.order_cast(0, x, y, Some(me)), CastClick::PageTurned);
        assert_eq!(w.level.objects[book].page, page);
    }
    // taking out the current page's scroll: its slot stays empty, the page turns on
    assert!(w.move_item((0, Content(5)), (0, Slot(6))));
    assert_eq!(slots(&w), [None, Some(a), None, Some(b)]);
    assert_eq!(w.level.objects[book].page, 1);
    // taking out another page leaves the current one
    assert!(w.move_item((0, Content(3)), (0, Slot(7))));
    assert_eq!(
        (slots(&w), w.level.objects[book].page),
        (vec![None, Some(a)], 1)
    );
    // into a chosen empty slot, and a swap within the book
    assert!(w.move_item((0, Slot(4)), (0, Content(4))));
    assert!(w.move_item((0, Content(4)), (0, Content(1))));
    assert_eq!(slots(&w), [None, Some(freeze), None, None, Some(a)]);
    assert_eq!(
        w.book_page(book),
        Some(freeze),
        "the current slot now holds FREEZE"
    );
    // only a scroll goes in
    let food = common::give(&mut w, 0, "tfood", 8, json!({}));
    assert!(!w.move_item((0, Slot(8)), (0, Content(0))));
    assert!(
        !w.move_item((0, Content(1)), (0, Slot(8))),
        "no food back into the book"
    );
    assert_eq!(w.slot(0, 8), Some(food));
    // empty: the click does nothing, the page stays
    assert!(w.move_item((0, Content(1)), (0, Slot(9))));
    assert!(w.move_item((0, Content(4)), (0, Slot(10))));
    assert!(slots(&w).is_empty());
    assert_eq!(w.hand_spell(0), None);
    let page = w.level.objects[book].page;
    assert_eq!(w.order_cast(0, x, y, Some(me)), CastClick::Refused);
    assert_eq!(w.level.objects[book].page, page);
}

/// Altars and the FORCE button recharge every page of a book with gaps (interaction.md,
/// Altars; Containers, giving, FORCE).
#[test]
fn a_book_with_gaps_recharges() {
    use ll_sim::items::Place::{Content, Slot};
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let book = common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    let a = scroll(&mut w, 0, 1, LIGHT);
    let b = scroll(&mut w, 0, 2, LIGHT);
    assert!(w.move_item((0, Slot(1)), (0, Content(2))));
    assert!(w.move_item((0, Slot(2)), (0, Content(4))));
    assert_eq!(
        w.level.objects[book].contents,
        [None, None, Some(a), None, Some(b)]
    );
    w.level.objects[a].charges = 1;
    w.level.objects[b].charges = 1;
    w.party[0].sheet.force = 10;
    assert!(w.force_button(0));
    assert_eq!(
        (w.level.objects[a].charges, w.level.objects[b].charges),
        (2, 2)
    );
    assert_eq!(w.party[0].sheet.force, 8);
}

// ----------------------------------------------------------------------------------------
// The member spells

/// retail-checks T6, S11, magic.md HEAL: HP + p (level 3–5) + 1..8, capped at max, 25 ticks
/// after the order (script `$0C`, release 24); the caster ends facing 5. Without a party
/// member under the cursor it does nothing and costs nothing (magic.md Target spells).
#[test]
fn heal() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, HEAL);
    w.party[0].sheet.max_hp = 200;
    w.party[0].sheet.hp = 10;
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert_eq!(w.cast_target_at(x, y), Some(CastTarget::Member(0)));
    assert_eq!(
        cast_at(&mut w, 14.5, 7.5),
        CastClick::Ordered,
        "nobody there"
    );
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!((w.party[0].sheet.hp, w.level.objects[s].charges), (10, 50));
    assert_eq!(w.party[0].sheet.magic_xp, 0);
    assert_eq!(
        w.order_cast(0, x, y, Some(CastTarget::Member(0))),
        CastClick::Ordered
    );
    let n = run_until(&mut w, 40, |w| w.party[0].sheet.hp != 10).unwrap();
    assert_eq!(n, 25);
    assert!((10 + 51..=10 + 58).contains(&w.party[0].sheet.hp));
    assert_eq!(w.level.objects[s].charges, 1);
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!(w.party[0].body.facing, 5);
}

/// D-F4 (magic.md Target spells, retail-checks S3): a HEAL landing while the target plays its
/// death animation cancels the death: no bones, nothing spilled.
#[test]
fn a_heal_during_the_death_animation_saves() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    let k = add_member(&mut w, x + 0x100, y);
    scroll(&mut w, 0, 0, HEAL);
    assert_eq!(
        w.order_cast(0, x + 0x100, y, Some(CastTarget::Member(k))),
        CastClick::Ordered
    );
    for _ in 0..20 {
        w.step();
    }
    w.party[k].sheet.hp = 0;
    w.step();
    assert!(matches!(w.party[k].life, Life::Dying(_)));
    run_until(&mut w, 20, |w| w.party[k].sheet.hp > 0).expect("healed");
    assert_eq!(w.party[k].life, Life::Alive);
    for _ in 0..20 {
        w.step();
    }
    assert_eq!(w.party[k].life, Life::Alive);
    assert!(w.level.objects.iter().all(|o| o.bones_of.is_none()));
}

/// retail-checks T1, S12, magic.md LIGHT: at level 0 the light rises 8 a tick to `$20` (4
/// ticks), holds 2240 ticks, then fades 2 a tick (16 ticks). A recast during the fade rises
/// back to full and holds a full duration again (level 6: `$60`, 3200).
#[test]
fn light() {
    let Some(mut w) = caster(10.5, 7.5, 0) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, LIGHT);
    let me = Some(CastTarget::Member(0));
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    assert_eq!(w.order_cast(0, x, y, me), CastClick::Ordered);
    let rel = run_until(&mut w, 40, |w| w.party[0].light.is_some()).unwrap();
    assert_eq!(rel, 25);
    let full = run_until(&mut w, 10, |w| w.party[0].light.unwrap().intensity == 32).unwrap();
    assert_eq!(full, 4, "rise");
    let steady = run_until(&mut w, 3000, |w| w.party[0].light.unwrap().fading).unwrap();
    assert_eq!(steady, 2240);
    let fade = run_until(&mut w, 40, |w| w.party[0].light.is_none()).unwrap();
    assert_eq!(fade, 16);
    // level 6, recast during the fade
    w.party[0].sheet.magic_level = 6;
    w.level.objects[s].charges = 50;
    assert_eq!(w.order_cast(0, x, y, me), CastClick::Ordered);
    run_until(&mut w, 3300, |w| w.party[0].light.is_some_and(|l| l.fading)).unwrap();
    for _ in 0..20 {
        w.step();
    }
    assert!(w.party[0].light.unwrap().intensity < 96);
    w.level.objects[s].charges = 50;
    assert_eq!(w.order_cast(0, x, y, me), CastClick::Ordered);
    run_until(&mut w, 40, |w| w.party[0].light.unwrap().intensity == 96).unwrap();
    let hold = run_until(&mut w, 4000, |w| w.party[0].light.unwrap().fading).unwrap();
    assert_eq!(hold, 3200);
    // the light is the sim's: the member's cell and its surroundings are bright
    let c = w.party[0].body.cell();
    assert_eq!(w.level.light(c.0 + 3, c.1), 2);
}

/// retail-checks S7, magic.md DARKNESS: the target's spell light ends and every lit torch in
/// its slots goes out (its fuel kept); a torch in a carried chest stays lit, as do other
/// members' torches.
#[test]
fn darkness() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    let k = add_member(&mut w, x + 0x100, y);
    scroll(&mut w, 0, 0, DARKNESS);
    let torch = common::give(&mut w, 0, "ttorch", 1, json!({"charges": 36, "max": 99}));
    let chest = common::give(&mut w, 0, "tchest", 2, json!({}));
    let inside = common::give(&mut w, 0, "ttorch", 3, json!({"charges": 36, "max": 99}));
    w.level.objects[chest].contents.push(Some(inside));
    w.party[0].slots[3] = None;
    let other = common::give(&mut w, k, "ttorch", 1, json!({"charges": 36, "max": 99}));
    for t in [torch, inside, other] {
        w.level.objects[t].lit = true;
    }
    w.party[0].light = Some(ll_sim::magic::SpellLight {
        intensity: 32,
        full: 32,
        hold: 500,
        fading: false,
        carry: 0,
        paused: false,
    });
    assert_eq!(
        w.order_cast(0, x, y, Some(CastTarget::Member(0))),
        CastClick::Ordered
    );
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert!(w.party[0].light.is_none());
    assert!(!w.level.objects[torch].lit);
    assert_eq!(w.level.objects[torch].charges, 36);
    assert!(w.level.objects[inside].lit, "in a chest");
    assert!(w.level.objects[other].lit, "another member's");
}

/// magic.md ARMOUR and STRENGTH (`$14622`): at level 4, p/8 + 9..16 for 3p ticks; each boost
/// takes away only its own amount when it ends (D-F3), and casts stack.
#[test]
fn armour_and_strength() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    let me = Some(CastTarget::Member(0));
    let base_armour = w.armour(0);
    let base_strength = w.party[0].sheet.strength;
    let a = scroll(&mut w, 0, 0, ARMOUR);
    assert_eq!(w.order_cast(0, x, y, me), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| w.armour(0) != base_armour).unwrap();
    assert_eq!(n, 25);
    let gain = w.armour(0) - base_armour;
    assert!((15..=22).contains(&gain), "{gain}");
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    w.party[0].slots[0] = None;
    w.level.objects[a].carried = false;
    scroll(&mut w, 0, 0, STRENGTH);
    assert_eq!(w.order_cast(0, x, y, me), CastClick::Ordered);
    run_until(&mut w, 40, |w| w.party[0].sheet.strength != base_strength).unwrap();
    let up = w.party[0].sheet.strength - base_strength;
    assert!((15..=22).contains(&up), "{up}");
    // the armour boost (150 ticks) ends first, the strength boost 25 + some ticks later
    run_until(&mut w, 200, |w| w.armour(0) == base_armour).unwrap();
    assert_eq!(w.party[0].sheet.strength, base_strength + up);
    run_until(&mut w, 200, |w| w.party[0].sheet.strength == base_strength).unwrap();
}

// ----------------------------------------------------------------------------------------
// The object spells

/// retail-checks S8, magic.md Callbacks: WATERBALL at level 4 does D = 54 at f0 (no ward in
/// Shadowlands), the FIREBALL 30 more.
#[test]
fn waterball() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, WATERBALL);
    let m = creature(&mut w, "tfireman", 14.5, 7.5, 300);
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !effects(w, "twaterb").is_empty()).unwrap();
    run_until(&mut w, 60, |w| hp(w, m) != 300).expect("a hit");
    assert_eq!(hp(&w, m), 300 - 54);
}

/// magic.md MULTI balls: three balls of D (no +30), the extra two copies of the first with
/// velocities spread by `$14900`.
#[test]
fn multi_fireball() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, MULTI_FIREBALL);
    assert_eq!(cast_at(&mut w, 16.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !effects(w, "tfireb").is_empty()).unwrap();
    let balls = effects(&w, "tfireb");
    assert_eq!(balls.len(), 3);
    let v: Vec<_> = balls
        .iter()
        .map(|&b| {
            let f = w.level.objects[b].flight.unwrap();
            (f.vx, f.vy, f.power)
        })
        .collect();
    let [a, b] = ll_sim::combat::volley_spread(64, 0);
    assert_eq!(v, [(64, 0, 54), (a.0, a.1, 54), (b.0, b.1, 54)]);
    let facings: Vec<_> = balls.iter().map(|&b| w.level.objects[b].facing).collect();
    assert!(facings.iter().all(|&f| f == facings[0]));
}

/// R1_magic_1, R1_magic_3, magic.md LIGHTENING: it appears at the clicked point 13 ticks
/// after the order (script `$0E`, release 12), strikes on its 3rd object tick (every 2nd game
/// tick) whatever lies between, D = 54 at level 4 at f0 and 41 at f1, and is gone at frame
/// 13. It lights its cell while it lasts.
#[test]
fn lightening() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, LIGHTENING);
    let a = creature(&mut w, "monster3", 15.5, 7.5, 300);
    let b = creature(&mut w, "monster3", 15.5, 8.5, 300);
    assert_eq!(cast_at(&mut w, 15.5, 7.5), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| !effects(w, "tlightin").is_empty()).unwrap();
    assert_eq!(n, 13);
    let l = effects(&w, "tlightin")[0];
    assert_eq!(
        (w.level.objects[l].x, w.level.objects[l].y),
        (at(15.5), at(7.5))
    );
    let strike = run_until(&mut w, 20, |w| hp(w, a) != 300).unwrap();
    assert_eq!(strike, 6);
    assert_eq!((hp(&w, a), hp(&w, b)), (300 - 54, 300 - 41));
    assert_eq!(w.level.light(15, 7), 2);
    run_until(&mut w, 40, |w| w.level.objects[l].gone).unwrap();
}

/// retail-checks S5, magic.md MINE: 3D = 162 at level 4, placed at the clicked point on the
/// 1/8-cell lattice; it arms over 15 ticks, then a member or creature on it sets it off: 162
/// at f0, 42 at f3. The party sets it off too.
#[test]
fn mine() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    let k = add_member(&mut w, x, y + 0x200);
    scroll(&mut w, 0, 0, MINE);
    assert_eq!(w.order_cast(0, x + 0x2F0, y, None), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| !effects(w, "mine").is_empty()).unwrap();
    assert_eq!(n, 13);
    let mine = effects(&w, "mine")[0];
    assert_eq!(w.level.objects[mine].x, (x + 0x2F0) & !0x1f);
    // arming: frames 0 → 3, one every 5 ticks; nothing sets it off before
    w.party[k].body.x = x + 0x2E0;
    w.party[k].body.y = y + 0x200;
    let armed = run_until(&mut w, 40, |w| w.level.objects[mine].frame == 3).unwrap();
    assert_eq!(armed, 11);
    w.move_member_to(0, 0, x + 0x2E0, y);
    let k2 = w.party[k].damage_taken;
    run_until(&mut w, 10, |w| w.party[0].damage_taken != 0).expect("set off");
    assert_eq!(w.party[0].damage_taken, 162);
    assert_eq!(w.party[k].damage_taken - k2, 42, "two cells south: f3");
    assert_eq!(w.level.objects[mine].frame, 4);
}

/// retail-checks T2, M6, magic.md FREEZE: min(255, p·k + 120) = 220 at level 4, added to the
/// creature's AI countdown (`+0x11`) where the ball is stopped: it flies at half the fireball's
/// pace (a step every 2nd tick), steps half a velocity on and freezes the diamond around that
/// cell, without falloff. Members are skipped.
#[test]
fn freeze() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, FREEZE);
    let m = creature(&mut w, "monster3", 14.5, 7.5, 300);
    let side = creature(&mut w, "monster3", 14.5, 5.5, 300);
    for i in [m, side] {
        let a = w.level.objects[i].monster.as_mut().unwrap();
        a.period = 30;
        a.countdown = 30;
    }
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !effects(w, "freeze").is_empty()).unwrap();
    let f = effects(&w, "freeze")[0];
    let count = |w: &World, i: usize| w.level.objects[i].monster.as_ref().unwrap().countdown;
    let mut before = [0, 0];
    run_until(&mut w, 60, |w| {
        let burst = w.level.objects[f].frame >= 4;
        if !burst {
            before = [count(w, m), count(w, side)];
        }
        burst
    })
    .expect("stopped by the creature");
    // this tick the AI countdown went down by one (or reloaded 30), then the freeze added 220
    let after = |c: u8| if c > 0 { c - 1 } else { 30 } as i32 + 220;
    assert_eq!(count(&w, m) as i32, after(before[0]));
    assert_eq!(count(&w, side) as i32, after(before[1]), "f3: no falloff");
    assert_eq!(w.party[0].damage_taken, 0);
}

/// The freeze ball collides with its module's `$40` box (api `$FE`, `box_check_obj` `$992C`
/// overwrites the `$20` that `freeze+$BA` loads): flying east at the room's wall, it stops
/// where that box still clears the wall, then steps half a velocity on, so it bursts inside
/// the last floor cell.
#[test]
fn freeze_stops_with_its_module_box() {
    let Some(mut w) = caster(33.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, FREEZE);
    assert_eq!(cast_at(&mut w, 38.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !effects(w, "freeze").is_empty()).unwrap();
    let f = effects(&w, "freeze")[0];
    // off the $40 lattice, so the two boxes stop it at different steps (0x90 vs 0xD0)
    w.level.objects[f].x = at(38.0) + 0x10;
    run_until(&mut w, 80, |w| w.level.objects[f].frame >= 4).expect("stopped by the wall");
    let o = &w.level.objects[f];
    let vx = o.spell.unwrap().vx;
    assert_eq!(vx, 0x40);
    assert_eq!(
        o.x,
        at(38.0) + 0x90 + 0x20,
        "stopped at 0x90, then half a step"
    );
}

/// retail-checks S6, magic.md Poison cloud: it drifts to the clicked point, then every 3rd
/// tick hurts every member and creature within `$C0` (undead spared) by `(rng & 1) + 4 −
/// decay` (decay 2 at level 4: 2–3); its life 6p = 300 gives 151 damaging ticks.
#[test]
fn poison_cloud() {
    let Some(mut w) = caster(6.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, POISON_CLOUD);
    let live = creature(&mut w, "monster3", 12.5, 7.5, 900);
    let undead = creature(&mut w, "tmummy", 12.5, 7.5, 200);
    w.level.objects[undead].x += 0x20;
    assert_eq!(cast_at(&mut w, 12.5, 7.5), CastClick::Ordered);
    let n = run_until(&mut w, 40, |w| !effects(w, "tpcloud").is_empty()).unwrap();
    assert_eq!(n, 19);
    let c = effects(&w, "tpcloud")[0];
    run_until(&mut w, 1000, |w| w.level.objects[c].gone).expect("it dissipates");
    let lost = 900 - hp(&w, live) as i32;
    assert!((2 * 151..=3 * 151).contains(&lost), "{lost}");
    assert_eq!(hp(&w, undead), 200, "undead are spared");
    assert_eq!(w.party[0].damage_taken, 0, "far from it");
}

/// magic.md `tnonmat`: the UNDEAD bolt takes D = 54 (level 4) from an undead creature, gives
/// a living one D back, up to its starting HP (D-S7; retail: no cap), and a member D/2.
#[test]
fn undead_bolt() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, UNDEAD);
    let undead = creature(&mut w, "monster7", 14.5, 7.5, 300);
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 80, |w| hp(w, undead) != 300).expect("a hit");
    assert_eq!(hp(&w, undead), 300 - 54);
    w.level.objects[undead].gone = true;
    w.level.objects[undead].hidden = true;
    run_until(&mut w, 80, |w| effects(w, "tnonmat").is_empty()).unwrap();
    let living = creature(&mut w, "monster3", 14.5, 7.5, 300);
    w.level.objects[living].monster.as_mut().unwrap().hp = 280;
    w.level.objects[s].charges = 50;
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 80, |w| hp(w, living) != 280).expect("a hit");
    assert_eq!(hp(&w, living), 300, "capped (D-S7)");
}

/// magic.md `tunlock`, D-S6: the UNLOCK bolt opens a lock of code `$0F` without a key and
/// pulls a lever, from the side they face; a lock of another code stays shut.
#[test]
fn unlock() {
    for (code, opens) in [(15, true), (14, false)] {
        let Some(mut w) = caster(10.5, 7.5, 4) else {
            return;
        };
        scroll(&mut w, 0, 0, UNLOCK);
        // a lock on the room's north wall above (10, 1)
        let lock = w.place("tlock", at(10.5), at(1.0), json!({"key_code": code}));
        w.level.objects[lock].mount = ll_sim::Mount::Wall;
        assert_eq!(cast_at(&mut w, 10.5, 1.5), CastClick::Ordered);
        run_until(&mut w, 80, |w| {
            effects(w, "tunlock").is_empty() && !w.casting(0)
        })
        .unwrap();
        assert_eq!(w.level.objects[lock].on, opens, "code {code}");
    }
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    scroll(&mut w, 0, 0, UNLOCK);
    let lever = w.place("tlever", at(10.5), at(1.0), json!({}));
    assert_eq!(cast_at(&mut w, 10.5, 1.5), CastClick::Ordered);
    run_until(&mut w, 80, |w| w.level.objects[lever].on).expect("pulled");
}

/// D-S6: a west-wall target is reached only from the west, the side it faces (its approach
/// point is west of the wall line). A bolt from the cell behind it, east of the line, is
/// removed without opening it. The lock stands in the open so nothing else stops the bolt.
#[test]
fn unlock_a_west_wall_lock_from_its_face_only() {
    for (from, aim, opens) in [(6.5, 8.5, true), (14.5, 12.5, false)] {
        let Some(mut w) = caster(from, 7.5, 4) else {
            return;
        };
        scroll(&mut w, 0, 0, UNLOCK);
        let lock = w.place("tlock", at(10.0), at(7.5), json!({"key_code": 15}));
        w.level.objects[lock].mount = ll_sim::Mount::Wall;
        assert_eq!(cast_at(&mut w, aim, 7.5), CastClick::Ordered);
        run_until(&mut w, 80, |w| {
            effects(w, "tunlock").is_empty() && !w.casting(0)
        })
        .unwrap();
        assert_eq!(w.level.objects[lock].on, opens, "cast from x {from}");
    }
}

// ----------------------------------------------------------------------------------------
// The front end's helpers

/// `cast_click` says what a cast click would do, doing nothing: with the item that would be
/// in the hand (the hand item, or the item on the cursor a click puts there first). It agrees
/// with `order_cast`: a point spell out of sight, spent or an empty book is refused, a book's
/// unusable page turns, an altar takes the item. A spell that flies is taken out of sight
/// (D-C31: the click sets only its direction).
#[test]
fn a_cast_click_previewed() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let fb = scroll(&mut w, 0, 1, FIREBALL);
    let ln = scroll(&mut w, 0, 3, LIGHTENING);
    let (x, y) = (at(14.5), at(7.5));
    // on the cursor: as if in the hand; nothing happens
    assert_eq!(w.cast_click(0, fb, x, y, None), CastClick::Ordered);
    assert_eq!(
        w.cast_click(0, ln, at(23.5), y, None),
        CastClick::Refused,
        "13 cells: out of reach (D-C37)"
    );
    assert_eq!(
        w.cast_click(0, fb, at(23.5), y, None),
        CastClick::Ordered,
        "a FIREBALL flies: any point (D-C31)"
    );
    assert!(!w.casting(0) && w.level.objects[fb].charges == 50);
    assert!(w.move_slot(0, 1, 0));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert!(w.level.objects[fb].spent());
    assert_eq!(w.cast_click(0, fb, x, y, None), CastClick::Refused, "spent");
    // an empty book does nothing (D-S8); a book on a spent page turns it; an altar takes
    // the item
    let book = common::give(&mut w, 0, "tbook", 2, json!({"charges": 50, "max": 50}));
    assert_eq!(w.cast_click(0, book, x, y, None), CastClick::Refused);
    w.level.objects[book].contents = vec![Some(fb), None, Some(fb)];
    assert_eq!(w.cast_click(0, book, x, y, None), CastClick::PageTurned);
    assert_eq!(w.level.objects[book].page, 0, "only previewed");
    w.level.objects[book].contents.clear();
    let altar = w.place("altar", at(12.5), at(7.5), json!({}));
    let t = Some(CastTarget::Object(altar));
    assert_eq!(w.cast_click(0, fb, at(12.5), y, t), CastClick::Altar);
}

/// The wizard's RECHARGE (design.md, Wizard mode; not retail): every carried scroll, loose or
/// in a carried book, back to its full power.
#[test]
fn the_wizard_recharges_its_scrolls() {
    let Some(mut w) = common::kitted_wizard_in(ROOM, 10.5, 7.5) else {
        return;
    };
    let loose = scroll(&mut w, 0, 3, FIREBALL);
    let book = w.slot(0, 13).unwrap();
    let page = w.contents(book)[2];
    for i in [loose, page] {
        w.level.objects[i].charges = 1;
    }
    assert_eq!(w.recharge_scrolls(0), 2);
    assert_eq!(w.level.objects[loose].charges, 50);
    assert_eq!(w.level.objects[page].charges, 50);
    assert_eq!(w.recharge_scrolls(0), 0, "all full");
}

/// D-C33: the hand item is used up for the attack/use cursor once a scroll is cast (power 1),
/// not while a book has pages, nor for a bow above its last charge; a bow at it is.
#[test]
fn a_cast_scroll_is_used_up() {
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    let s = scroll(&mut w, 0, 0, FIREBALL);
    assert!(!w.hand_spent(0));
    assert_eq!(cast_at(&mut w, 14.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 40, |w| !w.casting(0)).unwrap();
    assert!(w.level.objects[s].spent());
    assert!(w.hand_spent(0), "a cast scroll");
    // a book on a spent page isn't used up: its next page may cast
    assert!(w.move_slot(0, 0, 5));
    let book = common::give(&mut w, 0, "tbook", 0, json!({"charges": 50, "max": 50}));
    w.level.objects[book].contents = vec![Some(s)];
    assert!(!w.hand_spent(0), "a book");
    assert!(w.move_slot(0, 0, 6));
    let bow = common::give(&mut w, 0, "tbow", 0, json!({"charges": 2, "max": 15}));
    assert!(!w.hand_spent(0), "a bow with a shot left");
    w.level.objects[bow].charges = 1;
    assert!(w.hand_spent(0), "a bow at its last charge");
}

/// BALANCING (`World::balance`): the LIGHT rate runs the LIGHT spell's hold down in step
/// with a torch's burn (1 per 184 ticks, twice retail's 92: it shines twice as long), not its
/// brightness; OFF, it holds for good.
#[test]
fn the_light_rate_sets_the_light_spell_s_hold() {
    use ll_sim::Rate::{Every, Never, Retail};
    let mut holds = Vec::new();
    for light in [Retail, Every(184)] {
        let Some(mut w) = caster(10.5, 7.5, 4) else {
            return;
        };
        w.balance.light = light;
        scroll(&mut w, 0, 0, LIGHT);
        assert_eq!(cast_at(&mut w, 10.5, 7.5), CastClick::Ordered);
        run_until(&mut w, 200, |w| w.party[0].light.is_some()).unwrap();
        let full = w.party[0].light.unwrap().full;
        // the ticks it holds full
        let held = run_until(&mut w, 20000, |w| w.party[0].light.is_none_or(|l| l.fading)).unwrap();
        holds.push((held, full));
    }
    assert!(holds[0].0 > 10, "{holds:?}");
    assert!(
        holds[1].0.abs_diff(2 * holds[0].0) <= 10,
        "twice as long: {holds:?}"
    );
    assert_eq!(holds[0].1, holds[1].1, "the same brightness");
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    w.balance.light = Never;
    scroll(&mut w, 0, 0, LIGHT);
    assert_eq!(cast_at(&mut w, 10.5, 7.5), CastClick::Ordered);
    for _ in 0..(holds[1].0 * 3) {
        w.step();
    }
    let l = w.party[0].light.expect("still shining");
    assert!(!l.fading && l.intensity == l.full, "off: it holds");
}

/// The panel's flame (`World::gives_light`, retail's member light flag `$E2C0`) shows for a
/// LIGHT spell as for a lit torch, and its hover hint (`World::light_status`) says what gives
/// the light and how long it lasts: a line each, the torch with its fuel; at LIGHT off, the
/// torch doesn't burn down and the spell holds.
#[test]
fn the_light_spell_lights_the_panel_s_flame() {
    use ll_sim::Rate::Never;
    let Some(mut w) = caster(10.5, 7.5, 4) else {
        return;
    };
    w.party[0].powers.light = false;
    assert!(!w.gives_light(0) && w.light_status(0).is_empty());
    scroll(&mut w, 0, 0, LIGHT);
    assert_eq!(cast_at(&mut w, 10.5, 7.5), CastClick::Ordered);
    run_until(&mut w, 200, |w| w.party[0].light.is_some()).unwrap();
    assert!(w.gives_light(0), "the spell lights the flame");
    let s = w.light_status(0);
    assert_eq!(s.len(), 1, "{s:?}");
    assert!(
        s[0].starts_with("LIGHT SPELL: ABOUT ") && s[0].ends_with(" LEFT"),
        "{s:?}"
    );
    // a lit torch beside it: a line each, the torch first
    let t = common::give(&mut w, 0, "ttorch", 1, serde_json::json!({"charges": 30}));
    w.level.objects[t].lit = true;
    w.step();
    let s = w.light_status(0);
    assert_eq!(s.len(), 2, "{s:?}");
    assert!(s[0].contains("FUEL ") && s[0].contains("LEFT"), "{s:?}");
    w.balance.light = Never;
    let s = w.light_status(0);
    assert!(s[0].ends_with("IT DOESN'T BURN DOWN"), "{s:?}");
    assert_eq!(s[1], "LIGHT SPELL: IT HOLDS");
}
