//! Gates and events against the retail timing and loss rules (docs/logic.md, Timing and loss
//! rules; interaction.md, Wall-mounted inputs), over the Shadowlands bake. Departures cite
//! their deviations.md IDs.

use ll_sim::{World, data::GameData};
use std::sync::Arc;

mod common;
use common::{by_id, data as data_of};

fn data() -> Option<Arc<GameData>> {
    data_of(ll_sim::Game::Shadowlands)
}

/// Steps until the object's frame first changes; returns the step count (None within `max`).
fn steps_until_moves(w: &mut World, i: usize, max: u32) -> Option<u32> {
    let f0 = w.level.objects[i].frame;
    (1..=max).find(|_| {
        w.step();
        w.level.objects[i].frame != f0
    })
}

/// A lever pulled in tick 0 is on at tick 2, its gate fires in that tick's gate pass, and an
/// event with delay D runs on the (D+1)-th event pass after (logic.md: `subq.w #1; bcc`).
/// The event sets the door's request, which its next tick acts on: a door ticks every 3rd
/// game tick (objects.md, Tick rate; ours on ticks divisible by 3, retail's phase is the
/// record's countdown). So a delay-0 door, requested in tick 3, moves at tick 6, and a gate
/// delay byte of 1 (8 ticks), run 8·1 + 1 passes after firing (tick 11), at tick 12.
#[test]
fn event_runs_on_the_d_plus_first_pass() {
    let Some(d) = data() else { return };
    // level 2: lever 11083 → on door 10075, delay 0; lever 10037 → on door 11074, delay 8
    for (lever, door, moves_at) in [(11083, 10075, 6), (10037, 11074, 12)] {
        let mut w = World::new(d.clone(), 1);
        let (l, dr) = (by_id(&w, lever), by_id(&w, door));
        assert!(w.debug_use(l));
        assert_eq!(
            steps_until_moves(&mut w, dr, 40),
            Some(moves_at),
            "door {door}"
        );
    }
}

/// A released revert-on-release gate applies its inverse from the first pass: level 9's
/// gate 5 turns its door off while its light sensors see light (doors that stand open in
/// the dark; here the level's torches light them), so with every light out its door opens
/// at once, as retail's flood opens it
/// (D-G4: applied once, not every pass). (Level 4's gate 28 works the same way, but a
/// wandering fire creature, `tfireman` 12290, lights its sensors now and then.)
#[test]
fn released_gate_applies_its_inverse_at_start() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 8);
    let g = &w.level.gates[5];
    assert!(g.def.revert_on_release && g.def.action_code & 0xf == 5);
    let door = g.def.target.unwrap();
    let sensors: Vec<usize> = g.def.inputs.iter().filter_map(|i| i.object).collect();
    assert!(!w.level.objects[door].on, "starts closed");
    // the level's torches light these sensors: put every light out, so only the gate
    // rule decides
    for o in &mut w.level.objects {
        o.lit = false;
    }
    for _ in 0..10 {
        w.step();
    }
    assert!(
        sensors.iter().all(|&i| !w.level.objects[i].on),
        "the sensors are dark"
    );
    assert!(
        w.level.objects[door].on,
        "opened by the released gate's inverse"
    );
    // once: the queue doesn't fill with re-queued inverses (D-G4)
    assert!(
        w.level.events.len() < 5,
        "{} events pending",
        w.level.events.len()
    );
}

/// Self-reset (`$2B46`): the first signal after an input turns on queues a toggle on itself
/// after its entry's delay word, in raw ticks. Level 6's gate 24 levers spring back.
#[test]
fn self_reset_levers_spring_back() {
    let Some(d) = data() else { return };
    let w0 = World::new(d, 5);
    let gate = &w0.level.gates[24];
    for inp in &gate.def.inputs {
        let mut w = World::new(w0.data.clone(), 5);
        let (l, delay) = (inp.object.unwrap(), inp.reset_delay as u32);
        assert!(delay > 0);
        assert!(w.debug_use(l));
        // on at tick 2, where the toggle is queued during the object tick, so that tick's own
        // event pass already counts: it runs on pass 2 + delay, and the next tick the lever
        // starts back (frame 3: no longer on)
        let on_ticks: Vec<bool> = (1..=delay + 6)
            .map(|_| {
                w.step();
                w.level.objects[l].on
            })
            .collect();
        let first_on = on_ticks.iter().position(|&o| o).unwrap() as u32 + 1;
        let last_on = on_ticks.iter().rposition(|&o| o).unwrap() as u32 + 1;
        assert_eq!(first_on, 2);
        assert_eq!(
            last_on,
            delay + 2,
            "lever {} (delay {delay})",
            w.level.objects[l].id
        );
        assert!(!on_ticks.last().unwrap(), "stays off");
    }
}

