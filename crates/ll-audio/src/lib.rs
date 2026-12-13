//! Sound playback over kira (sound.md "Bake", design.md "Sound"): the bake's
//! `audio/audio.json` effects, decoded into memory at start, and its music, streamed from
//! disk. The engine plays clips and streams only; everything was rendered at bake time.
//!
//! An effect entry may share another's file at its own `rate` (Amiga pitch variants); a
//! request may also name a pitch slot of the source (`pitch_rates`), which overrides the
//! entry's rate. Kira resamples (its own interpolation: smooth, not Paula's stepped output).
//!
//! Effects and music play on two sub-tracks, whose volumes are the settings' (0..=1, mapped
//! to decibels). With no audio device, `Audio::open` fails and the game runs silent.

use anyhow::{Context, Result};
use kira::sound::FromFileError;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Panning, Tween};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `audio/audio.json`.
#[derive(Debug, Deserialize)]
pub struct Index {
    #[serde(default)]
    pub music: Vec<MusicEntry>,
    #[serde(default)]
    pub effects: Vec<EffectEntry>,
    /// The source's pitch slots, in Hz.
    #[serde(default)]
    pub pitch_rates: Vec<u32>,
}

#[derive(Debug, Deserialize)]
pub struct MusicEntry {
    pub id: String,
    pub file: String,
    pub rate: u32,
    /// Where a loop jumps back to, in frames.
    pub loop_start: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct EffectEntry {
    /// The game's effect id, decimal (`"00"`..).
    pub id: String,
    pub file: String,
    /// The rate the entry plays at (a variant replays another's file at its own).
    pub rate: u32,
}

impl Index {
    pub fn load(dir: &Path) -> Result<Index> {
        let p = dir.join("audio.json");
        let text = std::fs::read_to_string(&p).with_context(|| format!("{}", p.display()))?;
        serde_json::from_str(&text).with_context(|| format!("{}", p.display()))
    }
}

/// One loaded effect: the decoded file and the rate this id plays it at.
struct Effect {
    data: StaticSoundData,
    rate: u32,
}

/// Where and how loud an effect plays: `pan` −1 (left) ..= 1 (right), `gain` 0..=1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub pan: f32,
    pub gain: f32,
}

impl Placement {
    pub const CENTRE: Placement = Placement {
        pan: 0.0,
        gain: 1.0,
    };
}

/// The fade at the game's start (retail fades the title tune to 0, sound.md "Start").
const MUSIC_FADE: Duration = Duration::from_millis(1500);

pub struct Audio {
    /// Kept alive: dropping it closes the device.
    _manager: AudioManager<DefaultBackend>,
    effects_track: TrackHandle,
    music_track: TrackHandle,
    effects: HashMap<u8, Effect>,
    music: HashMap<String, (PathBuf, Option<f64>)>,
    pitch_rates: Vec<u32>,
    playing: Option<(String, StreamingSoundHandle<FromFileError>)>,
}

impl Audio {
    /// Open the default audio device and load the bake's sounds from `dir` (`audio/`).
    pub fn open(dir: &Path) -> Result<Audio> {
        let index = Index::load(dir)?;
        let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
            .context("opening the audio device")?;
        let effects_track = manager.add_sub_track(TrackBuilder::new())?;
        let music_track = manager.add_sub_track(TrackBuilder::new())?;
        // each file decoded once, shared by the ids that play it
        let mut files: HashMap<&str, StaticSoundData> = HashMap::new();
        let mut effects = HashMap::new();
        for e in &index.effects {
            let Ok(id) = e.id.parse::<u8>() else { continue };
            let data = match files.get(e.file.as_str()) {
                Some(d) => d.clone(),
                None => {
                    let p = dir.join(&e.file);
                    let d = StaticSoundData::from_file(&p)
                        .with_context(|| format!("decoding {}", p.display()))?;
                    files.insert(&e.file, d.clone());
                    d
                }
            };
            effects.insert(id, Effect { data, rate: e.rate });
        }
        let music = index
            .music
            .iter()
            .map(|m| {
                let start = m.loop_start.map(|f| f as f64 / m.rate.max(1) as f64);
                (m.id.clone(), (dir.join(&m.file), start))
            })
            .collect();
        Ok(Audio {
            _manager: manager,
            effects_track,
            music_track,
            effects,
            music,
            pitch_rates: index.pitch_rates,
            playing: None,
        })
    }

