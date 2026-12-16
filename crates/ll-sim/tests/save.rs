//! Saved games (engine.md, Saved games; `ll_sim::save`): a save holds the whole state, so a
//! loaded game plays on exactly as the saved one does, and its metadata reads without the
//! state; saves of a newer format or another game are refused, older ones and other bakes
//! load.

use ll_sim::items::HAND;
use ll_sim::items::Place::{Content, Slot};
use ll_sim::save::{SAVE_FORMAT, SaveMeta, read_save_meta};
use ll_sim::{CELL, Game, World};
use serde_json::json;

mod common;
use common::{at, give};

/// The whole state, as a save holds it (the same name and time every time).
fn state(w: &World) -> Vec<u8> {
    w.save_game("T", 0).unwrap()
}

/// Saved and loaded again.
fn reload(w: &World) -> World {
    World::load_game(w.data.clone(), &state(w)).unwrap()
}

/// The orders the test gives at tick `t`, the same to both worlds: the leader walking back
/// and forth, member 1 taking an item out of its chest and putting it back, a fireball.
fn orders(w: &mut World, t: u64) {
    let lead = w.leader;
    let (x, y) = (w.party[lead].body.x, w.party[lead].body.y);
    match t % 120 {
        0 => w.order_lead_walk(x + 3 * CELL, y),
        60 => w.order_lead_walk(x - 3 * CELL, y + CELL),
        _ => {}
    }
    if w.party.len() > 1 {
        match t % 90 {
            20 => {
                w.move_item((1, Content(1)), (1, Slot(5)));
            }
            50 => {
                w.move_item((1, Slot(5)), (1, Content(2)));
            }
            _ => {}
        }
    }
    if t % 150 == 75 {
        let (x, y) = (w.party[0].body.x, w.party[0].body.y);
        w.order_cast(0, x, y, None);
    }
}

/// Save `a` and load it as `b`; then `ticks` ticks of the same orders to both, their whole
/// states and the effects they ask for equal after every one.
fn plays_on_alike(mut a: World, ticks: u64) {
    a.take_sounds();
    let mut b = reload(&a);
    assert_eq!(state(&b), state(&a), "loaded as saved");
    for _ in 0..ticks {
        let t = a.tick;
        orders(&mut a, t);
        orders(&mut b, t);
        a.step();
        b.step();
        assert_eq!(b.take_sounds(), a.take_sounds(), "tick {}: sounds", a.tick);
        // a mismatch prints megabytes: say where only
        assert!(state(&a) == state(&b), "tick {}: states differ", a.tick);
    }
}

/// Run `w` for up to `max` ticks of the test's orders, every tick's state saved and loaded
/// back unchanged, until `cond` holds.
fn run_saving(w: &mut World, max: u32, mut cond: impl FnMut(&World) -> bool) -> bool {
    for _ in 0..max {
        let t = w.tick;
        orders(w, t);
        w.step();
        assert!(state(&reload(w)) == state(w), "tick {}: round trip", w.tick);
        if cond(w) {
            return true;
        }
    }
    false
}

/// Wake every monster on the current level, aimed at member 0.
fn wake_monsters(w: &mut World) {
    for i in 0..w.level.objects.len() {
        if w.level.objects[i].monster.is_some() && !w.level.objects[i].hidden {
            w.monster_alert(i, 0);
        }
    }
}

/// Member 1's chest in its hand, a key and food in its boxes; member 0 a fireball scroll in
/// its hand (what it held, the wizard's kit, moved to the pack).
fn kit(w: &mut World) {
    give(w, 1, "tchest", HAND, json!(null));
    give(w, 1, "tkey", 2, json!(null));
    give(w, 1, "tfood", 3, json!(null));
    assert!(w.move_item((1, Slot(2)), (1, Content(1))));
    assert!(w.move_item((1, Slot(3)), (1, Content(3))));
    if w.slot(0, HAND).is_some() {
        let free = (1..16).find(|&k| w.slot(0, k).is_none()).unwrap();
        assert!(w.move_item((0, Slot(HAND)), (0, Slot(free))));
    }
    let p = json!({"spell": 0, "charges": 50, "max": 50});
    give(w, 0, "tscroll", HAND, p);
    assert!(w.hand_spell(0).is_some());
}

