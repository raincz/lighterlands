//! The party's attacks with the wizard (combat.md "The attack", "The swing", "To-hit and
//! damage", "Ranged attacks", "Armour", "Experience and levels"; balance.md "Hitting",
//! "Damage"). Retail numbers are pinned through the world: every blow's wear, roll and
//! damage follow the retail RNG order, from the state before the tick (a frozen monster draws
//! nothing, so the blow is the tick's only draw). Departures: the clicked creature is the
//! one hit (D-C1, D-C2), orders wait for a swing's end and a walk ends the attack (D-C5,
//! D-C6), swings play in full (D-F1).

use ll_sim::items::HAND;
use ll_sim::monster::{CHASE, MELEE};
use ll_sim::rules::WeaponState;
use ll_sim::{CELL, World};
use serde_json::json;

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
########################################
";

/// A monster of type `ty` at (x, y) cells facing west, its territory the whole map.
fn monster(w: &mut World, ty: &str, x: f32, y: f32, params: serde_json::Value) -> usize {
    let mut p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
    if let (Some(p), serde_json::Value::Object(extra)) = (p.as_object_mut(), params) {
        p.extend(extra);
    }
    let i = w.place(ty, at(x), at(y), p);
    w.level.objects[i].facing = 6;
    i
}

fn hp(w: &World, i: usize) -> u16 {
    w.level.objects[i].monster.as_ref().unwrap().hp
}

/// Run member 0's attack on frozen creature `i` for `ticks`, checking every blow against the
/// retail order (`$1077C`, `party_to_hit` `$1175A`): XP +20; with a weapon the wear roll
/// (`rng & 3 == 0`, never below 1); the d100 roll at the to-hit chance with the condition
/// bonus; the damage `rand_range` from the state the roll left, with the strength bonus and
/// the defence band cut; XP + 2·damage. The game ticks of the blows and of the swings' starts.
fn melee_check(w: &mut World, i: usize, ticks: u32) -> (Vec<u64>, Vec<u64>) {
    let (mut blows, mut starts) = (Vec::new(), Vec::new());
    let hand = w.slot(0, HAND);
    let defence = w.level.objects[i].monster.as_ref().unwrap().defence as i32;
    for _ in 0..ticks {
        let rng = w.rng.clone();
        let (n, hp0, xp0) = (w.party[0].blows, hp(w, i), w.party[0].sheet.combat_xp);
        let cond0 = hand.map(|h| w.level.objects[h].charges);
        w.step();
        if w.party[0]
            .attack
            .and_then(|a| a.swing)
            .is_some_and(|s| s.t == 0)
        {
            starts.push(w.tick);
        }
        if w.party[0].blows == n {
            assert_eq!(hp(w, i), hp0, "damage only on a blow");
            continue;
        }
        blows.push(w.tick);
        let mut r = rng;
        let cond = cond0.map(|c| {
            let wear = r.next_u32() & 3 == 0;
            if wear && c > 1 { c - 1 } else { c }
        });
        let weapon = hand.zip(cond).map(|(h, c)| {
            let o = &w.level.objects[h];
            WeaponState {
                damage: o.beh.item.unwrap().melee.unwrap(),
                condition: c,
                max_condition: o.max_charges,
            }
        });
        if let (Some(h), Some(c)) = (hand, cond) {
            assert_eq!(w.level.objects[h].charges, c, "the wear roll");
        }
        let sh = &w.party[0].sheet;
        let chance = w
            .rules
            .to_hit_chance(sh.combat_level, defence, weapon.map(|w| w.condition));
        let d = w
            .rules
            .roll_hit(&mut r, chance)
            .then(|| w.rules.melee_damage(&r, weapon, sh.strength, defence));
        assert_eq!(r.0, w.rng.0, "the blow is the tick's last draw");
        let got = hp0 - hp(w, i);
        assert_eq!(got as i32, d.unwrap_or(0), "blow {}", blows.len());
        assert_eq!(
            sh.combat_xp - xp0,
            20 + 2 * d.unwrap_or(0),
            "XP: 20 a swing, 2 a point"
        );
    }
    (blows, starts)
}

fn gaps(t: &[u64]) -> Vec<u64> {
    t.windows(2).map(|p| p[1] - p[0]).collect()
}

/// combat.md "The swing", "Cadence" (T7, C1; balance.md "Hitting"): a sword blow lands 11
/// ticks after its swing starts and a swing starts every 16 ticks; all of them play in full
/// (D-F1). To-hit (combat level 2, condition bonus), the band cut of defence 40 (−⌊d/20⌋),
/// strength 20's bonus 0, wear 1 in 4 and XP follow the retail formulas blow by blow.
#[test]
fn sword_swings_every_16_ticks() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let sword = give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = monster(
        &mut w,
        "monster5",
        7.5,
        4.5,
        json!({"hp": 3000, "defence": 40}),
    );
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    let (blows, starts) = melee_check(&mut w, i, 16 * 40);
    assert!(blows.len() >= 38, "{} blows", blows.len());
    assert!(gaps(&blows).iter().all(|&g| g == 16), "{:?}", gaps(&blows));
    assert_eq!(blows[0] - starts[0], 11, "the blow 11 ticks into the swing");
    assert!(
        w.level.objects[sword].charges < 99,
        "worn: {}",
        w.level.objects[sword].charges
    );
    // it walked up to the monster and touches it
    let (mx, ox) = (w.party[0].body.x, w.level.objects[i].x);
    assert_eq!(ox - mx, 0x80, "boxes touching");
    // the swing script sets the facing as retail does: image set 7 during the swing, 0 at
    // its end; the direction is in the entry it plays (`a_swing_plays_its_directions_entry`)
    assert!(
        matches!(w.party[0].body.facing, 0 | 7),
        "facing {}",
        w.party[0].body.facing
    );
}

/// combat.md "Cadence": with an empty hand the member punches, the blow 3 ticks in and a
/// punch every 14 ticks, for fist damage 1–6 (strength 20: no bonus).
#[test]
fn fists_punch_every_14_ticks() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let i = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    let (blows, starts) = melee_check(&mut w, i, 14 * 40);
    assert!(blows.len() >= 38, "{} blows", blows.len());
    assert!(gaps(&blows).iter().all(|&g| g == 14), "{:?}", gaps(&blows));
    assert_eq!(blows[0] - starts[0], 3, "the blow 3 ticks into the punch");
    assert!(w.party[0].damage_dealt as usize <= 6 * blows.len());
}

