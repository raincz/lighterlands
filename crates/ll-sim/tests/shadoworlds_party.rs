//! Shadoworlds' Default Squad and the item rules its classic inventory screen exposes
//! (shadoworlds-mechanics.md "Starting a game", "Party, light, consumables", "Death, game
//! over, saving"; shadoworlds-ui.md "Inventory screen": Slots, Moving items, Containers and
//! the content-box bug, Consuming), and the pistol's firing poses ("Combat and guns").
//! Skipped without Shadoworlds data. Shadowlands' own rules stay pinned by the other test
//! files.

use ll_sim::items::{ARMOUR_SLOT, HAND, Inject, Place, Reach};
use ll_sim::sheet::Life;
use ll_sim::world::{Level, Tile};
use ll_sim::{Game, World, collision};
use serde_json::json;

mod common;
use Place::{Content, Slot};
use common::at;

fn data() -> Option<std::sync::Arc<ll_sim::data::GameData>> {
    common::data(Game::Shadoworlds)
}

/// The Default Squad in an open synthetic room of Shadoworlds (w × h cells, no walls inside),
/// member n at `spots[n]` (cells).
fn squad_in_room(w: i32, h: i32, spots: [(f32, f32); 4]) -> Option<World> {
    let d = data()?;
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
    let r = wd.rules.rules().clone();
    wd.party = (r.party.template.iter().zip(spots))
        .map(|(t, (x, y))| wd.new_member(t, 0, at(x), at(y)))
        .collect();
    Some(wd)
}

/// The squad standing together in the middle of a room: everyone in sight and reach.
fn squad() -> Option<World> {
    squad_in_room(
        12,
        12,
        [(5.25, 5.25), (5.75, 5.25), (5.25, 5.75), (5.75, 5.75)],
    )
}

fn give(w: &mut World, m: usize, ty: &str, slot: usize, params: serde_json::Value) -> usize {
    w.give_new_item(m, ty, slot, params)
        .unwrap_or_else(|| panic!("{ty} into member {m}'s slot {slot}"))
}

/// shadoworlds-mechanics.md "Starting a game", "The Default Squad" (PARTY1): the boot menu's
/// Default Squad is Shadowlands' quick start: level index 11 (file 12), cell (5, 2), the
/// quarter-cell spots, facing 4, retail's names and the Amiga stats, food, water and FORCE
/// 70, armour 0, no XP, all slots empty; member 0 leads.
#[test]
fn a_new_game_with_the_default_squad() {
    let Some(d) = data() else { return };
    let w = World::new_game(d).unwrap();
    assert!(w.quick_start());
    assert_eq!(w.level.index, 11, "file 12, the tutorial corridor");
    assert_eq!((w.leader, w.party.len(), w.tick), (0, 4, 0));
    let names: Vec<&str> = w.party.iter().map(|m| m.sheet.name.as_str()).collect();
    assert_eq!(names, ["HACKER", "SOLDIER", "SCOUT", "MERC"]);
    // (combat level, tech level, strength, HP)
    let stats = [
        (1, 2, 14, 16),
        (2, 1, 20, 20),
        (2, 2, 17, 17),
        (1, 2, 12, 18),
    ];
    // PARTY1: ($540, $240), ($5C0, $240), ($540, $2C0), ($5C0, $2C0)
    let spots = [
        (0x540, 0x240),
        (0x5C0, 0x240),
        (0x540, 0x2C0),
        (0x5C0, 0x2C0),
    ];
    for (n, m) in w.party.iter().enumerate() {
        let s = &m.sheet;
        assert_eq!(
            (s.combat_level, s.magic_level, s.strength, s.hp),
            stats[n],
            "member {n}"
        );
        assert_eq!((s.max_strength, s.max_hp), (stats[n].2, stats[n].3));
        assert_eq!((s.food, s.water, s.force, s.armour), (70, 70, 70, 0));
        assert_eq!((s.combat_xp, s.magic_xp), (0, 0));
        assert!(!m.powers.invulnerable && !m.powers.infinite_force && !m.powers.light);
        assert!(m.slots.iter().all(Option::is_none), "no starting equipment");
        assert_eq!((m.level, m.body.facing, m.life), (11, 4, Life::Alive));
        assert_eq!((m.body.x, m.body.y), spots[n], "member {n}");
        assert!(collision::wall_free(
            &w.level, m.body.x, m.body.y, 0x40, 0x40
        ));
    }
    assert_eq!(w.member_look(2), 2, "each member wears its own look");
}

