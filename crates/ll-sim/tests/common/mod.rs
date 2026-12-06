//! Shared helpers for the simulation tests. Tests pin retail behaviour, quirks included,
//! citing the doc section or emulator case they reproduce and the deviations.md ID where we
//! depart. Two kinds of setting:
//! - a retail level from the bake (`data`, `wizard_on`), for behaviour tied to real data;
//! - a small synthetic level (`synthetic`), for one rule in isolation (the Rust counterpart
//!   of `tools/testmap.py`).
#![allow(dead_code)]

use ll_sim::data::GameData;
use ll_sim::world::{Level, Tile};
use ll_sim::{CELL, Game, World};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// The game's bake, made or updated from `gamedata/` first. None (the test is skipped) when
/// there is no data for the game.
pub fn bake(game: &str) -> Option<PathBuf> {
    use ll_import::pipeline::{Outcome, ensure_baked};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // tests run in parallel: one bake at a time
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match ensure_baked(
        &root.join("gamedata"),
        &root.join("assets/baked"),
        game,
        ll_import::audio::Tracker::Builtin,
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

/// The game's data, loaded once per test binary.
pub fn data(game: Game) -> Option<Arc<GameData>> {
    type Cache = Mutex<Vec<(Game, Option<Arc<GameData>>)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, d)) = c.iter().find(|(g, _)| *g == game) {
        return d.clone();
    }
    let d = bake(game.id()).map(|p| Arc::new(GameData::load(&p).unwrap()));
    c.push((game, d.clone()));
    d
}

pub fn shadowlands() -> Option<Arc<GameData>> {
    data(Game::Shadowlands)
}

/// The index of the object with retail id `id` on the current level.
pub fn by_id(w: &World, id: u16) -> usize {
    w.level
        .objects
        .iter()
        .position(|o| o.id == id)
        .unwrap_or_else(|| panic!("no object {id} on level {}", w.level.index + 1))
}

/// Shadowlands level `level` (0-based) with the wizard at (x, y) in cells, or at the free
/// spot nearest to it.
pub fn wizard_on(level: usize, x: f32, y: f32) -> Option<World> {
    let mut w = World::new(shadowlands()?, level);
    let (px, py) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
    let (px, py) = w.free_spot_near(px, py).expect("a free spot");
    w.spawn_wizard(level, px, py);
    Some(w)
}

/// Steps until `cond` holds; the number of steps taken, or None within `max`.
pub fn run_until(w: &mut World, max: u32, mut cond: impl FnMut(&World) -> bool) -> Option<u32> {
    (1..=max).find(|_| {
        w.step();
        cond(w)
    })
}

/// A synthetic level from a cell map: `#` is rock, anything else floor. Walls stand on every
/// edge between rock and floor; the map's own edges close it. Uses Shadowlands' data for
/// sprites and types, with no objects or gates.
pub fn synthetic(map: &str) -> Option<World> {
    let rows: Vec<&[u8]> = map
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::as_bytes)
        .collect();
    let (w, h) = (rows[0].len() as i32, rows.len() as i32);
    let rock =
        |x: i32, y: i32| x < 0 || y < 0 || x >= w || y >= h || rows[y as usize][x as usize] == b'#';
    let mut tiles = Vec::new();
    for y in 0..h {
        for x in 0..w {
            tiles.push(Tile {
                floor: (!rock(x, y)).then_some(0),
                north: None,
                west: None,
                block_west: rock(x, y) != rock(x - 1, y),
                block_north: rock(x, y) != rock(x, y - 1),
            });
        }
    }
    Some(World::with_level(
        shadowlands()?,
        Level::test_level(w, h, tiles),
    ))
}

/// The wizard on a synthetic level, at (x, y) in cells, with nothing in its hands.
pub fn wizard_in(map: &str, x: f32, y: f32) -> Option<World> {
    let mut w = synthetic(map)?;
    let m = w.new_wizard(0, (x * CELL as f32) as i32, (y * CELL as f32) as i32);
    w.party = vec![m];
    Some(w)
}

/// The wizard on a synthetic level, at (x, y) in cells, with its kit.
pub fn kitted_wizard_in(map: &str, x: f32, y: f32) -> Option<World> {
    let mut w = synthetic(map)?;
    w.spawn_wizard(0, (x * CELL as f32) as i32, (y * CELL as f32) as i32);
    Some(w)
}

/// Cells to position units.
pub fn at(c: f32) -> i32 {
    (c * CELL as f32) as i32
}

/// Shadowlands level `level` (0-based) with the wizard, empty-handed, at (x, y) in cells or
/// the free spot nearest to it.
pub fn bare_wizard_on(level: usize, x: f32, y: f32) -> Option<World> {
    let mut w = World::new(shadowlands()?, level);
    let (px, py) = w.free_spot_near(at(x), at(y)).expect("a free spot");
    let m = w.new_wizard(level, px, py);
    w.party = vec![m];
    Some(w)
}

/// A new item of `type_name` in member `m`'s slot `slot`; its index.
pub fn give(
    w: &mut World,
    m: usize,
    type_name: &str,
    slot: usize,
    params: serde_json::Value,
) -> usize {
    w.give_new_item(m, type_name, slot, params)
        .unwrap_or_else(|| panic!("can't give {type_name} into slot {slot}"))
}

/// Steps until member `m` has no order, action or walk left; the steps taken.
pub fn run_order(w: &mut World, m: usize, max: u32) -> u32 {
    run_until(w, max, |w| {
        let mb = &w.party[m];
        mb.order.is_none() && mb.acting.is_none() && mb.next.is_none() && mb.target.is_none()
    })
    .expect("the order finishes")
}
