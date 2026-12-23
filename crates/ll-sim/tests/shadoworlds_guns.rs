//! Shadoworlds' guns and recharge points (shadoworlds-mechanics.md "Combat and guns";
//! sound.md "Gun shots"; `ll_sim::guns`): the command's refusals, the gun table's projectile
//! and damage per body and barrel frame, the volley's cadence (W5), charge and XP per shot,
//! its end, friendly fire (R4-2), the shot sounds and the WEAPON RECHARGE POINT (W8).
//! Skipped without Shadoworlds data.

use ll_sim::items::HAND;
use ll_sim::sound::Sound;
use ll_sim::world::{Level, Tile};
use ll_sim::{Game, World};
use serde_json::{Value, json};

mod common;
use common::at;

const BARREL: usize = 1;

/// A gun table row: (body frame, barrel frame) or None for the pistol, the projectile type,
/// its damage, burst mode.
type Row = (Option<(u16, u16)>, &'static str, i32, bool);

/// One member (the SOLDIER) at `me` in an open synthetic Shadoworlds room of w × h cells.
fn room(w: i32, h: i32, me: (f32, f32)) -> Option<World> {
    let d = common::data(Game::Shadoworlds)?;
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
    let t = wd.rules.rules().party.template[1].clone();
    wd.party = vec![wd.new_member(&t, 0, at(me.0), at(me.1))];
    Some(wd)
}

fn give(w: &mut World, m: usize, ty: &str, slot: usize, params: Value) -> usize {
    w.give_new_item(m, ty, slot, params)
        .unwrap_or_else(|| panic!("{ty} into member {m}'s slot {slot}"))
}

/// A frozen (still) creature at (x, y) cells, its territory the whole room.
fn target(w: &mut World, x: f32, y: f32, hp: u16, defence: u16) -> usize {
    let i = w.place(
        "monster6",
        at(x),
        at(y),
        json!({"hp": hp, "defence": defence, "home": [0, 0], "range": [64, 64]}),
    );
    w.level.objects[i].frozen = true;
    i
}

fn hp(w: &World, i: usize) -> u16 {
    w.level.objects[i].monster.as_ref().unwrap().hp
}

/// The gun projectiles in flight or fading.
fn shots(w: &World) -> Vec<usize> {
    (0..w.level.objects.len())
        .filter(|&i| {
            let o = &w.level.objects[i];
            !o.gone && o.beh.shot.is_some()
        })
        .collect()
}

/// A gun body of `body` frame in member 0's hand, a barrel of `barrel` frame in slot 1.
fn gun(w: &mut World, body: u16, barrel: u16, charges: i32) -> usize {
    let g = give(
        w,
        0,
        "tstock",
        HAND,
        json!({"frame": body, "charges": charges, "max": 50}),
    );
    give(w, 0, "tbarrel", BARREL, json!({"frame": barrel}));
    g
}

/// Runs `ticks` game ticks from now, noting the ticks (counted from now, 1 = the first
/// step) whose step fired a shot (the shot count rose).
fn shot_ticks(w: &mut World, ticks: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for t in 1..=ticks {
        let n = w.party[0].shots;
        w.step();
        if w.party[0].shots != n {
            out.push(t);
        }
    }
    out
}

/// The gun table (`gun_pick_projectile` `$1307A`, damage `$1316A`): each body and barrel
/// frame fires its projectile type with its damage; barrel frame 0 is burst mode (half
/// speed); the pistol fires `tmissile` for 4. Direct hits on defence 0 take the full
/// damage off the creature's HP; the area projectiles burst near it and hurt it too.
#[test]
fn the_gun_table() {
    let rows: [Row; 13] = [
        (Some((0, 0)), "tflame", 6, true),
        (Some((0, 1)), "tflame", 12, false),
        (Some((0, 2)), "tflame1", 15, false),
        (Some((1, 0)), "tmiss1", 6, true),
        (Some((1, 1)), "tmiss1", 6, false),
        (Some((1, 2)), "tgrenade", 12, false),
        (Some((2, 0)), "tlaser", 8, true),
        (Some((2, 1)), "tlaser", 8, false),
        (Some((2, 2)), "tlaser1", 15, false),
        (Some((3, 0)), "tfraz1", 6, true),
        (Some((3, 1)), "tfraz", 5, false),
        (Some((3, 2)), "tfraz", 10, false),
        (None, "tmissile", 4, false),
    ];
    for (g, ty, damage, burst) in rows {
        let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
            return;
        };
        match g {
            Some((b, r)) => {
                gun(&mut w, b, r, 50);
            }
            None => {
                give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
            }
        }
        let i = target(&mut w, 6.75, 5.5, 999, 0);
        assert!(w.order_attack(0, i), "{ty}");
        let mut first = None;
        for _ in 0..40 {
            w.step();
            if first.is_none() {
                first = shots(&w).first().copied();
            }
        }
        let p = first.unwrap_or_else(|| panic!("{g:?} fired nothing"));
        let o = &w.level.objects[p];
        let f = o.flight.unwrap();
        assert_eq!(o.type_name, ty, "{g:?}");
        assert_eq!(f.power, damage, "{g:?}");
        assert_eq!(f.burst, burst, "{g:?}");
        assert_eq!(f.vx.abs().max(f.vy.abs()), if burst { 0x40 } else { 0x80 });
        assert_eq!(f.late, g == Some((3, 2)), "body 3 + barrel 2 starts late");
        assert!(hp(&w, i) < 999, "{g:?} hurt the target");
        if !o.beh.shot.unwrap().area && !burst {
            assert_eq!(
                (999 - hp(&w, i)) as i32 % damage,
                0,
                "{g:?}: whole shots of {damage}"
            );
        }
    }
}