/// combat.md "Weapons", "Torch" (C9, R1_combat_2): a torch is a melee weapon whose condition
/// is its fuel: 1–8 at full fuel, the top point gone after the first wear (`f = 253`: 7),
/// and an unlit torch still wears 1 in 4 blows without burning.
#[test]
fn a_torch_is_a_weapon() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let torch = give(&mut w, 0, "ttorch", HAND, json!({"charges": 36, "max": 36}));
    let i = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    let (blows, _) = melee_check(&mut w, i, 16 * 60);
    assert!(blows.len() >= 55);
    let fuel = w.level.objects[torch].charges;
    assert!((1..36).contains(&fuel), "fuel {fuel}");
    assert!(!w.level.objects[torch].lit);
}

/// combat.md "Killing", monsters.md "Death": the blows only lower HP; at 0 the monster dies
/// on its own next AI tick and its record goes. The attack ends with it, and the member stops.
#[test]
fn a_kill_ends_the_attack() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = monster(
        &mut w,
        "monster5",
        7.5,
        4.5,
        json!({"hp": 30, "aggression": 9}),
    );
    assert!(w.order_attack(0, i));
    common::run_until(&mut w, 2000, |w| w.level.objects[i].gone).expect("killed");
    assert!(w.party[0].damage_dealt >= 30);
    assert!(w.party[0].hits >= 2);
    assert!(
        w.party[0].attack.is_none(),
        "the attack ends with the target"
    );
    let x = w.party[0].body.x;
    for _ in 0..50 {
        w.step();
    }
    assert_eq!(w.party[0].body.x, x, "the member stands");
    assert!(!w.order_attack(0, i), "nothing left to attack");
}

/// combat.md "Experience and levels": combat XP must exceed the threshold (800 from level
/// 2); the level-up comes on the next tick, subtracts it and raises max strength by 4–8 and
/// max HP by 5–12, not the current values.
#[test]
fn swings_raise_the_combat_level() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let i = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    w.party[0].sheet.combat_xp = 785;
    let sh = w.party[0].sheet.clone();
    assert!(w.order_attack(0, i));
    common::run_until(&mut w, 200, |w| w.party[0].blows == 1).expect("a punch");
    let xp = w.party[0].sheet.combat_xp;
    assert!(xp >= 805, "{xp}");
    w.step();
    let now = &w.party[0].sheet;
    assert_eq!(now.combat_level, sh.combat_level + 1);
    assert_eq!(now.combat_xp, xp - 800);
    assert!((4..=8).contains(&(now.max_strength - sh.max_strength)));
    assert!((5..=12).contains(&(now.max_hp - sh.max_hp)));
    assert_eq!((now.strength, now.hp), (sh.strength, sh.hp));
}

/// design.md "An attack order attacks", D-C1 (retail C3): two monsters touch the member's
/// front face side by side; retail's reach slab takes the first in table order. Here every
/// blow lands on the one that was clicked.
#[test]
fn the_clicked_monster_is_hit() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    w.party[0].body.facing = 2;
    let (mx, my) = (w.party[0].body.x, w.party[0].body.y);
    // both overlap retail's slab (y within 0x38 of the member's), touching each other
    let other = w.place(
        "monster5",
        mx + 0x80,
        my - 0x50,
        json!({"hp": 500, "home": [0, 0], "range": [64, 64]}),
    );
    let target = w.place(
        "monster5",
        mx + 0x80,
        my + 0x30,
        json!({"hp": 500, "home": [0, 0], "range": [64, 64]}),
    );
    for k in [other, target] {
        w.level.objects[k].frozen = true;
    }
    assert!(w.order_attack(0, target));
    for _ in 0..200 {
        w.step();
    }
    assert!(w.party[0].hits >= 5, "{} hits", w.party[0].hits);
    assert_eq!(hp(&w, other), 500, "the other monster isn't touched");
    assert_eq!(hp(&w, target) as u64, 500 - w.party[0].damage_dealt);
}

/// D-C1, D-C2 (retail C3: the member bumps the nearer of two monsters in a line and fights
/// it): ordered onto the farther one, the member walks up to the nearer one and stops; it
/// never swings at it, and keeps its order on the farther one. With PATHFINDING off (on:
/// `a_monster_in_the_way_is_gone_around`).
#[test]
fn a_monster_in_the_way_isn_t_hit() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.pathfinding = false;
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let near = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 500}));
    let far = monster(&mut w, "monster5", 7.5, 4.5, json!({"hp": 500}));
    for k in [near, far] {
        w.level.objects[k].frozen = true;
    }
    assert!(w.order_attack(0, far));
    for _ in 0..200 {
        w.step();
    }
    assert_eq!(
        w.party[0].blows, 0,
        "no swing at the wrong monster or at air"
    );
    assert_eq!((hp(&w, near), hp(&w, far)), (500, 500));
    assert_eq!(
        w.level.objects[near].x - w.party[0].body.x,
        0x80,
        "pressed against it"
    );
    assert_eq!(w.party[0].attack.and_then(|a| a.target), Some(far));
    // the bump alerted the one in the way (`party_bump_creature`)
    assert_eq!(w.level.objects[near].monster.as_ref().unwrap().state, CHASE);
}

/// D-C3 with PATHFINDING: ordered onto the farther of two monsters in a line, the member
/// bumps the nearer one (alerting it), waits a little, then goes around it and fights the
/// farther one; the nearer one is never struck.
#[test]
fn a_monster_in_the_way_is_gone_around() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let near = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 500}));
    let far = monster(&mut w, "monster5", 7.5, 4.5, json!({"hp": 500}));
    for k in [near, far] {
        w.level.objects[k].frozen = true;
    }
    assert!(w.order_attack(0, far));
    for _ in 0..200 {
        w.step();
    }
    assert!(w.party[0].hits >= 3, "{} hits", w.party[0].hits);
    assert_eq!(hp(&w, near), 500, "the one in the way isn't struck");
    assert_eq!(hp(&w, far) as u64, 500 - w.party[0].damage_dealt);
    assert_eq!(w.level.objects[near].monster.as_ref().unwrap().state, CHASE);
}

