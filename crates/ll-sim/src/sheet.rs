//! A member's character sheet and its life: hit points, FORCE, strength, levels and
//! experience, food and water, boosts; metabolism, level-ups, damage through FORCE, death,
//! bones and revival (docs/party.md "The party's records", "Food, water, rest";
//! docs/combat.md "Damage, HP and FORCE", "Death and resurrection", "Experience and levels").
//! The numbers come from the game's rules (`World::rules`).
//!
//! Departures (docs/deviations.md): an expiring boost removes only its own amount (D-F3);
//! armour is always the natural armour plus the worn shield plus active boosts (D-P5).

use crate::rules::{Rules, TemplateMember, rand_range};
use crate::sound::Sound;
use crate::world::World;

/// The party's scripts for idling, dying and getting up again (combat.md, Party animation
/// scripts; Shadoworlds' party module numbers them the same).
const IDLE_SCRIPT: u8 = 0;
const DEATH_SCRIPT: u8 = 3;
const REVIVAL_SCRIPT: u8 = 5;

/// The stats a member's records hold.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sheet {
    /// Up to 8 characters (ctrl `+0x7C`).
    pub name: String,
    /// HP (record `+0x20`). An invulnerable member's may go below 0 (design.md, Wizard mode).
    pub hp: i32,
    /// Max HP (ctrl `+0x50`), capped by `Rules::party.max_hp`.
    pub max_hp: i32,
    /// The FORCE pool (ctrl `+0x52`): soaks up to half + 1 of every hit.
    pub force: i32,
    /// Current strength (ctrl `+0x3C`), boosts included: melee bonus, capacity, throw range.
    pub strength: i32,
    /// Max strength (ctrl `+0x4C`): regeneration's ceiling.
    pub max_strength: i32,
    /// COMBAT LVL (record `+0x24`) and its XP (ctrl `+0x36`).
    pub combat_level: i32,
    pub combat_xp: i32,
    /// MAGIK LVL (ctrl `+0x3B`) and its XP (ctrl `+0x38`); Shadoworlds' TECH LVL, which
    /// nothing reads in play (shadoworlds-mechanics.md, Starting a game).
    pub magic_level: i32,
    pub magic_xp: i32,
    /// Food and water, 0–70 (ctrl `+0x41` / `+0x40`).
    pub food: i32,
    pub water: i32,
    /// Armour of the member itself, without shield or boosts: 0 for every retail character
    /// (the record's `+0x22` less the shield). Death sets it to 0.
    pub armour: i32,
    /// The food, water and regeneration countdowns (ctrl `+0x8A`, `+0x8C`, `+0x8E`).
    pub countdowns: [u32; 3],
    /// Potion (and later spell) boosts running.
    pub boosts: Vec<Boost>,
}

/// A temporary rise of a stat (combat.md, Armour; party.md, Eating and drinking).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Boost {
    pub stat: Stat,
    /// What it added (after the cap), and so what it takes away when it ends (D-F3).
    pub amount: i32,
    pub ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stat {
    Strength,
    Armour,
}

/// Where a member is between life and death (combat.md, Death and resurrection).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Life {
    Alive,
    /// HP reached 0: the death script plays for these ticks, then the death event.
    Dying(u32),
    /// Bones: the member follows them, and an altar brings it back.
    Dead,
    /// Revived, playing the revival script for these ticks.
    Reviving(u32),
}

impl Sheet {
    /// A quickstart character (party.md, The template party): its levels, strength and HP,
    /// food, water and FORCE full, armour 0, no XP, the awake countdowns.
    pub fn from_template(rules: &Rules, t: &TemplateMember, name: &str) -> Sheet {
        let p = &rules.party;
        let s = &rules.survival;
        Sheet {
            name: name.chars().take(8).collect(),
            hp: t.hp,
            max_hp: t.hp,
            force: p.max_force,
            strength: t.strength,
            max_strength: t.strength,
            combat_level: t.combat_level,
            combat_xp: 0,
            magic_level: t.magic_level,
            magic_xp: 0,
            food: p.max_food,
            water: p.max_water,
            armour: 0,
            countdowns: [s.food_period[0], s.water_period[0], s.regen_period[0]],
            boosts: Vec::new(),
        }
    }