/// W5: the pistol fires 10 ticks after the order, then every 19; each shot takes one
/// charge and gives 20 combat XP; defence 45 cuts 2, 50–59 cuts 3, 60 and up stops it.
#[test]
fn the_pistol_volley() {
    for (defence, hit) in [(0, 4), (45, 2), (55, 1), (60, 0)] {
        let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
            return;
        };
        let p = give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
        let i = target(&mut w, 9.5, 5.5, 999, defence);
        assert!(w.order_attack(0, i));
        let mut t = shot_ticks(&mut w, 5);
        // a second click on the same creature doesn't restart the run
        assert!(w.order_attack(0, i));
        t.extend(shot_ticks(&mut w, 95).into_iter().map(|t| t + 5));
        assert_eq!(t, [10, 29, 48, 67, 86], "defence {defence}");
        assert_eq!(w.level.objects[p].charges, 45);
        assert_eq!(w.party[0].sheet.combat_xp, 5 * 20);
        for _ in 0..30 {
            w.step();
        }
        assert_eq!(
            999 - hp(&w, i),
            hit * 6,
            "defence {defence}: 6 hits of {hit}"
        );
    }
}

/// A pistol of frame ≠ 0 (BERETTA, TAZER) takes the entries 8–15 (`pistol_script_pos`
/// `$1BCB6`), whose run repeats the shot pose with two `$8D` events before the `$90`: three
/// shots a run, 6 ticks apart.
#[test]
fn three_shots_a_run() {
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let p = give(
        &mut w,
        0,
        "tbow",
        HAND,
        json!({"frame": 1, "charges": 50, "max": 50}),
    );
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    assert!(w.order_attack(0, i));
    assert_eq!(shot_ticks(&mut w, 50), [10, 16, 22, 35, 41, 47]);
    assert_eq!(w.level.objects[p].charges, 44);
}