/// A wall between the member and the monster means it isn't in reach (design.md "No probe
/// exploits"): with only a thin wall edge between them, their boxes 0x10 apart, no blow is
/// struck; without the wall the same spot is in reach.
#[test]
fn no_blows_through_a_wall() {
    for wall in [true, false] {
        let Some(mut w) = common::wizard_in(ROOM, 4.75, 2.5) else {
            return;
        };
        if wall {
            let width = w.level.width;
            for y in 1..8 {
                w.level.tiles[(y * width + 5) as usize].block_west = true;
            }
            w.level.walls_version += 1;
        }
        let i = monster(&mut w, "monster5", 5.3125, 2.5, json!({"hp": 500}));
        w.level.objects[i].frozen = true;
        assert_eq!(w.in_melee_reach(0, i), !wall);
        assert!(w.order_attack(0, i));
        for _ in 0..100 {
            w.step();
        }
        assert_eq!(w.party[0].blows == 0, wall, "wall {wall}");
    }
}

/// Run an attack order on frozen creature `i` until the first swing starts; its tick, else a
/// description of where the member got stuck.
fn first_swing(w: &mut World, i: usize, max: u32) -> Result<u32, String> {
    assert!(w.order_attack(0, i));
    common::run_until(w, max, |w| w.swinging(0)).ok_or_else(|| {
        let (b, o) = (&w.party[0].body, &w.level.objects[i]);
        format!(
            "stuck at ({:#x}, {:#x}) facing {}, the monster at ({:#x}, {:#x})",
            b.x, b.y, b.facing, o.x, o.y
        )
    })
}

/// D-C15: with a step above retail's 0x20 (the wizard's step sizes), a step into the creature
/// used to be refused whole, leaving the boxes up to a step apart, out of reach, until the
/// creature moved closer (a third to two thirds of approaches in an open room). The step is
/// now cut short where the boxes touch, so the member swings, from all eight headings and
/// off the lattice.
#[test]
fn a_big_step_reaches_the_monster() {
    for step in [0x30, 0x40, 0x50, 0x60, 0x80] {
        for (dx, dy) in [
            (0, -2),
            (3, -2),
            (3, 0),
            (3, 2),
            (0, 2),
            (-3, 2),
            (-3, 0),
            (-3, -2),
        ] {
            for off in [0, 0x08, 0x14] {
                let Some(mut w) = common::wizard_in(ROOM, 12.5, 4.5) else {
                    return;
                };
                give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
                let i = monster(&mut w, "monster5", 12.5, 4.5, json!({"hp": 500}));
                w.level.objects[i].frozen = true;
                let mb = &mut w.party[0];
                mb.step = step;
                mb.body.x = at(12.5) + dx * CELL + off - 0x4c;
                mb.body.y = at(4.5) + dy * CELL + off + 0x38;
                let t = first_swing(&mut w, i, 150);
                assert!(
                    t.is_ok(),
                    "step {step:#x} from ({dx}, {dy}) +{off:#x}: {t:?}"
                );
                assert!(w.in_melee_reach(0, i));
            }
        }
    }
}

/// Square pillars (one rock cell each) to approach monsters past.
const PILLARS: &str = "
##############
#............#
#..#...#..#..#
#............#
#....#.#.....#
#............#
#..#...#..#..#
#............#
##############
";

/// D-C15, at retail's step: a walk whose diagonal step is blocked by a pillar's corner
/// beside the creature, or whose straight step is blocked by a pillar the creature stands
/// past, used to press on there for good, a step short of reach. Retail's detour would get it
/// round (`$10DA0`, movement.md); ours steps along each axis toward the creature instead, so
/// it swings soon after.
#[test]
fn past_a_pillar_beside_the_monster() {
    // (member, monster) in position units; the member's first move is blocked by a pillar
    for (start, at_) in [
        ((0x680, 0x380), (0x3c8, 0x140)), // north-west, the diagonal on (3,2)'s corner
        ((0x680, 0x380), (0xb60, 0x648)), // south-east, the diagonal on (10,6)'s corner
        ((0x690, 0x380), (0x8d8, 0x2b0)), // north, straight into (7,2)
    ] {
        let Some(mut w) = common::wizard_in(PILLARS, 0.0, 0.0) else {
            return;
        };
        give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
        (w.party[0].body.x, w.party[0].body.y) = start;
        let i = w.place(
            "monster5",
            at_.0,
            at_.1,
            json!({"hp": 500, "home": [0, 0], "range": [64, 64]}),
        );
        w.level.objects[i].frozen = true;
        let t = first_swing(&mut w, i, 150);
        assert!(t.is_ok(), "from {start:x?} to {at_:x?}: {t:?}");
        common::run_until(&mut w, 20, |w| w.party[0].blows == 1).expect("its blow");
    }
}

/// D-C15 keeps the wall rule (design.md "No probe exploits"): a monster just across a wall
/// with no way round is never hit, whether the member comes straight at it or slanting (its
/// steps along the wall don't get it through), at retail's step or a big one.
#[test]
fn no_way_through_a_wall() {
    for step in [0x20, 0x40, 0x80] {
        for from in [(10.5, 4.5), (10.25, 1.5), (9.75, 7.25)] {
            let Some(mut w) = common::wizard_in(ROOM, from.0, from.1) else {
                return;
            };
            let width = w.level.width;
            for y in 1..8 {
                w.level.tiles[(y * width + 13) as usize].block_west = true;
            }
            w.level.walls_version += 1;
            give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
            w.party[0].step = step;
            let i = monster(&mut w, "monster5", 13.3125, 4.5, json!({"hp": 500}));
            w.level.objects[i].frozen = true;
            assert!(w.order_attack(0, i));
            for _ in 0..300 {
                w.step();
                assert!(w.party[0].body.x <= at(13.0) - 0x40, "on its side");
            }
            assert_eq!(w.party[0].blows, 0, "step {step:#x} from {from:?}");
            assert!(w.party[0].attack.is_some(), "the order stands");
        }
    }
}

