//! ProTracker modules (`M.K.`, 4 channels, 31 samples) and a replayer that renders one to PCM.
//!
//! Shadowlands' Amiga title music is such a module, embedded in the main program (docs/sound.md).
//! The replayer follows ProTracker 2 semantics for the effects in common use; it renders at
//! any output rate with linear interpolation and no Amiga output filter.

use crate::{Error, Result, be16};

/// PAL Paula clock: an Amiga period `p` plays at `PAULA_PAL / p` Hz.
pub const PAULA_PAL: f64 = 3_546_895.0;

/// One of the module's 31 sample slots.
#[derive(Debug, Clone)]
pub struct Sample {
    pub name: String,
    /// Signed 8-bit PCM.
    pub data: Vec<i8>,
    /// −8..7.
    pub finetune: i8,
    /// 0..64.
    pub volume: u8,
    /// Loop start and length in bytes; a length ≤ 2 means no loop.
    pub loop_start: usize,
    pub loop_len: usize,
}

/// One pattern cell.
#[derive(Debug, Clone, Copy, Default)]
pub struct Note {
    pub period: u16,
    /// 1..31, 0 = none.
    pub sample: u8,
    pub effect: u8,
    pub param: u8,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub title: String,
    pub samples: Vec<Sample>,
    /// Pattern numbers, song length entries.
    pub order: Vec<u8>,
    /// Patterns of 64 rows × 4 channels.
    pub patterns: Vec<Vec<Note>>,
    /// Bytes the module occupies (header, patterns, sample data).
    pub size: usize,
}

const HEADER: usize = 1084;

fn name(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim_end().to_string()
}

/// Parses a module that starts at `d[0]`; trailing bytes past the module are ignored.
pub fn parse(d: &[u8]) -> Result<Module> {
    if d.get(1080..1084) != Some(b"M.K.") {
        return Err(Error::BadMagic { expected: "M.K." });
    }
    let song_len = d[950] as usize;
    if song_len == 0 || song_len > 128 {
        return Err(Error::Corrupt("song length"));
    }
    let order = d[952..952 + song_len].to_vec();
    let n_pat = d[952..952 + 128].iter().copied().max().unwrap_or(0) as usize + 1;
    let mut patterns = Vec::with_capacity(n_pat);
    for p in 0..n_pat {
        let base = HEADER + p * 1024;
        let raw = d
            .get(base..base + 1024)
            .ok_or(Error::Truncated("pattern data"))?;
        patterns.push(
            raw.as_chunks::<4>()
                .0
                .iter()
                .map(|c| Note {
                    period: u16::from_be_bytes([c[0] & 0x0f, c[1]]),
                    sample: (c[0] & 0xf0) | (c[2] >> 4),
                    effect: c[2] & 0x0f,
                    param: c[3],
                })
                .collect(),
        );
    }
    let mut pos = HEADER + n_pat * 1024;
    let mut samples = Vec::with_capacity(31);
    for i in 0..31 {
        let h = 20 + i * 30;
        let len = be16(d, h + 22)? as usize * 2;
        let data = d
            .get(pos..pos + len)
            .ok_or(Error::Truncated("sample data"))?;
        pos += len;
        let ft = d[h + 24] & 0x0f;
        samples.push(Sample {
            name: name(&d[h..h + 22]),
            data: data.iter().map(|&b| b as i8).collect(),
            finetune: if ft > 7 { ft as i8 - 16 } else { ft as i8 },
            volume: d[h + 25].min(64),
            loop_start: be16(d, h + 26)? as usize * 2,
            loop_len: be16(d, h + 28)? as usize * 2,
        });
    }
    Ok(Module {
        title: name(&d[..20]),
        samples,
        order,
        patterns,
        size: pos,
    })
}

/// Finds the first `M.K.` module inside a larger blob (e.g. a main program) and parses it.
/// Returns the module and its offset.
pub fn find(blob: &[u8]) -> Option<(usize, Module)> {
    let mut from = 0;
    while let Some(i) = blob[from..].windows(4).position(|w| w == b"M.K.") {
        let at = from + i;
        if at >= 1080
            && let Ok(m) = parse(&blob[at - 1080..])
        {
            return Some((at - 1080, m));
        }
        from = at + 1;
    }
    None
}

