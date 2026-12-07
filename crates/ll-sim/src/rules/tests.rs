//! Rule data and formula tests. Expected values cite balance.md (section in quotes) or the
//! retail doc and emulator case.

use super::*;
use crate::Rng;

fn sl() -> Rules {
    Rules::for_game(Game::Shadowlands)
}

fn sl_code() -> Shadowlands {
    Shadowlands::new(sl())
}

/// An RNG state whose next step yields a d100 index `pred` accepts, and whose post-step high
/// word is `hi` mod `m` (so the damage roll is known).
fn rng_with(pred: impl Fn(u8) -> bool, hi_mod: Option<(u32, u32)>) -> Rng {
    let d100 = sl().to_hit.d100;
    for seed in 1u32.. {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9));
        let start = r.clone();
        let b = r.byte();
        let ok_hi = hi_mod.is_none_or(|(m, v)| (r.0 >> 16) % m == v);
        if pred(d100.get(b as usize)) && ok_hi {
            return start;
        }
    }
    unreachable!()
}

// ---- the embedded files ----------------------------------------------------------------------

#[test]
fn embedded_files_parse() {
    for g in Game::ALL {
        let r = Rules::for_game(g);
        assert_eq!(r.game(), g);
    }
}

#[test]
fn shadoworlds_inherits_and_overrides() {
    let sl = sl();
    let sw = Rules::for_game(Game::Shadoworlds);
    // shadoworlds-mechanics.md "Combat and guns": same to-hit, d100, damage table, band cut.
    assert_eq!(sw.to_hit, sl.to_hit);
    assert_eq!(sw.monsters.damage_class, sl.monsters.damage_class);
    assert_eq!(sw.melee.armour_cut_div, sl.melee.armour_cut_div);
    // No spells as released.
    assert!(!sw.magic.available);
    assert!(sl.magic.available);
    assert!(sl.guns.is_none());
    let guns = sw.guns.expect("guns");
    // shadoworlds-mechanics.md gun table: body 0 (tflame) 6 / 12 / 15, body 2 with barrel 2 15.
    assert_eq!(guns.damage(0, 0), 6);
    assert_eq!(guns.damage(0, 1), 12);
    assert_eq!(guns.damage(2, 2), 15);
    assert_eq!(guns.pistol_damage, 4);
    // D-T4: body frame >= 4 clamps to frame 3.
    assert_eq!(guns.damage(7, 1), guns.damage(3, 1));
    assert_eq!(guns.damage(7, 1), 5);
    // No spell damage without magic.
    let code = Shadowlands::new(Rules::for_game(Game::Shadoworlds));
    assert_eq!(code.spell_damage(0, 50, 4), None);
}

#[test]
fn override_inherits_and_changes_one_value() {
    let r = Rules::parse("inherits = \"shadowlands\"\n[to_hit]\nbase = 60\n").unwrap();
    assert_eq!(r.to_hit.base, 60);
    assert_eq!(r.to_hit.d100, sl().to_hit.d100);
    assert_eq!(r.magic, sl().magic);
}

#[test]
fn bad_files_are_rejected() {
    // A typo in a key is an error, not a silently ignored value.
    assert!(Rules::parse("inherits = \"shadowlands\"\n[to_hit]\nbsae = 60\n").is_err());
    assert!(Rules::parse("inherits = \"shadowlands\"\n[bow]\narmour = []\n").is_err());
    assert!(Rules::parse("inherits = \"shadowlands\"\n[to_hit]\nd100 = [1, 2]\n").is_err());
    assert!(Rules::parse("inherits = \"nowhere\"\n").is_err());
}

// ---- spot values -----------------------------------------------------------------------------