/// A room with corridor mouths to the south: one cell wide (x 4) for small monsters, two
/// wide (x 10–11) for full-cell ones.
const MOUTHS: &str = "
####################
#..................#
#..................#
#..................#
#..................#
####.#####..########
####.#####..########
####.#####..########
####.#####..########
####################
";

/// Member 0 attacks creature `i` (chasing it, territory the whole map) until both have
/// struck: the ticks of the member's first blow and the monster's, else what happened.
fn both_strike(w: &mut World, i: usize, max: u32) -> Result<(u32, u32), String> {
    let a = w.level.objects[i].monster.as_mut().unwrap();
    a.state = CHASE;
    a.target = Some(0);
    assert!(w.order_attack(0, i));
    let (mut ours, mut theirs) = (None, None);
    for t in 0..max {
        w.step();
        ours = ours.or((w.party[0].blows > 0).then_some(t));
        theirs = theirs.or((w.level.objects[i].monster.as_ref().unwrap().blows > 0).then_some(t));
        if let (Some(a), Some(b)) = (ours, theirs) {
            return Ok((a, b));
        }
    }
    let (b, o) = (&w.party[0].body, &w.level.objects[i]);
    Err(format!(
        "member blow {ours:?}, monster blow {theirs:?}: member ({:#x}, {:#x}), monster ({:#x}, \
         {:#x}) state {}",
        b.x,
        b.y,
        o.x,
        o.y,
        o.monster.as_ref().unwrap().state
    ))
}

/// D-F5 (the user's report, 2026-12-08: a Minotaur walked toward a spot it could hit from,
/// but never got there while the member hit it): a member next to a monster in a corridor
/// mouth, beside it or diagonal, off the lattice after a big step, was in its own reach, but
/// the monster's chase step along one axis was blocked by the wall (not the member), so it
/// gave up, looked, chased and gave up again; retail's front slab, one unit thick, also missed
/// a member a few units off. Reach is now one symmetric rule and a blocked chase with the
/// target in reach starts melee: from every side and step, small and full-cell monsters
/// strike back within 60 ticks of the member's first blow (before: 312 of 7680 approaches in
/// this room waited 140–170 ticks or for good).
#[test]
fn the_monster_strikes_back() {
    let mut late = Vec::new();
    for (ty, mon) in [
        ("monster7", (0x480, 0x580)),
        ("monster7", (0x480, 0x5c0)),
        ("monster4", (0xb00, 0x580)),
        ("monster4", (0xb00, 0x5c0)),
    ] {
        for step in [0x20, 0x40, 0x80] {
            for sx in (0x180..0x12c0).step_by(0x90) {
                for sy in [0x140, 0x250, 0x3a8] {
                    let Some(mut w) = common::wizard_in(MOUTHS, 0.0, 0.0) else {
                        return;
                    };
                    (w.party[0].body.x, w.party[0].body.y) = (sx, sy);
                    w.party[0].step = step;
                    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
                    let i = w.place(
                        ty,
                        mon.0,
                        mon.1,
                        json!({"hp": 30000, "home": [0, 0], "range": [64, 64], "aggression": 5}),
                    );
                    match both_strike(&mut w, i, 600) {
                        Ok((a, b)) if b <= a + 60 => {}
                        r => late.push(format!(
                            "{ty} step {step:#x} from ({sx:#x}, {sy:#x}): {r:?}"
                        )),
                    }
                }
            }
        }
    }
    assert!(late.is_empty(), "{} late: {late:#?}", late.len());
}

/// D-F5 in an open room: from eight headings, off the lattice, at every step size, a small
/// and a full-cell monster and the member both strike.
#[test]
fn both_reach_from_every_side() {
    for ty in ["monster7", "monster4"] {
        for step in [0x20, 0x30, 0x60] {
            for (dx, dy) in [
                (0, -3),
                (3, -3),
                (3, 0),
                (3, 3),
                (0, 3),
                (-3, 3),
                (-3, 0),
                (-3, -3),
            ] {
                for off in [(0, 0), (0x1f, 0x11), (-0x24, 0x0c)] {
                    let Some(mut w) = common::wizard_in(ROOM, 0.0, 0.0) else {
                        return;
                    };
                    w.party[0].body.x = at(12.5) + dx * 0xa0 + off.0;
                    w.party[0].body.y = at(4.5) + dy * 0x60 + off.1;
                    w.party[0].step = step;
                    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
                    let i = monster(&mut w, ty, 12.5, 4.5, json!({"hp": 30000, "aggression": 5}));
                    let r = both_strike(&mut w, i, 400);
                    assert!(
                        r.as_ref().is_ok_and(|&(a, b)| b <= a + 60),
                        "{ty} step {step:#x} from ({dx}, {dy}) {off:x?}: {r:?}"
                    );
                }
            }
        }
    }
}

/// D-F5 is symmetric: wherever a member and a monster stand, the member reaches the monster
/// exactly when the monster reaches the member, walls included (D-M4), whatever the
/// monster's facing; and reach is the boxes less than 0x20 apart on both axes.
#[test]
fn reach_is_symmetric() {
    let Some(mut w) = common::wizard_in(ROOM, 0.0, 0.0) else {
        return;
    };
    let width = w.level.width;
    for y in 1..4 {
        w.level.tiles[(y * width + 13) as usize].block_west = true;
    }
    w.level.walls_version += 1;
    for ty in ["monster7", "monster4"] {
        let i = monster(&mut w, ty, 13.0, 3.5, json!({"hp": 500}));
        let oh = ll_sim::collision::half_extents(&w.level.objects[i]);
        let (mut reached, mut walled) = (0, 0);
        for facing in [0, 2, 4, 6] {
            w.level.objects[i].facing = facing;
            for x in (at(10.0)..at(16.0)).step_by(0x0d) {
                for y in (at(1.5)..at(6.0)).step_by(0x0b) {
                    w.party[0].body.x = x;
                    w.party[0].body.y = y;
                    let o = &w.level.objects[i];
                    let gap = ((o.x - x).abs() - 0x40 - oh.0, (o.y - y).abs() - 0x40 - oh.1);
                    let ours = w.in_melee_reach(0, i);
                    assert_eq!(ours, w.in_reach(i, 0), "{ty} f{facing} at ({x:#x}, {y:#x})");
                    let near = gap.0 < 0x20 && gap.1 < 0x20;
                    assert!(!ours || near, "{ty}: {gap:x?}");
                    reached += ours as u32;
                    walled += (near && !ours) as u32;
                }
            }
        }
        assert!(
            reached > 0 && walled > 0,
            "{ty}: {reached} in reach, {walled} walled off"
        );
    }
}