/// ProTracker's period table: 16 finetunes (0..7, then −8..−1) × 36 notes (C-1..B-3).
#[rustfmt::skip]
const PERIODS: [[u16; 36]; 16] = [
    [856,808,762,720,678,640,604,570,538,508,480,453,428,404,381,360,339,320,302,285,269,254,240,226,214,202,190,180,170,160,151,143,135,127,120,113],
    [850,802,757,715,674,637,601,567,535,505,477,450,425,401,379,357,337,318,300,284,268,253,239,225,213,201,189,179,169,159,150,142,134,126,119,113],
    [844,796,752,709,670,632,597,563,532,502,474,447,422,398,376,355,335,316,298,282,266,251,237,224,211,199,188,177,167,158,149,141,133,125,118,112],
    [838,791,746,704,665,628,592,559,528,498,470,444,419,395,373,352,332,314,296,280,264,249,235,222,209,198,187,176,166,157,148,140,132,125,118,111],
    [832,785,741,699,660,623,588,555,524,495,467,441,416,392,370,350,330,312,294,278,262,247,233,220,208,196,185,175,165,156,147,139,131,124,117,110],
    [826,779,736,694,655,619,584,551,520,491,463,437,413,390,368,347,328,309,292,276,260,245,232,219,206,195,184,174,164,155,146,138,130,123,116,109],
    [820,774,730,689,651,614,580,547,516,487,460,434,410,387,365,345,325,307,290,274,258,244,230,217,205,193,183,172,163,154,145,137,129,122,115,109],
    [814,768,725,684,646,610,575,543,513,484,457,431,407,384,363,342,323,305,288,272,256,242,228,216,204,192,181,171,161,152,144,136,128,121,114,108],
    [907,856,808,762,720,678,640,604,570,538,508,480,453,428,404,381,360,339,320,302,285,269,254,240,226,214,202,190,180,170,160,151,143,135,127,120],
    [900,850,802,757,715,675,636,601,567,535,505,477,450,425,401,379,357,337,318,300,284,268,253,238,225,212,200,189,179,169,159,150,142,134,126,119],
    [894,844,796,752,709,670,632,597,563,532,502,474,447,422,398,376,355,335,316,298,282,266,251,237,223,211,199,188,177,167,158,149,141,133,125,118],
    [887,838,791,746,704,665,628,592,559,528,498,470,444,419,395,373,352,332,314,296,280,264,249,235,222,209,198,187,176,166,157,148,140,132,125,118],
    [881,832,785,741,699,660,623,588,555,524,494,467,441,416,392,370,350,330,312,294,278,262,247,233,220,208,196,185,175,165,156,147,139,131,123,117],
    [875,826,779,736,694,655,619,584,551,520,491,463,437,413,390,368,347,328,309,292,276,260,245,232,219,206,195,184,174,164,155,146,138,130,123,116],
    [868,820,774,730,689,651,614,580,547,516,487,460,434,410,387,365,345,325,307,290,274,258,244,230,217,205,193,183,172,163,154,145,137,129,122,115],
    [862,814,768,725,684,646,610,575,543,513,484,457,431,407,384,363,342,323,305,288,272,256,242,228,216,203,192,181,171,161,152,144,136,128,121,114],
];

const SINE: [u8; 32] = [
    0, 24, 49, 74, 97, 120, 141, 161, 180, 197, 212, 224, 235, 244, 250, 253, 255, 253, 250, 244,
    235, 224, 212, 197, 180, 161, 141, 120, 97, 74, 49, 24,
];

fn ft_row(ft: i8) -> usize {
    (ft as i32).rem_euclid(16) as usize
}

/// The period of `period`'s note at finetune `ft` (a finetune-0 period goes in).
fn tune(period: u16, ft: i8) -> u16 {
    match PERIODS[0].iter().position(|&p| p <= period) {
        Some(i) => PERIODS[ft_row(ft)][i],
        None => period,
    }
}