#[test]
fn party_values() {
    let r = sl();
    // balance.md "Template party"
    let names: Vec<_> = r.party.template.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["MAGICIAN", "WARRIOR", "ORC", "PRIEST"]);
    let w = &r.party.template[1];
    assert_eq!(
        (w.combat_level, w.magic_level, w.strength, w.hp),
        (2, 1, 20, 20)
    );
    // balance.md "Caps"
    assert_eq!((r.party.max_level, r.party.max_hp), (99, 999));
    assert_eq!(r.party.max_force, 70);
    // balance.md "Character creation"
    assert_eq!(r.party.creation.strength, [5, 20]);
    assert_eq!(r.party.creation.hp, [10, 30]);
    // party.md "Inventory": capacity (strength + 30)·4 in 1/4 kg
    assert_eq!(r.party.capacity(20), 200);
    // the wizard starts from a template that exists, and a bad one is rejected
    assert!(r.party.template(&r.wizard.template).is_some());
    assert!(Rules::parse("inherits = \"shadowlands\"\n[wizard]\ntemplate = \"NOBODY\"\n").is_err());
}

/// movement.md "Throw": flight ticks are `octlen(d) >> 6`, capped at
/// `max(6, R[strength] − (weight/4 − 4))`. O1: strength 20, a ration (2), 2.9 cells → 11;
/// O2: the cap for strength 20 and a ration is 15. R[0] holds R[1] (D-T6).
#[test]
fn thrown_flight_ticks() {
    let r = sl();
    let t = &r.thrown;
    assert_eq!(t.range.len(), 100);
    assert_eq!((t.range.at(1), t.range.at(20), t.range.at(99)), (8, 11, 25));
    assert_eq!(t.flight_ticks(742, 20, 2, 4), 11);
    assert_eq!(t.flight_ticks(0x1000, 20, 2, 4), 15);
    // a 2.5 kg sword: 11 − (2 − 4) = 13; a heavy chest (10 kg): 11 − 6 = 5 → at least 6
    assert_eq!(t.flight_ticks(0x1000, 20, 10, 4), 13);
    assert_eq!(t.flight_ticks(0x1000, 20, 40, 4), 6);
    assert_eq!(
        t.flight_ticks(0x1000, 0, 2, 4),
        t.flight_ticks(0x1000, 1, 2, 4)
    );
    assert_eq!(t.height.at(1), 3);
    assert_eq!(t.height.at(40), 18);
}

#[test]
fn experience_values_and_level_cap() {
    let x = sl().experience;
    // balance.md "Experience" table
    assert_eq!(x.combat_to_next(1), 300);
    assert_eq!(x.magic_to_next(1), 400);
    assert_eq!(x.combat_to_next(5), 1000);
    assert_eq!(x.combat_to_next(9), 2000);
    // Retail caps the lookup at level 9.
    assert_eq!(x.combat_to_next(10), 2000);
    assert_eq!(x.magic_to_next(99), 2000);
    // D-T5: level 0 reads level 1's threshold, not $FFFF.
    assert_eq!(x.combat_to_next(0), 300);
}

#[test]
fn combat_table_values() {
    let r = sl();
    // balance.md weapon-condition, strength and armour tables
    let c = &r.to_hit.condition_bonus;
    assert_eq!(
        [
            c.get(10),
            c.get(11),
            c.get(75),
            c.get(90),
            c.get(98),
            c.get(99)
        ],
        [-10, 0, 10, 15, 20, 25]
    );
    let s = &r.melee.strength_bonus;
    assert_eq!(
        [
            s.get(10),
            s.get(30),
            s.get(31),
            s.get(75),
            s.get(90),
            s.get(91)
        ],
        [-10, 0, 10, 20, 30, 40]
    );
    let a = &r.melee.armour_cut_div;
    assert_eq!(
        [a.get(30), a.get(31), a.get(51), a.get(98), a.get(99)],
        [0, 20, 10, 6, 5]
    );
    // balance.md "Monster melee": class 0 is 0-2, 14 is 50-200, 15 is 100-300.
    assert_eq!(r.monsters.damage_class.get(0), [0, 2]);
    assert_eq!(r.monsters.damage_class.get(14), [50, 200]);
    assert_eq!(r.monsters.damage_class.get(15), [100, 300]);
    // balance.md "Shields"
    assert_eq!(r.armour.shields.0, vec![10, 20, 30, 40, 50]);
}