    /// The wizard's sheet: the rules' wizard template under the wizard's name.
    pub fn wizard(rules: &Rules) -> Sheet {
        let w = &rules.wizard;
        let t = rules
            .party
            .template(&w.template)
            .expect("the wizard's template exists (validated)");
        Sheet::from_template(rules, t, &w.name)
    }

    /// The total of the boosts of one stat.
    pub fn boost(&self, stat: Stat) -> i32 {
        self.boosts
            .iter()
            .filter(|b| b.stat == stat)
            .map(|b| b.amount)
            .sum()
    }
}

impl World {
    /// Member `m`'s armour (record `+0x22`): its own, plus the worn shield's (slot 16, by
    /// frame), plus boosts, capped (combat.md, Armour; D-P5).
    pub fn armour(&self, m: usize) -> i32 {
        let Some(mb) = self.party.get(m) else {
            return 0;
        };
        let r = self.rules.rules();
        let shield = self.shield_armour(m);
        (mb.sheet.armour + shield + mb.sheet.boost(Stat::Armour)).min(r.armour.max.max(0))
    }

    /// Member `m` takes `amount` damage: added to its pending damage (ctrl `+0x44`) and
    /// counted whole in `damage_taken`, before FORCE soaks its share. The pending damage is
    /// applied at the end of the tick (`apply_damage`), so the hits of one tick are soaked
    /// together, as retail does. Not dealt by a party member (`damage_member_by`).
    pub fn damage_member(&mut self, m: usize, amount: u32) {
        self.damage_member_by(m, amount, None);
    }

    /// `damage_member`, dealt by party member `by` (friendly fire), marked as such
    /// (`crate::damage`).
    pub fn damage_member_by(&mut self, m: usize, amount: u32, by: Option<usize>) {
        self.mark(crate::damage::Struck::Member(m), amount, by);
        if let Some(mb) = self.party.get_mut(m) {
            mb.damage_taken += amount as u64;
            mb.recent_taken[0] = mb.recent_taken[0].saturating_add(amount);
            mb.pending = mb
                .pending
                .saturating_add(amount.min(i32::MAX as u32) as i32);
        }
    }

    /// `party_apply_damage` (`$1143A`), once per tick for each member not dead: FORCE soaks
    /// up to half + 1 of the pending damage (none without `Rules::force.soaks`: Shadoworlds'
    /// `$134AA`), the rest comes off HP (down to 0, or below for
    /// an invulnerable member), and damage that got through wakes a sleeper. Infinite FORCE
    /// refills the pool afterwards.
    pub(crate) fn apply_damage(&mut self) {
        let max_force = self.rules.rules().party.max_force;
        for m in 0..self.party.len() {
            let d = std::mem::take(&mut self.party[m].pending);
            if self.party[m].life == Life::Dead {
                continue;
            }
            if d > 0 {
                let force = self.party[m].sheet.force;
                let (soaked, through) = self.rules.force_soak(d, force);
                let mb = &mut self.party[m];
                mb.sheet.force -= soaked;
                if through > 0 {
                    mb.sheet.hp -= through;
                    if !mb.powers.invulnerable {
                        mb.sheet.hp = mb.sheet.hp.max(0);
                    }
                    mb.asleep = false;
                }
            }
            let mb = &mut self.party[m];
            if mb.powers.infinite_force {
                mb.sheet.force = max_force;
            }
        }
    }