/// W5: a burst barrel (frame 0) on body frame 1 fires 1 and 5 ticks after the order, then
/// every 6 (the reload count 4 skips two shot events); every shot event gives 20 XP, the
/// skipped ones too. Barrel frame 1 fires every 13 ticks (a `tgrenade` too, barrel 2);
/// body frames 0 and 3 in burst every 2 ticks (reload 1).
#[test]
fn burst_and_cadence() {
    let cases: [(u16, u16, &[u32]); 4] = [
        (1, 0, &[1, 5, 11, 17, 23, 29]),
        (1, 1, &[13, 26]),
        (1, 2, &[13, 26]),
        (0, 0, &[1, 5, 7, 9, 11, 13]),
    ];
    for (body, barrel, want) in cases {
        let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
            return;
        };
        let g = gun(&mut w, body, barrel, 50);
        let i = target(&mut w, 6.75, 5.5, 999, 0);
        assert!(w.order_attack(0, i));
        let t = shot_ticks(&mut w, 30);
        assert_eq!(
            &t[..want.len().min(t.len())],
            want,
            "body {body}, barrel {barrel}"
        );
        assert_eq!(
            w.level.objects[g].charges,
            50 - t.len() as i32,
            "a charge a shot"
        );
        if (body, barrel) == (1, 0) {
            // shot events at 1, then every 2nd tick from 5: 1, 5, 7, … 29
            assert_eq!(w.party[0].sheet.combat_xp, 14 * 20);
        }
    }
}

/// The command (`$15C74`): a gun body fires only with a barrel in slot 1, and no gun fires
/// at charge 0; a barrel alone, a battery or a body with something else in slot 1 doesn't
/// attack.
#[test]
fn what_doesnt_fire() {
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    give(&mut w, 0, "tstock", HAND, json!({"charges": 50, "max": 50}));
    assert!(!w.order_attack(0, i), "no barrel");
    assert!(!w.can_shoot(0));
    give(
        &mut w,
        0,
        "tbattery",
        BARREL,
        json!({"charges": 50, "max": 50}),
    );
    assert!(!w.order_attack(0, i), "a battery is no barrel");

    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    gun(&mut w, 1, 1, 0);
    assert!(!w.order_attack(0, i), "charge 0");
    assert!(!w.can_shoot(0));

    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    give(&mut w, 0, "tbow", HAND, json!({"charges": 0, "max": 50}));
    assert!(!w.order_attack(0, i), "an empty pistol");
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    give(&mut w, 0, "tbarrel", HAND, json!({}));
    assert!(!w.order_attack(0, i), "a barrel alone");
}

/// `gun_reaim` (`$12F6C`): the volley goes on until the target's HP is 0 or the charge runs
/// out, then the member stands; a shot at a floor point plays one run.
#[test]
fn the_volley_ends() {
    // the target dies: 3 pistol hits of 4
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let p = give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    let i = target(&mut w, 9.5, 5.5, 12, 0);
    assert!(w.order_attack(0, i));
    for _ in 0..200 {
        w.step();
    }
    assert_eq!(hp(&w, i), 0);
    assert!(
        w.party[0].attack.is_none(),
        "it stops at the target's death"
    );
    assert!(w.level.objects[p].charges >= 46, "no shots after it");

    // the charge runs out
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    let g = gun(&mut w, 1, 0, 4);
    let i = target(&mut w, 6.75, 5.5, 999, 0);
    assert!(w.order_attack(0, i));
    for _ in 0..80 {
        w.step();
    }
    assert_eq!(w.level.objects[g].charges, 0);
    assert_eq!(w.party[0].shots, 4);
    assert!(w.party[0].attack.is_none(), "it stops at charge 0");
    assert_eq!(w.party[0].body.anim.script, 0, "standing again");

    // a floor point: one run, one shot
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    assert!(w.can_shoot(0));
    assert!(w.order_shoot(0, at(9.5), at(5.5)));
    for _ in 0..80 {
        w.step();
    }
    assert_eq!(w.party[0].shots, 1);
    assert!(w.party[0].attack.is_none());
}

/// A walk ends a volley at once (D-C6; retail fires on until the target dies or the charge
/// runs out, W6).
#[test]
fn a_walk_ends_the_volley() {
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    give(&mut w, 0, "tbow", HAND, json!({"charges": 50, "max": 50}));
    let i = target(&mut w, 9.5, 5.5, 999, 0);
    assert!(w.order_attack(0, i));
    for _ in 0..15 {
        w.step();
    }
    w.order_walk(0, at(4.25), at(9.5));
    assert!(w.party[0].attack.is_none());
    let n = w.party[0].shots;
    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.party[0].shots, n);
    assert!(w.party[0].body.y > at(8.0), "it walked");
}

