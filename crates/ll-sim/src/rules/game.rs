//! The per-game rules interface (design.md "Architecture": rules that don't reduce to data plug
//! in per game). The world holds one (`World::rules`) and runs its combat through it.

use super::{Range, Rules};
use crate::{Game, Rng};

/// A hand weapon as the formulas see it: module damage and current / max condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponState {
    pub damage: Range,
    pub condition: i32,
    pub max_condition: i32,
}

/// `rand_range(lo, hi)` (`$11922`, combat.md): `lo + (RNG high word mod (hi − lo + 1))`.
/// It reads the current state without stepping the generator.
pub fn rand_range(rng: &Rng, lo: i32, hi: i32) -> i32 {
    let hi = hi.max(lo);
    lo + ((rng.0 >> 16) % (hi - lo + 1) as u32) as i32
}

/// Per-game rule code over a `Rules` value. Values come from `rules()`; methods hold the
/// formulas' shape.
pub trait GameRules: Send + Sync {
    fn rules(&self) -> &Rules;
    /// For live changes (the editor).
    fn rules_mut(&mut self) -> &mut Rules;

    /// To-hit chance 1..=99 (balance.md "To-hit"). `condition` is the hand weapon's.
    fn to_hit_chance(&self, attack: i32, defence: i32, condition: Option<i32>) -> i32;

    /// One d100 roll against `chance`; steps the RNG (`$1165A`).
    fn roll_hit(&self, rng: &mut Rng, chance: i32) -> bool;

    /// Party melee damage on a hit, before FORCE (combat.md "To-hit and damage"). Doesn't step
    /// the RNG: retail reads the state the hit roll left.
    fn melee_damage(
        &self,
        rng: &Rng,
        weapon: Option<WeaponState>,
        strength: i32,
        defence: i32,
    ) -> i32;

    /// Monster melee damage on a hit, by damage class, before FORCE (monsters.md, `$151B8`).
    fn monster_melee_damage(&self, rng: &Rng, class: i32, armour: i32) -> i32;

    /// An arrow's power at the shot (its `+0x1E`, `$1076C`): by the shooter's combat and magic
    /// levels and the shot's charge cost (combat.md "Bow").
    fn arrow_power(&self, combat_level: i32, magic_level: i32, cost: i32) -> i32;

    /// What an arrow of `power` does on impact against `defence` (armour); 0 means no damage
    /// (combat.md "The arrow").
    fn arrow_cut(&self, power: i32, defence: i32) -> i32;

    /// Arrow damage on impact; 0 means no damage (combat.md "The arrow").
    fn arrow_damage(&self, combat_level: i32, magic_level: i32, cost: i32, defence: i32) -> i32 {
        self.arrow_cut(self.arrow_power(combat_level, magic_level, cost), defence)
    }

    /// Damage per projectile of spell `id`, or None for a non-damage spell or no magic.
    fn spell_damage(&self, id: usize, power: i32, magic_level: i32) -> Option<i32>;

    /// A hit on a member split into (FORCE taken, HP taken) (combat.md `party_apply_damage`).
    fn force_soak(&self, hit: i32, force: i32) -> (i32, i32);

    /// A full party melee blow: the roll, then damage on a hit; None on a miss.
    fn party_melee(
        &self,
        rng: &mut Rng,
        combat_level: i32,
        weapon: Option<WeaponState>,
        strength: i32,
        defence: i32,
    ) -> Option<i32> {
        let chance = self.to_hit_chance(combat_level, defence, weapon.map(|w| w.condition));
        self.roll_hit(rng, chance)
            .then(|| self.melee_damage(rng, weapon, strength, defence))
    }
}

/// Shadowlands' rule code. Shadoworlds shares its combat code (shadoworlds-mechanics.md
/// "Combat and guns") and uses it too until its own rules are written.
#[derive(Debug, Clone)]
pub struct Shadowlands {
    pub rules: Rules,
}

