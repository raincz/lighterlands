//! The member panel's buttons (retail `panel_button_jt` `$A800`; ui.md, Buttons; party.md,
//! Commands and the leader): what a press does to the member, and which cursor mode it
//! leaves on. The cursor mode is the front end's state (it decides what a world click
//! means); it hands the mode in and gets the new one back. Holding a button (the ring's
//! repeat, the torch) is input timing, also the front end's.

use crate::World;
use crate::behaviour::ItemKind;
use crate::items::HAND;
use crate::sheet::Life;

/// The seven buttons, in retail's order (`$A800`; their zones on the figure come from the
/// bake, `ui/panel.json`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Button {
    /// 0, the upper arrow: rotate the ring forward (the hand goes to slot 15).
    RingForward,
    /// 1, the lower arrow: rotate the ring back (slot 15 becomes the hand).
    RingBack,
    /// 2, the right leg: the walk cursor.
    Walk,
    /// 3, the left arm: the attack/use cursor; held with a torch in hand, light it or put
    /// it out.
    AttackUse,
    /// 4, the right arm: the take cursor; in the attack/use cursor with a hand item, the
    /// put/throw cursor.
    Take,
    /// 5, the left leg: the walk-in-formation cursor.
    Formation,
    /// 6, the head: the examine cursor; in the attack/use cursor with something edible in
    /// the hand, eat or drink it now.
    Head,
}

impl Button {
    pub const ALL: [Button; 7] = [
        Button::RingForward,
        Button::RingBack,
        Button::Walk,
        Button::AttackUse,
        Button::Take,
        Button::Formation,
        Button::Head,
    ];

    /// The button a bake's `action` name stands for (`ui/panel.json` → `buttons`).
    pub fn from_action(action: &str) -> Option<Button> {
        Some(match action {
            "rotate_ring_forward" => Button::RingForward,
            "rotate_ring_back" => Button::RingBack,
            "walk" => Button::Walk,
            "attack_use" => Button::AttackUse,
            "take" => Button::Take,
            "walk_formation" => Button::Formation,
            "examine" => Button::Head,
            _ => return None,
        })
    }

    /// A ring button: lit only while held, repeating while held.
    pub fn is_ring(self) -> bool {
        matches!(self, Button::RingForward | Button::RingBack)
    }
}

/// A cursor mode a button turns on (party.md, cursor modes `$AB9C`): what a click on the
/// world means while it is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Mode {
    /// 2: walk to the clicked point, the leader alone.
    Walk,
    /// 4: walk in formation: the leader to the clicked point, the party following it, each
    /// member of its grid to its spot around wherever the leader is
    /// (`World::order_lead_walk`; D-C19).
    Formation,
    /// 3: take the clicked item, or pull the clicked lever or brick.
    Take,
    /// 5: put the hand item down near the member (`order_put_or_throw`), else throw it.
    PutThrow,
    /// 6: attack the clicked creature, or use the hand item on an altar, fountain, lock or
    /// slot.
    AttackUse,
    /// `$A`: read a sign, drink at a fountain, eat or drink food or a flask on the floor.
    Examine,
}

impl Mode {
    /// The button whose part lights for this mode. Put/throw lights both arms: the take
    /// button's part and the attack button's (`$A95C`).
    pub fn button(self) -> Button {
        match self {
            Mode::Walk => Button::Walk,
            Mode::Formation => Button::Formation,
            Mode::Take | Mode::PutThrow => Button::Take,
            Mode::AttackUse => Button::AttackUse,
            Mode::Examine => Button::Head,
        }
    }

    /// The mode stays on after a click that gave an order: walk, formation, take and
    /// attack/use do (their handlers keep the mode, interaction.md "Walk and attack repeat
    /// while held"; take and use return to their mode on release); put/throw and examine
    /// drop back to no mode (`$B5AA`, `$ACDA`).
    pub fn stays(self) -> bool {
        !matches!(self, Mode::PutThrow | Mode::Examine)
    }
}

/// What a member's panel picture shows (`$123DC`…`$1276C`; ui.md, What the panel shows).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Portrait {
    /// Dead (the dead mask): the skull.
    Skull,
    /// The leader: the figure with the selected parts lit, wherever it is.
    Leader,
    /// Available: the figure.
    Figure,
    /// On another level: the away emblem.
    Away,
    /// Out of the leader's sight: the member's face.
    Face,
}