#[test]
fn d100_table_matches_documented_hit_rates() {
    let t = sl().to_hit.d100;
    // combat.md "The d100 table": six 99s and two 1s.
    assert_eq!(t.0.iter().filter(|&&r| r == 99).count(), 6);
    assert_eq!(t.0.iter().filter(|&&r| r == 1).count(), 2);
    // balance.md "Real hit rates", in tenths of a percent.
    for (p, rate) in [
        (1, 23),
        (10, 109),
        (25, 254),
        (50, 543),
        (75, 793),
        (90, 914),
        (99, 992),
    ] {
        let hits =
            t.0.iter()
                .filter(|&&r| r == 99 || (r != 1 && i32::from(r) <= p))
                .count();
        assert_eq!((hits * 1000 + 128) / 256, rate, "chance {p}");
    }
}

#[test]
fn survival_values() {
    let r = sl();
    // balance.md "Survival": food 600 / 60, water 500 / 50, regen 700 / 100.
    assert_eq!(r.survival.food_period, [600, 60]);
    assert_eq!(r.survival.water_period, [500, 50]);
    assert_eq!(r.survival.regen_period, [700, 100]);
    assert_eq!(r.survival.ration, 50);
    // balance.md "Torches": 1 fuel per 92 ticks; party.md "Light by fuel".
    assert_eq!(r.torch.burn_ticks, 92);
    let i = &r.torch.intensity;
    assert_eq!(
        [
            i.get(1),
            i.get(2),
            i.get(7),
            i.get(15),
            i.get(19),
            i.get(36)
        ],
        [0, 0, 0x0E, 0x16, 0x20, 0x24]
    );
}

#[test]
fn spell_table_values() {
    let m = sl().magic;
    // magic.md "The spells": 15 spells by retail id; $13E2C levels.
    assert_eq!(m.spells.len(), 15);
    assert_eq!(m.spell_id("FIREBALL"), Some(0));
    assert_eq!(m.spell_id("undead"), Some(14));
    for s in &m.spells {
        let want = if matches!(s.name.as_str(), "FIREBALL" | "LIGHT") {
            0
        } else {
            4
        };
        assert_eq!(s.min_level, want, "{}", s.name);
    }
    // balance.md "Cast time": HEAL and LIGHT 24, FIREBALL and FREEZE 18, MINE and LIGHTENING 12.
    let cast = |n| m.cast_script(m.spell_id(n).unwrap()).unwrap().release;
    assert_eq!(
        [
            cast("HEAL"),
            cast("LIGHT"),
            cast("FIREBALL"),
            cast("FREEZE"),
            cast("MINE"),
            cast("LIGHTENING")
        ],
        [24, 24, 18, 18, 12, 12]
    );
}

// ---- clamps at the overflow cases (design.md "Rules: clamp what retail overflows") -----------

#[test]
fn light_clamps_past_level_17() {
    let m = sl().magic;
    assert_eq!(m.light_intensity.len(), 18);
    let l17 = m.light(17, 50);
    assert_eq!(
        l17,
        Light {
            intensity: 0x60,
            ticks: 3840
        }
    );
    // Retail: level 18 gives no light, level 20 $0A for 5664 ticks (S12). D-T1 clamps.
    assert_eq!(m.light(18, 50), l17);
    assert_eq!(m.light(20, 50), l17);
    assert_eq!(m.light(99, 50), l17);
}

#[test]
fn ranged_threshold_clamps_past_aggression_9() {
    let mon = sl().monsters;
    // monsters.md "Ranged roll": T = 92 at a = 0, 20 at a = 9; 64 % and 92 % to fire.
    assert_eq!(mon.ranged_threshold.get(0), 92);
    assert_eq!(mon.ranged_threshold.get(9), 20);
    assert_eq!((mon.ranged_fire_chance(0) * 100 + 128) / 256, 64);
    assert_eq!((mon.ranged_fire_chance(9) * 100 + 128) / 256, 92);
    // Retail: a = 12 wraps to T = 252 (rare rolls). D-T2 clamps; T never reaches $81.
    for a in 10..=15 {
        assert_eq!(mon.ranged_threshold.at(a), 20);
        assert_eq!(mon.melee_pause.at(a), 0);
    }
    assert!(mon.ranged_threshold.0.iter().all(|&t| t < 0x81));
}