/// D-F5 keeps the wall rule (D-M4): a member and a chasing monster just across a wall, their
/// boxes less than 0x20 apart, never strike each other.
#[test]
fn no_blows_either_way_through_a_wall() {
    for ty in ["monster7", "monster4"] {
        for dy in [0.0, 0.4, 1.1] {
            let Some(mut w) = common::wizard_in(ROOM, 12.75, 4.5 + dy) else {
                return;
            };
            let width = w.level.width;
            for y in 1..8 {
                w.level.tiles[(y * width + 13) as usize].block_west = true;
            }
            w.level.walls_version += 1;
            give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
            let half = if ty == "monster4" { 0.5 } else { 0.25 };
            let i = monster(
                &mut w,
                ty,
                13.0 + half + 0.0625,
                4.5,
                json!({"hp": 500, "aggression": 9}),
            );
            assert!(both_strike(&mut w, i, 400).is_err());
            assert_eq!(w.party[0].blows, 0, "{ty} {dy}");
            assert_eq!(
                w.level.objects[i].monster.as_ref().unwrap().blows,
                0,
                "{ty} {dy}"
            );
            assert!(w.party[0].body.x <= at(13.0) - 0x40, "on its side");
        }
    }
}

/// combat.md "Ranged attacks", C10 (tools/retail_cases/C10.py): combat 1, magic 2, a
/// 15-charge bow against a still monster of defence 0. The first arrow comes 7 ticks after
/// the order, then one every 25; each shot costs 1–3 charges (the last clamped to leave 1),
/// gives 20 XP and an arrow of 8 / 12 / 16 for cost 1 / 2 / 3; at 1 charge the bow stops for
/// good. With defence 45 the arrow armour table takes 2 (index 4).
#[test]
fn the_bow() {
    for (defence, cut) in [(0, 0), (45, 2)] {
        let Some(mut w) = common::wizard_in(ROOM, 13.5, 4.5) else {
            return;
        };
        w.party[0].sheet.combat_level = 1;
        w.party[0].sheet.magic_level = 2;
        let bow = give(&mut w, 0, "tbow", HAND, json!({"charges": 15, "max": 15}));
        let i = monster(
            &mut w,
            "monster4",
            20.5,
            4.5,
            json!({"hp": 999, "defence": defence}),
        );
        w.level.objects[i].frozen = true;
        assert!(w.order_attack(0, i));
        let start = w.tick;
        let (mut shots, mut drops) = (Vec::new(), Vec::new());
        let (mut ch, mut h) = (15, 999);
        for _ in 0..600 {
            w.step();
            let c = w.level.objects[bow].charges;
            if c != ch {
                shots.push((w.tick - start, ch - c));
                ch = c;
            }
            if hp(&w, i) != h {
                drops.push(h - hp(&w, i));
                h = hp(&w, i);
            }
        }
        assert_eq!(ch, 1, "it stops at 1 charge");
        assert!(
            shots.iter().all(|&(_, c)| (1..=3).contains(&c)),
            "{shots:?}"
        );
        assert_eq!(shots[0].0, 7, "the first arrow 7 ticks after the order");
        let times: Vec<u64> = shots.iter().map(|s| s.0).collect();
        assert!(gaps(&times).iter().all(|&g| g == 25), "{times:?}");
        let want: Vec<u16> = shots
            .iter()
            .map(|&(_, c)| (4 * (c + 1) - cut) as u16)
            .collect();
        assert_eq!(drops, want, "damage by cost, less the armour table");
        assert_eq!(w.party[0].sheet.combat_xp, 20 * shots.len() as i32);
        assert!(w.party[0].attack.is_none());
        assert!(!w.order_attack(0, i), "the bow doesn't fire at 1");
        // no arrow left flying
        assert!(w.level.objects.iter().all(|o| !o.beh.arrow || o.gone));
        // not alerted (no alert on arrow hits)
        assert_ne!(w.level.objects[i].monster.as_ref().unwrap().state, MELEE);
    }
}

/// combat.md "Ranged attacks": a shot at a floor point fires once.
#[test]
fn a_shot_at_the_floor_fires_once() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let bow = give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    assert!(w.order_shoot(0, at(10.5), at(4.5)));
    for _ in 0..100 {
        w.step();
    }
    assert_eq!(w.party[0].shots, 1);
    assert!(w.level.objects[bow].charges < 50);
    assert!(w.party[0].attack.is_none());
}

/// combat.md "Throwing", movement.md "Flight": a thrown item hitting a creature takes 1–4
/// HP, with no roll, no XP and no alert.
#[test]
fn a_throw_at_a_monster() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = monster(&mut w, "monster5", 7.5, 4.5, json!({"hp": 100}));
    w.level.objects[i].frozen = true;
    let state = w.level.objects[i].monster.as_ref().unwrap().state;
    assert!(w.order_throw(0, at(7.5), at(4.5)));
    for _ in 0..40 {
        w.step();
    }
    let lost = 100 - hp(&w, i);
    assert!((1..=4).contains(&lost), "{lost}");
    assert_eq!(w.party[0].sheet.combat_xp, 0);
    assert_eq!(w.level.objects[i].monster.as_ref().unwrap().state, state);
}

