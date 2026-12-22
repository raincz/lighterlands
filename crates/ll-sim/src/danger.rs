//! Danger signs (design.md, Playtest round two, 5; an Enhancement, the front end's DANGER
//! SIGNS): retail's monsters have no classes, so a deadly one looks like a harmless one. Each
//! monster's danger is read from its own record as three scales, each relative to the most
//! dangerous monster in the whole game's data (the user, 2026-12-22): rebalanced damage
//! tables rescale the signs instead of breaking them, and every game (Shadoworlds' numbers
//! included) gets its own scale without bands to tune. The renderer draws them
//! procedurally from the fractions.
//!
//! - **Melee:** its blow's top damage (the rules' damage class table); 0 for a creature that
//!   doesn't attack.
//! - **Fire:** fireball damage per game tick, as the ranged roll gives it: balls per attack
//!   (a volley's three) × a ball's damage (attack + `monsters.ranged_damage_add`) × the
//!   roll's chance ((255 − T) / 256, T by aggression) / its cooldown (T AI ticks) / the AI
//!   period (`monster.rs`, the ranged roll).
//! - **Toughness:** its starting HP (999 is all but unkillable).

use crate::monster::MonsterAi;
use crate::world::World;

/// A monster's danger (`World::danger`): each scale 0–1, a fraction of the game's most
/// dangerous value on that scale.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Danger {
    pub melee: f32,
    pub fire: f32,
    pub toughness: f32,
}

/// The raw values a scale is a fraction of (`raw`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Raw {
    melee: f32,
    fire: f32,
    toughness: f32,
}

impl World {
    /// The danger of object `i` (on the current level): a living monster's, else None.
    pub fn danger(&self, i: usize) -> Option<Danger> {
        let o = self.level.objects.get(i).filter(|o| !o.gone && !o.hidden)?;
        let a = o.monster.as_ref().filter(|a| a.hp > 0)?;
        let r = self.raw_danger(a, o.beh.attacks.unwrap_or_default());
        let top = self.danger_top();
        let of = |v: f32, m: f32| {
            if m > 0.0 {
                (v / m).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Some(Danger {
            melee: of(r.melee, top.melee),
            fire: of(r.fire, top.fire),
            toughness: of(r.toughness, top.toughness),
        })
    }

    /// A monster's raw danger values (see the module).
    fn raw_danger(&self, a: &MonsterAi, attacks: crate::behaviour::Attacks) -> Raw {
        let r = self.rules.rules();
        let melee = if a.attack == 0 {
            0.0
        } else {
            r.monsters.damage_class.get(a.damage_class as usize)[1] as f32
        };
        let fire = if a.ranged && (attacks.single || attacks.volley) {
            let balls = if attacks.volley { 3.0 } else { 1.0 };
            let ball = (a.attack as i32 + r.monsters.ranged_damage_add).max(0) as f32;
            // the ranged roll (`monster.rs`): T by aggression, the cooldown T AI ticks
            let t = (((10u8.wrapping_sub(a.aggression.wrapping_add(1))).wrapping_mul(8))
                .wrapping_add(0x14))
            .max(1) as f32;
            let chance = (255.0 - t).max(0.0) / 256.0;
            balls * ball * chance / t / (a.period as f32 + 1.0)
        } else {
            0.0
        };
        Raw {
            melee,
            fire,
            toughness: a.max_hp as f32,
        }
    }

    /// The highest raw values over every monster placed in the game's data (all levels),
    /// found once per world (the rules they depend on don't change in play).
    fn danger_top(&self) -> Raw {
        *self.danger_top.get_or_init(|| {
            let mut top = Raw::default();
            for objs in &self.data.objects {
                for o in objs {
                    let Some(def) = self.data.types.get(&o.type_name) else {
                        continue;
                    };
                    if !def.behaviour.monster {
                        continue;
                    }
                    let a = MonsterAi::from_params(&o.params);
                    let r = self.raw_danger(&a, def.behaviour.attacks.unwrap_or_default());
                    top.melee = top.melee.max(r.melee);
                    top.fire = top.fire.max(r.fire);
                    top.toughness = top.toughness.max(r.toughness);
                }
            }
            top
        })
    }
}