#[test]
fn arrow_armour_clamps_at_its_last_entry() {
    let code = sl_code();
    let bow = &code.rules.bow;
    // combat.md "The arrow": 0 0 1 1 2 3 4 5 5 6 7, then retail reads past the end (a 0 at
    // index 11, pixel data after); D-T3 clamps to index 10, so defence never helps less.
    assert_eq!(bow.armour.get(10), 7);
    assert_eq!(bow.armour.get(11), 7);
    assert_eq!(bow.armour.get(25), 7);
    assert_eq!(
        code.arrow_damage(1, 2, 1, 100),
        code.arrow_damage(1, 2, 1, 250)
    );
    assert_eq!(code.arrow_damage(1, 2, 1, 250), 1);
}

#[test]
fn retail_caps_kept() {
    let r = sl();
    // Arrow damage index capped at 15 (combat.md $1076C): huge levels give 28.
    assert_eq!(r.bow.damage.len(), 16);
    assert_eq!(sl_code().arrow_damage(99, 99, 3, 0), 28);
    // XP lookup capped at level 9: see experience_values_and_level_cap.
    assert_eq!(r.experience.combat_to_next.len(), 9);
}

// ---- formulas against the docs' worked examples ----------------------------------------------

#[test]
fn to_hit_chance_worked_examples() {
    let code = sl_code();
    // combat.md "Rats": a rat (attack 0) against armour 0 has to-hit 75.
    assert_eq!(code.to_hit_chance(0, 0, None), 75);
    // A shield lowers it 1:1: 25 against armour 50.
    assert_eq!(code.to_hit_chance(0, 50, None), 25);
    // balance.md "999-HP monsters": against defence 90 the party's to-hit is 2·combat − 15,
    // plus at most +25 for a weapon in perfect condition (before the 1..=99 clamp).
    for lvl in 2..=6 {
        assert_eq!(code.to_hit_chance(lvl, 90, None), 1);
        assert_eq!(code.to_hit_chance(lvl, 90, Some(99)), 2 * lvl - 15 + 25);
    }
    assert_eq!(code.to_hit_chance(20, 90, None), 25);
    // Clamped to 1..=99 (balance.md "To-hit"): attack-90 monsters stay at 99.
    assert_eq!(code.to_hit_chance(90, 50, None), 99);
    assert_eq!(code.to_hit_chance(1, 90, Some(5)), 1);
}

#[test]
fn roll_hit_uses_d100_and_steps_rng() {
    let code = sl_code();
    // A 99 always hits, even at chance 1; a 1 always misses, even at chance 99.
    let mut r = rng_with(|v| v == 99, None);
    let before = r.0;
    assert!(code.roll_hit(&mut r, 1));
    assert_ne!(r.0, before);
    let mut r = rng_with(|v| v == 1, None);
    assert!(!code.roll_hit(&mut r, 99));
    // Otherwise hit when the entry <= chance.
    let mut r = rng_with(|v| v == 50, None);
    assert!(code.roll_hit(&mut r.clone(), 50));
    assert!(!code.roll_hit(&mut r, 49));
}

#[test]
fn condition_scaling_worked_examples() {
    // balance.md "Condition scaling": a sword at 98 of 99 does 1-19.
    let sword = WeaponState {
        damage: [1, 20],
        condition: 98,
        max_condition: 99,
    };
    assert_eq!(Shadowlands::condition_scale(sword), [1, 19]);
    assert_eq!(
        Shadowlands::condition_scale(WeaponState {
            condition: 99,
            ..sword
        }),
        [1, 20]
    );
    // A 36-fuel torch: 8 only at full fuel, 7 after one point, 4 at half (C9).
    let torch = |c| WeaponState {
        damage: [1, 8],
        condition: c,
        max_condition: 36,
    };
    assert_eq!(Shadowlands::condition_scale(torch(36))[1], 8);
    assert_eq!(Shadowlands::condition_scale(torch(35))[1], 7);
    assert_eq!(Shadowlands::condition_scale(torch(18))[1], 4);
}

