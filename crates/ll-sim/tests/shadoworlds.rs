//! Runs the simulation over the Shadoworlds bake, made from `gamedata/` first if needed
//! (skipped when there's no Shadoworlds data): the engine-level
//! properties that hold for any game.

use ll_sim::{Archetype, CELL, World, data::GameData};
use std::sync::Arc;

mod common;
use common::data as data_of;

fn data() -> Option<Arc<GameData>> {
    data_of(ll_sim::Game::Shadoworlds)
}

#[test]
fn every_level_loads_and_runs() {
    let Some(d) = data() else { return };
    for level in 0..d.levels.len() {
        let mut w = World::new(d.clone(), level);
        for _ in 0..200 {
            w.step();
        }
    }
}

#[test]
fn monsters_roam_within_walls() {
    let Some(d) = data() else { return };
    let mut moved = 0;
    for level in 0..d.levels.len() {
        let mut w = World::new(d.clone(), level);
        let start: Vec<(i32, i32)> = w.level.objects.iter().map(|o| (o.x, o.y)).collect();
        for _ in 0..2000 {
            let before: Vec<(i32, i32)> = w.level.objects.iter().map(|o| (o.x, o.y)).collect();
            w.step();
            for (i, o) in w.level.objects.iter().enumerate() {
                // a walk step (not a teleporter or a pit) always ends clear of walls
                let (dx, dy) = (o.x - before[i].0, o.y - before[i].1);
                if o.monster.is_some()
                    && !o.gone
                    && (dx, dy) != (0, 0)
                    && dx.abs() <= 16
                    && dy.abs() <= 16
                {
                    let (hx, hy) = ll_sim::collision::half_extents(o);
                    assert!(
                        ll_sim::collision::wall_free(&w.level, o.x, o.y, hx, hy),
                        "level {} obj {i} ({}) walked into a wall",
                        level + 1,
                        o.type_name
                    );
                }
            }
        }
        moved += w
            .level
            .objects
            .iter()
            .zip(&start)
            .filter(|(o, s)| o.monster.is_some() && !o.hidden && (o.x, o.y) != **s)
            .count();
    }
    assert!(moved > 20, "only {moved} monsters moved");
}