#[derive(Default, Clone)]
struct Chan {
    sample: usize, // 0 = none, else 1..31
    pos: f64,
    playing: bool,
    period: u16,
    volume: i32,
    finetune: i8,
    note: Note,
    porta_target: u16,
    porta_speed: u8,
    vib_speed: u8,
    vib_depth: u8,
    vib_pos: u8,
    vib_delta: i32,
    arp: [u16; 3],
    offset: u8,
    loop_row: usize,
    loop_count: u8,
}

/// How to render a module.
#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub rate: u32,
    /// 0.0 = mono, 1.0 = Amiga hard left/right (channels 1 and 4 left, 2 and 3 right).
    pub separation: f32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            rate: 48_000,
            separation: 0.6,
        }
    }
}

/// A rendered song: interleaved stereo 16-bit samples, plus where it loops back to.
pub struct Render {
    pub rate: u32,
    pub samples: Vec<i16>,
    /// The stereo frame at which the song's loop starts (the end jumps back here), if it loops.
    pub loop_start: Option<usize>,
}

/// Renders one pass through the song: until it jumps back to a row it has played (the loop
/// point), runs off the end of the order list, or stops (`F00`).
pub fn render(m: &Module, opt: RenderOptions) -> Render {
    let rate = opt.rate as f64;
    let mut ch = vec![Chan::default(); 4];
    let (mut speed, mut bpm) = (6u32, 125u32);
    let (mut pos, mut row) = (0usize, 0usize);
    let mut seen: std::collections::HashMap<(usize, usize), usize> = Default::default();
    let mut out: Vec<i16> = Vec::new();
    let mut frame_acc = 0.0f64;
    let side = 0.5 + opt.separation as f64 * 0.5; // own-side weight
    let gain = 0.85 * 128.0 / 64.0; // 4 channels at full volume just fit 16 bits
    let mut loop_start = None;
    'song: loop {
        if pos >= m.order.len() {
            loop_start = seen.get(&(0, 0)).copied();
            break;
        }
        let pat = &m.patterns[m.order[pos] as usize];
        let any_loop = ch.iter().any(|c| c.loop_count > 0);
        if !any_loop {
            if let Some(&at) = seen.get(&(pos, row)) {
                loop_start = Some(at);
                break;
            }
            seen.insert((pos, row), out.len() / 2);
        }
        let mut next: Option<(usize, usize)> = None; // (pos, row) from B/D
        let mut pattern_delay = 0u32;
        let mut loop_jump: Option<usize> = None;
        for (c, chn) in ch.iter_mut().enumerate() {
            let n = pat[row * 4 + c];
            chn.note = n;
            if n.sample != 0 && (n.sample as usize) <= m.samples.len() {
                let s = &m.samples[n.sample as usize - 1];
                chn.sample = n.sample as usize;
                chn.volume = s.volume as i32;
                chn.finetune = s.finetune;
            }
            let fx = n.effect;
            let exy = n.param >> 4;
            if fx == 0xE && exy == 5 {
                chn.finetune = {
                    let v = (n.param & 15) as i8;
                    if v > 7 { v - 16 } else { v }
                };
            }
            if n.period != 0 {
                let p = tune(n.period, chn.finetune);
                if fx == 3 || fx == 5 {
                    chn.porta_target = p;
                } else if !(fx == 0xE && exy == 0xD && n.param & 15 != 0) {
                    chn.period = p;
                    chn.pos = 0.0;
                    chn.playing = chn.sample != 0;
                    chn.vib_pos = 0;
                }
            }
            chn.vib_delta = 0;
            match fx {
                0x3 if n.param != 0 => chn.porta_speed = n.param,
                0x4 => {
                    if n.param >> 4 != 0 {
                        chn.vib_speed = n.param >> 4
                    }
                    if n.param & 15 != 0 {
                        chn.vib_depth = n.param & 15
                    }
                }
                0x9 => {
                    if n.param != 0 {
                        chn.offset = n.param
                    }
                    if n.period != 0 {
                        chn.pos = chn.offset as f64 * 256.0
                    }
                }
                0xB => next = Some((n.param as usize, 0)),
                0xC => chn.volume = n.param.min(64) as i32,
                0xD => {
                    let r = (n.param >> 4) as usize * 10 + (n.param & 15) as usize;
                    next = Some((next.map_or(pos + 1, |(p, _)| p), r.min(63)));
                }
                0xE => match exy {
                    1 => chn.period = chn.period.saturating_sub((n.param & 15) as u16).max(113),
                    2 => chn.period = (chn.period + (n.param & 15) as u16).min(856),
                    6 => {
                        let x = n.param & 15;
                        if x == 0 {
                            chn.loop_row = row;
                        } else if chn.loop_count == 0 {
                            chn.loop_count = x;
                            loop_jump = Some(chn.loop_row);
                        } else {
                            chn.loop_count -= 1;
                            if chn.loop_count > 0 {
                                loop_jump = Some(chn.loop_row)
                            }
                        }
                    }
                    0xA => chn.volume = (chn.volume + (n.param & 15) as i32).min(64),
                    0xB => chn.volume = (chn.volume - (n.param & 15) as i32).max(0),
                    0xE => pattern_delay = (n.param & 15) as u32,
                    _ => {}
                },
                0xF => {
                    if n.param == 0 {
                        break 'song;
                    }
                    if n.param < 0x20 {
                        speed = n.param as u32
                    } else {
                        bpm = n.param as u32
                    }
                }
                0x0 if n.param != 0 => {
                    let base = chn.period;
                    let step = |k: u8| -> u16 {
                        let row = &PERIODS[ft_row(chn.finetune)];
                        match row.iter().position(|&p| p <= base) {
                            Some(i) => row[(i + k as usize).min(35)],
                            None => base,
                        }
                    };
                    chn.arp = [base, step(n.param >> 4), step(n.param & 15)];
                }
                _ => {}
            }
        }
        for tick in 0..speed * (1 + pattern_delay) {
            // (a pattern delay's repeated rows run tick-0 effects only once)
            let t = tick % speed;
            if t > 0 {
                for chn in ch.iter_mut() {
                    tick_effects(chn, t);
                }
            }
            // E9 retrigger, EC cut, ED delayed note
            for chn in ch.iter_mut() {
                let n = chn.note;
                if n.effect == 0xE {
                    let x = (n.param & 15) as u32;
                    match n.param >> 4 {
                        9 if x != 0 && t % x == 0 && t > 0 => chn.pos = 0.0,
                        0xC if t == x => chn.volume = 0,
                        0xD if t == x && x != 0 && n.period != 0 => {
                            chn.period = tune(n.period, chn.finetune);
                            chn.pos = 0.0;
                            chn.playing = chn.sample != 0;
                        }
                        _ => {}
                    }
                }
            }
            // mix one tick
            frame_acc += rate * 2.5 / bpm as f64;
            let frames = frame_acc as usize;
            frame_acc -= frames as f64;
            for _ in 0..frames {
                let mut lr = [0.0f64; 2];
                for (c, chn) in ch.iter_mut().enumerate() {
                    let v = mix(m, chn, rate);
                    let own = if c == 0 || c == 3 { 0 } else { 1 };
                    lr[own] += v * side;
                    lr[1 - own] += v * (1.0 - side);
                }
                for v in lr {
                    out.push((v * gain).round().clamp(-32768.0, 32767.0) as i16);
                }
            }
        }
        if let Some(r) = loop_jump {
            row = r;
            continue;
        }
        match next {
            Some((p, r)) => {
                pos = p;
                row = r;
            }
            None => {
                row += 1;
                if row == 64 {
                    row = 0;
                    pos += 1;
                }
            }
        }
    }
    Render {
        rate: opt.rate,
        samples: out,
        loop_start,
    }
}