/// When its animation stops, a door re-arms the gate that targets it if that gate has no
/// trailer (interaction.md): closed by hand while its lever stays on, it is opened again.
#[test]
fn door_rearms_its_gate() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 1);
    let (l, dr) = (by_id(&w, 11083), by_id(&w, 10075));
    assert!(w.debug_use(l));
    for _ in 0..10 {
        w.step();
    }
    assert!(w.level.objects[dr].on);
    assert!(w.debug_use(dr));
    let mut closed = false;
    for _ in 0..20 {
        w.step();
        closed |= !w.level.objects[dr].on && w.level.objects[dr].frame & 3 == 0;
    }
    assert!(closed, "the door closed");
    assert!(w.level.objects[dr].on, "re-armed gate opened it again");
}

/// A level left keeps its state and its pending events, frozen until it is entered again
/// (party.md, Level persistence; D-G2: events are never dropped at a level change).
#[test]
fn levels_persist_with_frozen_events() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 1);
    // an open door stays open
    let (l, dr) = (by_id(&w, 11083), by_id(&w, 10075));
    w.debug_use(l);
    for _ in 0..10 {
        w.step();
    }
    assert!(w.level.objects[dr].on);
    // lever 10037's delayed event is pending when the party leaves
    let (l2, dr2) = (by_id(&w, 10037), by_id(&w, 11074));
    w.debug_use(l2);
    for _ in 0..4 {
        w.step();
    }
    assert!(!w.level.events.is_empty());
    w.enter_level(2);
    for _ in 0..50 {
        w.step();
    }
    w.enter_level(1);
    assert!(w.level.objects[dr].on, "state kept");
    assert_eq!(w.level.objects[dr2].frame & 3, 0, "frozen while away");
    // fired at tick 2 with 8 passes to skip; ticks 3-4 skipped 2 before leaving, so 6 more
    // are skipped after the return, the 7th runs it and the door moves the tick after
    let n = steps_until_moves(&mut w, dr2, 20).unwrap();
    assert_eq!(n, 12 - 4, "resumes where it stopped");
}

/// The inspect text names a target's gate, its action and inputs, and its pending events.
#[test]
fn describe_shows_wiring_and_pending_events() {
    let Some(d) = data() else { return };
    let mut w = World::new(d, 1);
    let (l, dr) = (by_id(&w, 10037), by_id(&w, 11074));
    let text = w.describe(dr).join("\n");
    assert!(text.contains("GATE 7 ON FROM 10037"), "{text}");
    assert!(text.contains("DELAY 8"), "{text}");
    w.debug_use(l);
    for _ in 0..3 {
        w.step();
    }
    let text = w.describe(dr).join("\n");
    assert!(text.contains("PENDING ON IN"), "{text}");
    assert!(
        w.describe(l)
            .join("\n")
            .contains("INPUT OF GATE 7: ON 11074")
    );
}

/// A light sensor (`tlswitch`) is on while the cell it faces is lit (interaction.md): level
/// 2's sensor 10055 comes on in the wizard's light and its gates act on their targets; in
/// the dark it goes off again.
#[test]
fn light_sensor_follows_the_light() {
    let Some(mut w) = common::wizard_on(1, 51.5, 9.5) else {
        return;
    };
    let s = by_id(&w, 10055);
    w.step();
    assert!(w.level.objects[s].on, "on in the wizard's light");
    let targets: Vec<usize> = w.level.objects[s]
        .outputs
        .iter()
        .filter_map(|&g| w.level.gates[g].def.target)
        .collect();
    assert!(!targets.is_empty());
    let before: Vec<(bool, u16)> = targets
        .iter()
        .map(|&t| (w.level.objects[t].on, w.level.objects[t].frame))
        .collect();
    for _ in 0..40 {
        w.step();
    }
    let after: Vec<(bool, u16)> = targets
        .iter()
        .map(|&t| (w.level.objects[t].on, w.level.objects[t].frame))
        .collect();
    assert_ne!(before, after, "its gates acted on {targets:?}");
    // the wizard leaves: dark, off
    let (x, y) = w.free_spot_near(30 * 256, 30 * 256).unwrap();
    let l = w.level.index;
    w.move_member_to(0, l, x, y);
    w.step();
    w.step();
    assert!(!w.level.objects[s].on, "off in the dark");
}

/// The user's case: a lit torch dropped in front of light sensor 10055 keeps it on with
/// nobody there (the wizard's own light switched off, and the wizard gone afterwards).
#[test]
fn a_dropped_torch_works_a_light_sensor() {
    let Some(mut w) = common::wizard_on(1, 51.5, 9.5) else {
        return;
    };
    w.party[0].powers.light = false;
    let s = by_id(&w, 10055);
    let torch = (0..ll_sim::items::SLOTS)
        .find(|&k| {
            w.slot(0, k)
                .is_some_and(|i| w.level.objects[i].type_name == "ttorch")
        })
        .expect("the kit's torch");
    w.move_slot(0, torch, ll_sim::items::HAND);
    assert!(w.toggle_torch(0), "lit");
    w.step();
    assert!(w.level.objects[s].on, "on in the carried torch's light");
    assert!(w.drop_slot(0, ll_sim::items::HAND));
    let (x, y) = w.free_spot_near(30 * 256, 30 * 256).unwrap();
    let l = w.level.index;
    w.move_member_to(0, l, x, y);
    for _ in 0..5 {
        w.step();
    }
    assert!(
        w.level.objects[s].on,
        "still on in the dropped torch's light"
    );
}
