//! Animation script interpreter (original `$11278`, see docs/monsters.md).

use crate::Rng;
use crate::data::Scripts;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AnimState {
    pub script: u8,
    pub pos: u16,
    pub wait: u8,
    /// Event bits raised by `86 b` since the last step (bit 0: script end, bit 1: blow lands).
    pub events: u8,
}

/// Movement and facing side effects of a script step.
#[derive(Debug, Default, Clone, Copy)]
pub struct StepOut {
    pub frame: Option<u8>,
    pub dx: i32,
    pub dy: i32,
    pub facing: Option<u8>,
    pub turn: i8,
}

/// The frames script `script` shows from entry `entry` (a byte offset into it, as
/// `+0x1D` sets it) to its end event, one per step (a frame held for several steps repeats).
/// For drawing: the renderer swaps a pose between entries that show the same motion from
/// other sides (render.rs, a member on the stairs). Random choices take a fixed seed.
pub fn entry_frames(s: &Scripts, script: u8, entry: u16) -> Vec<u8> {
    let mut a = AnimState {
        script,
        pos: entry,
        ..Default::default()
    };
    let mut rng = Rng(1);
    let mut frame = None;
    let mut out = Vec::new();
    for _ in 0..128 {
        let step = a.step(s, &mut rng);
        if step.frame.is_some() {
            frame = step.frame;
        }
        if let Some(f) = frame {
            out.push(f);
        }
        if a.events & 1 != 0 {
            break;
        }
    }
    out
}

impl AnimState {
    pub fn start(&mut self, script: u8) {
        if self.script != script {
            self.script = script;
            self.pos = 0;
        }
    }

    /// Run commands until the next frame byte (`$11278`), with the event bits cleared first.
    /// Retail scripts have no terminator and run on into the next script's bytes; ours wrap
    /// to their start at the next script's offset (D-M6). Guarded against runaway scripts.
    pub fn step(&mut self, s: &Scripts, rng: &mut Rng) -> StepOut {
        let mut out = StepOut::default();
        self.events = 0;
        if self.wait > 0 {
            self.wait -= 1;
            return out;
        }
        let Some(&base) = s.offsets.get(self.script as usize) else {
            return out;
        };
        if base == 0 {
            return out;
        }
        let at = |p: usize| s.code.get(p).copied();
        let end = s
            .offsets
            .iter()
            .copied()
            .filter(|&o| o > base)
            .min()
            .map_or(s.code.len(), |o| o as usize);
        for _ in 0..32 {
            if base as usize + self.pos as usize >= end {
                self.pos = 0;
            }
            let p = base as usize + self.pos as usize;
            let Some(b) = at(p) else { return out };
            if b < 0x80 {
                self.pos += 1;
                out.frame = Some(b);
                return out;
            }
            let arg = at(p + 1).unwrap_or(0) as i8;
            match b & 0x7f {
                0 => {
                    out.dx += arg as i32;
                    self.pos += 2;
                }
                1 => {
                    out.dy += arg as i32;
                    self.pos += 2;
                }
                2 => self.pos += 2, // z
                3 => {
                    out.facing = Some(arg as u8 & 7);
                    self.pos += 2;
                }
                4 => self.pos = (self.pos as i32 + arg as i32 + 2).max(0) as u16,
                5 => {
                    self.script = arg as u8;
                    self.pos = 0;
                    return out;
                }
                6 => {
                    self.events |= 1 << (arg as u8 & 7);
                    self.pos += 2;
                }
                7 => {
                    self.wait = arg as u8;
                    self.pos += 2;
                    return out;
                }
                8 => {
                    out.turn -= 2;
                    self.pos += 1;
                }
                9 => {
                    out.turn += 2;
                    self.pos += 1;
                }
                10 => {
                    // with probability p/256 fall through, else jump
                    let jump = at(p + 2).unwrap_or(0) as i8;
                    if (arg as u8) < rng.byte() {
                        self.pos += 3;
                    } else {
                        self.pos = (self.pos as i32 + jump as i32 + 2).max(0) as u16;
                    }
                }
                // Shadoworlds' additions (`$132A2`, shadoworlds-mechanics.md, Monsters):
                12 => {
                    // `$8C` (`$13404`): a jump by an unsigned byte
                    let by = at(p + 1).unwrap_or(0) as i32;
                    self.pos = (self.pos as i32 + by + 2) as u16;
                }
                13 | 16 => {
                    // `$8D` (`$13374`) event 1; `$90` (`$132E6`) the same, also ctrl `+0x3A`
                    // bit 2 (a command may be taken), which no caller needs
                    self.events |= 2;
                    self.pos += 1;
                }
                14 => {
                    // `$8E` (`$13384`): event 0
                    self.events |= 1;
                    self.pos += 1;
                }
                _ => {
                    // `$8F` (`$13300`, ctrl `+0x3A` bit 2 only); `$8B` (a branch on a UI bit,
                    // `$133E2`) is used by no script we run
                    self.pos += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shadoworlds' one-byte event ops (shadoworlds-mechanics.md, Monsters: the animation
    /// bytecode) in the pistol's east entry: `$90` raises event 1, `$8E` event 0, and the
    /// entry ends turned to the aim (`83 2 0`).
    #[test]
    fn shadoworlds_event_ops() {
        let s = Scripts {
            offsets: vec![1],
            code: vec![0, 14, 0x90, 20, 0x8E, 0x83, 2, 0, 0x8D, 5, 0x8C, 0x80, 7],
        };
        let mut a = AnimState::default();
        let mut rng = Rng(1);
        let mut step = || {
            let o = a.step(&s, &mut rng);
            (o.frame, o.facing, a.events)
        };
        assert_eq!(step(), (Some(14), None, 0));
        assert_eq!(step(), (Some(20), None, 2));
        assert_eq!(step(), (Some(0), Some(2), 1));
        assert_eq!(step(), (Some(5), None, 2));
        // `$8C`: an unsigned jump (here 128 bytes: past the end, so back to the start)
        assert_eq!(step(), (Some(14), None, 0));
    }
}