fn tick_effects(c: &mut Chan, t: u32) {
    let n = c.note;
    let slide = |c: &mut Chan, p: u8| {
        let (up, dn) = ((p >> 4) as i32, (p & 15) as i32);
        c.volume = (c.volume + if up != 0 { up } else { -dn }).clamp(0, 64);
    };
    let porta = |c: &mut Chan| {
        if c.porta_target == 0 {
            return;
        }
        let s = c.porta_speed as u16;
        if c.period < c.porta_target {
            c.period = (c.period + s).min(c.porta_target);
        } else {
            c.period = c.period.saturating_sub(s).max(c.porta_target);
        }
    };
    let vibrato = |c: &mut Chan| {
        let d = SINE[(c.vib_pos & 31) as usize] as i32 * c.vib_depth as i32 / 128;
        c.vib_delta = if c.vib_pos & 32 != 0 { -d } else { d };
        c.vib_pos = (c.vib_pos + c.vib_speed) & 63;
    };
    c.vib_delta = 0;
    match n.effect {
        0x0 if n.param != 0 => c.vib_delta = c.arp[(t % 3) as usize] as i32 - c.period as i32,
        0x1 => c.period = c.period.saturating_sub(n.param as u16).max(113),
        0x2 => c.period = (c.period + n.param as u16).min(856),
        0x3 => porta(c),
        0x4 => vibrato(c),
        0x5 => {
            porta(c);
            slide(c, n.param)
        }
        0x6 => {
            vibrato(c);
            slide(c, n.param)
        }
        0xA => slide(c, n.param),
        _ => {}
    }
}

