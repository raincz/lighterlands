//! Gate evaluation and the delayed-event queue (original `$2D9C`, `$2B8C`; docs/logic.md).
//!
//! Per tick, in retail order (logic.md, Timing and loss rules): the objects tick, the inputs
//! that are on signal their gates, due events run, then the gates are evaluated. An event
//! queued with delay D runs on the (D+1)-th event pass after it was queued, so a gate's
//! delay-0 action runs in the next tick.
//!
//! Departures (deviations.md): no queue limit (D-G3); events survive a level change, frozen
//! with their level (D-G2); a released revert-on-release gate applies its inverse once, not on
//! every pass, after its own pending events, waiting for a moving door (D-G4, D-W4).

use crate::data::GateFile;

/// Event flag: clear the source gate's latch once the event has run.
pub const REARM: u16 = 0x100;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Gate {
    pub def: GateFile,
    pub inputs: u8,
    pub fired: bool,
    pub latched: bool,
    /// A revert-on-release gate's inverse is still to apply for the current release. Set at
    /// the start: retail's flood applies the inverse from the first pass, which is what opens
    /// the doors of "off while pressed" plates (D-G4).
    release_due: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Event {
    /// Event passes still to skip: 0 runs on the next pass.
    pub remaining: u32,
    pub target: usize,
    pub action: u16,
    /// The gate that queued it, for the re-arm flag.
    pub gate: Option<usize>,
    /// A released gate's inverse (D-G4, once): meeting a door still moving, it waits a pass
    /// and tries again instead of being dropped, as retail's flood re-applies it every pass
    /// until it takes (an elevator's door reopening after its close, D-W4).
    #[serde(default)]
    pub retry: bool,
}

impl Gate {
    pub fn new(def: GateFile) -> Self {
        Gate {
            release_due: def.revert_on_release,
            def,
            inputs: 0,
            fired: false,
            latched: false,
        }
    }

    pub fn satisfied(&self) -> bool {
        let n = self.def.inputs.len();
        if self.def.all_inputs {
            let all = if n >= 8 { 0xff } else { (1u16 << n) as u8 - 1 };
            self.inputs == all
        } else {
            self.inputs != 0
        }
    }

    /// Has a delay or revert trailer: it latches when it fires.
    pub fn has_trailer(&self) -> bool {
        self.def.delay_ticks != 0 || self.def.revert_after_ticks != 0
    }

    /// Evaluate after the inputs were collected and due events ran; queues the events.
    pub fn evaluate(&mut self, index: usize, out: &mut Vec<Event>) {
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
            self.release_due = false;
            // Bit 8 (0x100) = re-arm the gate after this event runs. The original sets it with
            // byte-sized bset on a word variable, i.e. the high byte's bit 0.
            let mut action = self.def.action_code;
            let mut inverse = action ^ 1;
            if self.has_trailer() {
                self.latched = true;
                if self.def.revert_after_ticks != 0 {
                    inverse |= REARM;
                } else {
                    action |= REARM;
                }
            }
            out.push(Event {
                remaining: self.def.delay_ticks,
                target,
                action,
                gate: Some(index),
                retry: false,
            });
            if self.def.revert_after_ticks != 0 {
                out.push(Event {
                    remaining: self.def.delay_ticks + self.def.revert_after_ticks,
                    target,
                    action: inverse,
                    gate: Some(index),
                    retry: false,
                });
            }
        } else if self.def.revert_on_release && (self.fired || self.release_due) {
            // retail ($2E90) re-queues this on every pass while released (D-G4: once), so it
            // lands after the gate's own delayed action even when the input lets go first (a
            // brick resets after a tick: an elevator's door closes after 16 ticks and must
            // open again, D-W4). Ours, once, runs after this gate's pending events.
            self.fired = false;
            self.release_due = false;
            let after = (out.iter())
                .filter(|e| e.gate == Some(index))
                .map(|e| e.remaining + 1)
                .max()
                .unwrap_or(0);
            out.push(Event {
                remaining: after,
                target,
                action: self.def.action_code ^ 1,
                gate: Some(index),
                retry: true,
            });
        }
    }
}
