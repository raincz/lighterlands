//! Gate evaluation and the delayed-event queue (original `$2D9C`, `$2B8C`; docs/logic.md).

use crate::data::GateFile;

/// Event flag: clear the source gate's latch once the event has run.
pub const REARM: u16 = 0x100;

#[derive(Debug, Clone)]
pub struct Gate {
    pub def: GateFile,
    pub inputs: u8,
    pub fired: bool,
    pub latched: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub due: u64,
    pub target: usize,
    pub action: u16,
    pub gate: Option<usize>,
}

impl Gate {
    pub fn new(def: GateFile) -> Self {
        Gate {
            def,
            inputs: 0,
            fired: false,
            latched: false,
        }
    }

    fn satisfied(&self) -> bool {
        let n = self.def.inputs.len();
        if self.def.all_inputs {
            let all = if n >= 8 { 0xff } else { (1u16 << n) as u8 - 1 };
            self.inputs == all
        } else {
            self.inputs != 0
        }
    }

    /// Evaluate after inputs were collected this tick; returns events to schedule.
    pub fn evaluate(&mut self, index: usize, now: u64, out: &mut Vec<Event>) {
        if self.latched {
            return;
        }
        let Some(target) = self.def.target else {
            return;
        };
        if self.satisfied() {
            if self.fired {
                return;
            }
            self.fired = true;
            let delay = self.def.delay_ticks as u64;
            // Bit 8 (0x100) = re-arm the gate after this event runs. The original sets it with
            // byte-sized bset on a word variable, i.e. the high byte's bit 0.
            let mut action = self.def.action_code;
            let mut inverse = action ^ 1;
            if self.def.delay_ticks != 0 || self.def.revert_after_ticks != 0 {
                self.latched = true;
                if self.def.revert_after_ticks != 0 {
                    inverse |= REARM;
                } else {
                    action |= REARM;
                }
            }
            out.push(Event {
                due: now + delay,
                target,
                action,
                gate: Some(index),
            });
            if self.def.revert_after_ticks != 0 {
                out.push(Event {
                    due: now + delay + self.def.revert_after_ticks as u64,
                    target,
                    action: inverse,
                    gate: Some(index),
                });
            }
        } else if self.def.revert_on_release && self.fired {
            self.fired = false;
            out.push(Event {
                due: now,
                target,
                action: self.def.action_code ^ 1,
                gate: Some(index),
            });
        }
    }
}