#[test]
fn melee_damage_worked_examples() {
    let code = sl_code();
    let sword = Some(WeaponState {
        damage: [1, 20],
        condition: 99,
        max_condition: 99,
    });
    // rand_range reads the RNG high word: 1 + 9 mod 20 = 10.
    let rng = Rng(9 << 16);
    assert_eq!(rand_range(&rng, 1, 20), 10);
    // combat.md "Zero-damage hits": strength < 11 (−10), a roll of exactly 10, defence < 31 → 0.
    assert_eq!(code.melee_damage(&rng, sword, 5, 0), 0);
    // The same hit against defence >= 31 is lifted to 1.
    assert_eq!(code.melee_damage(&rng, sword, 5, 40), 1);
    // A negative sum becomes 1: roll 1 (high word 0) with −10.
    assert_eq!(code.melee_damage(&Rng(0), sword, 5, 0), 1);
    // Roll 10 + strength 20 (bonus 0) = 10; against defence 90 the 76-98 band cuts 10/6 → 9.
    assert_eq!(code.melee_damage(&rng, sword, 20, 0), 10);
    assert_eq!(code.melee_damage(&rng, sword, 20, 90), 9);
    // Fists 1-6: high word 5 → 6, strength 91+ adds 40, defence 99 cuts 46/5 → 37.
    assert_eq!(code.melee_damage(&Rng(5 << 16), None, 91, 99), 37);
}

#[test]
fn party_melee_rolls_then_damages_from_the_same_state() {
    let code = sl_code();
    let sword = Some(WeaponState {
        damage: [1, 20],
        condition: 99,
        max_condition: 99,
    });
    // A sure hit whose post-step high word gives a roll of 13: 13 + 0 against defence 0.
    let mut r = rng_with(|v| v == 99, Some((20, 12)));
    assert_eq!(code.party_melee(&mut r, 1, sword, 20, 0), Some(13));
    let mut r = rng_with(|v| v == 1, None);
    assert_eq!(code.party_melee(&mut r, 99, sword, 20, 0), None);
}

#[test]
fn monster_melee_damage_by_class() {
    let code = sl_code();
    // Class 15 is 100-300; high word 0 gives the minimum, and armour 50 cuts 100/20 → 95.
    assert_eq!(code.monster_melee_damage(&Rng(0), 15, 0), 100);
    assert_eq!(code.monster_melee_damage(&Rng(0), 15, 50), 95);
    // combat.md "Rats": a 1-2 bite is never changed by the band cut.
    assert_eq!(code.monster_melee_damage(&Rng(2 << 16), 0, 50), 2);
}

#[test]
fn arrow_damage_worked_examples() {
    let code = sl_code();
    // C10: combat 1, magic 2, costs 1/2/3 gave 8/12/16 against defence 0.
    assert_eq!(
        [1, 2, 3].map(|c| code.arrow_damage(1, 2, c, 0)),
        [8, 12, 16]
    );
    // W5 (Shadoworlds pistol, same table): 4 damage does 2 at defence 45, nothing at 60.
    assert_eq!(4 - code.rules.bow.armour.at(45 / 10), 2);
    assert_eq!((4 - code.rules.bow.armour.at(60 / 10)).max(0), 0);
}

