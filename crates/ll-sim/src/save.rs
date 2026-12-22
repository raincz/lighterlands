//! Saved games: the whole world state, exactly, so a loaded game plays on as the saved one
//! would have (engine.md, Saved games). Retail packs a save its own way and loses state on
//! the way (party.md, Levels, saving, the end; Level persistence); we copy none of that.
//!
//! A save is two lines of JSON: the first a `SaveMeta`, enough for a list of saves to show
//! without reading the rest, the second the state. No files here: the front end gives and
//! takes the bytes, and the time of saving (`SaveMeta::saved_at`), since the simulation has
//! no clock.
//!
//! What isn't saved, and what a load makes of it:
//! - the bake (`World::data`): the caller's, checked against the save's game and bake format;
//! - the rules (`World::rules`): rebuilt for the game, so a front end's overrides of them
//!   (ITEM PASSING REACH) are its own to apply again;
//! - the effects and hits not yet taken (`World::take_sounds`, `World::take_marks`):
//!   dropped.
//!
//! Everything else is saved as it is, every level visited included: the current one, the
//! ones left (`World::stored`) and every object's fields, its behaviour (`Object::beh`) too,
//! which isn't always its type's (the party's bodies). `World::pathfinding` and
//! `World::footsteps` are saved as well, though they are the front end's settings, which it
//! sets again after a load as after a new game.

use crate::data::GameData;
use crate::party::Member;
use crate::rules::game_rules;
use crate::world::{Level, World};
use crate::{Game, Rng};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The save format this build writes. Saves of this format and older ones load; a newer
/// one (a later build's) is refused. So a field added to a saved type takes
/// `#[serde(default)]` (an older save loads with it empty), and a change of a field's shape
/// bumps the format and converts older saves on load.
pub const SAVE_FORMAT: u32 = 1;

/// What a save says about itself: its first line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    /// The save format (`SAVE_FORMAT` when written by this build).
    pub format: u32,
    /// The game (`Game::id`).
    pub game: String,
    /// The format of the bake the game was played on (`GameData::format`), for the record:
    /// another bake loads (the save holds every visited level whole; levels not yet visited
    /// come from the bake in use).
    pub bake_format: u32,
    /// The name the player gave it.
    pub name: String,
    /// The level the game shows (the leader's), 1-based as the game numbers them.
    pub level: usize,
    /// Game ticks played (`World::tick`).
    pub tick: u64,
    /// The members' names, in party order.
    pub party: Vec<String>,
    /// A wizard is in the party (`World::wizard_party`): wizard mode, not a party game.
    pub wizard: bool,
    /// When it was saved: Unix seconds, as the front end gave them.
    pub saved_at: u64,
}

impl SaveMeta {
    /// Can it be loaded on `data`? It must be of this game and of this build's save format or
    /// an older one (`SAVE_FORMAT`); the error says which isn't so.
    pub fn check(&self, data: &GameData) -> Result<()> {
        ensure!(
            self.format <= SAVE_FORMAT,
            "save {:?} is from a newer version (save format {}, this build reads up to \
             {SAVE_FORMAT})",
            self.name,
            self.format
        );
        ensure!(
            Game::parse(&self.game) == Some(data.game),
            "save {:?} is a {} game, not {}",
            self.name,
            self.game,
            data.game.id()
        );
        Ok(())
    }
}

/// A save's metadata from its first line, without reading the state: `bytes` may be the
/// whole save or only its first line. It reads a save of any format whose first line parses,
/// so a list can show saves it can't load (`SaveMeta::check` says whether it can).
pub fn read_save_meta(bytes: &[u8]) -> Result<SaveMeta> {
    let line = bytes.split(|&b| b == b'\n').next().unwrap_or_default();
    serde_json::from_slice(line).context("not a saved game")
}

/// The state, as it is written: borrowed from the world.
#[derive(Serialize)]
struct StateRef<'a> {
    level: &'a Level,
    /// The levels left, by index.
    stored: Vec<&'a Level>,
    party: &'a [Member],
    leader: usize,
    last_death: Option<u64>,
    tick: u64,
    rng: &'a Rng,
    uses: &'a [(usize, Option<usize>)],
    won: bool,
    released: &'a [usize],
    follow: bool,
    formation: &'a crate::formation::Formation,
    day: crate::light::DayClock,
    sound_mute: u8,
    footsteps: bool,
    pathfinding: bool,
    read: Option<usize>,
}

/// The state, as it is read: `StateRef`'s fields, owned.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    level: Level,
    stored: Vec<Level>,
    party: Vec<Member>,
    leader: usize,
    last_death: Option<u64>,
    tick: u64,
    rng: Rng,
    uses: Vec<(usize, Option<usize>)>,
    won: bool,
    released: Vec<usize>,
    follow: bool,
    formation: crate::formation::Formation,
    day: crate::light::DayClock,
    sound_mute: u8,
    footsteps: bool,
    pathfinding: bool,
    read: Option<usize>,
}

