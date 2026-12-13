//! Sound requests (sound.md "Every event and its effect"; `ll_sim::sound`): which events ask
//! for which effect, the settling mute after a level entry, and that every effect the rules
//! and monsters name is in the bake.

use ll_sim::rules::Rules;
use ll_sim::sound::{Cue, Sound};
use ll_sim::{Game, World};
use serde_json::json;

mod common;
use common::{at, by_id};

const ROOM: &str = "
########################################
#......................................#
#......................................#
#......................................#
########################################
";

/// Step `ticks` times; every cue asked for on the way.
fn listen(w: &mut World, ticks: u32) -> Vec<Cue> {
    (0..ticks)
        .flat_map(|_| {
            w.step();
            w.take_sounds()
        })
        .collect()
}

fn of(cues: &[Cue], s: Sound) -> Vec<&Cue> {
    cues.iter().filter(|c| c.sound == s).collect()
}

/// The effect ids a bake has (`audio/audio.json`).
fn baked_effects(game: Game) -> Option<Vec<u8>> {
    let dir = common::bake(game.id())?;
    let text = std::fs::read_to_string(dir.join("audio/audio.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    Some(
        v["effects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().parse().unwrap())
            .collect(),
    )
}

/// Every effect the rules and the monsters name is baked, but for Shadoworlds' masked
/// samples (17 and 18: retail asks for them and hears nothing, sound.md).
#[test]
fn every_named_effect_is_baked() {
    for game in [Game::Shadowlands, Game::Shadoworlds] {
        let Some(baked) = baked_effects(game) else {
            continue;
        };
        let masked: &[u8] = match game {
            Game::Shadoworlds => &[0x11, 0x12],
            _ => &[],
        };
        let rules = Rules::for_game(game);
        for (s, r) in &rules.sounds {
            if let Some(&id) = r.first() {
                assert!(
                    baked.contains(&id) || masked.contains(&id),
                    "{game:?} {s:?}: effect {id} not baked"
                );
            }
        }
        let data = common::data(game).unwrap();
        for (name, t) in &data.types {
            let m = t.behaviour.sounds;
            for id in [m.blow, m.alert, m.hurt, m.death].into_iter().flatten() {
                assert!(
                    baked.contains(&id),
                    "{game:?} {name}: effect {id} not baked"
                );
            }
        }
    }
}

/// Shadoworlds' own ids (shadoworlds-mechanics.md, Sounds changed).
#[test]
fn shadoworlds_overrides_its_ids() {
    let sw = Rules::for_game(Game::Shadoworlds).sounds;
    assert_eq!(sw[&Sound::ExitStep], vec![0x13]);
    assert_eq!(sw[&Sound::LockOpens], vec![0x0C]);
    assert!(sw[&Sound::Footstep].is_empty());
    assert!(sw[&Sound::MeleeMiss].is_empty());
    assert_eq!(sw[&Sound::GateShow], vec![0x15], "inherited");
}

/// The walking leader's footstep comes every 3 ticks, effect `$11` at pitch slot 6; key F
/// (`World::footsteps`) turns them off.
#[test]
fn the_leader_walks_audibly() {
    let Some(mut w) = common::wizard_in(ROOM, 2.5, 2.5) else {
        return;
    };
    listen(&mut w, 3); // past the start's mute
    w.order_walk(0, at(30.5), at(2.5));
    let cues = listen(&mut w, 40);
    let steps = of(&cues, Sound::Footstep);
    assert!(steps.len() >= 10, "{} footsteps", steps.len());
    assert!(steps.iter().all(|c| c.effect == 0x11 && c.slot == Some(6)));
    let gaps: Vec<u64> = steps.windows(2).map(|p| p[1].tick - p[0].tick).collect();
    assert!(gaps.iter().all(|&g| g == 3), "{gaps:?}");

    w.footsteps = false;
    w.order_walk(0, at(2.5), at(2.5));
    assert!(of(&listen(&mut w, 30), Sound::Footstep).is_empty());
}

/// A pulled lever sounds `$0C` and its door `$00` as it starts (level 2: lever 11083 → door
/// 10075, delay 0).
#[test]
fn a_lever_and_its_door() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new(d, 1);
    listen(&mut w, 3);
    let (l, door) = (by_id(&w, 11083), by_id(&w, 10075));
    assert!(w.debug_use(l));
    let cues = listen(&mut w, 10);
    let lever = of(&cues, Sound::Lever);
    assert_eq!(lever.len(), 1, "{cues:?}");
    assert_eq!(lever[0].effect, 0x0C);
    let o = &w.level.objects[door];
    let snd = o.beh.sound.expect("a door with a sound");
    let door_cues = of(&cues, snd);
    assert_eq!(door_cues.len(), 1, "{cues:?}");
    assert_eq!(door_cues[0].effect, 0x00);
    // where the door stood as it started (a sliding door moves along its edge)
    let (dx, dy) = (door_cues[0].at.0 - o.x, door_cues[0].at.1 - o.y);
    assert!(dx.abs() <= at(2.0) && dy.abs() <= at(2.0), "{dx},{dy}");
}

/// Entering a level mutes the entering tick and the next (retail's settle, sound.md): a
/// lever pulled at the entry is silent, one pulled after is heard.
#[test]
fn a_level_entry_is_muted() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new(d, 0);
    listen(&mut w, 3);
    w.enter_level(1);
    let l = by_id(&w, 11083);
    assert!(w.debug_use(l));
    assert!(listen(&mut w, 1).is_empty());
    listen(&mut w, 20); // the lever's animation ends
    assert!(w.debug_use(l));
    assert_eq!(of(&listen(&mut w, 3), Sound::Lever).len(), 1);
}

/// A monster's own sounds (module `+0x38..3B`; monster7: blow `$10`, alert `$07`, hurt
/// `$06`, death `$05`): a hurt monster plays its hurt sound on half its AI ticks with a
/// change of HP, and its death sound when it starts dying. One present at the entry doesn't
/// grunt on its first tick.
#[test]
fn a_monster_hurts_and_dies_audibly() {
    let mut hurt_heard = 0;
    for seed in 1..=16u32 {
        let Some(mut w) = common::synthetic(ROOM) else {
            return;
        };
        // well-mixed states (small seeds keep the generator's low bit fixed for a while)
        w.rng = ll_sim::Rng(seed.wrapping_mul(0x9E37_79B9));
        let p = json!({"hp": 50, "home": [0, 0], "range": [64, 64]});
        let i = w.place("monster7", at(20.5), at(2.5), p);
        let first = listen(&mut w, 4);
        assert!(
            of(&first, Sound::MonsterHurt).is_empty(),
            "settled at placing"
        );
        w.damage_monster(i, 10);
        let cues = listen(&mut w, 4);
        let hurt = of(&cues, Sound::MonsterHurt);
        assert!(hurt.len() <= 1 && hurt.iter().all(|c| c.effect == 0x06));
        hurt_heard += hurt.len();
        w.damage_monster(i, 100);
        let death = of(&listen(&mut w, 4), Sound::MonsterDeath)
            .into_iter()
            .map(|c| c.effect)
            .collect::<Vec<_>>();
        assert_eq!(death, vec![0x05], "seed {seed}");
    }
    assert!((3..=13).contains(&hurt_heard), "{hurt_heard} of 16");
}