/// A pit at member `m`'s feet, falling to (x, y) cells on `level` (1-based).
fn pit_under(w: &mut World, m: usize, level: usize, x: f32, y: f32) {
    let b = &w.party[m].body;
    let (px, py) = (b.x, b.y);
    let p = json!({"dest_level": level, "dest_x": x, "dest_y": y});
    w.place("tpit", px + 0x40, py, p);
    w.order_walk(m, px + 0x40, py);
}

/// A busy party game: the quick-start party down the stairs to level 2 (level 1 kept as
/// left), a chest packed, the monsters woken, walks, a cast and a fall under way. Saved
/// mid-fall and mid-cast, the loaded game plays on as the saved one for 400 ticks.
#[test]
fn a_party_game_plays_on_alike() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d).unwrap();
    kit(&mut w);
    wake_monsters(&mut w);
    // down the stairs (quick_start.rs, the_party_follows_the_leader_down_the_stairs)
    let st = common::by_id(&w, 10029);
    let (sx, sy) = (w.level.objects[st].x, w.level.objects[st].y);
    let (dl, _, _) = w.level.objects[st].destination().unwrap();
    let (lx, ly) = (sx - 0x80, sy + 2 * CELL);
    w.move_member_to(0, 0, lx, ly);
    for m in 1..4 {
        let (x, y) = w.free_spot_near(lx, ly + m as i32 * 0x40).unwrap();
        w.move_member_to(m, 0, x, y);
    }
    w.order_lead_walk(sx, sy);
    common::run_until(&mut w, 600, |w| w.party.iter().all(|m| m.level == dl)).unwrap();
    assert!(!w.stored.is_empty(), "the first level kept");
    wake_monsters(&mut w);
    // a fall and a cast under way
    pit_under(&mut w, 3, dl + 1, 20.5, 20.5);
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    w.order_cast(0, x, y, None);
    assert!(
        run_saving(&mut w, 200, |w| w.party[3].fall.is_some()),
        "member 3 falls"
    );
    let busy = w
        .party
        .iter()
        .any(|m| m.cast.is_some() || m.target.is_some());
    assert!(busy, "a cast or walk under way");
    plays_on_alike(w, 400);
}

/// A wizard game: the wizard and its companions on level 3, level 1 left behind with a
/// monster woken, the wizard's kit and a chest, walks and casts. The loaded game plays on as
/// the saved one for 400 ticks.
#[test]
fn a_wizard_game_plays_on_alike() {
    let Some(mut w) = common::wizard_on(0, 12.5, 17.5) else {
        return;
    };
    assert_eq!(w.spawn_companions(), 3);
    wake_monsters(&mut w);
    let (x, y) = w
        .free_spot_near(w.party[0].body.x + 2 * CELL, w.party[0].body.y)
        .unwrap();
    w.place("tfood", x, y, json!(null));
    // to level 3
    w.enter_level(2);
    let (cx, cy) = (w.level.width * CELL / 2, w.level.height * CELL / 2);
    for m in 0..w.party.len() {
        let (x, y) = w.free_spot_near(cx, cy + m as i32 * 0x40).unwrap();
        w.move_member_to(m, 2, x, y);
    }
    assert!(w.wizard_party() && !w.stored.is_empty());
    kit(&mut w);
    wake_monsters(&mut w);
    let (x, y) = (w.party[0].body.x, w.party[0].body.y);
    w.order_cast(0, x, y, None);
    assert!(run_saving(&mut w, 100, |w| w.party[0].cast.is_some()));
    plays_on_alike(w, 400);
}

/// The metadata reads from the first line alone, the state unread (a list of saves), and
/// says what a list shows.
#[test]
fn metadata_reads_alone() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d.clone()).unwrap();
    for _ in 0..30 {
        w.step();
    }
    let bytes = w.save_game("BY THE GATE", 1_765_000_000).unwrap();
    let first = bytes.split(|&b| b == b'\n').next().unwrap();
    assert!(first.len() < 512, "a short first line");
    let meta = read_save_meta(first).unwrap();
    assert_eq!(meta, read_save_meta(&bytes).unwrap());
    assert_eq!(
        meta,
        SaveMeta {
            format: SAVE_FORMAT,
            game: "shadowlands".into(),
            bake_format: d.format,
            name: "BY THE GATE".into(),
            level: d.start_level + 1,
            tick: 30,
            party: ["HELVER", "NANOCK", "KORVASH", "RATHOR"]
                .map(String::from)
                .into(),
            wizard: false,
            saved_at: 1_765_000_000,
        }
    );
    assert!(meta.check(&d).is_ok());
    // a damaged state doesn't spoil the listing, but doesn't load
    let mut cut = bytes.clone();
    cut.truncate(first.len() + 100);
    assert_eq!(read_save_meta(&cut).unwrap(), meta);
    assert!(World::load_game(d.clone(), &cut).is_err());
    assert!(read_save_meta(b"not a save").is_err());

    let w = common::wizard_on(0, 12.5, 17.5).unwrap();
    let meta = read_save_meta(&w.save_game("W", 0).unwrap()).unwrap();
    assert!(meta.wizard);
    assert_eq!(meta.party.len(), 1);
}

