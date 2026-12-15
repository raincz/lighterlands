//! The names tables (`names/<game>.toml`) against the bakes: every type they name exists
//! there as an item or a monster, and every item and monster type has a name.

use ll_sim::Game;

mod common;

#[test]
fn tables_match_the_bakes() {
    for g in Game::ALL {
        let Some(data) = common::data(g) else {
            continue;
        };
        let (items, monsters) = ll_sim::names::named_types(g);
        let kind = |t: &str| {
            data.types
                .get(t)
                .map(|d| (d.behaviour.item.is_some(), d.behaviour.monster))
        };
        for t in &items {
            assert_eq!(
                kind(t).map(|k| k.0),
                Some(true),
                "{}: {t} isn't an item",
                g.id()
            );
        }
        for t in &monsters {
            assert_eq!(
                kind(t).map(|k| k.1),
                Some(true),
                "{}: {t} isn't a monster",
                g.id()
            );
        }
        for (t, d) in &data.types {
            if d.behaviour.item.is_some() {
                assert!(
                    items.contains(&t.as_str()),
                    "{}: item {t} has no name",
                    g.id()
                );
            }
            if d.behaviour.monster {
                assert!(
                    monsters.contains(&t.as_str()),
                    "{}: monster {t} has no name",
                    g.id()
                );
            }
        }
    }
}

/// A few names as the hints show them: by the icon, a scroll with its spell, a spent one
/// (retail: plain SCROLL).
#[test]
fn names_by_state() {
    let Some(mut w) = common::kitted_wizard_in("#####\n#...#\n#####", 1.5, 1.5) else {
        return;
    };
    let at = |c: f32| (c * ll_sim::CELL as f32) as i32;
    let coin = w.place("tcoin", at(2.5), at(1.5), serde_json::json!(null));
    w.level.objects[coin].frame = 2;
    assert_eq!(w.name_of(coin).as_deref(), Some("COPPER COIN"));
    let fireball = w.place(
        "tscroll",
        at(2.5),
        at(1.5),
        serde_json::json!({"spell": 0, "charges": 50}),
    );
    assert_eq!(w.name_of(fireball).as_deref(), Some("FIREBALL SCROLL"));
    let spent = w.place(
        "tscroll",
        at(2.5),
        at(1.5),
        serde_json::json!({"spell": 0, "charges": 1}),
    );
    assert_eq!(w.name_of(spent).as_deref(), Some("SCROLL"));
    let rat = w.place("trat", at(3.5), at(1.5), serde_json::json!(null));
    assert_eq!(w.name_of(rat).as_deref(), Some("RAT"));
    let table = w.place("ttable", at(3.5), at(1.5), serde_json::json!(null));
    assert_eq!(w.name_of(table), None);
}

/// The wizard's SPAWN tools: every monster type and every item variant of both games
/// spawns, and goes by the name the picker lists for it.
#[test]
fn every_spawnable_spawns_with_its_listed_name() {
    for g in Game::ALL {
        let Some(data) = common::data(g) else {
            continue;
        };
        let mut w = ll_sim::World::new(data, 0);
        let at = 2 * ll_sim::CELL + 0x80;
        let mut all = w.spawnable_monsters();
        for t in w.spawnable_item_types() {
            all.extend(w.item_variants(&t));
        }
        assert!(all.len() > 40, "{}: {} spawnables", g.id(), all.len());
        for s in &all {
            let i = w.spawn(s, at, at);
            assert_eq!(
                w.name_of(i),
                Some(w.spawnable_name(s)),
                "{}: {}",
                g.id(),
                s.label()
            );
        }
    }
}