/// The squad lives: a minute of play on the start level, and they stay where they are.
#[test]
fn the_default_squad_plays() {
    let Some(d) = data() else { return };
    let mut w = World::new_game(d).unwrap();
    for _ in 0..200 {
        w.step();
    }
    assert!(
        w.party
            .iter()
            .all(|m| m.life == Life::Alive && m.level == 11)
    );
}

/// A Default Squad game saves and loads like Shadowlands' (engine.md, Saved games): the
/// loaded game is the saved one, and both play on alike, an item passed and a flask drunk
/// on the way.
#[test]
fn the_squad_saves_and_loads() {
    let Some(d) = data() else { return };
    let mut w = World::new_game(d.clone()).unwrap();
    give(&mut w, 1, "tflask", 3, json!({"frame": 2}));
    let bytes = w.save_game("SQUAD", 0).unwrap();
    let mut l = World::load_game(d, &bytes).unwrap();
    assert_eq!(l.save_game("SQUAD", 0).unwrap(), bytes);
    for t in 0..120 {
        for x in [&mut w, &mut l] {
            if t == 10 {
                assert!(x.move_item((1, Slot(3)), (0, Slot(HAND))));
            }
            if t == 20 {
                assert_eq!(x.inject(0, (0, Slot(HAND))), Inject::Emptied);
            }
            x.step();
        }
    }
    assert_eq!(
        w.save_game("SQUAD", 0).unwrap(),
        l.save_game("SQUAD", 0).unwrap()
    );
}

/// shadoworlds-ui.md "Slots": no shield slot. Slot 16 takes nothing, not even a shield; the
/// other 16 slots take anything (slot 1, the barrel box, too).
#[test]
fn no_armour_slot() {
    let Some(mut w) = squad() else { return };
    assert!(!w.has_armour_slot());
    assert!(
        w.give_new_item(0, "shield", ARMOUR_SLOT, json!({}))
            .is_none()
    );
    let shield = give(&mut w, 0, "shield", 2, json!({}));
    assert!(!w.move_slot(0, 2, ARMOUR_SLOT));
    assert!(!w.move_item((0, Slot(2)), (0, Slot(ARMOUR_SLOT))));
    assert!(!w.move_item((0, Slot(2)), (1, Slot(ARMOUR_SLOT))));
    assert_eq!(w.slot(0, 2), Some(shield));
    assert_eq!(w.armour(0), 0, "nothing worn");
    // slot 1 holds anything
    assert!(w.move_slot(0, 2, 1));
    assert_eq!(w.slot(0, 1), Some(shield));
}

/// shadoworlds-ui.md "Moving items": the crate (Shadowlands' chest) in the hand takes
/// anything but a crate; the medi kit (Shadowlands' book) only food and flasks.
#[test]
fn crate_and_medi_kit_boxes() {
    let Some(mut w) = squad() else { return };
    let crate_ = give(&mut w, 0, "tchest", HAND, json!({}));
    let sword = give(&mut w, 0, "tsword", 2, json!({"charges": 99}));
    let other = give(&mut w, 0, "tchest", 3, json!({}));
    let flask = give(&mut w, 0, "tflask", 4, json!({"frame": 1, "charges": 50}));
    assert_eq!(w.open_container(0), Some(crate_));
    assert!(
        w.move_item((0, Slot(2)), (0, Content(0))),
        "a sword into the crate"
    );
    assert!(!w.move_item((0, Slot(3)), (0, Content(1))), "never a crate");
    assert!(w.move_item((0, Slot(4)), (0, Content(1))));
    assert_eq!(w.contents(crate_), [sword, flask]);
    assert_eq!(w.slot(0, 3), Some(other));

    let mut w = squad().unwrap();
    let kit = give(&mut w, 1, "tbook", HAND, json!({}));
    let flask = give(&mut w, 1, "tflask", 2, json!({"frame": 2, "charges": 50}));
    let food = give(&mut w, 1, "tfood", 3, json!({"charges": 30}));
    give(&mut w, 1, "tsword", 4, json!({"charges": 99}));
    give(&mut w, 1, "tbattery", 5, json!({"charges": 50}));
    assert_eq!(w.open_container(1), Some(kit));
    assert!(w.move_item((1, Slot(2)), (1, Content(0))));
    assert!(w.move_item((1, Slot(3)), (1, Content(5))));
    assert!(!w.move_item((1, Slot(4)), (1, Content(1))), "no sword");
    assert!(!w.move_item((1, Slot(5)), (1, Content(1))), "no battery");
    assert_eq!(w.contents(kit), [flask, food]);
    // and a flask passes from the kit to a member in range, into any slot
    assert!(w.move_item((1, Content(0)), (2, Slot(9))));
    assert_eq!(w.slot(2, 9), Some(flask));
}