/// combat.md "Armour": the worn shield is the armour monsters roll against (frame 4: 50),
/// lowering their to-hit 1:1 and cutting their damage by band, exactly as the same armour
/// on the sheet.
#[test]
fn the_shield_is_armour() {
    let run = |shield: bool| {
        let mut w = common::wizard_in(ROOM, 6.5, 4.5)?;
        let i = monster(
            &mut w,
            "monster5",
            7.5,
            4.5,
            json!({"attack": 40, "damage_class": 8, "aggression": 9}),
        );
        if shield {
            give(&mut w, 0, "shield", 16, json!({"frame": 4}));
        } else {
            w.party[0].sheet.armour = 50;
        }
        assert_eq!(w.armour(0), 50);
        let a = w.level.objects[i].monster.as_mut().unwrap();
        a.state = CHASE;
        a.target = Some(0);
        for _ in 0..2000 {
            w.step();
        }
        let a = w.level.objects[i].monster.as_ref().unwrap();
        Some((a.blows, a.hits, w.party[0].damage_taken))
    };
    let (Some(with), Some(sheet)) = (run(true), run(false)) else {
        return;
    };
    assert_eq!(with, sheet);
    assert!(with.0 > 20 && with.1 > 0, "{with:?}");
}

/// D-C5, D-C6: an order given mid-swing waits for the swing's end (its blow still lands);
/// a walk ends the attack after the swing, an item order replaces it.
#[test]
fn orders_wait_for_the_swing() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    common::run_until(&mut w, 100, |w| w.swinging(0)).expect("a swing");
    w.order_walk(0, at(2.5), at(4.5));
    assert!(w.swinging(0), "the swing goes on");
    common::run_until(&mut w, 20, |w| w.party[0].blows == 1).expect("its blow lands");
    common::run_until(&mut w, 20, |w| !w.swinging(0)).expect("the swing ends");
    assert!(w.party[0].attack.is_none(), "the walk ended the attack");
    common::run_until(&mut w, 200, |w| w.party[0].body.x == at(2.5)).expect("walked off");

    // an item order mid-swing waits, then replaces the attack
    let ration = w.place("tfood", at(3.5), at(4.5), json!({"charges": 50}));
    assert!(w.order_attack(0, i));
    common::run_until(&mut w, 200, |w| w.swinging(0)).expect("a swing");
    assert!(w.order_take(0, ration));
    assert!(w.party[0].next.is_some(), "waiting");
    common::run_until(&mut w, 300, |w| w.level.objects[ration].carried).expect("taken");
    assert!(w.party[0].attack.is_none());
}

/// combat.md "The attack", C4: rats can't be attacked (neither solid nor a creature), and
/// an item in the hand that is neither a weapon nor a bow makes no attack; nor does a bow at
/// its last charge.
#[test]
fn what_can_t_be_attacked() {
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let rat = monster(&mut w, "trat", 6.5, 4.5, json!({"hp": 30}));
    assert!(!w.order_attack(0, rat), "a rat");
    let m = monster(&mut w, "monster5", 8.5, 4.5, json!({"hp": 30}));
    let ration = give(&mut w, 0, "tfood", HAND, json!({"charges": 50}));
    assert!(!w.order_attack(0, m), "a ration in hand");
    assert!(w.drop_slot(0, HAND));
    assert!(!w.order_attack(0, ration), "an item");
    give(&mut w, 0, "tbow", HAND, json!({"charges": 1, "max": 15}));
    assert!(!w.order_attack(0, m), "a bow at 1 charge");
    assert!(w.party[0].attack.is_none());
    let _ = CELL;
}

/// Where retail draws a `tplayer` frame (combat.md "How a frame is found", `tplayer`'s
/// layout): the stand and walk frames 0–4 at any facing; the swing and handling poses 5–27
/// only at facing 7 and the poses from 28 on (death, cast, fall, bow, punch, sleep) only at
/// facing 0. At any other facing the draw adds another bank to the frame's offset and reads
/// another pose's pixels (cut, wrapped: the figure too high or too low) or runs past the
/// module (no image). The image must be baked, as the frame table gives it.
fn drawable(w: &World, frame: u16, facing: u8) -> Result<(), String> {
    let home = match frame {
        0..=4 => facing,
        5..=27 => 7,
        _ => 0,
    };
    if facing != home {
        return Err(format!(
            "frame {frame} at facing {facing}, retail draws it at {home}"
        ));
    }
    let Some(Some(st)) = w.data.sprites.get("tplayer") else {
        return Err("no tplayer".into());
    };
    let fi = st.facings[st.facing(facing as usize)]
        .get(frame as usize)
        .and_then(Option::as_ref)
        .ok_or(format!("frame {frame} at facing {facing}: no image"))?;
    if fi.w != 16 || !(14..=42).contains(&fi.h) || frame >= 5 && !fi.fixed {
        return Err(format!("frame {frame} at facing {facing}: {fi:?}"));
    }
    Ok(())
}

/// The bow script `$11` as retail plays it (combat.md "Party animation scripts", BOW,
/// tools/retail_cases/BOW.py): run per shot, entered at the target's quarter (dir4, so a
/// target to the north-east shoots east and one dead south-west west), stepping every 3rd
/// tick; every bow pose at facing 0, then one step at facing 2q+1 and the end at 2q. Ticks
/// after the order: the emulator's (facing, frame) for ticks 1–26.
#[test]
fn the_bow_plays_retail_s_script() {
    // east: 76 ×3, 77 ×6 (the arrow at 7), 78 ×12, stand at 3 ×3, at 2 ×1, then 76 again
    let run = |a: u16, b: u16, c: u16, diag: u8, card: u8| {
        let mut v = Vec::new();
        v.extend([(0, a); 3]);
        v.extend([(0, b); 6]);
        v.extend([(0, c); 12]);
        v.extend([(diag, 0); 3]);
        v.push((card, 0));
        v.push((0, a));
        v
    };
    for ((dx, dy), want) in [
        ((6.0, 0.0), run(76, 77, 78, 3, 2)),
        ((6.0, -4.0), run(76, 77, 78, 3, 2)),
        ((-2.0, 2.0), run(82, 83, 84, 7, 6)),
        ((0.0, -3.0), run(73, 74, 75, 1, 0)),
        ((0.5, 3.0), run(79, 80, 81, 5, 4)),
    ] {
        let Some(mut w) = common::wizard_in(ROOM, 13.5, 4.5) else {
            return;
        };
        give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
        let i = monster(&mut w, "monster4", 13.5 + dx, 4.5 + dy, json!({"hp": 999}));
        w.level.objects[i].frozen = true;
        assert!(w.order_attack(0, i));
        let mut got = Vec::new();
        for _ in 0..26 {
            w.step();
            let b = &w.party[0].body;
            got.push((b.facing, b.frame));
        }
        assert_eq!(got, want, "target at ({dx}, {dy})");
        assert_eq!(w.party[0].shots, 1, "one arrow, at tick 7");
    }
}

