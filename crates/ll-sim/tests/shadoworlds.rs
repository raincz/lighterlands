//! Runs the simulation over the Shadoworlds bake, made from `gamedata/` first if needed
//! (skipped when there's no Shadoworlds data): the engine-level
//! properties that hold for any game.

use ll_sim::{Archetype, CELL, Game, World, data::GameData};
use std::path::PathBuf;
use std::sync::Arc;

/// The game's bake, made or updated from `gamedata/` first (skipped when there's no data).
fn bake(game: &str) -> Option<PathBuf> {
    use ll_import::pipeline::{Outcome, ensure_baked};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // tests run in parallel: one bake at a time
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tracker = ll_import::audio::Tracker::Builtin;
    match ensure_baked(
        &root.join("gamedata"),
        &root.join("assets/baked"),
        game,
        tracker,
        false,
    ) {
        Ok(Outcome::NoData) => {
            eprintln!("skipping: no {game} data in gamedata/");
            None
        }
        Ok(Outcome::UpToDate(d) | Outcome::Baked(d)) => Some(d),
        Err(e) => panic!("baking {game}: {e:#}"),
    }
}

fn data() -> Option<Arc<GameData>> {
    let dir = bake("shadoworlds")?;
    let d = GameData::load(&dir).unwrap();
    assert_eq!(d.game, Game::Shadoworlds);
    Some(Arc::new(d))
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
                if o.monster.is_some() && (o.x, o.y) != before[i] {
                    assert!(
                        w.level.passable(before[i].0, before[i].1, o.x, o.y),
                        "level {} obj {i} ({}) crossed a wall",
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