impl Shadowlands {
    pub fn new(rules: Rules) -> Self {
        Shadowlands { rules }
    }

    /// Condition scaling (`$1193A`): `f = cond·256/max`, bounds `·f >> 8`, at least 1, hi ≥ lo.
    pub fn condition_scale(w: WeaponState) -> Range {
        let f = w.condition.max(0) * 256 / w.max_condition.max(1);
        let lo = ((w.damage[0] * f) >> 8).max(1);
        let hi = ((w.damage[1] * f) >> 8).max(1).max(lo);
        [lo, hi]
    }

    /// The armour band cut `d − d/k` for defence ≥ the first cutting band.
    fn armour_cut(&self, d: i32, defence: i32) -> Option<i32> {
        let k = self.rules.melee.armour_cut_div.get(defence);
        (k > 0).then(|| d - d / k)
    }
}

impl GameRules for Shadowlands {
    fn rules(&self) -> &Rules {
        &self.rules
    }
    fn rules_mut(&mut self) -> &mut Rules {
        &mut self.rules
    }

    fn to_hit_chance(&self, attack: i32, defence: i32, condition: Option<i32>) -> i32 {
        let t = &self.rules.to_hit;
        let bonus = condition.map_or(0, |c| t.condition_bonus.get(c));
        (t.base + t.attack_mul * attack - (defence - t.defence_offset) + bonus).clamp(t.min, t.max)
    }

    fn roll_hit(&self, rng: &mut Rng, chance: i32) -> bool {
        let t = &self.rules.to_hit;
        let r = t.d100.get(rng.byte() as usize);
        r == t.always_hit || (r != t.always_miss && i32::from(r) <= chance)
    }

    fn melee_damage(
        &self,
        rng: &Rng,
        weapon: Option<WeaponState>,
        strength: i32,
        defence: i32,
    ) -> i32 {
        let [lo, hi] = weapon.map_or(self.rules.melee.fist, Self::condition_scale);
        let mut d = rand_range(rng, lo, hi) + self.rules.melee.strength_bonus.get(strength);
        if d < 0 {
            d = 1; // d == 0 stays 0 (combat.md "Zero-damage hits")
        }
        if let Some(cut) = self.armour_cut(d, defence) {
            d = cut.max(1);
        }
        d
    }

    fn monster_melee_damage(&self, rng: &Rng, class: i32, armour: i32) -> i32 {
        let [lo, hi] = self.rules.monsters.damage_class.at(class);
        let d = rand_range(rng, lo, hi);
        // TODO(combat.md "Monster melee"): whether the monster path also lifts a cut 0 to 1 is
        // undocumented; the measured rat drain (R2_balance_2) fits no lift.
        self.armour_cut(d, armour).unwrap_or(d)
    }

    fn arrow_power(&self, combat_level: i32, magic_level: i32, cost: i32) -> i32 {
        let bow = &self.rules.bow;
        bow.damage.at((combat_level + magic_level) / 2 + cost - 1)
    }

    fn arrow_cut(&self, power: i32, defence: i32) -> i32 {
        (power - self.rules.bow.armour.at(defence / 10)).max(0)
    }

    fn spell_damage(&self, id: usize, power: i32, magic_level: i32) -> Option<i32> {
        let magic = &self.rules.magic;
        let spell = magic
            .spells
            .get(id)
            .filter(|s| magic.available && s.damage != 0)?;
        Some(magic.base_damage(power, magic_level) * spell.damage + spell.damage_add)
    }

    fn force_soak(&self, hit: i32, force: i32) -> (i32, i32) {
        let f = &self.rules.force;
        if !f.soaks {
            return (0, hit.max(0));
        }
        let a = (hit / f.soak_div + f.soak_add)
            .min(force.max(0))
            .min(hit.max(0));
        (a, (hit - a).max(0))
    }
}

/// The rule code for a game, over its embedded rule set.
pub fn game_rules(game: Game) -> Box<dyn GameRules> {
    Box::new(Shadowlands::new(Rules::for_game(game)))
}