/// shadoworlds-ui.md "Containers and the content-box bug" (INV3): retail lets a flask
/// dropped on the content boxes of a member holding a non-container corrupt the hand item
/// and lift a member record. Not reproduced (D-W10): only a crate or medi kit in the hand
/// has boxes.
#[test]
fn no_content_boxes_without_a_container() {
    let Some(mut w) = squad() else { return };
    let gun = give(&mut w, 0, "tbow", HAND, json!({"charges": 50}));
    let flask = give(&mut w, 2, "tflask", 2, json!({"frame": 1, "charges": 50}));
    assert_eq!(w.open_container(0), None);
    for k in 0..6 {
        assert!(!w.move_item((2, Slot(2)), (0, Content(k))), "box {k}");
        assert_eq!(w.item_at(0, Content(k)), None);
    }
    assert_eq!((w.slot(0, HAND), w.slot(2, 2)), (Some(gun), Some(flask)));
    assert!(w.level.objects[gun].contents.is_empty());
    assert_eq!(w.party[0].sheet.name, "HACKER");
}

/// shadoworlds-ui.md "Consuming (the injector)", shadoworlds-mechanics.md "Consumables"
/// (NUT1, INV1): fixed amounts by frame; the flask stays as an EMPTY flask where it was; an
/// empty flask does nothing; food is eaten up; nothing else is injected.
#[test]
fn the_injector() {
    let Some(mut w) = squad() else { return };
    // NUTRIENT (frame 1): food 10 → 70, the retail bug kept (NUT1)
    let nutrient = give(&mut w, 0, "tflask", 2, json!({"frame": 1, "charges": 50}));
    w.party[0].sheet.food = 10;
    assert_eq!(w.inject(0, (0, Slot(2))), Inject::Emptied);
    assert_eq!(w.party[0].sheet.food, 70);
    assert_eq!(
        (w.slot(0, 2), w.level.objects[nutrient].frame),
        (Some(nutrient), 0)
    );
    // the empty flask does nothing (returns 1: the animation is cancelled)
    assert_eq!(w.inject(0, (0, Slot(2))), Inject::Refused);
    // frame 5: NUTRIENT too
    give(&mut w, 0, "tflask", 3, json!({"frame": 5, "charges": 50}));
    w.party[0].sheet.food = 1;
    assert_eq!(w.inject(0, (0, Slot(3))), Inject::Emptied);
    assert_eq!(w.party[0].sheet.food, 70);
    // HEALTH: HP + 20 capped at max (NUT1: 5 → 18, the maximum)
    give(&mut w, 0, "tflask", 4, json!({"frame": 2, "charges": 50}));
    w.party[3].sheet.hp = 5;
    assert_eq!(
        w.inject(3, (0, Slot(4))),
        Inject::Emptied,
        "into a member in range"
    );
    assert_eq!(w.party[3].sheet.hp, 18);
    // STRENGTH: + 12 (frame 3) and + 6 (frame 4), for 1300 ticks
    give(&mut w, 0, "tflask", 5, json!({"frame": 3, "charges": 50}));
    give(&mut w, 0, "tflask", 6, json!({"frame": 4, "charges": 50}));
    assert_eq!(w.inject(1, (0, Slot(5))), Inject::Emptied);
    assert_eq!(w.party[1].sheet.strength, 32);
    assert_eq!(w.inject(1, (0, Slot(6))), Inject::Emptied);
    assert_eq!(w.party[1].sheet.strength, 38);
    assert!(w.party[1].sheet.boosts.iter().all(|b| b.ticks == 1300));
    // food: + its +0x1E, capped at 70, and gone
    let food = give(&mut w, 0, "tfood", 7, json!({"charges": 30}));
    w.party[2].sheet.food = 50;
    assert_eq!(w.inject(2, (0, Slot(7))), Inject::Consumed);
    assert_eq!(w.party[2].sheet.food, 70);
    assert_eq!(w.slot(0, 7), None);
    assert!(w.level.objects[food].gone);
    // not edible
    give(&mut w, 0, "tsword", 8, json!({"charges": 99}));
    assert_eq!(w.inject(0, (0, Slot(8))), Inject::Refused);
    // from a medi kit's box
    give(&mut w, 1, "tbook", HAND, json!({}));
    give(&mut w, 1, "tflask", 2, json!({"frame": 2, "charges": 50}));
    assert!(w.move_item((1, Slot(2)), (1, Content(0))));
    w.party[1].sheet.hp = 1;
    assert_eq!(w.inject(1, (1, Content(0))), Inject::Emptied);
    assert_eq!(w.party[1].sheet.hp, 20);
}

