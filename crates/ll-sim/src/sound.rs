//! Sound requests (sound.md "Effects in play"): as things happen, the world records the
//! effects retail would play; the front end drains them after each tick (`World::sounds`)
//! and plays them.
//!
//! The engine names events (`Sound`); each game's rules map them to its effect ids
//! (`rules/<game>.toml`, `[sounds]`), and monsters carry their own ids (module `+0x38..3B`,
//! `Behaviour::sounds`). An id indexes the bake's `audio/audio.json` effects; an id the bake
//! doesn't have (Shadoworlds' masked samples) plays nothing.
//!
//! Where we leave retail (design.md "Sound"): every request plays. Retail's two channel
//! pairs (a third effect is lost), its door repeat filter and its frame-counted repeat
//! test are not modelled. The settling mute after a level entry is (`World::enter_level`).

use crate::World;
use serde::{Deserialize, Serialize};

/// The most cues kept for a front end that doesn't take them.
const MAX_PENDING: usize = 256;

/// An event that makes a sound. Monster sounds take their id from the monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sound {
    /// The leader's walk script event 3, while footsteps are on (key F).
    Footstep,
    /// A party melee hit with an item in the hand.
    MeleeHit,
    /// A party melee hit bare-handed.
    MeleeHitBare,
    /// A party melee blow that found nothing or missed.
    MeleeMiss,
    Throw,
    /// A thrown item comes down.
    ThrownLands,
    Drink,
    Eat,
    /// A member walks into an exit.
    ExitStep,
    LevelUp,
    /// A destroyable wall opens.
    WallRemoved,
    /// A gate shows an item or a wall object.
    GateShow,
    /// A swinging door (`tdoor`) starts to move.
    DoorSwing,
    /// A sliding door or portcullis starts to move.
    DoorSlide,
    Lever,
    /// A pushed brick (`tbrick`) starts to move.
    Brick,
    /// A floor plate is pressed.
    Plate,
    LockOpens,
    CoinAccepted,
    /// A teleporter sends something.
    Teleport,
    /// A member falls into a pit.
    PitFall,
    /// A pit moves an object.
    PitMove,
    FireballImpact,
    LightningStrike,
    WaterballImpact,
    MonsterBlow,
    MonsterAlert,
    MonsterHurt,
    MonsterDeath,
    /// A gun shot (Shadoworlds: its effect, pitch slot and delay come from the gun table,
    /// `Guns::shot_sound`).
    GunShot,
    /// An area projectile bursts (Shadoworlds `tflame1`, `tlaser1`, `tgrenade`).
    ShotBurst,
    /// A stasis pod hatches (Shadoworlds `teggs`).
    PodHatch,
    /// A character typed on a terminal (Shadoworlds' message box, `$2C14`; the front end).
    TypeKey,
}

/// A game's effect for an event: `[]` is silent, `[id]` plays at the sample's own rate,
/// `[id, slot]` at the game's pitch slot (`audio.json` `pitch_rates`). A list rather than a
/// table, so a game inheriting another's rules can silence an event.
pub type SoundRef = Vec<u8>;

/// One effect requested this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    /// What made it (for logs and tests).
    pub sound: Sound,
    /// The game's effect id (`audio.json` effect `id`, as a number).
    pub effect: u8,
    /// A pitch slot overriding the effect's own rate.
    pub slot: Option<u8>,
    /// Where it happened, in level units, and on which level.
    pub at: (i32, i32),
    pub level: usize,
    /// The tick that asked for it.
    pub tick: u64,
}

impl World {
    /// Request the game's effect for `sound` at `at` on the current level.
    pub(crate) fn sound(&mut self, sound: Sound, at: (i32, i32)) {
        let level = self.level.index;
        self.sound_on(sound, at, level);
    }

    /// Request the game's effect for `sound` at `at` on the current level, for the front end's
    /// own scenes (the outro).
    pub fn play_sound(&mut self, sound: Sound, at: (i32, i32)) {
        self.sound(sound, at);
    }

    /// Request the game's effect for `sound` at `at` on `level`.
    pub(crate) fn sound_on(&mut self, sound: Sound, at: (i32, i32), level: usize) {
        let Some(r) = self.rules.rules().sounds.get(&sound) else {
            return;
        };
        let Some(&effect) = r.first() else {
            return;
        };
        let slot = r.get(1).copied();
        self.cue(Cue {
            sound,
            effect,
            slot,
            at,
            level,
            tick: self.tick,
        });
    }

    /// Request the game's effect for `sound` at member `m`, on its level.
    pub(crate) fn member_sound(&mut self, m: usize, sound: Sound) {
        let mb = &self.party[m];
        let (at, level) = ((mb.body.x, mb.body.y), mb.level);
        self.sound_on(sound, at, level);
    }

    /// Request the sound of object `i`'s own action (`Behaviour::sound`), at the object.
    pub(crate) fn object_sound(&mut self, i: usize) {
        let o = &self.level.objects[i];
        if let Some(snd) = o.beh.sound {
            let at = (o.x, o.y);
            self.sound(snd, at);
        }
    }

    /// Request effect `effect` (a monster's own id; `$FF` = none) at `at`.
    pub(crate) fn sound_effect(&mut self, sound: Sound, effect: Option<u8>, at: (i32, i32)) {
        let Some(effect) = effect.filter(|&e| e != 0xFF) else {
            return;
        };
        let level = self.level.index;
        self.cue(Cue {
            sound,
            effect,
            slot: None,
            at,
            level,
            tick: self.tick,
        });
    }

    pub(crate) fn cue(&mut self, c: Cue) {
        // the settling mute after a level entry (`sfx_mute`, sound.md)
        if self.sound_mute > 0 {
            return;
        }
        // one effect once per tick: a teleporter sending the whole party asks once per
        // member (sound.md, Teleporter); retail's copies only add 2-3 dB on its channel pairs
        if self
            .sounds
            .iter()
            .any(|s| s.tick == c.tick && s.effect == c.effect && s.slot == c.slot)
        {
            return;
        }
        // nobody listening (a headless run, the editor): keep only the latest
        if self.sounds.len() >= MAX_PENDING {
            self.sounds.remove(0);
        }
        self.sounds.push(c);
    }

    /// The effects requested since the last call, oldest first.
    pub fn take_sounds(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.sounds)
    }
}