/// Every party pose is drawn where retail draws it, at all eight headings: a bow volley at a
/// creature and a shot at the floor (both played to the end), a sword swing, a punch and a
/// fireball cast (magic.md: its frames at facing 0 too).
/// The user's report: the bow poses were shown at the 8-way facing toward the target, so
/// they vanished (past the module) or showed cut, misplaced pixels.
#[test]
fn every_attack_pose_is_drawable() {
    let dirs: [(f32, f32); 8] = [
        (0.0, -2.0),
        (2.0, -2.0),
        (2.0, 0.0),
        (2.0, 2.0),
        (0.0, 2.0),
        (-2.0, 2.0),
        (-2.0, 0.0),
        (-2.0, -2.0),
    ];
    for kind in ["bow", "floor", "sword", "fist", "cast"] {
        for (dx, dy) in dirs {
            let Some(mut w) = common::wizard_in(ROOM, 13.5, 4.5) else {
                return;
            };
            match kind {
                "bow" | "floor" => {
                    give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
                }
                "sword" => {
                    give(&mut w, 0, "tsword", HAND, json!({}));
                }
                "cast" => {
                    // FIREBALL (spell 0), power 50
                    let spell = json!({"spell": 0, "charges": 50, "max": 50});
                    give(&mut w, 0, "tscroll", HAND, spell);
                    w.party[0].sheet.magic_level = 4;
                }
                _ => {}
            }
            let (mx, my) = if kind == "sword" || kind == "fist" {
                (13.5 + dx / 2.0, 4.5 + dy / 2.0)
            } else {
                (13.5 + dx, 4.5 + dy)
            };
            if kind == "floor" {
                assert!(w.order_shoot(0, at(mx), at(my)));
            } else if kind == "cast" {
                let c = w.order_cast(0, at(mx), at(my), None);
                assert_eq!(c, ll_sim::magic::CastClick::Ordered);
            } else {
                let i = monster(&mut w, "monster4", mx, my, json!({"hp": 999}));
                w.level.objects[i].frozen = true;
                assert!(w.order_attack(0, i));
            }
            let mut seen = std::collections::BTreeSet::new();
            for t in 0..120 {
                w.step();
                let b = &w.party[0].body;
                seen.insert(b.frame);
                if let Err(e) = drawable(&w, b.frame, b.facing) {
                    panic!("{kind} toward ({dx}, {dy}), tick {t}: {e}");
                }
            }
            let posed = seen.iter().any(|&f| f >= 5);
            assert!(posed, "{kind} toward ({dx}, {dy}): no pose {seen:?}");
            if kind == "floor" {
                assert!(w.party[0].attack.is_none());
                assert_eq!(w.party[0].body.frame, 0, "the run ends standing");
            }
        }
    }
}

/// Every `tplayer` script, from each of its entries and at every facing it can start at,
/// shows only frames drawn where retail draws them (`drawable`): its facing ops always come
/// before its posed frames. The revival (5) starts at facing 0 (`tbones+$8E`). A walk stops
/// at its end event (0; the death's 2), whose handler ends or restarts it, and at the
/// script's last byte: retail runs on into the next bytes there, which the scripts that end
/// never reach.
#[test]
fn every_party_script_frame_is_drawable() {
    let Some(w) = common::wizard_in(ROOM, 13.5, 4.5) else {
        return;
    };
    let s = w.scripts("tplayer").expect("tplayer scripts").clone();
    let mut rng = ll_sim::Rng(1);
    for (script, &off) in s.offsets.iter().enumerate() {
        if off == 0 {
            continue;
        }
        // directional scripts start with four `83 f 84 d` or `84 d` jumps: every entry
        let entries: Vec<u16> = if s.code[off as usize] == 0x84 && s.code[off as usize + 2] == 0x84
        {
            vec![0, 2, 4, 6]
        } else if s.code[off as usize] == 0x83 && s.code[off as usize + 2] == 0x84 {
            vec![0, 4, 8, 12]
        } else {
            vec![0]
        };
        let end = s
            .offsets
            .iter()
            .copied()
            .filter(|&o| o > off)
            .min()
            .map_or(s.code.len(), |o| o as usize);
        let facings: Vec<u8> = if script == 5 {
            vec![0]
        } else {
            (0..8).collect()
        };
        for &entry in &entries {
            for &f0 in &facings {
                let mut a = ll_sim::anim::AnimState {
                    script: script as u8,
                    pos: entry,
                    ..Default::default()
                };
                let mut facing = f0;
                for step in 0..40 {
                    let out = a.step(&s, &mut rng);
                    if let Some(f) = out.facing {
                        facing = f;
                    }
                    facing = (facing as i8 + out.turn).rem_euclid(8) as u8;
                    let Some(frame) = out.frame else { continue };
                    if a.script as usize != script {
                        break; // `85`: on to another script
                    }
                    if let Err(e) = drawable(&w, frame as u16, facing) {
                        panic!(
                            "script {script:#x} entry {entry} from facing {f0}, step {step}: {e}"
                        );
                    }
                    if a.events & 0b101 != 0 || off as usize + a.pos as usize >= end {
                        break;
                    }
                }
            }
        }
    }
}

/// The punch has an entry per quarter, as the swing (combat.md, Party animation scripts):
/// north 86–88, east 90–92, south 94–96, west 98–100; between punches the member stands
/// facing the creature. (D-F6, struck: the punch was taken for single-entry.)
#[test]
fn punches_have_a_pose_per_quarter() {
    for ((dx, dy), frames, facing) in [
        ((0.0, -0.5), 86..=88, 0),
        ((0.5, 0.0), 90..=92, 2),
        ((0.0, 0.5), 94..=96, 4),
        ((-0.5, 0.0), 98..=100, 6),
    ] {
        let Some(mut w) = common::wizard_in(ROOM, 13.5, 4.5) else {
            return;
        };
        let i = monster(&mut w, "monster5", 13.5 + dx, 4.5 + dy, json!({}));
        w.level.objects[i].frozen = true;
        assert!(w.order_attack(0, i));
        let (mut poses, mut stands) = (0, 0);
        for _ in 0..40 {
            w.step();
            let b = &w.party[0].body;
            assert!(
                b.frame == 0 || frames.contains(&b.frame),
                "{frames:?}: frame {}",
                b.frame
            );
            if frames.contains(&b.frame) {
                poses += 1;
            } else if w.party[0].attack.is_some_and(|a| a.swing.is_some()) {
                stands += 1;
                assert_eq!(b.facing, facing, "{frames:?}: standing toward it");
            }
        }
        assert!(
            poses > 20 && stands > 0,
            "{frames:?}: {poses} poses, {stands} stands"
        );
    }
}

