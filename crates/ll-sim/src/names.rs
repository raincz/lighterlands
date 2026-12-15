//! Display names for hints (design.md, Hints): items and monsters, from each
//! game's `names/<game>.toml` (the user's to write; the file says how it is laid out).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::{Game, World};

/// A type's name: one for every state, one per inventory icon, or one per frame (where the
/// icon doesn't tell the frames apart, as Shadoworlds' pistol's).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Name {
    One(String),
    ByIcon(Vec<String>),
    ByFrame { frames: Vec<String> },
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Names {
    #[serde(default)]
    items: HashMap<String, Name>,
    #[serde(default)]
    monsters: HashMap<String, String>,
}

const SHADOWLANDS: &str = include_str!("../names/shadowlands.toml");
const SHADOWORLDS: &str = include_str!("../names/shadoworlds.toml");

fn names(game: Game) -> &'static Names {
    static SL: OnceLock<Names> = OnceLock::new();
    static SW: OnceLock<Names> = OnceLock::new();
    let (cell, text) = match game {
        Game::Shadowlands => (&SL, SHADOWLANDS),
        Game::Shadoworlds => (&SW, SHADOWORLDS),
    };
    cell.get_or_init(|| {
        toml::from_str(text).unwrap_or_else(|e| panic!("names/{}.toml: {e}", game.id()))
    })
}

/// The types game `game`'s table names: items, then monsters (for checking the table
/// against a bake).
pub fn named_types(game: Game) -> (Vec<&'static str>, Vec<&'static str>) {
    let n = names(game);
    (
        n.items.keys().map(String::as_str).collect(),
        n.monsters.keys().map(String::as_str).collect(),
    )
}

/// A type with no name in the table: its type name, without retail's leading `t`, in
/// capitals ("TSWORD" would be no better).
fn fallback(type_name: &str) -> String {
    let n = type_name.strip_prefix('t').unwrap_or(type_name);
    n.to_ascii_uppercase()
}

/// The name of a monster of type `type_name` in game `game`.
pub fn monster_name(game: Game, type_name: &str) -> String {
    names(game)
        .monsters
        .get(type_name)
        .cloned()
        .unwrap_or_else(|| fallback(type_name))
}

/// The name of an item of type `type_name` in game `game` at frame `frame`, showing
/// inventory icon `icon`; a scroll's "{spell}" becomes `spell`.
pub fn item_name(game: Game, type_name: &str, icon: usize, frame: u16, spell: &str) -> String {
    let pick = |v: &[String], k: usize| v.get(k).or(v.last()).cloned();
    let name = match names(game).items.get(type_name) {
        None => None,
        Some(Name::One(s)) => Some(s.clone()),
        Some(Name::ByIcon(v)) => pick(v, icon),
        Some(Name::ByFrame { frames }) => pick(frames, frame as usize),
    };
    match name {
        Some(n) => n.replace("{spell}", spell),
        None => fallback(type_name),
    }
}

/// How many frames the table names type `type_name` by, if it names it by frame.
pub fn named_frames(game: Game, type_name: &str) -> Option<usize> {
    match names(game).items.get(type_name)? {
        Name::ByFrame { frames } => Some(frames.len()),
        _ => None,
    }
}

impl World {
    /// The name a hint shows for object `i` on the current level: an item's (by the icon
    /// it shows; a readable scroll with its spell) or a creature's; None for anything else
    /// (furniture, doors, walls' fittings).
    pub fn name_of(&self, i: usize) -> Option<String> {
        let o = self.level.objects.get(i)?;
        if o.beh.monster {
            return Some(monster_name(self.data.game, &o.type_name));
        }
        o.item_kind()?;
        let icon = self.item_icon(i, None).unwrap_or(0);
        let spell = o
            .params
            .get("spell")
            .and_then(|v| v.as_u64())
            .and_then(|s| self.rules.rules().magic.spells.get(s as usize))
            .map_or("", |s| s.name.as_str());
        Some(item_name(
            self.data.game,
            &o.type_name,
            icon,
            o.frame,
            spell,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both tables parse, and name only types each game has (checked against the bakes in
    /// `tests/names.rs`).
    #[test]
    fn tables_parse() {
        for g in Game::ALL {
            let n = names(g);
            assert!(!n.items.is_empty() && !n.monsters.is_empty(), "{}", g.id());
        }
    }

    #[test]
    fn fallback_drops_the_t() {
        assert_eq!(fallback("tsword"), "SWORD");
        assert_eq!(fallback("shield"), "SHIELD");
    }
}