impl World {
    /// Each member's panel picture, first match wins: dead, the leader, available (on this
    /// level, its cell in the leader's sight: `visible_cells`), away (another level), else
    /// its face. Retail's dead mask is set by the death event, so a dying member still shows
    /// its figure.
    pub fn portraits(&self) -> Vec<Portrait> {
        let seen = self.visible_cells(self.leader);
        (self.party.iter().enumerate())
            .map(|(m, mb)| {
                if mb.life == Life::Dead {
                    Portrait::Skull
                } else if m == self.leader {
                    Portrait::Leader
                } else if mb.level != self.level.index {
                    Portrait::Away
                } else if seen.contains(&mb.body.cell()) {
                    Portrait::Figure
                } else {
                    Portrait::Face
                }
            })
            .collect()
    }

    /// Before any panel button acts (`$AA28`): member `m` wakes and its pending action is
    /// cancelled: no walk, no waiting order, no attack (after the swing under way, as a
    /// walk order ends one, D-C6). An action already under way (an item script counting to
    /// its event) finishes (deviations.md D-C13).
    pub fn panel_cancel(&mut self, m: usize) {
        if self.party.get(m).is_none() {
            return;
        }
        self.end_attack_for_walk(m);
        let mb = &mut self.party[m];
        mb.asleep = false;
        mb.target = None;
        mb.heading = None;
        mb.order = None;
        mb.next = None;
    }

    /// Member `m` presses panel button `b` while cursor mode `mode` is on; the mode it
    /// leaves on. A member that is dead (or dying, reviving) gets no button (retail's mode
    /// 7, `$A68A`); any other press wakes it and cancels its pending action first
    /// (`panel_cancel`). Then (`$A800`):
    /// - the ring buttons rotate the ring one step, and leave no mode (`$ACF8`: on release
    ///   the mode returns to 0);
    /// - walk, formation and attack/use turn their mode on; formation also starts the party
    ///   following `m` (`order_assemble`: retail's formation bit, `$A9B4`, `$100F6`; party.md,
    ///   Formations), the others taking their places around it where it stands, on every
    ///   press, so a second press stops `m` and they re-assemble; walk stops the following
    ///   (retail's walk button clears the bit: the others stay where they are);
    /// - take turns on put/throw in the attack/use mode with a hand item, else take;
    /// - the head eats or drinks the hand item now in the attack/use mode when it is food
    ///   or a flask (module `+0x25` bit 5), leaving no mode; else it turns on examine.
    pub fn panel_press(&mut self, m: usize, b: Button, mode: Option<Mode>) -> Option<Mode> {
        if !self.party.get(m).is_some_and(|mb| mb.life == Life::Alive) {
            return None;
        }
        self.panel_cancel(m);
        let hand = self.slot_object(m, HAND).and_then(|o| o.item_kind());
        let attack = mode == Some(Mode::AttackUse);
        match b {
            Button::RingForward | Button::RingBack => {
                self.ring_arrow(m, b == Button::RingForward);
                None
            }
            Button::Walk => {
                self.stop_follow();
                Some(Mode::Walk)
            }
            Button::Formation => {
                self.order_assemble(m);
                Some(Mode::Formation)
            }
            Button::AttackUse => Some(Mode::AttackUse),
            Button::Take if attack && hand.is_some() => Some(Mode::PutThrow),
            Button::Take => Some(Mode::Take),
            Button::Head if attack && matches!(hand, Some(ItemKind::Food | ItemKind::Flask)) => {
                self.consume(m, HAND);
                None
            }
            Button::Head => Some(Mode::Examine),
        }
    }

    /// Is floor point (x, y) near enough to member `m` for the put/throw cursor to put there
    /// rather than throw (`$B4E4`–`$B506`): max(|dx|, |dy|) + min(|dx|, |dy|) / 4 < `$100`.
    pub fn put_near(&self, m: usize, x: i32, y: i32) -> bool {
        self.party.get(m).is_some_and(|mb| {
            let (dx, dy) = ((x - mb.body.x).abs(), (y - mb.body.y).abs());
            dx.max(dy) + dx.min(dy) / 4 < crate::CELL
        })
    }

    /// The put/throw cursor's click at floor point (x, y) (mode 5, `ui_mode_put_throw`
    /// `$B470`): a point near member `m` gets the hand item put down there (command 2), a
    /// farther one gets it thrown (command 5). Near is retail's octagonal distance
    /// max(|dx|, |dy|) + min(|dx|, |dy|) / 4 < `$100` (`$B4E4`–`$B506`, the throw path at
    /// `$B5B8`) **[static]**. Retail also takes the click only on a visible cell (`$B4BA`,
    /// map_slots bit 7) and has its own rules for a put against a wall (`$B50A`–`$B52C`):
    /// the front end checks those (`ll_input::FloorClick`), with `put_near`.
    pub fn order_put_or_throw(&mut self, m: usize, x: i32, y: i32) -> bool {
        self.order_put_or_throw_with(m, x, y, None)
    }