/// shadoworlds-ui.md "Moving items", "A member's panel" (INV2, INV3): giving to a member out
/// of range is refused; lifting from one is allowed (its own slots, its own injector); the
/// statuses are measured from the shown member.
#[test]
fn reach_from_the_shown_member() {
    // MERC 4 cells off: in sight, out of reach (3 cells: D-C16)
    let Some(mut w) = squad_in_room(12, 6, [(2.25, 2.5), (2.75, 2.5), (2.5, 3.25), (6.5, 2.5)])
    else {
        return;
    };
    assert_eq!(w.reach(0, 0), Reach::InRange, "the shown member itself");
    assert_eq!(w.reach(0, 1), Reach::InRange);
    assert_eq!(w.reach(0, 3), Reach::OutOfRange);
    assert_eq!(w.reach(3, 0), Reach::OutOfRange, "the same both ways");
    let flask = give(&mut w, 3, "tflask", 2, json!({"frame": 2, "charges": 50}));
    give(&mut w, 0, "tsword", 2, json!({"charges": 99}));
    // giving out of range refused, both ways
    assert!(!w.move_item((3, Slot(2)), (0, Slot(5))));
    assert!(!w.move_item((0, Slot(2)), (3, Slot(5))));
    assert_eq!(w.inject(0, (3, Slot(2))), Inject::Refused);
    // lifting from MERC is allowed: its own slots, its own injector
    assert!(w.can_lift(3));
    assert!(w.move_item((3, Slot(2)), (3, Slot(9))));
    w.party[3].sheet.hp = 3;
    assert_eq!(w.inject(3, (3, Slot(9))), Inject::Emptied);
    assert_eq!((w.party[3].sheet.hp, w.slot(3, 9)), (18, Some(flask)));
    // can_give agrees with the reach
    for a in 0..4 {
        for b in 0..4 {
            assert_eq!(
                w.can_give(a, b),
                a != b && w.reach(a, b) == Reach::InRange,
                "{a} → {b}"
            );
        }
    }
    // away, dead
    w.party[2].level = 5;
    assert_eq!(w.reach(0, 2), Reach::Away);
    assert!(!w.can_lift(2));
    w.party[1].life = Life::Dead;
    assert_eq!(w.reach(0, 1), Reach::Dead);
}

/// A wall between them: out of sight.
#[test]
fn out_of_sight() {
    let Some(d) = data() else { return };
    let (wd, h) = (9, 5);
    let tiles = (0..wd * h)
        .map(|k| {
            let (x, y) = (k % wd, k / wd);
            Tile {
                floor: Some(0),
                north: None,
                west: None,
                block_west: x == 0 || x == 4,
                block_north: y == 0,
            }
        })
        .collect();
    let mut w = World::with_level(d, Level::test_level(wd, h, tiles));
    let r = w.rules.rules().clone();
    w.party = vec![
        w.new_member(&r.party.template[0], 0, at(3.5), at(2.5)),
        w.new_member(&r.party.template[1], 0, at(4.5), at(2.5)),
    ];
    assert_eq!(w.reach(0, 1), Reach::Unseen);
    assert!(!w.can_give(0, 1));
}

/// shadoworlds-ui.md "A member's panel" (the battery bar, `battery_totals` `$1651A`): the
/// charges of the batteries in slots 0–15, not inside containers.
#[test]
fn the_battery_total() {
    let Some(mut w) = squad() else { return };
    assert_eq!(w.battery(0), (0, 0));
    give(&mut w, 0, "tbattery", 2, json!({"charges": 30, "max": 50}));
    give(&mut w, 0, "tbattery", 15, json!({"charges": 50}));
    give(&mut w, 0, "tchest", HAND, json!({}));
    give(&mut w, 0, "tbattery", 3, json!({"charges": 50}));
    assert!(w.move_item((0, Slot(3)), (0, Content(0))));
    assert_eq!(w.battery(0), (80, 100));
    assert_eq!(w.battery(1), (0, 0));
}

/// shadoworlds-ui.md "Sleep and weight": the total weight in quarter kilograms, contents
/// included (INV1: 015.00 for the crate with a sword and a battery).
#[test]
fn weight() {
    let Some(mut w) = squad() else { return };
    give(&mut w, 0, "tchest", HAND, json!({}));
    give(&mut w, 0, "tsword", 2, json!({"charges": 99}));
    give(&mut w, 0, "tbattery", 3, json!({"charges": 50}));
    assert!(w.move_item((0, Slot(2)), (0, Content(0))));
    assert!(w.move_item((0, Slot(3)), (0, Content(1))));
    assert_eq!(w.carried_weight(0), 60, "15 kg");
}