#[test]
fn transports_land_inside_and_link_the_levels() {
    let Some(d) = data() else { return };
    let n = d.levels.len();
    let mut edges = vec![std::collections::BTreeSet::new(); n];
    for (level, edge_set) in edges.iter_mut().enumerate() {
        let w = World::new(d.clone(), level);
        for o in w.level.objects.iter().filter(|o| o.arch.is_transport()) {
            let Some((l, x, y)) = o.destination() else {
                panic!("{} on level {} has no destination", o.type_name, level + 1);
            };
            assert!(
                l < n,
                "{} on level {} → level {}",
                o.type_name,
                level + 1,
                l + 1
            );
            let dest = World::new(d.clone(), l);
            assert!(
                dest.level.tile(x / CELL, y / CELL).is_some(),
                "{} on level {} points outside level {}",
                o.type_name,
                level + 1,
                l + 1
            );
            edge_set.insert(l);
        }
    }
    let mut seen = vec![false; n];
    let mut queue = std::collections::VecDeque::from([0usize]);
    seen[0] = true;
    while let Some(l) = queue.pop_front() {
        for &m in &edges[l] {
            if !seen[m] {
                seen[m] = true;
                queue.push_back(m);
            }
        }
    }
    let populated: Vec<usize> = (0..n).filter(|&l| !d.objects[l].is_empty()).collect();
    let unreached: Vec<usize> = populated
        .iter()
        .filter(|&&l| !seen[l])
        .map(|l| l + 1)
        .collect();
    eprintln!(
        "links: {:?}",
        edges
            .iter()
            .enumerate()
            .map(|(l, e)| (l + 1, e.iter().map(|x| x + 1).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    );
    assert!(
        unreached.is_empty(),
        "populated levels not reachable from level 1: {unreached:?}"
    );
}

#[test]
fn lever_drives_its_gates() {
    let Some(d) = data() else { return };
    for level in 0..d.levels.len() {
        let mut w = World::new(d.clone(), level);
        let Some(li) = w
            .level
            .objects
            .iter()
            .position(|o| o.arch == Archetype::Lever && !o.outputs.is_empty())
        else {
            continue;
        };
        let gi = w.level.objects[li].outputs[0];
        let Some(t) = w.level.gates[gi].def.target else {
            continue;
        };
        let before = (w.level.objects[t].on, w.level.objects[t].hidden);
        let (x, y) = (w.level.objects[li].x, w.level.objects[li].y);
        w.debug_use_near(x, y);
        let mut changed = false;
        for _ in 0..400 {
            w.step();
            changed |= (w.level.objects[t].on, w.level.objects[t].hidden) != before;
        }
        assert!(
            changed,
            "level {}: lever {li} → gate {gi} → target {t} never changed",
            level + 1
        );
        return;
    }
    panic!("no lever with a gate found");
}

/// The party sprite has its standing and walking frames in every facing (its module keeps a
/// frame table per facing; read as one plain table, frames 0 and 1 were missing and the
/// standing figure vanished).
#[test]
fn party_sprite_stands_in_every_facing() {
    let Some(d) = data() else { return };
    let s = d
        .sprites
        .get("tplayer")
        .and_then(|s| s.as_ref())
        .expect("tplayer");
    assert_eq!(s.facings.len(), 8);
    for (f, frames) in s.facings.iter().enumerate() {
        assert!(frames[..5].iter().all(Option::is_some), "facing {f}");
    }
}

/// Input objects whose record +0x07 bit 2 is set are never drawn (the draw-list builder
/// skips them, `$FBF4`): level 12's developer lever by the start room, which shows a
/// teleporter, is invisible as in retail; the visible levers stay drawn.
#[test]
fn hidden_developer_lever() {
    let Some(d) = data() else { return };
    let w = World::new(d, 11);
    let lever = w
        .level
        .objects
        .iter()
        .find(|o| o.id == 11317)
        .expect("lever 11317");
    assert!(lever.invisible);
    assert!(
        w.level
            .objects
            .iter()
            .any(|o| o.type_name == "tlever" && o.id != 11317 && !o.invisible),
        "the other levers are drawn"
    );
}

/// Keycards carry their reader's code (record +0x20, Shadowlands' key layout): level 12's
/// card opens the corridor's third reader, which then shows its door open.
#[test]
fn keycard_opens_its_reader() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 11);
    let card = w
        .level
        .objects
        .iter()
        .position(|o| o.id == 11217)
        .expect("card");
    let reader = w
        .level
        .objects
        .iter()
        .position(|o| o.id == 11216)
        .expect("reader");
    assert_eq!(w.level.objects[card].code, w.level.objects[reader].code);
    assert_eq!(w.level.objects[card].code, 15);
    // the card used on the reader (its use request, as a member's use makes it)
    w.level.objects[reader].request = Some(Some(card));
    for _ in 0..40 {
        w.step();
    }
    assert!(w.level.objects[reader].on, "the reader took the card");
    let door = w
        .level
        .objects
        .iter()
        .find(|o| o.id == 11209)
        .expect("door");
    assert!(door.on, "its door opened");
}