    /// `order_put_or_throw` with the item `with` names (`items::With`).
    pub fn order_put_or_throw_with(
        &mut self,
        m: usize,
        x: i32,
        y: i32,
        with: crate::items::With,
    ) -> bool {
        if self.party.get(m).is_none() {
            return false;
        }
        if self.put_near(m, x, y) {
            self.order_put_with(m, x, y, with)
        } else {
            self.order_throw_with(m, x, y, with)
        }
    }

    /// What gives member `m` its light (`gives_light`), for the flame's hover hint, one line
    /// each: a lit item in slots 0–15 by its name (a torch with its fuel and about how long
    /// it burns on, at the LIGHT rate: `World::balance`), the LIGHT spell with about how long
    /// it shines on, a light of its own. Empty when it gives none.
    pub fn light_status(&self, m: usize) -> Vec<String> {
        let Some(mb) = self.party.get(m) else {
            return Vec::new();
        };
        let r = self.rules.rules();
        let tps = r.ticks_per_second.max(1.0);
        let left = |ticks: u64| {
            let s = (ticks as f32 / tps).round() as u64;
            if s < 60 {
                format!("ABOUT {s} S LEFT")
            } else {
                format!("ABOUT {} MIN LEFT", (s + 30) / 60)
            }
        };
        let mut out = Vec::new();
        for slot in 0..crate::items::RING {
            let Some(i) = self.slot(m, slot) else {
                continue;
            };
            let o = &self.level.objects[i];
            if !(o.lit && o.glow.is_some()) {
                continue;
            }
            let name = self.item_name(i);
            if o.item_kind() == Some(crate::behaviour::ItemKind::Torch) {
                let burn = r.torch.burn_ticks;
                let fuel = o.charges.max(1);
                let time = match self.balance.light.period(burn, burn) {
                    None => "IT DOESN'T BURN DOWN".to_string(),
                    // out at fuel 1: the points still to burn, the current one part done
                    Some(p) => left(
                        ((fuel - 1).max(0) as u64).saturating_sub(1) * p as u64
                            + if o.burn > 0 { o.burn as u64 } else { p as u64 },
                    ),
                };
                out.push(format!("{name}: FUEL {fuel}, {time}"));
            } else {
                out.push(format!("{name}: LIT"));
            }
        }
        if let Some(l) = mb.light {
            let fade = r.magic.light_fade_per_tick.max(1) as u64;
            let fading = (l.intensity.max(0) as u64).div_ceil(fade);
            // the hold's retail ticks at the LIGHT rate (`World::light_tick`); off, it holds
            let burn = r.torch.burn_ticks.max(1) as u64;
            let hold = self
                .balance
                .light
                .period(burn as u32, burn as u32)
                .map(|n| {
                    (l.hold as u64 * n as u64)
                        .saturating_sub(l.carry as u64)
                        .div_ceil(burn)
                });
            let time = match hold {
                _ if l.fading => format!("FADING, {}", left(fading)),
                None => "IT HOLDS".to_string(),
                Some(h) if l.paused => left(h),
                Some(h) => left(h + (l.full.max(0) as u64).div_ceil(fade)),
            };
            out.push(if l.paused {
                format!("PAUSED MAGIC LIGHT: {time}")
            } else {
                format!("LIGHT SPELL: {time}")
            });
        }
        if mb.powers.light {
            out.push("A LIGHT OF ITS OWN".to_string());
        }
        out
    }

    /// An item's name for the panel's hints: the hint table's (`name_of`), upper case.
    fn item_name(&self, i: usize) -> String {
        self.name_of(i)
            .map_or_else(|| "LIGHT".to_string(), |n| n.to_uppercase())
    }

    /// Member `m` gives light (ctrl `+0x2A` bit 0, `$E2C0`; the panel's flame): a LIGHT spell
    /// running on it, a lit emitter in slots 0–15, or a light of its own (the wizard's).
    pub fn gives_light(&self, m: usize) -> bool {
        let Some(mb) = self.party.get(m) else {
            return false;
        };
        mb.powers.light
            || mb.light.is_some_and(|l| !l.paused)
            || (0..crate::items::RING).any(|s| {
                self.slot_object(m, s)
                    .is_some_and(|o| o.lit && o.glow.is_some())
            })
    }

    /// Member `m`'s LIGHT spell is paused (DOUSE LIGHT, D-C40): the panel's flame shows it
    /// can be relit.
    pub fn light_paused(&self, m: usize) -> bool {
        self.party
            .get(m)
            .and_then(|mb| mb.light)
            .is_some_and(|l| l.paused)
    }
}