    /// Does the bake have effect `id`?
    pub fn has_effect(&self, id: u8) -> bool {
        self.effects.contains_key(&id)
    }

    /// Play effect `id`, at pitch slot `slot` if given; an id the bake lacks plays nothing.
    pub fn play_effect(&mut self, id: u8, slot: Option<u8>, at: Placement) {
        let Some(e) = self.effects.get(&id) else {
            return;
        };
        let rate = slot
            .and_then(|s| self.pitch_rates.get(s as usize).copied())
            .unwrap_or(e.rate);
        let speed = rate as f64 / e.data.sample_rate.max(1) as f64;
        let data = e
            .data
            .playback_rate(speed)
            .panning(Panning(at.pan.clamp(-1.0, 1.0)))
            .volume(decibels(at.gain));
        // a full mixer just drops the sound
        let _ = self.effects_track.play(data);
    }

    /// Start music `id` (looping from its loop start) unless it is already playing.
    pub fn play_music(&mut self, id: &str) -> Result<()> {
        if self.playing.as_ref().is_some_and(|(p, _)| p == id) {
            return Ok(());
        }
        self.stop_music();
        let Some((path, start)) = self.music.get(id) else {
            return Ok(());
        };
        let mut data = StreamingSoundData::from_file(path)
            .with_context(|| format!("opening {}", path.display()))?;
        if let Some(s) = *start {
            data = data.loop_region(s..);
        }
        let h = self.music_track.play(data)?;
        self.playing = Some((id.to_string(), h));
        Ok(())
    }

    /// Fade the music out and stop it.
    pub fn stop_music(&mut self) {
        if let Some((_, mut h)) = self.playing.take() {
            h.stop(Tween {
                duration: MUSIC_FADE,
                ..Default::default()
            });
        }
    }

    /// The music playing, if any.
    pub fn music_playing(&self) -> Option<&str> {
        self.playing.as_ref().map(|(id, _)| id.as_str())
    }

    /// The settings' volumes, 0..=1 each.
    pub fn set_volumes(&mut self, music: f32, effects: f32) {
        let t = Tween {
            duration: Duration::from_millis(50),
            ..Default::default()
        };
        self.music_track.set_volume(decibels(music), t);
        self.effects_track.set_volume(decibels(effects), t);
    }
}

/// A linear gain 0..=1 as decibels (0 → silence).
pub fn decibels(gain: f32) -> Decibels {
    if gain <= 0.001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * gain.min(1.0).log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_map_to_decibels() {
        assert_eq!(decibels(1.0), Decibels::IDENTITY);
        assert_eq!(decibels(0.0), Decibels::SILENCE);
        assert!((decibels(0.5).0 + 6.02).abs() < 0.01);
    }

    /// Both bakes' indexes parse and every file decodes to the length the index gives
    /// (skipped unbaked). Symphonia refused flacenc's STREAMINFO before the bake fixed it.
    #[test]
    fn baked_files_decode() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/baked");
        for game in ["shadowlands", "shadoworlds"] {
            let dir = root.join(game).join("audio");
            if !dir.exists() {
                eprintln!("skipping: no {game} bake");
                continue;
            }
            let text = std::fs::read_to_string(dir.join("audio.json")).unwrap();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap();
            let i = Index::load(&dir).unwrap();
            assert!(!i.effects.is_empty());
            for e in v["effects"]
                .as_array()
                .unwrap()
                .iter()
                .chain(v["music"].as_array().unwrap())
            {
                let file = e["file"].as_str().unwrap();
                let d = StaticSoundData::from_file(dir.join(file))
                    .unwrap_or_else(|x| panic!("{game} {file}: {x:?}"));
                assert_eq!(
                    d.num_frames() as u64,
                    e["frames"].as_u64().unwrap(),
                    "{file}"
                );
            }
        }
    }
}