/// D-C3: walking off from a creature the member fights plans around it from the start (a
/// creature beside the member counts as an obstacle when the route is made), so the walk
/// never bumps it, even at the wizard's largest step; and a creature blocking the only way
/// (a one-cell corridor) stops the walk, the member standing, not pressing into it.
#[test]
fn walking_off_from_a_fight() {
    for step in [0x20, 0x80] {
        let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
            return;
        };
        w.party[0].step = step;
        give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
        let mo = monster(&mut w, "monster7", 6.0, 4.5, json!({"hp": 5000}));
        w.level.objects[mo].frozen = true;
        assert!(w.order_attack(0, mo));
        common::run_until(&mut w, 100, |w| w.party[0].blows > 0).expect("fighting");
        w.order_walk(0, at(12.5), at(4.5));
        let mut bumped = false;
        common::run_until(&mut w, 400, |w| {
            bumped |= w.party[0].stalled;
            w.party[0].target.is_none() && !w.swinging(0)
        })
        .expect("ends");
        assert_eq!((w.party[0].body.x, w.party[0].body.y), (at(12.5), at(4.5)));
        assert!(!bumped, "step {step:x}: went round, never into it");
    }
    const CORRIDOR: &str = "
##########
#........#
##########
";
    let Some(mut w) = common::wizard_in(CORRIDOR, 2.5, 1.5) else {
        return;
    };
    let mo = monster(&mut w, "monster7", 5.5, 1.5, json!({"hp": 5000}));
    w.level.objects[mo].frozen = true;
    w.order_walk(0, at(8.5), at(1.5));
    common::run_until(&mut w, 200, |w| w.party[0].target.is_none()).expect("gives up");
    assert!(w.party[0].body.x < at(5.5));
    w.step();
    assert_eq!(w.party[0].body.anim.script, 0, "standing");
}

/// With PATHFINDING, attackers spread around their creature (`World::attack_side`): four
/// ordered onto one from the same side end on four sides of it, each touching it, none on
/// top of another, all swinging (the user, 2026-12-20: a gang-up from all directions, not
/// the party in one spot now that members pass through each other).
#[test]
fn attackers_spread_around_the_creature() {
    let Some(mut w) = common::synthetic(ROOM) else {
        return;
    };
    let r = w.rules.rules().clone();
    w.party = (r.party.template.iter().enumerate())
        .map(|(n, t)| {
            let mut mb = w.new_member(t, 0, common::at(2.5 + n as f32 * 0.5), common::at(4.5));
            mb.sheet.hp = 999;
            mb
        })
        .collect();
    let i = monster(&mut w, "monster5", 7.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    for m in 0..4 {
        assert!(w.order_attack(m, i));
    }
    for _ in 0..200 {
        w.step();
    }
    let o = &w.level.objects[i];
    let mut sides = Vec::new();
    for (m, mb) in w.party.iter().enumerate() {
        let side = mb.attack.and_then(|a| a.side);
        assert!(side.is_some(), "member {m} took a side");
        sides.push(side);
        assert!(w.in_melee_reach(m, i), "member {m} in reach");
        assert!(
            mb.attack.and_then(|a| a.swing).is_some() || mb.blows > 0,
            "member {m} swings"
        );
        let rel = (mb.body.x - o.x, mb.body.y - o.y);
        for (k, other) in w.party.iter().enumerate().skip(m + 1) {
            assert_ne!(
                (mb.body.x, mb.body.y),
                (other.body.x, other.body.y),
                "{m} on {k}, {rel:?}"
            );
        }
    }
    sides.sort();
    sides.dedup();
    assert_eq!(sides.len(), 4, "four sides: {sides:?}");
    // with PATHFINDING off: retail's walk straight at it, no sides
    let Some(mut w) = common::wizard_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.pathfinding = false;
    let i = monster(&mut w, "monster5", 7.5, 4.5, json!({"hp": 3000}));
    w.level.objects[i].frozen = true;
    w.order_attack(0, i);
    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.party[0].attack.and_then(|a| a.side), None);
}

/// D-C3 with PATHFINDING: chasing a creature that moves off near a diagonal (a staircase,
/// one axis then the other, as monsters steer), the attacker keeps its diagonal instead of
/// flipping between it and the next direction every tick or two, each flip a tick spent
/// turning (the user, 2026-12-23: a chase that shuffled and fell behind).
#[test]
fn a_chase_near_a_diagonal_keeps_it() {
    let Some(mut w) = common::wizard_in(ROOM, 3.5, 1.5) else {
        return;
    };
    give(&mut w, 0, "tsword", HAND, json!({"charges": 99, "max": 99}));
    let i = monster(&mut w, "monster5", 6.5, 4.5, json!({"hp": 5000}));
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    let (mut turns, mut last, mut blow) = (0, w.party[0].body.facing, None);
    for t in 0..120u32 {
        // a cell east, then a cell south, ... at 10 units a tick
        let o = &mut w.level.objects[i];
        if (t / 26) % 2 == 0 {
            o.x += 10;
        } else if o.y + 10 < at(6.5) {
            o.y += 10;
        }
        w.step();
        if w.party[0].attack.is_some_and(|a| a.swing.is_some()) {
            blow = Some(t);
            break;
        }
        let f = w.party[0].body.facing;
        if f != last {
            turns += 1;
            last = f;
        }
    }
    let blow = blow.expect("the attacker catches up");
    assert!(turns <= 4, "{turns} turns on the way");
    assert!(blow < 45, "first blow at tick {blow}");
}