/// An elevator (file 04's brick 10583, door 10582): its door closes 16 ticks after the brick,
/// is shut in the ticks the elevator sends the party, and opens again by itself, as in
/// retail (W1: shut at T+26, reopening from T+29, open at T+35). The brick lets go after a
/// tick, before the delayed close, so the once-only inverse (D-G4) must wait for it (D-W4).
#[test]
fn an_elevator_door_closes_and_reopens() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 3);
    let brick = w.level.objects.iter().position(|o| o.id == 10583).unwrap();
    let door = w.level.objects.iter().position(|o| o.id == 10582).unwrap();
    // it is closed in the level data; the gate's released inverse opens it at the start
    for _ in 0..20 {
        w.step();
    }
    assert!(w.level.objects[door].on, "open at the start");
    w.debug_use(brick);
    let mut shut = None;
    let mut reopened = None;
    for t in 1..=60 {
        w.step();
        let on = w.level.objects[door].on;
        if !on && shut.is_none() {
            shut = Some(t);
        }
        if on && shut.is_some() && reopened.is_none() {
            reopened = Some(t);
        }
    }
    let (shut, reopened) = (shut.expect("closes"), reopened.expect("reopens"));
    assert!((24..=29).contains(&shut), "shut at {shut}");
    assert!((33..=40).contains(&reopened), "open again at {reopened}");
}

/// The ending (assets/analysis/sw/drafts/cinematics.md, SW ending trigger): file 11's code-14
/// lock 11158 taking its key (11169, carried by the type-80 boss) wins the game, as
/// Shadowlands' code-14 lock does (`World::won`; the front end then plays the ending).
#[test]
fn the_ending_lock() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 10);
    let find = |w: &World, id| {
        w.level
            .objects
            .iter()
            .position(|o| o.id == id)
            .expect("object")
    };
    let (lock, key) = (find(&w, 11158), find(&w, 11169));
    assert_eq!(w.level.objects[key].code, 14);
    assert!(!w.won);
    w.level.objects[lock].request = Some(Some(key));
    for _ in 0..40 {
        w.step();
    }
    assert!(w.level.objects[lock].on, "the lock took the key");
    assert!(w.won, "won");
}

/// Shadoworlds' own tick loops (`games::shadoworlds::behaviour`): the specimen tanks (type 7
/// `tcolumn` at frames 9–11, file 06 has five) loop 9 → 10 → 11 while the rest of the
/// furniture of that type stands still; the teleporters loop 3 frames (`ttele+$80`, `cmpi
/// #3`), never Shadowlands' 4th, which this module has no picture for; the light strips
/// loop their 4 frames.
#[test]
fn tanks_bubble_strips_flicker_and_teleporters_loop_three_frames() {
    let Some(d) = data() else { return };
    let mut w = World::new(d.clone(), 5);
    let cols: Vec<(usize, u16)> = w
        .level
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.type_name == "tcolumn")
        .map(|(i, o)| (i, o.frame))
        .collect();
    let tanks: Vec<usize> = cols
        .iter()
        .filter(|(_, f)| (9..=11).contains(f))
        .map(|&(i, _)| i)
        .collect();
    assert_eq!(tanks.len(), 5, "file 06's tanks");
    let mut seen = vec![std::collections::BTreeSet::new(); tanks.len()];
    for _ in 0..30 {
        w.step();
        for &(i, f) in &cols {
            let now = w.level.objects[i].frame;
            if let Some(k) = tanks.iter().position(|&t| t == i) {
                assert!((9..=11).contains(&now));
                seen[k].insert(now);
            } else {
                assert_eq!(now, f, "still furniture stays");
            }
        }
    }
    for s in seen {
        assert_eq!(
            s.into_iter().collect::<Vec<_>>(),
            [9, 10, 11],
            "each tank loops"
        );
    }
    // the one teleporter shown from the start (file 07's 11012; hidden ones don't tick)
    let mut w = World::new(d.clone(), 6);
    let t = (0..w.level.objects.len())
        .find(|&i| w.level.objects[i].id == 11012)
        .unwrap();
    assert!(!w.level.objects[t].hidden);
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..30 {
        w.step();
        frames.insert(w.level.objects[t].frame);
    }
    assert_eq!(frames.into_iter().collect::<Vec<_>>(), [0, 1, 2]);
    // the light strips flicker (`tstrip+$B8`): file 05's shown strip 10616 (frame 4, the
    // other slant) runs 4, 5, 6, 7 and keeps its slant
    let mut w = World::new(d.clone(), 4);
    let s = (0..w.level.objects.len())
        .find(|&i| w.level.objects[i].id == 10616)
        .unwrap();
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..8 {
        w.step();
        frames.insert(w.level.objects[s].frame);
    }
    assert_eq!(frames.into_iter().collect::<Vec<_>>(), [4, 5, 6, 7]);
}