    /// The life of the members each tick, before their orders (`game_tick_objects` `$FA52`
    /// steps 2–6): metabolism, level-ups, boost timers and encumbrance for the members on
    /// this level; the dying and the reviving count down; a mortal member at HP 0 starts
    /// dying; a dead member follows its bones.
    pub(crate) fn party_life_tick(&mut self) {
        for m in 0..self.party.len() {
            self.follow_bones(m);
            if self.party[m].level != self.level.index {
                continue;
            }
            match self.party[m].life {
                Life::Dead => continue,
                Life::Dying(t) => {
                    if t <= 1 {
                        self.member_died(m);
                    } else {
                        self.member_script_step(m);
                        self.party[m].life = Life::Dying(t - 1);
                    }
                    continue;
                }
                Life::Reviving(t) => {
                    if t <= 1 {
                        self.party[m].life = Life::Alive;
                        self.start_member_script_at(m, IDLE_SCRIPT, 0);
                    } else {
                        self.member_script_step(m);
                        self.party[m].life = Life::Reviving(t - 1);
                    }
                }
                Life::Alive => {}
            }
            let mb = &self.party[m];
            // a member at HP 0 starts dying, unless it is falling or climbing (combat.md,
            // Dying)
            if mb.sheet.hp <= 0 && !mb.powers.invulnerable && !mb.passing() {
                let t = self
                    .member_script_ticks(DEATH_SCRIPT, 2)
                    .unwrap_or(self.rules.rules().party.death_ticks)
                    .max(1);
                self.start_member_script_at(m, DEATH_SCRIPT, 0);
                let mb = &mut self.party[m];
                mb.life = Life::Dying(t);
                mb.order = None;
                mb.next = None;
                mb.acting = None;
                mb.attack = None;
                mb.cast = None;
                mb.target = None;
                mb.heading = None;
                continue;
            }
            self.metabolism(m);
            self.level_up(m);
            self.boost_timers(m);
            self.light_tick(m);
            self.encumbrance(m);
        }
    }

    /// Metabolism (`$FB62`): the food, water and regeneration countdowns, awake or asleep.
    /// Food and water at the player's FOOD and WATER rates (`World::balance`; off: never).
    fn metabolism(&mut self, m: usize) {
        let r = self.rules.rules();
        let s = r.survival.clone();
        let asleep = self.party[m].asleep as usize;
        let b = self.balance;
        let periods = [
            b.food.period(s.food_period[asleep], s.food_period[0]),
            b.water.period(s.water_period[asleep], s.water_period[0]),
            Some(s.regen_period[asleep]),
        ];
        let mut fired = [false; 3];
        let sh = &mut self.party[m].sheet;
        for k in 0..3 {
            let Some(period) = periods[k] else { continue };
            // asleep, the countdowns run at the short periods at once
            sh.countdowns[k] = sh.countdowns[k].min(period).saturating_sub(1);
            if sh.countdowns[k] == 0 {
                sh.countdowns[k] = period.max(1);
                fired[k] = true;
            }
        }
        if fired[0] {
            sh.food = (sh.food - 1).max(0);
        }
        // Shadoworlds' water never changes (`Rules::survival.water_drains`)
        if fired[1] && s.water_drains {
            sh.water = (sh.water - 1).max(0);
        }
        if !fired[2] {
            return;
        }
        if sh.food > 0 && sh.water > 0 {
            // strength +3 up to max, then HP +3 up to max (only while below it)
            if sh.strength < sh.max_strength {
                sh.strength = (sh.strength + s.regen_amount).min(sh.max_strength);
            } else if sh.hp < sh.max_hp {
                sh.hp = (sh.hp + s.regen_amount).min(sh.max_hp);
            }
            return;
        }
        // starvation: strength −1, or −3 with both empty, down to 1; then damage
        let amount = if sh.food == 0 && sh.water == 0 {
            s.starve_both
        } else {
            s.starve_one
        };
        if sh.strength > 1 {
            sh.strength = (sh.strength - amount).max(1);
        } else {
            self.damage_member(m, amount.max(0) as u32);
        }
    }