/// Friendly fire (R4-2, combat.md): a member in the line of fire is hit as a creature is,
/// `tmiss1` for 6 a burst shot; the shooter isn't.
#[test]
fn friendly_fire() {
    let Some(mut w) = room(16, 12, (5.75, 5.25)) else {
        return;
    };
    let t = w.rules.rules().party.template[0].clone();
    let front = w.new_member(&t, 0, at(5.25), at(5.25));
    w.party.push(front);
    w.party[1].sheet.hp = 999;
    w.party[1].sheet.max_hp = 999;
    gun(&mut w, 1, 0, 50);
    let i = target(&mut w, 2.25, 5.25, 999, 0);
    assert!(w.order_attack(0, i));
    let hp0 = w.party[0].sheet.hp;
    for _ in 0..12 {
        w.step();
    }
    assert_eq!(
        w.party[1].sheet.hp,
        999 - 2 * 6,
        "two shots through member 1"
    );
    assert_eq!(hp(&w, i), 999, "they never got past");
    assert_eq!(w.party[0].sheet.hp, hp0, "the shooter is spared");
}

/// An area projectile (`tgrenade`) bursts with sfx `$0D` and hurts everything in the area
/// effect around its cell, the shooter included when close (the mine callback).
#[test]
fn area_projectiles() {
    let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
        return;
    };
    w.party[0].sheet.hp = 999;
    w.party[0].sheet.max_hp = 999;
    gun(&mut w, 1, 2, 50);
    let i = target(&mut w, 5.75, 5.5, 999, 0);
    assert!(w.order_attack(0, i));
    let mut cues = Vec::new();
    let mut lit = false;
    for _ in 0..20 {
        w.step();
        cues.extend(w.take_sounds());
        lit |= shots(&w).iter().any(|&p| w.level.objects[p].lit);
    }
    assert!(hp(&w, i) < 999);
    assert!(
        w.party[0].sheet.hp < 999,
        "the blast reaches the shooter a cell away"
    );
    assert!(
        cues.iter()
            .any(|c| c.sound == Sound::ShotBurst && c.effect == 0x0D)
    );
    assert!(lit, "the burst lights up");
}

/// sound.md "Gun shots" (R2-sound 2): a `tmiss1` shot sounds `$09` at pitch slot 2 four
/// ticks after the shot; `tflame` `$0A` on the next tick.
#[test]
fn shot_sounds() {
    for (body, effect, slot, delay) in [(1, 0x09, 2, 4), (0, 0x0A, 0, 1)] {
        let Some(mut w) = room(16, 12, (4.25, 5.5)) else {
            return;
        };
        for _ in 0..12 {
            w.step(); // past the settling mute
        }
        w.take_sounds();
        gun(&mut w, body, 1, 50);
        let i = target(&mut w, 9.5, 5.5, 999, 0);
        assert!(w.order_attack(0, i));
        let mut shot = None;
        let mut heard = None;
        for t in 1..40u64 {
            let n = w.party[0].shots;
            w.step();
            if shot.is_none() && w.party[0].shots != n {
                shot = Some(t);
            }
            if heard.is_none()
                && let Some(c) = w
                    .take_sounds()
                    .into_iter()
                    .find(|c| c.sound == Sound::GunShot)
            {
                assert_eq!((c.effect, c.slot), (effect, Some(slot)), "body {body}");
                heard = Some(t);
            }
        }
        assert_eq!(heard.unwrap() - shot.unwrap(), delay, "body {body}");
    }
}

