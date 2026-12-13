//! Audio bake: everything is prerendered to FLAC, so the engine only plays clips and streams
//! (docs/sound.md). Music from tracker modules goes through a swappable renderer
//! (`--tracker`); digitised effects are stored at their own rate, losslessly.
//!
//! Output (under the bake's `audio/`):
//!   music/<id>.flac   stereo, 16-bit
//!   sfx/<id>.flac     mono, the source's bit depth and rate (aliases share a file at another rate)
//!   audio.json        every clip: file, rate, frames, loop point, provenance

use anyhow::{Context, Result, anyhow, bail};
use flacenc::component::BitRepr;
use flacenc::error::Verify;
use ll_formats::{amiga, protracker, voc};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Which tracker renders modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracker {
    /// `ll_formats::protracker::render`: linear interpolation, no Amiga output filter.
    Builtin,
}

impl Tracker {
    pub fn parse(s: &str) -> Result<Tracker> {
        match s {
            "builtin" => Ok(Tracker::Builtin),
            _ => bail!("unknown tracker {s:?} (known: builtin)"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tracker::Builtin => "builtin",
        }
    }
}

/// The audio a source offers, gathered by the game profile.
#[derive(Default)]
pub struct AudioPieces {
    /// Tracker modules by music id, with a provenance note.
    pub modules: Vec<(&'static str, String, Vec<u8>)>,
    /// Digitised effects, mono, ready to store.
    pub effects: Vec<Effect>,
    /// Effects that replay another effect's sample at another rate (no file of their own).
    pub aliases: Vec<Alias>,
    /// Rates (Hz) the source's code can pick to play any effect at another pitch.
    pub pitch_rates: Vec<u32>,
}

pub struct Effect {
    pub id: String,
    /// Signed samples within `bits`.
    pub pcm: Vec<i32>,
    pub bits: u32,
    pub rate: u32,
    pub source: String,
}

pub struct Alias {
    pub id: String,
    /// The `Effect::id` whose sample it plays.
    pub of: String,
    pub rate: u32,
    pub source: String,
}

/// The sound in an Amiga main program (either game): the music module and the sampled
/// effects. Effects the player refuses to play (Shadoworlds' leftovers) are left out.
pub fn amiga_pieces(main: &[u8], music_id: &'static str) -> AudioPieces {
    let mut a = AudioPieces::default();
    match protracker::find(main) {
        Some((o, m)) => a.modules.push((
            music_id,
            "Amiga main program".into(),
            main[o..o + m.size].to_vec(),
        )),
        None => eprintln!("warning: no music module in the Amiga main program"),
    }
    let fx = match amiga::effects(main) {
        Ok(fx) => fx,
        Err(e) => {
            eprintln!("warning: Amiga sound effects not found: {e}");
            return a;
        }
    };
    let hz = |slot: u16| (protracker::PAULA_PAL / fx.periods[slot as usize] as f64).round() as u32;
    a.pitch_rates = (0..fx.periods.len() as u16).map(hz).collect();
    for (i, s) in fx.samples.iter().enumerate() {
        if fx.disabled.contains(&(i as u16)) {
            continue;
        }
        a.effects.push(Effect {
            id: format!("{i:02}"),
            pcm: s.iter().map(|&v| v as i32).collect(),
            bits: 8,
            rate: hz(0),
            source: format!("Amiga main program, effect {i}"),
        });
    }
    for (k, &(sample, slot)) in fx.variants.iter().enumerate() {
        if fx.disabled.contains(&sample) {
            continue;
        }
        let n = fx.samples.len() + k;
        a.aliases.push(Alias {
            id: format!("{n:02}"),
            of: format!("{sample:02}"),
            rate: hz(slot),
            source: format!("Amiga main program, effect {n} (effect {sample}, pitch slot {slot})"),
        });
    }
    a
}

/// Effects from Shadoworlds' VOC bank (`M.BLK` entry 5); ids are the bank's entry numbers.
pub fn voc_effects(bank: &[u8], source: &str) -> Result<Vec<Effect>> {
    Ok(voc::bank(bank)?
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| {
            c.map(|c| Effect {
                id: format!("{i:02}"),
                pcm: c.data.iter().map(|&b| b as i32 - 128).collect(),
                bits: 8,
                rate: c.rate,
                source: format!("{source}, entry {i}"),
            })
        })
        .collect())
}

#[derive(Serialize)]
struct Clip {
    id: String,
    file: String,
    rate: u32,
    channels: u32,
    bits: u32,
    frames: usize,
    /// Frame the music loops back to; absent for one-shot clips.
    #[serde(skip_serializing_if = "Option::is_none")]
    loop_start: Option<usize>,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    renderer: Option<&'static str>,
}

#[derive(Serialize)]
struct AudioJson {
    music: Vec<Clip>,
    effects: Vec<Clip>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pitch_rates: Vec<u32>,
}

/// Encodes interleaved PCM (each value within `bits`) as a FLAC file.
fn write_flac(path: &Path, samples: &[i32], channels: u32, bits: u32, rate: u32) -> Result<()> {
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|e| anyhow!("flac config: {e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(
        samples,
        channels as usize,
        bits as usize,
        rate as usize,
    );
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| anyhow!("flac encode: {e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|e| anyhow!("flac write: {e:?}"))?;
    let mut bytes = sink.as_slice().to_vec();
    fixed_block_streaminfo(&mut bytes);
    fs::write(path, &bytes).with_context(|| format!("writing {}", path.display()))
}

/// Mark a fixed-blocksize stream as such: STREAMINFO's minimum block size = its maximum, as
/// libFLAC writes it. flacenc counts the short last block in the minimum (2810 against 4096
/// for a one-frame clip), and Symphonia then takes the stream for variable-blocksize, refuses
/// every fixed-blocksize frame header and fails at the end of the file.
fn fixed_block_streaminfo(flac: &mut [u8]) {
    // "fLaC", then the STREAMINFO block header (4 bytes): min at 8..10, max at 10..12
    if flac.len() >= 12 && &flac[..4] == b"fLaC" && flac[4] & 0x7F == 0 {
        let (min, max) = flac[8..12].split_at_mut(2);
        min.copy_from_slice(max);
    }
}

pub fn bake(a: &AudioPieces, tracker: Tracker, out: &Path) -> Result<()> {
    let dir = out.join("audio");
    // start clean: an earlier bake may have used other sources or numbering
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("clearing {}", dir.display()))?;
    }
    let mut json = AudioJson {
        music: vec![],
        effects: vec![],
        pitch_rates: a.pitch_rates.clone(),
    };
    if !a.modules.is_empty() {
        fs::create_dir_all(dir.join("music"))?;
    }
    for (id, source, bytes) in &a.modules {
        let m = protracker::parse(bytes)?;
        let r = match tracker {
            Tracker::Builtin => protracker::render(&m, protracker::RenderOptions::default()),
        };
        let pcm: Vec<i32> = r.samples.iter().map(|&v| v as i32).collect();
        let file = format!("music/{id}.flac");
        write_flac(&dir.join(&file), &pcm, 2, 16, r.rate)?;
        json.music.push(Clip {
            id: id.to_string(),
            file,
            rate: r.rate,
            channels: 2,
            bits: 16,
            frames: pcm.len() / 2,
            loop_start: r.loop_start,
            source: format!("{source}: module \"{}\"", m.title),
            renderer: Some(tracker.name()),
        });
    }
    if !a.effects.is_empty() {
        fs::create_dir_all(dir.join("sfx"))?;
    }
    let clip = |id: &str, e: &Effect, rate: u32, source: &str| Clip {
        id: id.to_string(),
        file: format!("sfx/{}.flac", e.id),
        rate,
        channels: 1,
        bits: e.bits,
        frames: e.pcm.len(),
        loop_start: None,
        source: source.to_string(),
        renderer: None,
    };
    // a sample stored under several effect numbers is written once; the others share its file
    let mut written: Vec<&Effect> = vec![];
    for e in &a.effects {
        let first = written
            .iter()
            .find(|w| w.pcm == e.pcm && w.bits == e.bits)
            .copied();
        let mut c = clip(&e.id, first.unwrap_or(e), e.rate, &e.source);
        if let Some(f) = first {
            c.source = format!("{} (same sample as effect {})", e.source, f.id);
        } else {
            write_flac(&dir.join(&c.file), &e.pcm, 1, e.bits, e.rate)?;
            written.push(e);
        }
        json.effects.push(c);
    }
    for al in &a.aliases {
        let e = a
            .effects
            .iter()
            .find(|e| e.id == al.of)
            .context("alias of a missing effect")?;
        json.effects.push(clip(&al.id, e, al.rate, &al.source));
    }
    if json.music.is_empty() && json.effects.is_empty() {
        eprintln!("warning: no audio for this source");
        return Ok(());
    }
    fs::write(dir.join("audio.json"), serde_json::to_string_pretty(&json)?)?;
    eprintln!(
        "baked {} music and {} effect clips into {}",
        json.music.len(),
        json.effects.len(),
        dir.display()
    );
    Ok(())
}