    /// `party_level_up` (`$16464`): at most one combat and one magic level per tick, when the
    /// XP exceeds the threshold, which is subtracted. Gains raise the maxima only; both rolls
    /// of a level-up read the same RNG state.
    fn level_up(&mut self, m: usize) {
        let r = self.rules.rules();
        let (x, p) = (&r.experience, &r.party);
        let sh = &self.party[m].sheet;
        let combat = (sh.combat_level < p.max_level
            && sh.combat_xp > x.combat_to_next(sh.combat_level))
        .then(|| {
            (
                x.combat_to_next(sh.combat_level),
                rand_range(
                    &self.rng,
                    x.combat_level_strength[0],
                    x.combat_level_strength[1],
                ),
                rand_range(&self.rng, x.combat_level_hp[0], x.combat_level_hp[1]),
            )
        });
        let magic = (sh.magic_level < p.max_level && sh.magic_xp > x.magic_to_next(sh.magic_level))
            .then(|| {
                (
                    x.magic_to_next(sh.magic_level),
                    rand_range(&self.rng, x.magic_level_hp[0], x.magic_level_hp[1]),
                )
            });
        let (max_level, max_strength, max_hp) = (p.max_level, p.max_strength, p.max_hp);
        let sh = &mut self.party[m].sheet;
        if let Some((th, ds, dh)) = combat {
            sh.combat_xp -= th;
            sh.combat_level = (sh.combat_level + 1).min(max_level);
            sh.max_strength = (sh.max_strength + ds).min(max_strength);
            sh.max_hp = (sh.max_hp + dh).min(max_hp);
        }
        if let Some((th, dh)) = magic {
            sh.magic_xp -= th;
            sh.magic_level = (sh.magic_level + 1).min(max_level);
            sh.max_hp = (sh.max_hp + dh).min(max_hp);
        }
        // `$164A0` (combat), `$1653A` (magic): one sound each; one per tick is kept
        if combat.is_some() || magic.is_some() {
            self.member_sound(m, Sound::LevelUp);
        }
    }

    /// Boost timers (ctrl `+0x70`/`+0x76`): when one runs out it takes away its own amount
    /// (D-F3; retail resets armour to the shield and strength to max).
    fn boost_timers(&mut self, m: usize) {
        let sh = &mut self.party[m].sheet;
        let mut ended = Vec::new();
        sh.boosts.retain_mut(|b| {
            b.ticks = b.ticks.saturating_sub(1);
            if b.ticks == 0 {
                ended.push(*b);
            }
            b.ticks != 0
        });
        for b in ended {
            if b.stat == Stat::Strength {
                sh.strength = (sh.strength - b.amount).max(1);
            }
        }
    }

    /// Add a boost of `amount` (capped so the stat stays ≤ the rules' cap) for `ticks`.
    pub(crate) fn add_boost(&mut self, m: usize, stat: Stat, amount: i32, ticks: u32) {
        let r = self.rules.rules();
        let cap = match stat {
            Stat::Strength => r.party.max_strength,
            Stat::Armour => r.armour.max,
        };
        let now = match stat {
            Stat::Strength => self.party[m].sheet.strength,
            Stat::Armour => self.armour(m),
        };
        let amount = amount.min(cap - now).max(0);
        let sh = &mut self.party[m].sheet;
        if stat == Stat::Strength {
            sh.strength += amount;
        }
        sh.boosts.push(Boost {
            stat,
            amount,
            ticks: ticks.max(1),
        });
    }

    /// Encumbrance (`$E178`): overloaded while the carried weight (`carried_weight`) is over
    /// `(strength + 30)·4`. Overloading halves the step; when it ends the member snaps back
    /// onto the 1/8-cell lattice.
    fn encumbrance(&mut self, m: usize) {
        let cap = self
            .rules
            .rules()
            .party
            .capacity(self.party[m].sheet.strength);
        let over = self.carried_weight(m) > cap;
        let mb = &mut self.party[m];
        if mb.overloaded && !over {
            mb.body.x = crate::party::snap(mb.body.x);
            mb.body.y = crate::party::snap(mb.body.y);
        }
        mb.overloaded = over;
    }