impl World {
    /// The metadata a save of this world would have, named `name`, saved at `saved_at`
    /// (Unix seconds).
    pub fn save_meta(&self, name: &str, saved_at: u64) -> SaveMeta {
        SaveMeta {
            format: SAVE_FORMAT,
            game: self.data.game.id().into(),
            bake_format: self.data.format,
            name: name.into(),
            level: self.level.index + 1,
            tick: self.tick,
            party: self.party.iter().map(|m| m.sheet.name.clone()).collect(),
            wizard: self.wizard_party(),
            saved_at,
        }
    }

    /// The game saved, named `name`, at `saved_at` (Unix seconds): the bytes of a save file,
    /// for `World::load_game`. Between ticks, as the front end runs them.
    pub fn save_game(&self, name: &str, saved_at: u64) -> Result<Vec<u8>> {
        let mut stored: Vec<&Level> = self.stored.values().collect();
        stored.sort_by_key(|l| l.index);
        let state = StateRef {
            level: &self.level,
            stored,
            party: &self.party,
            leader: self.leader,
            last_death: self.last_death,
            tick: self.tick,
            rng: &self.rng,
            uses: &self.uses,
            won: self.won,
            released: &self.released,
            follow: self.follow,
            formation: &self.formation,
            day: self.day,
            sound_mute: self.sound_mute,
            footsteps: self.footsteps,
            pathfinding: self.pathfinding,
            read: self.read,
        };
        let mut out = serde_json::to_vec(&self.save_meta(name, saved_at))?;
        out.push(b'\n');
        serde_json::to_writer(&mut out, &state)?;
        out.push(b'\n');
        Ok(out)
    }

    /// A saved game on `data`, as it was saved. Refused (with the reason) when it isn't a
    /// save, is of another save format, game or bake format (`SaveMeta::check`), or doesn't
    /// fit the bake.
    pub fn load_game(data: Arc<GameData>, bytes: &[u8]) -> Result<World> {
        let meta = read_save_meta(bytes)?;
        meta.check(&data)?;
        let Some(nl) = bytes.iter().position(|&b| b == b'\n') else {
            bail!("save {:?} has no state", meta.name);
        };
        let s: State = serde_json::from_slice(&bytes[nl + 1..])
            .with_context(|| format!("save {:?} is damaged", meta.name))?;
        let levels = data.levels.len();
        for l in std::iter::once(&s.level).chain(&s.stored) {
            ensure!(
                l.index < levels,
                "save {:?} has a level {} the game doesn't",
                meta.name,
                l.index + 1
            );
            // the grids the play indexes without checks
            let cells = (l.width.max(0) * l.height.max(0)) as usize;
            ensure!(
                l.tiles.len() == cells && (l.light.is_empty() || l.light.len() == cells),
                "save {:?} is damaged (level {}'s map)",
                meta.name,
                l.index + 1
            );
        }
        ensure!(
            s.party.iter().all(|m| m.level < levels)
                && (s.party.is_empty() || s.leader < s.party.len()),
            "save {:?} has a party that doesn't fit the game",
            meta.name
        );
        // an object's behaviour is its type's, never changed in play: taken from the bake in
        // use, so an older save gets the behaviours fixed or added since (a level visited
        // before keeps its objects' states, not their old behaviour)
        let mut s = s;
        for lvl in std::iter::once(&mut s.level).chain(s.stored.iter_mut()) {
            for o in &mut lvl.objects {
                if let Some(t) = data.types.get(&o.type_name) {
                    o.beh = t.behaviour;
                }
            }
        }
        let rules = game_rules(data.game);
        // every field named: a field added to `World` doesn't build here until it is saved
        // (`StateRef`, `State`) or made on load
        Ok(World {
            data,
            level: s.level,
            stored: s.stored.into_iter().map(|l| (l.index, l)).collect(),
            party: s.party,
            leader: s.leader,
            last_death: s.last_death,
            tick: s.tick,
            rng: s.rng,
            rules,
            uses: s.uses,
            won: s.won,
            released: s.released,
            follow: s.follow,
            formation: s.formation,
            day: s.day,
            sounds: Vec::new(),
            marks: Vec::new(),
            sound_mute: s.sound_mute,
            gun_sound: None,
            footsteps: s.footsteps,
            pathfinding: s.pathfinding,
            balance: crate::world::Balance::default(),
            fixed_ring: false,
            lamp_aiming: false,
            douse_light: false,
            danger_top: std::sync::OnceLock::new(),
            read: s.read,
        })
    }
}

/// An `Option<Option<T>>` as JSON: `null` for None, `[inner]` for Some (serde_json writes
/// both None and Some(None) as `null`, so the plain derive loses Some(None)).
pub(crate) mod opt_opt {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        v: &Option<Option<T>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|inner| [inner]).serialize(s)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Ok(Option::<[Option<T>; 1]>::deserialize(d)?.map(|[inner]| inner))
    }
}

#[cfg(test)]
mod tests {
    /// `opt_opt` keeps all three states apart.
    #[test]
    fn opt_opt_round_trip() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct R(#[serde(with = "super::opt_opt")] Option<Option<usize>>);
        for v in [None, Some(None), Some(Some(7))] {
            let j = serde_json::to_string(&R(v)).unwrap();
            assert_eq!(serde_json::from_str::<R>(&j).unwrap(), R(v), "{j}");
        }
    }
}
