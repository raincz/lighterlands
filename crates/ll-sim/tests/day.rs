//! The day clock (party.md "Day and night"): its phases, lengths and base light from the
//! rules, applied only on outdoor levels, and what follows from the cell light (signs,
//! light-bound monsters), over the Shadowlands bake.

use ll_sim::World;
use ll_sim::light::{DayClock, Phase};

mod common;
use common::{at, shadowlands};

/// A new game starts at the beginning of day (`$3846`), then runs day 16250, dusk 60,
/// night 16250, dawn 60 ticks (T5), on any level: here a dungeon.
#[test]
fn phase_lengths_and_order() {
    let Some(data) = shadowlands() else {
        return;
    };
    let mut w = World::new(data.clone(), 1);
    let day = w.rules.rules().day.clone();
    assert_eq!(day.phase_ticks, [60, 16250, 60, 16250]);
    assert_eq!(day.base_light, [1, 2, 1, 0]);
    assert_eq!(
        w.day,
        DayClock {
            phase: Phase::Day,
            countdown: 16250
        }
    );
    let mut changes = Vec::new();
    for t in 1..=2 * 32620u32 {
        let before = w.day.phase;
        w.step();
        if w.day.phase != before {
            changes.push((t, w.day.phase));
        }
    }
    assert_eq!(
        changes,
        [
            (16250, Phase::Dusk),
            (16310, Phase::Night),
            (32560, Phase::Dawn),
            (32620, Phase::Day),
            (48870, Phase::Dusk),
            (48930, Phase::Night),
            (65180, Phase::Dawn),
            (65240, Phase::Day),
        ]
    );
    // the quick-start game too
    let g = World::new_game(data).unwrap();
    assert_eq!(g.day, DayClock::new_game(&day));
    assert_eq!(g.day.phase, Phase::Day);
}

/// The cells' light away from any emitter on `w`'s level: (bright, dim, dark) counts of
/// the cells no lit object is within 6 cells of.
fn far_light(w: &World) -> (usize, usize, usize) {
    let lights: Vec<(i32, i32)> = w
        .level
        .objects
        .iter()
        .filter(|o| o.lit && o.glow.is_some())
        .map(|o| o.cell())
        .collect();
    let mut n = (0, 0, 0);
    for y in 0..w.level.height {
        for x in 0..w.level.width {
            if lights
                .iter()
                .any(|&(lx, ly)| (lx - x).abs() <= 6 && (ly - y).abs() <= 6)
            {
                continue;
            }
            match w.level.light(x, y) {
                2 => n.0 += 1,
                1 => n.1 += 1,
                _ => n.2 += 1,
            }
        }
    }
    n
}

/// `light_reset`: an outdoor level (Shadowlands 1, 7, 13: palette index 1) takes the phase's
/// base light in every cell, bright by day, dim at dawn and dusk, dark at night; a dungeon
/// (level 2, 3) stays dark in every phase (R1_party_3).
#[test]
fn outdoor_only() {
    let Some(data) = shadowlands() else {
        return;
    };
    for (level, outdoor) in [(0, true), (6, true), (12, true), (1, false), (2, false)] {
        let mut w = World::new(data.clone(), level);
        assert_eq!(w.level.daylight, outdoor, "level {}", level + 1);
        for (p, base) in [
            (Phase::Day, 2),
            (Phase::Dusk, 1),
            (Phase::Night, 0),
            (Phase::Dawn, 1),
        ] {
            w.set_time(p);
            let (b, d, k) = far_light(&w);
            let total = b + d + k;
            assert!(total > 0);
            let want = if outdoor { base } else { 0 };
            let got = [k, d, b];
            assert_eq!(got[want], total, "level {} {p:?}", level + 1);
            // the next tick keeps it
            w.step();
            assert_eq!(far_light(&w), (b, d, k), "level {} {p:?}", level + 1);
        }
    }
}

/// The picture's daylight: 1 by day, 0 at night and in a dungeon, eased from one to the
/// other across dawn and dusk.
#[test]
fn picture_daylight_blends() {
    let Some(data) = shadowlands() else {
        return;
    };
    let mut w = World::new(data.clone(), 0);
    w.set_time(Phase::Day);
    assert_eq!(w.daylight(0.0), 1.0);
    w.set_time(Phase::Night);
    assert_eq!(w.daylight(0.0), 0.0);
    w.set_time(Phase::Dawn);
    assert!(w.daylight(0.0) < 0.01);
    for _ in 0..30 {
        w.step();
    }
    assert!((w.daylight(0.0) - 0.5).abs() < 0.01, "{}", w.daylight(0.0));
    let a = w.daylight(0.0);
    assert!(w.daylight(0.5) > a, "moves on between ticks");
    w.set_time(Phase::Dusk);
    assert!(w.daylight(0.0) > 0.99);
    let mut last = 1.0;
    for _ in 0..59 {
        w.step();
        assert!(w.daylight(0.0) <= last);
        last = w.daylight(0.0);
    }
    assert!(last < 0.01);
    let d = World::new(data, 2);
    assert_eq!(d.daylight(0.0), 0.0, "a dungeon");
}