fn mix(m: &Module, c: &mut Chan, rate: f64) -> f64 {
    if !c.playing || c.sample == 0 {
        return 0.0;
    }
    let s = &m.samples[c.sample - 1];
    let period = (c.period as i32 + c.vib_delta).max(1) as f64;
    let looped = s.loop_len > 2 && s.loop_start + s.loop_len <= s.data.len();
    let end = if looped {
        s.loop_start + s.loop_len
    } else {
        s.data.len()
    };
    if c.pos >= end as f64 {
        if looped {
            c.pos = s.loop_start as f64 + (c.pos - end as f64) % s.loop_len as f64;
        } else {
            c.playing = false;
            return 0.0;
        }
    }
    let i = c.pos as usize;
    let f = c.pos - i as f64;
    let a = s.data[i] as f64;
    let j = if i + 1 < end {
        i + 1
    } else if looped {
        s.loop_start
    } else {
        i
    };
    let b = s.data[j] as f64;
    c.pos += PAULA_PAL / period / rate;
    (a + (b - a) * f) * c.volume as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-pattern module: sample 1 (a looped square wave) at C-2 on channel 1, row 0.
    fn tiny() -> Vec<u8> {
        let mut d = vec![0u8; HEADER + 1024];
        d[..4].copy_from_slice(b"tiny");
        d[20..25].copy_from_slice(b"squar");
        d[42..44].copy_from_slice(&16u16.to_be_bytes()); // 32 bytes
        d[45] = 64;
        d[46..48].copy_from_slice(&0u16.to_be_bytes());
        d[48..50].copy_from_slice(&16u16.to_be_bytes());
        d[950] = 1;
        d[1080..1084].copy_from_slice(b"M.K.");
        d[HEADER..HEADER + 4].copy_from_slice(&[0x01, 0xac, 0x10, 0x00]); // period 428, sample 1
        d.extend((0..32).map(|i| if i < 16 { 100u8 } else { 156u8 }));
        d.extend(b"trailing");
        d
    }

    #[test]
    fn parses_and_finds() {
        let d = tiny();
        let m = parse(&d).unwrap();
        assert_eq!(
            (m.title.as_str(), m.samples[0].name.as_str()),
            ("tiny", "squar")
        );
        assert_eq!(m.size, d.len() - 8);
        let mut blob = vec![0xffu8; 3000];
        blob.extend(&d);
        assert_eq!(find(&blob).map(|(o, _)| o), Some(3000));
    }

    #[test]
    fn renders_one_pass_and_loops_to_start() {
        let m = parse(&tiny()).unwrap();
        let r = render(
            &m,
            RenderOptions {
                rate: 48_000,
                separation: 1.0,
            },
        );
        // 64 rows × 6 ticks × 960 frames (125 BPM = 50 ticks/s)
        assert_eq!(r.samples.len() / 2, 64 * 6 * 960);
        assert_eq!(r.loop_start, Some(0));
        // channel 1 is hard left; the square wave plays at full volume
        assert!(r.samples.iter().step_by(2).any(|&v| v.abs() > 10_000));
        assert!(r.samples.iter().skip(1).step_by(2).all(|&v| v == 0));
    }
}