/// shadoworlds-mechanics.md "Stasis pods" (`teggs+$A4`, the rules' `pods`; R1-3, R2-4): file
/// 06's pods are props, not monsters. In the dark each wobbles 0-1-2-1, a frame every 2nd
/// game tick. Lit, it hatches after 10 lit pod ticks (frames 3, 4 … for 13 pod ticks) into
/// the empty frame 5 with the hatch sound, and the alien (HP 40, attack 3, no ranged attack,
/// the whole level its territory) stands at (x − $40, y + $40): about 46 game ticks after the
/// first light, as measured. The empty pod stays empty.
#[test]
fn pods_wobble_in_the_dark_and_hatch_in_the_light() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 5);
    let pods: Vec<usize> = (0..w.level.objects.len())
        .filter(|&i| w.level.objects[i].type_name == "teggs")
        .collect();
    assert_eq!(pods.len(), 10, "file 06's pods");
    for &i in &pods {
        let o = &w.level.objects[i];
        assert!(o.monster.is_none() && o.beh.pod && o.beh.solid);
    }
    // a dark pod: find one whose cell is dark and stays so
    let p = *pods
        .iter()
        .find(|&&i| {
            let o = &w.level.objects[i];
            w.level.light(o.x.div_euclid(CELL), o.y.div_euclid(CELL)) == 0
        })
        .expect("a pod in the dark");
    let mut frames = Vec::new();
    for _ in 0..16 {
        w.step();
        let f = w.level.objects[p].frame;
        if frames.last() != Some(&f) {
            frames.push(f);
        }
    }
    assert!(
        frames
            .windows(4)
            .any(|s| s == [0, 1, 2, 1] || s == [1, 2, 1, 0] || s == [2, 1, 0, 1]),
        "wobbles: {frames:?}"
    );
    assert!(frames.iter().all(|&f| f <= 2));
    // light it: a torch on its cell
    let (x, y) = (w.level.objects[p].x, w.level.objects[p].y);
    w.place(
        "ttorch",
        x,
        y,
        serde_json::json!({"glow": {"intensity": 36}, "charges": 5000}),
    );
    assert_ne!(w.level.light(x.div_euclid(CELL), y.div_euclid(CELL)), 0);
    let before = w.level.objects.len();
    w.take_sounds();
    let mut heard = false;
    let t = (1..=200)
        .find(|_| {
            w.step();
            heard |= w
                .take_sounds()
                .iter()
                .any(|c| c.sound == ll_sim::sound::Sound::PodHatch);
            w.level.objects[p].frame == 5
        })
        .expect("hatched");
    assert!(heard, "the hatch sound");
    assert!((40..=50).contains(&t), "hatched {t} ticks after the light");
    let a = (before..w.level.objects.len())
        .find(|&i| w.level.objects[i].type_name == "tfireman")
        .expect("the alien");
    let o = &w.level.objects[a];
    assert_eq!((o.x, o.y), (x - 0x40, y + 0x40));
    let ai = o.monster.as_ref().unwrap();
    assert_eq!((ai.hp, ai.attack, ai.ranged), (40, 3, false));
    assert!(ai.in_territory(0, 0) && ai.in_territory(62 * CELL, 62 * CELL));
    for _ in 0..50 {
        w.step();
    }
    assert_eq!(w.level.objects[p].frame, 5, "stays empty");
}
