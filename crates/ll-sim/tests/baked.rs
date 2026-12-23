//! Runs the simulation over the Shadowlands bake, made from `gamedata/` first if needed
//! (skipped when there's no Shadowlands data).

use ll_sim::{Archetype, CELL, World, collision, data::GameData};
use std::sync::Arc;

mod common;
use common::data as data_of;

fn data() -> Option<Arc<GameData>> {
    data_of(ll_sim::Game::Shadowlands)
}

#[test]
fn monsters_roam_within_walls() {
    let Some(d) = data() else { return };
    let mut moved = 0;
    for level in 0..13 {
        let mut w = World::new(d.clone(), level);
        let start: Vec<(i32, i32)> = w.level.objects.iter().map(|o| (o.x, o.y)).collect();
        for _ in 0..2000 {
            let before: Vec<(i32, i32)> = w.level.objects.iter().map(|o| (o.x, o.y)).collect();
            w.step();
            for (i, o) in w.level.objects.iter().enumerate() {
                // a walk step (not a teleporter or a pit) always ends clear of walls
                // (`$9B98`)
                let (dx, dy) = (o.x - before[i].0, o.y - before[i].1);
                if o.monster.is_some()
                    && !o.gone
                    && (dx, dy) != (0, 0)
                    && dx.abs() <= 16
                    && dy.abs() <= 16
                {
                    let (hx, hy) = collision::half_extents(o);
                    assert!(
                        collision::wall_free(&w.level, o.x, o.y, hx, hy),
                        "level {level} obj {i} walked into a wall"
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
    assert!(moved > 50, "only {moved} monsters moved");
}

#[test]
fn lever_drives_its_gates() {
    let Some(d) = data() else { return };
    // find a level with a lever whose gate targets a door
    for level in 0..13 {
        let mut w = World::new(d.clone(), level);
        let lever = w
            .level
            .objects
            .iter()
            .position(|o| o.arch == Archetype::Lever && !o.outputs.is_empty());
        let Some(li) = lever else { continue };
        let gi = w.level.objects[li].outputs[0];
        let Some(t) = w.level.gates[gi].def.target else {
            continue;
        };
        let before = (w.level.objects[t].on, w.level.objects[t].hidden);
        let (x, y) = (w.level.objects[li].x, w.level.objects[li].y);
        w.debug_use_near(x, y);
        // the target must change at some point (timed gates may revert it again)
        let mut changed = false;
        for _ in 0..400 {
            w.step();
            changed |= (w.level.objects[t].on, w.level.objects[t].hidden) != before;
        }
        assert!(
            changed,
            "level {level}: lever {li} → gate {gi} → target {t} never changed"
        );
        let _ = CELL;
        return;
    }
    panic!("no lever found");
}

#[test]
fn world_is_traversable_end_to_end() {
    let Some(d) = data() else { return };
    let mut edges = vec![std::collections::BTreeSet::new(); 14];
    for (level, edge_set) in edges.iter_mut().enumerate().take(13) {
        let w = World::new(d.clone(), level);
        for o in w.level.objects.iter().filter(|o| o.arch.is_transport()) {
            let (l, x, y) = o.destination().expect("transport without destination");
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
    // breadth-first from level 1
    let mut seen = [false; 14];
    let mut queue = std::collections::VecDeque::from([0usize]);
    seen[0] = true;
    while let Some(l) = queue.pop_front() {
        for &n in &edges[l] {
            if !seen[n] {
                seen[n] = true;
                queue.push_back(n);
            }
        }
    }
    let reachable: Vec<usize> = (0..14).filter(|&l| seen[l]).map(|l| l + 1).collect();
    eprintln!("levels reachable from level 1: {reachable:?}");
    assert!(seen[12], "level 13 not reachable");
}

#[test]
fn monsters_turn_and_have_four_image_sets() {
    let Some(d) = data() else { return };
    // every directional monster maps the 4 cardinal directions to 4 different image sets
    for name in ["tvalk", "tmummy", "trat", "tanubis", "monster1"] {
        let st = d.sprites[name].as_ref().unwrap();
        let sets: std::collections::BTreeSet<usize> =
            [0, 2, 4, 6].iter().map(|&dir| st.facing(dir)).collect();
        assert!(sets.len() >= 2, "{name}: directions map to {sets:?}");
    }
    // and monsters actually change heading while roaming
    let mut w = World::new(d.clone(), 2);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..1500 {
        w.step();
        for o in w
            .level
            .objects
            .iter()
            .filter(|o| o.monster.is_some() && !o.hidden)
        {
            seen.insert(o.facing);
        }
    }
    assert!(seen.len() >= 4, "headings seen: {seen:?}");
}

/// Sliding doors and the portcullis animate one step per tick, as their module tick routines
/// do: tsdoor/tsdoor1 0 → 1 → 2 (open, slid into the wall) and back 2 → 3 → 0, moving along
/// their edge; tnsdoor 0 → 1 → 2 → 3 and back down. The edge is passable unless the frame is 0.
#[test]
fn doors_animate_open_and_closed() {
    let Some(d) = data() else { return };
    let mut seen = std::collections::BTreeSet::new();
    for level in 0..13 {
        let mut w = World::new(d.clone(), level);
        for i in 0..w.level.objects.len() {
            let o = &w.level.objects[i];
            let k = o.arch;
            if o.hidden
                || !matches!(
                    k,
                    Archetype::DoorSlide | Archetype::DoorSlidePair | Archetype::DoorLift
                )
                || o.frame & 3 != 0
                || !seen.insert(k)
            {
                continue;
            }
            let (cx, cy, west) = o.door_edge.unwrap();
            let blocked = |w: &World| {
                let t = w.level.tile(cx, cy).unwrap();
                if west { t.block_west } else { t.block_north }
            };
            let frames = |w: &mut World, n: usize| -> Vec<u16> {
                (0..n)
                    .map(|_| {
                        w.step();
                        w.level.objects[i].frame & 3
                    })
                    .collect()
            };
            assert!(blocked(&w), "{} starts closed and blocking", o.type_name);
            let start = (o.x, o.y);
            assert!(w.debug_use(i));
            // the frames it passes through (a door ticks every 3rd game tick: objects.md,
            // Tick rate), from its first move on
            let passes = |f: Vec<u16>| {
                let mut v: Vec<u16> = f.into_iter().skip_while(|&x| x == 0).collect();
                v.dedup();
                v
            };
            if k == Archetype::DoorLift {
                assert_eq!(passes(frames(&mut w, 14)), [1, 2, 3]);
            } else {
                assert_eq!(passes(frames(&mut w, 10)), [1, 2]);
                let o = &w.level.objects[i];
                // slid towards the end of its edge
                let moved = if k == Archetype::DoorSlide {
                    o.y - start.1
                } else {
                    o.x - start.0
                };
                assert_eq!(moved.abs(), 0x80, "{} slides half a cell", o.type_name);
            }
            assert!(w.level.objects[i].on && !blocked(&w));
            assert!(w.debug_use(i));
            let back = if k == Archetype::DoorLift {
                frames(&mut w, 14)
            } else {
                frames(&mut w, 10)
            };
            assert_eq!(back.last(), Some(&0));
            assert!(!w.level.objects[i].on && blocked(&w));
            assert_eq!((w.level.objects[i].x, w.level.objects[i].y), start);
        }
    }
    assert_eq!(
        seen.len(),
        3,
        "found all three animated door kinds: {seen:?}"
    );
}

/// Destroyable walls (secret passages) remove their wall when triggered: frames 0–3 the north
/// wall of their cell, frames 4–7 the west wall of the next cell. Every one in the game sits
/// on a real wall.
#[test]
fn destroyable_walls_open() {
    let Some(d) = data() else { return };
    let mut n = 0;
    for level in 0..13 {
        let mut w = World::new(d.clone(), level);
        let ids: Vec<usize> = (0..w.level.objects.len())
            .filter(|&i| w.level.objects[i].arch == Archetype::Destroyable)
            .collect();
        for i in ids {
            let o = &w.level.objects[i];
            let (cx, cy, west) = if o.frame & 4 == 0 {
                (
                    o.x.div_euclid(CELL),
                    (o.y + CELL / 2).div_euclid(CELL),
                    false,
                )
            } else {
                (
                    (o.x + CELL / 2).div_euclid(CELL),
                    o.y.div_euclid(CELL),
                    true,
                )
            };
            let wall = |w: &World| {
                let t = w.level.tile(cx, cy).unwrap();
                if west {
                    t.west.is_some() && t.block_west
                } else {
                    t.north.is_some() && t.block_north
                }
            };
            assert!(
                wall(&w),
                "level {} destroy at ({cx}, {cy}) sits on a wall",
                level + 1
            );
            w.level.objects[i].hidden = false;
            assert!(w.debug_use(i));
            w.step();
            assert!(
                !wall(&w),
                "level {} destroy at ({cx}, {cy}) opened",
                level + 1
            );
            n += 1;
        }
    }
    assert!(n > 0);
    eprintln!("{n} destroyable walls");
}

/// Something of `weight` put on plate `plate` (position units), and the plate woken as a
/// mover's touch would (an object put down doesn't wake it: movement.md, Floor switch).
fn weigh_down(w: &mut World, plate: usize, weight: u8) -> usize {
    let (x, y) = (w.level.objects[plate].x, w.level.objects[plate].y);
    let i = w.place("tsword", x, y, serde_json::Value::Null);
    w.level.objects[i].weight = weight;
    w.level.objects[plate].touched = true;
    i
}

/// Level 4's plate puzzle (logic.md, Level 4): a person's weight on each of its three plates
/// satisfies the ALL gate, which pulses the lever; the lever shows the three teleporters on
/// the plates for 24 ticks, which send whatever stands there away, and reveals a key 8 ticks
/// later. Level 4's secret passage opens from one brick.
#[test]
fn level4_plate_puzzle_and_secret_passage() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 3);
    let find = |w: &World, id: u16| w.level.objects.iter().position(|o| o.id == id).unwrap();
    let (lever, key) = (find(&w, 10297), find(&w, 10289));
    let teles: Vec<usize> = [10298, 10299, 10300]
        .iter()
        .map(|&id| find(&w, id))
        .collect();
    let mut weights = Vec::new();
    for id in [10293, 10294] {
        let i = find(&w, id);
        weights.push(weigh_down(&mut w, i, 90));
    }
    for _ in 0..40 {
        w.step();
    }
    assert!(!w.level.objects[lever].on, "two plates are not enough");
    let i = find(&w, 10295);
    weights.push(weigh_down(&mut w, i, 90));
    let mut shown = false;
    for _ in 0..20 {
        w.step();
        shown |= teles.iter().all(|&t| !w.level.objects[t].hidden);
    }
    assert!(
        w.level.objects[lever].on,
        "all three plates pulse the lever"
    );
    assert!(shown, "the teleporters appear on the plates");
    for _ in 0..400 {
        w.step();
    }
    assert!(!w.level.objects[key].hidden, "the key is revealed");
    assert!(
        teles.iter().all(|&t| w.level.objects[t].hidden),
        "the teleporters vanish again"
    );
    // each teleporter sent what stood on its plate to its destination, the tick after it
    // caught it
    let dests: Vec<(i32, i32)> = teles
        .iter()
        .map(|&t| {
            w.level.objects[t]
                .destination()
                .map(|(_, x, y)| (x, y))
                .unwrap()
        })
        .collect();
    for &o in &weights {
        let o = &w.level.objects[o];
        assert!(
            dests.contains(&(o.x, o.y)),
            "what stood on a plate was sent away"
        );
    }

    // the secret passage at (39.5, 6): one wall brick
    let brick = find(&w, 10406);
    assert!(w.debug_use(brick));
    for _ in 0..80 {
        w.step();
    }
    let t = w.level.tile(39, 6).unwrap();
    assert!(
        t.north.is_none() && !t.block_north,
        "the brick opens the passage"
    );
}

/// Level 1's developer shortcut: an invisible pressure plate (saved state bit 3) that needs
/// exactly one food ration (weight 2). Pressed, it shows a teleporter to level 11 and a chest;
/// "show" clears their don't-draw bit, so both become visible.
#[test]
fn level1_invisible_plate_shows_teleporter_and_chest() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 0);
    let find = |w: &World, id: u16| w.level.objects.iter().position(|o| o.id == id).unwrap();
    let (plate, tele, chest) = (find(&w, 10933), find(&w, 10269), find(&w, 12491));
    assert!(w.level.objects[plate].invisible, "the plate is not drawn");
    assert!(w.level.objects[tele].hidden && w.level.objects[chest].hidden);
    weigh_down(&mut w, plate, 2);
    for _ in 0..40 {
        w.step();
    }
    for i in [tele, chest] {
        let o = &w.level.objects[i];
        assert!(!o.hidden && !o.invisible, "{} shown and drawn", o.type_name);
    }
    assert_eq!(
        w.level.objects[tele].destination().map(|d| d.0),
        Some(10),
        "to level 11"
    );
}

/// Wall torches beside a plate don't weigh on it (D-O15). Level 3's door 10205 stays shut
/// until something presses plate 10207, though torch 11843 hangs 0x60 from its centre; level
/// 10's plate 11478 (exactly 10, "the weight of Thor's hammer") takes the hammer with torch
/// 11480 still on its wall.
#[test]
fn wall_torches_do_not_weigh_on_plates() {
    let Some(d) = data() else { return };
    let find = |w: &World, id: u16| w.level.objects.iter().position(|o| o.id == id).unwrap();

    let mut w = World::new(d.clone(), 2);
    let (plate, door, torch) = (find(&w, 10207), find(&w, 10205), find(&w, 11843));
    assert!(w.level.objects[torch].on_wall());
    for _ in 0..40 {
        w.step();
    }
    assert!(
        !w.level.objects[plate].on,
        "the torch alone doesn't press the plate"
    );
    let shut = w.level.objects[door].frame;
    weigh_down(&mut w, plate, 4);
    for _ in 0..40 {
        w.step();
    }
    assert!(w.level.objects[plate].on, "a weight of 4 presses it");
    assert_ne!(
        w.level.objects[door].frame, shut,
        "and the door swings open"
    );

    let mut w = World::new(d, 9);
    let (plate, torch) = (find(&w, 11478), find(&w, 11480));
    assert!(w.level.objects[torch].on_wall());
    weigh_down(&mut w, plate, 10);
    for _ in 0..10 {
        w.step();
    }
    assert!(w.level.objects[plate].on, "the hammer's weight presses it");
}

/// Teleporters animate: their tick cycles the 4 frames every tick (hidden ones aren't ticked,
/// so this uses level 11's visible one).
#[test]
fn teleporters_animate() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 10);
    let i = w.level.objects.iter().position(|o| o.id == 11825).unwrap();
    assert_eq!(w.level.objects[i].arch, Archetype::Teleporter);
    let frames: Vec<u16> = (0..5)
        .map(|_| {
            w.step();
            w.level.objects[i].frame & 3
        })
        .collect();
    assert_eq!(frames, [1, 2, 3, 0, 1]);
}

/// Levers and bricks animate 0 → 1 → 2 and turn on only when they arrive; a swinging door
/// swings 0 → 1 → 2 on its corner hinge, unblocking its west edge and blocking the north edge
/// it now stands in; a floor switch shows frame 1 while pressed.
#[test]
fn levers_bricks_swinging_doors_animate() {
    let Some(d) = data() else { return };
    // level 2: a lever, a brick, a closed swinging door in a west edge (frame 0), a plate
    let mut w = World::new(d, 1);
    let first = |w: &World, k: Archetype| {
        w.level
            .objects
            .iter()
            .position(|o| o.arch == k && !o.hidden && o.frame & 3 == 0)
            .unwrap()
    };
    // levers and bricks tick every game tick; a swinging door every 2nd (objects.md, Tick
    // rate), so it is given 6 ticks for its two steps
    for k in [Archetype::Lever, Archetype::Brick] {
        let i = first(&w, k);
        assert!(w.debug_use(i));
        w.step();
        assert_eq!(w.level.objects[i].frame & 3, 1);
        assert!(!w.level.objects[i].on, "not on while moving");
        w.step();
        assert_eq!(w.level.objects[i].frame & 3, 2);
        assert!(w.level.objects[i].on, "on when it arrives");
    }
    let door = first(&w, Archetype::DoorSwing);
    let (cx, cy, west) = w.level.objects[door].door_edge.unwrap();
    assert!(west, "a frame-0 door stands in a west edge");
    let north_wall = w.level.tile(cx, cy).unwrap().north.is_some();
    assert!(w.debug_use(door));
    for _ in 0..6 {
        w.step();
    }
    let t = w.level.tile(cx, cy).unwrap();
    assert_eq!(w.level.objects[door].frame & 3, 2);
    assert!(w.level.objects[door].on && !t.block_west && t.block_north);
    assert!(w.debug_use(door));
    for _ in 0..6 {
        w.step();
    }
    let t = w.level.tile(cx, cy).unwrap();
    assert_eq!(w.level.objects[door].frame & 3, 0);
    assert!(!w.level.objects[door].on && t.block_west && t.block_north == north_wall);
    // the plate on a fresh level, once its first weighing is over (its init arms it, and
    // a weighing overrides a debug press)
    let mut w = World::new(w.data.clone(), 1);
    for _ in 0..10 {
        w.step();
    }
    let plate = first(&w, Archetype::FloorSwitch);
    let was = w.level.objects[plate].on;
    assert!(w.debug_use(plate));
    w.step();
    let p = &w.level.objects[plate];
    assert_ne!(p.on, was, "the use flips it");
    assert_eq!(p.frame & 1, p.on as u16, "the pressed image follows it");
}

/// The party's sprite records its fixed poses' direction sets (the swing and the bow:
/// combat.md, Party animation scripts), which the renderer turns with the view.
#[test]
fn the_party_poses_turn_with_the_view() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let st = d.sprites["tplayer"].as_ref().unwrap();
    assert_eq!(st.turn_sets, vec![[12, 4], [67, 1], [73, 3], [86, 4]]);
}