/// The WEAPON RECHARGE POINT (W8): a use with a drained battery fills it to capacity and
/// spends the machine's one use (frame 7, dark); a second battery gets nothing. The game's
/// click offers the use (`use_would_act`) only while it would refill something.
#[test]
fn the_recharge_point() {
    let Some(d) = common::data(Game::Shadoworlds) else {
        return;
    };
    let mut w = World::new(d, 1);
    let r = common::by_id(&w, 11198);
    assert_eq!(w.level.objects[r].type_name, "twcharge");
    assert_eq!(w.level.objects[r].charges, 1, "one use (record +0x12)");
    assert!(w.level.objects[r].lit);
    let spot = w.reach_point(r).unwrap();
    let (x, y) = w.free_spot_near(spot.0, spot.1).unwrap();
    let t = w.rules.rules().party.template[0].clone();
    w.party = vec![w.new_member(&t, 1, x, y)];
    let a = give(
        &mut w,
        0,
        "tbattery",
        HAND,
        json!({"charges": 0, "max": 50}),
    );
    let b = give(&mut w, 0, "tbattery", 2, json!({"charges": 3, "max": 50}));
    let full = give(&mut w, 0, "tbow", 3, json!({"charges": 50, "max": 50}));
    assert!(w.use_would_act(r, Some(a)));
    assert!(
        !w.use_would_act(r, Some(full)),
        "a full pistol: nothing to do"
    );
    assert!(w.use_accepts(r, Some(full)), "but a forced use takes it");
    assert!(w.order_use(0, r));
    common::run_order(&mut w, 0, 400);
    for _ in 0..3 {
        w.step();
    }
    assert_eq!(w.level.objects[a].charges, 50);
    let m = &w.level.objects[r];
    assert_eq!((m.charges, m.frame, m.lit), (0, 7, false), "spent");
    assert!(!w.use_would_act(r, Some(b)));
    assert!(w.move_item(
        (0, ll_sim::items::Place::Slot(2)),
        (0, ll_sim::items::Place::Slot(HAND))
    ));
    assert_eq!(w.slot(0, HAND), Some(b));
    assert!(w.order_use(0, r));
    common::run_order(&mut w, 0, 400);
    for _ in 0..3 {
        w.step();
    }
    assert_eq!(w.level.objects[b].charges, 3, "the machine is spent");
}

/// Shadowlands has no guns: its bow keeps its own path (combat.md "Ranged attacks"), its
/// `tmissile` is an arrow and nothing has a `shot`.
#[test]
fn shadowlands_unchanged() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    assert!(d.types.values().all(|t| t.behaviour.shot.is_none()));
    assert!(d.types["tmissile"].behaviour.arrow);
    assert_eq!(d.types["tbow"].fires.as_deref(), Some("tmissile"));
}

/// The black wall screen (type 38, `fountain+$C2`; file 01's 10646): its picture loops frames
/// 0, 1, 2, and an EMPTY flask (frame 0) used on it becomes a NUTRIENT one (frame 1); a full
/// flask gets nothing, and the screen can't be examined (no water in Shadoworlds).
#[test]
fn the_nutrient_screen() {
    let Some(d) = common::data(Game::Shadoworlds) else {
        return;
    };
    let mut w = World::new(d, 0);
    let s = common::by_id(&w, 10646);
    assert_eq!(w.level.objects[s].type_name, "fountain");
    assert!(!w.can_examine(s));
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..12 {
        w.step();
        frames.insert(w.level.objects[s].frame & 3);
    }
    assert_eq!(
        frames.into_iter().collect::<Vec<_>>(),
        [0, 1, 2],
        "it loops"
    );
    let spot = w.reach_point(s).unwrap();
    let (x, y) = w.free_spot_near(spot.0, spot.1).unwrap();
    let t = w.rules.rules().party.template[0].clone();
    w.party = vec![w.new_member(&t, 0, x, y)];
    let empty = give(&mut w, 0, "tflask", HAND, json!({"charges": 50, "max": 50}));
    w.level.objects[empty].frame = 0;
    let health = give(&mut w, 0, "tflask", 2, json!({"charges": 50, "max": 50}));
    w.level.objects[health].frame = 2;
    assert!(w.use_would_act(s, Some(empty)));
    assert!(
        !w.use_would_act(s, Some(health)),
        "a full flask: nothing to do"
    );
    assert!(w.order_use(0, s));
    common::run_order(&mut w, 0, 400);
    for _ in 0..3 {
        w.step();
    }
    assert_eq!(w.level.objects[empty].frame, 1, "NUTRIENT");
}