/// Reading needs light (party.md; `msg_dark`): a sign on level 1 away from the wall torches
/// stands in a dark cell at night and a bright one by day; a lit torch carried up to it
/// lights it at night.
#[test]
fn a_sign_by_night_and_day() {
    let Some(mut w) = common::wizard_on(0, 30.5, 20.5) else {
        return;
    };
    w.party[0].powers.light = false;
    w.set_time(Phase::Night);
    let sign = (0..w.level.objects.len())
        .find(|&i| {
            let o = &w.level.objects[i];
            let (x, y) = o.cell();
            o.type_name == "tsign" && w.level.light(x, y) == 0
        })
        .expect("a sign in the dark at night");
    let (sx, sy) = w.level.objects[sign].cell();
    w.set_time(Phase::Day);
    assert_eq!(w.level.light(sx, sy), 2, "readable by day");
    w.set_time(Phase::Night);
    assert_eq!(w.level.light(sx, sy), 0, "the black box at night");
    // the kit's torch, lit, carried up to the sign
    let torch = (0..ll_sim::items::SLOTS)
        .find(|&k| {
            w.slot(0, k)
                .is_some_and(|i| w.level.objects[i].type_name == "ttorch")
        })
        .expect("the kit's torch");
    w.move_slot(0, torch, ll_sim::items::HAND);
    assert!(w.toggle_torch(0), "lit");
    let (x, y) = w
        .free_spot_near(at(sx as f32 + 0.5), at(sy as f32 + 0.5))
        .unwrap();
    w.move_member_to(0, 0, x, y);
    for _ in 0..20 {
        w.step();
    }
    assert_eq!(w.day.phase, Phase::Night);
    assert_ne!(w.level.light(sx, sy), 0, "readable in the torch's light");
}

/// A light-bound monster that wants light (level 7's `monster1`): by day every outdoor cell
/// is lit, so it is in its light anywhere; at night, away from the torches, it stands out of
/// its light and steps freely (`monster_step_zone`, movement.md).
#[test]
fn light_bound_monster_by_night_and_day() {
    let Some(data) = shadowlands() else {
        return;
    };
    let mut w = World::new(data, 6);
    let torches: Vec<(i32, i32)> = w
        .level
        .objects
        .iter()
        .filter(|o| o.lit && o.glow.is_some())
        .map(|o| o.cell())
        .collect();
    let m = (0..w.level.objects.len())
        .find(|&i| {
            let o = &w.level.objects[i];
            let (x, y) = o.cell();
            o.monster
                .as_ref()
                .is_some_and(|a| a.light_bound && a.wants_light)
                && !o.hidden
                && !o.gone
                && torches
                    .iter()
                    .all(|&(tx, ty)| (tx - x).abs() > 6 || (ty - y).abs() > 6)
        })
        .expect("a light-loving monster away from the torches");
    let out = |w: &mut World| {
        let _ = w.monster_step_zone(m, false);
        w.level.objects[m].monster.as_ref().unwrap().out_of_light
    };
    w.set_time(Phase::Day);
    assert!(!out(&mut w), "in its light by day");
    w.set_time(Phase::Night);
    assert!(out(&mut w), "out of its light at night");
    w.set_time(Phase::Dawn);
    assert!(!out(&mut w), "dim is lit");
}

/// Shadoworlds: the same phases at 30 / 1625 / 30 / 1625 ticks, outdoors only on files 08–10
/// (shadoworlds-mechanics.md, Day and night; W9).
#[test]
fn shadoworlds_day() {
    let Some(data) = common::data(ll_sim::Game::Shadoworlds) else {
        return;
    };
    let outdoor: Vec<usize> = (0..data.levels.len())
        .filter(|&i| data.levels[i].daylight)
        .collect();
    assert_eq!(outdoor, [7, 8, 9]);
    let mut w = World::new(data, 7);
    assert_eq!(w.rules.rules().day.phase_ticks, [30, 1625, 30, 1625]);
    assert_eq!(w.day.phase, Phase::Day);
    w.set_time(Phase::Night);
    assert_eq!(far_light(&w).0, 0, "nothing bright far from the lights");
    w.set_time(Phase::Day);
    let (b, d, k) = far_light(&w);
    assert_eq!((d, k), (0, 0));
    assert!(b > 0);
}

/// The picture's light field (`light::field`) is play's cell light made continuous over a
/// real level: on level 3 with the wizard's light and the level's wall torches, every
/// texel of a dark cell is 0 and every texel of a lit cell above 0 (design.md, Light: one
/// model for play and picture).
#[test]
fn light_field_matches_cell_light() {
    let Some(data) = shadowlands() else {
        return;
    };
    let mut w = World::new(data, 3);
    w.spawn_wizard(3, 22 * 256 + 128, 49 * 256 + 128);
    w.step();
    let sources = w.light_sources();
    assert!(sources.len() > 1, "the wizard and the wall torches");
    let sub = 4;
    let f = ll_sim::light::field(&w.level, &sources, &Default::default(), sub);
    let lw = w.level.width as usize * sub;
    let (mut dark, mut lit) = (0, 0);
    for cy in 0..w.level.height {
        for cx in 0..w.level.width {
            let l = w.level.light(cx, cy);
            if l == 0 {
                dark += 1
            } else {
                lit += 1
            }
            for t in 0..sub * sub {
                let i = (cy as usize * sub + t / sub) * lw + cx as usize * sub + t % sub;
                assert_eq!(f[i] > 0.0, l > 0, "({cx},{cy}) light {l}: {}", f[i]);
            }
        }
    }
    assert!(
        dark > 10 * lit,
        "a dungeon is mostly dark: {dark} dark, {lit} lit"
    );
}