    /// The death event (`party_member_died` `$10024`): bones at the member's position holding
    /// its FORCE + 1, the inventory laid out in its cell, effects reset (armour 0, strength =
    /// max, boosts cleared). The member is out of play until revived. With
    /// `Rules::party.bones_frame_member` the bones' frame is the member number (Shadoworlds'
    /// DNA POD, a capsule in the member's colour).
    fn member_died(&mut self, m: usize) {
        let (x, y) = (self.party[m].body.x, self.party[m].body.y);
        let force = self.party[m].sheet.force;
        if let Some(bones_type) = self.type_with_item(crate::behaviour::ItemKind::Bones) {
            let i = self.place(&bones_type, x, y, serde_json::Value::Null);
            let b = &mut self.level.objects[i];
            b.charges = force + 1;
            b.max_charges = force + 1;
            b.bones_of = Some(m);
            if self.rules.rules().party.bones_frame_member {
                self.level.objects[i].frame = m as u16;
            }
        }
        self.spill_inventory(m);
        self.last_death = Some(self.tick);
        let mb = &mut self.party[m];
        mb.life = Life::Dead;
        mb.light = None;
        mb.body.hidden = true;
        mb.asleep = false;
        mb.overloaded = false;
        let sh = &mut mb.sheet;
        sh.boosts.clear();
        sh.armour = 0;
        sh.strength = sh.max_strength;
    }

    /// While dead, the member stands where its bones are, on their level (`tbones+$4C`; the
    /// bones' carrier, if carried).
    fn follow_bones(&mut self, m: usize) {
        if self.party[m].life != Life::Dead {
            return;
        }
        let here = self.level.index;
        let found = self
            .level
            .objects
            .iter()
            .find(|o| !o.gone && o.bones_of == Some(m))
            .map(|o| (here, o.x, o.y))
            .or_else(|| {
                self.stored.values().find_map(|l| {
                    l.objects
                        .iter()
                        .find(|o| !o.gone && o.bones_of == Some(m))
                        .map(|o| (l.index, o.x, o.y))
                })
            });
        if let Some((l, x, y)) = found {
            let mb = &mut self.party[m];
            mb.level = l;
            mb.body.x = x;
            mb.body.y = y;
        }
    }

    /// Ticks of the dying or the revival: one per step of the party's script `script` up to
    /// the step that raises event bit `event` (the death event 2, the revival's end 1), and
    /// the tick that acts on it. Shadowlands' death: 9 steps, so 10 ticks from HP 0 to the
    /// death event, as measured (combat.md, Death and resurrection); its revival 8 steps.
    /// None when the party has no such script (the rules' `death_ticks` / `revive_ticks`).
    fn member_script_ticks(&self, script: u8, event: u8) -> Option<u32> {
        let s = self.scripts("tplayer")?;
        let mut a = crate::anim::AnimState {
            script,
            ..Default::default()
        };
        // no party death or revival script draws random numbers; a throwaway stream anyway
        let mut rng = crate::Rng(1);
        (1..=64)
            .find(|_| {
                a.step(s, &mut rng);
                a.events & (1 << event) != 0
            })
            .map(|n| n + 1)
    }

    /// Revive the member whose bones `bones` are (an altar, combat.md Resurrection): HP 1,
    /// FORCE as it was at death, standing where the bones are (in their carrier's cell);
    /// the bones vanish. The revival script plays before it can act.
    pub(crate) fn revive(&mut self, bones: usize) {
        let Some(b) = self.level.objects.get(bones).filter(|b| !b.gone) else {
            return;
        };
        let Some(m) = b.bones_of.filter(|&m| m < self.party.len()) else {
            return;
        };
        let (x, y, force) = (b.x, b.y, (b.charges - 1).max(0));
        self.consume_item(bones);
        let t = self
            .member_script_ticks(REVIVAL_SCRIPT, 1)
            .unwrap_or(self.rules.rules().party.revive_ticks);
        let here = self.level.index;
        self.start_member_script_at(m, REVIVAL_SCRIPT, 0);
        let mb = &mut self.party[m];
        mb.life = Life::Reviving(t.max(1));
        mb.body.hidden = false;
        mb.body.x = x;
        mb.body.y = y;
        mb.body.facing = 0;
        mb.level = here;
        mb.sheet.hp = 1;
        mb.sheet.force = force;
        mb.pending = 0;
    }

    /// Have all members died? (combat.md, Game over: all four dead.)
    pub fn party_dead(&self) -> bool {
        !self.party.is_empty() && self.party.iter().all(|m| m.life == Life::Dead)
    }
}