/// A save of a newer format or of another game is refused, saying why; an older format and
/// another bake load, and a field the save lacks (added since) takes its default.
#[test]
fn other_formats_and_games_refused() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let w = World::new_game(d.clone()).unwrap();
    let bytes = state(&w);
    let nl = bytes.iter().position(|&b| b == b'\n').unwrap();
    let with_meta = |f: &dyn Fn(&mut SaveMeta)| {
        let mut meta = read_save_meta(&bytes).unwrap();
        f(&mut meta);
        let mut out = serde_json::to_vec(&meta).unwrap();
        out.extend_from_slice(&bytes[nl..]);
        out
    };
    assert!(World::load_game(d.clone(), &with_meta(&|_| {})).is_ok());
    let err = |b: Vec<u8>| World::load_game(d.clone(), &b).err().unwrap().to_string();
    assert!(err(with_meta(&|m| m.format = SAVE_FORMAT + 1)).contains("newer"));
    assert!(err(with_meta(&|m| m.game = "shadoworlds".into())).contains("shadoworlds"));
    assert!(World::load_game(d.clone(), &with_meta(&|m| m.bake_format += 1)).is_ok());
    assert!(World::load_game(d.clone(), &with_meta(&|m| m.format = 0)).is_ok());
    // a defaulted field missing (as in a save from before it existed): the same world (the
    // sliding doors' outline bit, on level 2)
    let mut w2 = World::new_game(d.clone()).unwrap();
    w2.enter_level(1);
    let full = state(&w2);
    let text = String::from_utf8(full.clone()).unwrap();
    assert!(
        text.contains(",\"outline\":4"),
        "the doors' outline bit is saved"
    );
    let old = text.replace(",\"outline\":4", "");
    let loaded = World::load_game(d.clone(), old.as_bytes()).unwrap();
    assert_eq!(state(&loaded), full, "loads as the full save");

    // a Shadoworlds save on Shadowlands' bake, and the other way round
    let Some(sw) = common::data(Game::Shadoworlds) else {
        return;
    };
    let mut o = World::new(sw.clone(), sw.start_level);
    let (x, y) = o
        .free_spot_near(at(10.5), at(10.5))
        .unwrap_or((at(10.5), at(10.5)));
    o.spawn_wizard(sw.start_level, x, y);
    let swb = o.save_game("SW", 0).unwrap();
    assert!(World::load_game(sw.clone(), &swb).is_ok());
    assert!(World::load_game(d.clone(), &swb).is_err());
    assert!(World::load_game(sw, &bytes).is_err());
}

/// Objects take their behaviour from the bake in use, not the save: a save from before a
/// behaviour was added (Shadoworlds' recharge point, given its use in bake format 51) loads
/// with it, on a level the save holds.
#[test]
fn behaviours_come_from_the_bake() {
    let Some(sw) = common::data(Game::Shadoworlds) else {
        return;
    };
    let mut w = World::new(sw.clone(), 1);
    let (x, y) = w.free_spot_near(at(10.5), at(10.5)).unwrap();
    w.spawn_wizard(1, x, y);
    let i = (w.level.objects.iter())
        .position(|o| o.type_name == "twcharge")
        .expect("a recharge point on level 2");
    let text = String::from_utf8(w.save_game("OLD", 0).unwrap()).unwrap();
    assert!(text.contains("\"uses\":\"recharge\""));
    let old = text.replace("\"uses\":\"recharge\"", "\"uses\":null");
    let loaded = World::load_game(sw, old.as_bytes()).unwrap();
    assert_eq!(loaded.level.objects[i].beh, w.level.objects[i].beh);
    assert!(loaded.level.objects[i].beh.uses.is_some());
}
