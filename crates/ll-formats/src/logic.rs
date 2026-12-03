//! Puzzle logic: per-level gate tables (`express.pak`). See `docs/logic.md`.
//!
//! File: 14 × u16 level offsets, data from +0x1C. A level's gates are consecutive variable-size
//! entries terminated by a flags byte of 0xFF:
//! ```text
//! +0  u8  input state (runtime)        +1  u8 low 3 bits: input count − 1
//! +2  u8  mode bits                    +3  u8 (unused)
//! +4  n × { u16 source object id ; u16 source self-reset delay (ticks, 0 = none) }
//! end−6 u16 target object id   end−4 u16 action   end−2 u8 delay ×8 ticks ; u8 revert-after ×8 ticks
//! ```

use crate::{Error, Result, be16};

/// Mode bits (byte +2).
pub const MODE_REVERT_ON_RELEASE: u8 = 0x01;
pub const MODE_FIRED: u8 = 0x02;
pub const MODE_ALL_INPUTS: u8 = 0x04;
pub const MODE_LATCHED: u8 = 0x08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Toggle,
    Hide,
    Show,
    TurnOn,
    TurnOff,
    /// Request a state change only if currently off (6) / on (7).
    PulseIfOff,
    PulseIfOn,
}

impl Action {
    pub fn from_code(c: u16) -> Action {
        match c & 0xf {
            0 | 1 => Action::Toggle,
            2 => Action::Hide,
            3 => Action::Show,
            4 => Action::TurnOn,
            5 => Action::TurnOff,
            6 => Action::PulseIfOff,
            _ => Action::PulseIfOn,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Action::Toggle => "toggle",
            Action::Hide => "hide",
            Action::Show => "show",
            Action::TurnOn => "on",
            Action::TurnOff => "off",
            Action::PulseIfOff => "pulse_if_off",
            Action::PulseIfOn => "pulse_if_on",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Input {
    pub source: u16,
    /// Ticks after which the source object toggles itself back (0 = never).
    pub reset_delay: u16,
}

#[derive(Debug, Clone)]
pub struct Gate {
    /// Byte offset within the level's table (what object output fields refer to).
    pub offset: u16,
    pub mode: u8,
    pub inputs: Vec<Input>,
    pub target: u16,
    pub action_code: u16,
    /// Fire after `delay × 8` ticks.
    pub delay: u8,
    /// If non-zero, apply the inverse action `revert × 8` ticks after firing (timed doors etc.).
    pub revert: u8,
}

impl Gate {
    pub fn action(&self) -> Action {
        Action::from_code(self.action_code)
    }
}

const LEVELS: usize = 14;
const BASE: usize = 0x1c;

/// Parse all levels' gates.
pub fn gate_tables(data: &[u8]) -> Result<Vec<Vec<Gate>>> {
    let mut out = Vec::with_capacity(LEVELS);
    for l in 0..LEVELS {
        let start = BASE + be16(data, 2 * l)? as usize;
        let mut p = start;
        let mut gates = Vec::new();
        loop {
            let flags = *data.get(p + 1).ok_or(Error::Truncated("gate table"))?;
            if flags == 0xff {
                break;
            }
            let n = (flags & 7) as usize + 1;
            let size = 0x0e + (n - 1) * 4;
            if p + size > data.len() {
                return Err(Error::Truncated("gate entry"));
            }
            let inputs = (0..n)
                .map(|i| {
                    Ok(Input {
                        source: be16(data, p + 4 + 4 * i)?,
                        reset_delay: be16(data, p + 6 + 4 * i)?,
                    })
                })
                .collect::<Result<_>>()?;
            gates.push(Gate {
                offset: (p - start) as u16,
                mode: data[p + 2],
                inputs,
                target: be16(data, p + size - 6)?,
                action_code: be16(data, p + size - 4)?,
                delay: data[p + size - 2],
                revert: data[p + size - 1],
            });
            p += size;
        }
        out.push(gates);
    }
    Ok(out)
}