#[test]
fn spell_damage_worked_examples() {
    let code = sl_code();
    let m = &code.rules.magic;
    // balance.md "Magic": D with power 50 at levels 1, 3, 6, 9, 18, 50.
    let d: Vec<_> = [1, 3, 6, 9, 18, 50]
        .iter()
        .map(|&l| m.base_damage(50, l))
        .collect();
    assert_eq!(d, [27, 54, 81, 108, 189, 459]);
    // FIREBALL 57 at L 0-2 and 84 at L 4 (S2, S8); MINE 162 at L 4 (S5).
    assert_eq!(code.spell_damage(0, 50, 0), Some(57));
    assert_eq!(code.spell_damage(0, 50, 2), Some(57));
    assert_eq!(code.spell_damage(0, 50, 4), Some(84));
    assert_eq!(
        code.spell_damage(m.spell_id("MINE").unwrap(), 50, 4),
        Some(162)
    );
    // WATERBALL 54 at L 4, exactly FIREBALL's +30 apart (S8).
    assert_eq!(
        code.spell_damage(m.spell_id("WATERBALL").unwrap(), 50, 4),
        Some(54)
    );
    // LIGHT does no damage.
    assert_eq!(code.spell_damage(1, 50, 4), None);
}

#[test]
fn freeze_and_light_worked_examples() {
    let m = sl().magic;
    // magic.md FREEZE: 170 / 220 / 255 for L < 4 / < 8 / >= 8 at power 50 (T2).
    assert_eq!(
        [
            m.freeze_ticks(3, 50),
            m.freeze_ticks(4, 50),
            m.freeze_ticks(7, 50),
            m.freeze_ticks(8, 50)
        ],
        [170, 220, 220, 255]
    );
    // balance.md LIGHT: 2240 ticks at L 0, 2560 at L 1-2, $60 for 3200 at L 6 (T1, S12).
    assert_eq!(
        m.light(0, 50),
        Light {
            intensity: 0x20,
            ticks: 2240
        }
    );
    assert_eq!(m.light(2, 50).ticks, 2560);
    assert_eq!(
        m.light(6, 50),
        Light {
            intensity: 0x60,
            ticks: 3200
        }
    );
}

#[test]
fn force_soak_worked_examples() {
    let code = sl_code();
    // balance.md "Damage taken by a member" / C5: 1-2 fully soaked; 3 → 1, 10 → 4, 20 → 9,
    // 100 → 49 reach HP.
    for (hit, hp) in [
        (1, 0),
        (2, 0),
        (3, 1),
        (4, 1),
        (5, 2),
        (10, 4),
        (20, 9),
        (100, 49),
    ] {
        assert_eq!(code.force_soak(hit, 70), (hit - hp, hp), "hit {hit}");
    }
    // Out of FORCE: all of it reaches HP.
    assert_eq!(code.force_soak(10, 0), (0, 10));
    assert_eq!(code.force_soak(10, 2), (2, 8));
}

// ---- the rulebook ----------------------------------------------------------------------------

#[test]
fn rulebook_renders_from_the_data() {
    let r = sl();
    let book = rulebook::render(&r);
    assert!(book.contains("50 + 2 × attack − (defence − 25)"), "{book}");
    assert!(
        book.contains("| FIREBALL | 0 | D + 30, area | 18 |"),
        "{book}"
    );
    assert!(
        book.contains("| 14+ |"),
        "LIGHT's last column runs on: {book}"
    );
    assert!(book.contains("| combat XP to next | 300 | 800 |"), "{book}");

    // A changed value shows up in the text.
    let mut tuned = r.clone();
    tuned.to_hit.base = 60;
    tuned.experience.combat_to_next.0[0] = 250;
    tuned.magic.spells[0].damage_add = 40;
    let book = rulebook::render(&tuned);
    assert!(book.contains("60 + 2 × attack"), "{book}");
    assert!(book.contains("| combat XP to next | 250 | 800 |"), "{book}");
    assert!(
        book.contains("| FIREBALL | 0 | D + 40, area | 18 |"),
        "{book}"
    );
}

#[test]
fn rulebook_without_magic_has_no_spells() {
    let book = rulebook::render(&Rules::for_game(Game::Shadoworlds));
    assert!(book.contains("## Hitting and damage"));
    assert!(!book.contains("## Spells"));
}