/// shadoworlds-mechanics.md "Party, light, consumables": water is always 70 and FORCE never
/// soaks damage (`party_apply_damage` `$134AA`).
#[test]
fn constant_water_and_no_force_soak() {
    let Some(mut w) = squad() else { return };
    for _ in 0..1200 {
        w.step();
    }
    let s = &w.party[0].sheet;
    assert_eq!((s.water, s.food), (70, 68), "food falls every 600 ticks");
    w.damage_member(1, 7);
    w.step();
    assert_eq!((w.party[1].sheet.hp, w.party[1].sheet.force), (13, 70));
}

/// shadoworlds-mechanics.md "Death, game over, saving": the DNA POD shows its member (frame
/// = member number, [needs-emulator]); the regenesis machine takes only a pod.
#[test]
fn dna_pods_and_regenesis() {
    let Some(mut w) = squad() else { return };
    w.party[2].sheet.hp = 0;
    common::run_until(&mut w, 40, |w| w.party[2].life == Life::Dead).expect("dies");
    let pod = (w.level.objects.iter())
        .find(|o| !o.gone && o.bones_of == Some(2))
        .expect("a DNA POD");
    assert_eq!((pod.type_name.as_str(), pod.frame), ("tbones", 2));

    // file 02's regenesis machine (altar 10662): a pod, never a worn item
    let Some(d) = data() else { return };
    let mut w = World::new(d, 1);
    let altar = common::by_id(&w, 10662);
    let (x, y) = (w.level.objects[altar].x, w.level.objects[altar].y);
    let sword = w.place("tsword", x, y, json!({"charges": 3, "max": 99}));
    let pod = w.place("tbones", x, y, json!({}));
    assert!(!w.use_would_act(altar, Some(sword)));
    assert!(w.use_would_act(altar, Some(pod)));
}

/// Shadowlands keeps its own rules: the shield slot, the book's scrolls, FORCE soaking and
/// falling water.
#[test]
fn shadowlands_unchanged() {
    let Some(mut w) = common::wizard_in("#####\n#...#\n#####", 2.5, 1.5) else {
        return;
    };
    assert!(w.has_armour_slot());
    let r = w.rules.rules();
    assert!(r.force.soaks && r.survival.water_drains && r.items.altar_restores);
    assert!(r.items.battery_types.is_empty() && !r.party.bones_frame_member);
    let shield = give(&mut w, 0, "shield", 2, json!({}));
    assert!(w.move_slot(0, 2, ARMOUR_SLOT));
    assert_eq!(w.slot(0, ARMOUR_SLOT), Some(shield));
}

/// shadoworlds-mechanics.md "Combat and guns", shadoworlds.md "Types" (the party module's
/// frame tables): the pistol's shot clears the member's facing to 0 (`$15D50`) and enters
/// script `$11` at its 8-way aim's entry (`pistol_script_pos` `$1BCAE`). Every pose of the run
/// (frames past the per-facing tables) is drawn at facing 0; the entry's `8E` (event 0) ends
/// it, turned to the aim (`83 d 0`). The member started at facing 4: drawn there, or run on
/// past event 0 into the other aims' entries, the poses read another facing's bank.
#[test]
fn the_pistol_poses_are_drawn_at_facing_0() {
    for ((tx, ty), aim, poses) in [
        ((9.25, 5.25), 2, [14, 20, 21]), // east: entry 22
        ((5.25, 1.25), 0, [22, 23, 24]), // north: entry 0
        ((8.25, 8.25), 3, [42, 43, 44]), // south-east: entry 34
    ] {
        let Some(mut w) = squad() else { return };
        give(&mut w, 0, "tbow", HAND, json!({"charges": 30, "max": 30}));
        assert_eq!(w.party[0].body.facing, 4);
        assert!(w.order_shoot(0, at(tx), at(ty)));
        let mut seen = Vec::new();
        for _ in 0..60 {
            w.step();
            let b = &w.party[0].body;
            if b.frame >= 5 {
                assert_eq!(
                    b.facing, 0,
                    "aim {aim}: frame {} drawn at facing 0",
                    b.frame
                );
                if seen.last() != Some(&b.frame) {
                    seen.push(b.frame);
                }
            }
        }
        assert_eq!(seen, poses, "aim {aim}");
        assert_eq!(w.party[0].shots, 1);
        assert!(w.party[0].attack.is_none());
        let b = &w.party[0].body;
        assert_eq!(
            (b.facing, b.frame),
            (aim, 0),
            "the run ends turned to the aim"
        );
    }
}
