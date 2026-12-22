//! Rules as data (design.md "Rules as data, and an in-game rulebook"): every formula constant
//! and table of docs/balance.md in one `Rules` value, from `rules/<game>.toml`.
//!
//! The rule files are part of the code: compiled in, with no runtime override (decided
//! 2026-12-06). We rebalance by editing them; the editor may change a `Rules` value live, in
//! memory.
//!
//! - `Rules`: the data, in sections that mirror balance.md;
//! - `Table` / `Bands`: lookups that clamp what retail overflows (design.md);
//! - `GameRules`: the per-game formulas that don't reduce to data (rolls, effects);
//! - `rulebook`: the human-readable rulebook generated from a `Rules` value.

mod game;
pub mod rulebook;
mod table;

pub use game::{GameRules, Shadowlands, WeaponState, game_rules, rand_range};
pub use table::{Bands, Range, Table};

use crate::Game;
use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The embedded retail rule sets.
const SHADOWLANDS: &str = include_str!("../../rules/shadowlands.toml");
const SHADOWORLDS: &str = include_str!("../../rules/shadoworlds.toml");

/// One game's rules. Field docs give the meaning; values and citations are in the TOML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// The game id (`Game::id`).
    pub game: String,
    /// The retail tick rate the game runs at by default (party.md, Time and Timing in the
    /// DOS versions; the TICK RATE setting scales it): the walk step is 1/8 cell per tick in
    /// every version, so this alone sets the pace.
    pub ticks_per_second: f32,
    pub party: Party,
    pub wizard: Wizard,
    pub experience: Experience,
    pub to_hit: ToHit,
    pub melee: Melee,
    pub bow: Bow,
    pub thrown: Thrown,
    pub falls: Falls,
    pub armour: Armour,
    pub force: Force,
    pub survival: Survival,
    pub potions: Potions,
    pub torch: Torch,
    pub day: Day,
    pub items: Items,
    pub magic: Magic,
    pub monsters: Monsters,
    /// Shadoworlds only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guns: Option<Guns>,
    /// Head lamps (`crate::lamp`); Shadoworlds only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lamp: Option<Lamp>,
    /// Stasis pods (objects with the `pod` behaviour); Shadoworlds only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pods: Option<Pods>,
    /// The effect each event plays (sound.md "Every event and its effect"; `crate::sound`).
    #[serde(default)]
    pub sounds: BTreeMap<crate::sound::Sound, crate::sound::SoundRef>,
}

/// balance.md "The party".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub max_level: i32,
    pub max_hp: i32,
    pub max_strength: i32,
    pub max_food: i32,
    pub max_water: i32,
    pub max_force: i32,
    /// Carrying capacity is strength + this, in kg.
    pub carry_base_kg: f32,
    pub overload_speed_div: i32,
    /// Bones count this many times their weight (encumbrance, plates).
    pub bones_weight_mul: i32,
    /// Weight units (record `+0x1A`) per kg.
    pub weight_units_per_kg: i32,
    /// A member's own weight (`tplayer` `+0x26`), and its factor on floor plates.
    pub body_weight: i32,
    pub plate_weight_mul: i32,
    /// Ticks from arriving to the action (take, put, use, operate, examine): at a wall
    /// object, and on the floor.
    pub action_ticks_wall: u32,
    pub action_ticks_floor: u32,
    /// Ticks from HP 0 to the death event, and of the revival.
    pub death_ticks: u32,
    pub revive_ticks: u32,
    /// Game ticks from the last member's death event (all four dead) to the game-over
    /// message (`$17DFA`).
    pub game_over_ticks: u64,
    /// The game-over message's lines (`game_over_text` `$17EAC`), shown in the message box.
    pub game_over_text: Vec<String>,
    /// Where a dead member's inventory is laid out in its cell: x and y low-byte ranges and
    /// the step, row by row.
    pub death_layout_x: [i32; 2],
    pub death_layout_y: [i32; 2],
    pub death_layout_step: i32,
    /// A dead member's bones show their member: frame = the member number (Shadoworlds' DNA
    /// POD, four capsules in the member colours); else frame 0.
    pub bones_frame_member: bool,
    /// The type drawn over each member as its visor (Shadoworlds' `tvisor`: the helmet,
    /// drawn unshaded where retail's visor sync `$1014` leaves it so); none in Shadowlands.
    #[serde(default)]
    pub visor: Option<String>,
    pub creation: Creation,
    /// The new game's party: `template`, in order, as members 0–3.
    pub quick_start: QuickStart,
    pub template: Vec<TemplateMember>,
}

/// A new game with the template party (party.md, The template party; `party_place_start`
/// `$42AC`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickStart {
    /// Whether the game's template party is known well enough to play: otherwise only
    /// wizard mode runs.
    pub enabled: bool,
    /// The start cell on the bake's start level; member n stands at its quarter-cell spot.
    pub cell: [i32; 2],
    /// The facing every member starts with (0 north, clockwise).
    pub facing: u8,
}

impl Party {
    /// The quickstart template named `name`.
    pub fn template(&self, name: &str) -> Option<&TemplateMember> {
        self.template
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// Carrying capacity at `strength`, in weight units (`(strength + 30)·4`, party.md).
    pub fn capacity(&self, strength: i32) -> i32 {
        (strength + self.carry_base_kg as i32) * self.weight_units_per_kg
    }
}

/// The wizard (design.md "Wizard mode"): its template, name and kit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wizard {
    pub template: String,
    pub name: String,
    /// Its magic level, over the template's (a wizard power: casts every spell from 4).
    #[serde(default)]
    pub magic_level: Option<i32>,
    #[serde(default)]
    pub kit: Vec<KitItem>,
}

/// One item the wizard starts with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitItem {
    /// The type name (the game's data).
    #[serde(rename = "type")]
    pub type_name: String,
    /// Inventory slot: 0 the hand, 1–15 the pack, 16 the armour slot.
    pub slot: usize,
    #[serde(default)]
    pub frame: u16,
    /// Condition, fuel, power or nourishment (`+0x1E`, and its maximum).
    #[serde(default)]
    pub charges: Option<i32>,
    /// A book's pages: a scroll of each of these spells (`Magic::spell_id`), of the book's
    /// `charges` as power, in the game's scroll type (the item type of kind scroll).
    #[serde(default)]
    pub pages: Vec<String>,
}

/// balance.md "Character creation".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creation {
    pub slider_sum: Range,
    pub combat_level: Range,
    pub magic_level: Range,
    pub strength: Range,
    pub hp: Range,
}

/// balance.md "Template party".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateMember {
    /// Retail's record name (the profession), also the template's key.
    pub name: String,
    /// The name the member gets in a new game, at most 8 characters (ctrl `+0x7C`); the
    /// template's `name` without one.
    #[serde(default)]
    pub given_name: Option<String>,
    pub combat_level: i32,
    /// Ctrl `+0x3B`: Shadowlands' MAGIK LVL, Shadoworlds' TECH LVL (written `tech_level`).
    #[serde(alias = "tech_level")]
    pub magic_level: i32,
    pub strength: i32,
    pub hp: i32,
}

/// balance.md "Experience", "Per level-up".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    pub combat_per_swing: i32,
    pub combat_per_damage: i32,
    /// Added to the scroll power per cast.
    pub magic_per_cast: i32,
    /// XP to the next level, by current level − 1 (retail caps at level 9).
    pub combat_to_next: Table<i32>,
    pub magic_to_next: Table<i32>,
    pub combat_level_strength: Range,
    pub combat_level_hp: Range,
    pub magic_level_hp: Range,
}

impl Experience {
    /// Combat XP needed to leave `level`. Level 0 reads level 1's threshold (D-T5).
    pub fn combat_to_next(&self, level: i32) -> i32 {
        self.combat_to_next.at(level.max(1) - 1)
    }
    pub fn magic_to_next(&self, level: i32) -> i32 {
        self.magic_to_next.at(level.max(1) - 1)
    }
}

/// balance.md "To-hit".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToHit {
    pub base: i32,
    pub attack_mul: i32,
    pub defence_offset: i32,
    pub min: i32,
    pub max: i32,
    pub always_hit: u8,
    pub always_miss: u8,
    pub monster_dark_attack_div: i32,
    /// By weapon condition.
    pub condition_bonus: Bands,
    /// d100 table `$1165A`, indexed by the RNG low byte.
    pub d100: Table<u8>,
}

/// balance.md "Damage" (party melee).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Melee {
    pub fist: Range,
    pub swing_ticks: u32,
    pub swing_blow_tick: u32,
    pub punch_ticks: u32,
    pub punch_blow_tick: u32,
    pub wear_mask: u32,
    /// By current strength.
    pub strength_bonus: Bands,
    /// Divisor of the armour cut by defender defence; 0 = no cut.
    pub armour_cut_div: Bands,
    pub weapons: BTreeMap<String, Weapon>,
}

/// A weapon module's numbers (balance.md weapon table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub damage: Range,
    pub weight_kg: f32,
}

/// balance.md "Bow".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bow {
    /// Arrow damage by (combat + magic level)/2 + cost − 1.
    pub damage: Table<i32>,
    pub cost_draw: Table<i32>,
    pub min_charges: i32,
    pub first_shot_ticks: u32,
    pub shot_ticks: u32,
    /// The arrow's speed toward the target, per tick.
    pub arrow_speed: i32,
    /// Subtracted on impact, by defence / 10.
    pub armour: Table<i32>,
}

/// balance.md "Thrown items".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrown {
    pub damage: Range,
    pub light_damage: i32,
    pub light_under_kg: f32,
    /// Speed toward the target, per tick.
    pub speed: i32,
    pub min_ticks: i32,
    pub free_kg: i32,
    /// The range by strength (`$13695`), clamped past its end.
    pub range: Table<i32>,
    /// Height by remaining flight ticks (`$DAA8`), clamped past its end.
    pub height: Table<i32>,
    /// A hit or a wall caps the remaining flight ticks at this.
    pub hit_ticks: i32,
}

impl Thrown {
    /// Flight ticks of a throw over `dist` (octlen) by a member of `strength` of an item of
    /// `weight` units (movement.md, Throw).
    pub fn flight_ticks(&self, dist: i32, strength: i32, weight: i32, units_per_kg: i32) -> i32 {
        let cap = (self.range.at(strength) - (weight / units_per_kg.max(1) - self.free_kg))
            .max(self.min_ticks);
        (dist >> 6).min(cap)
    }
}

/// combat.md "Damage sources" (pits).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Falls {
    pub pit_damage: Range,
}

/// balance.md "Shields".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Armour {
    pub shields: Table<i32>,
    pub max: i32,
}

/// balance.md "Damage taken by a member".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Force {
    /// FORCE soaks damage (Shadowlands); else hits come straight off HP and FORCE is never
    /// read for damage (Shadoworlds).
    pub soaks: bool,
    pub soak_div: i32,
    pub soak_add: i32,
    /// The FORCE button's gain per drained point of an item, by magic level (interaction.md,
    /// Containers, giving, FORCE: table `$ECB1`).
    pub button_gain: Bands,
}

/// balance.md "Survival". Periods are `[awake, asleep]` game ticks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Survival {
    /// Water falls every water period (Shadowlands); else it never changes (Shadoworlds:
    /// always 70).
    pub water_drains: bool,
    pub food_period: [u32; 2],
    pub water_period: [u32; 2],
    pub regen_period: [u32; 2],
    pub regen_amount: i32,
    pub starve_one: i32,
    pub starve_both: i32,
    pub ration: i32,
}

/// balance.md "Potions".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Potions {
    /// What a flask's frame holds: `empty`, `water`, `force`, `strength`, `armour`, `heal`,
    /// `nutrient` (food + the power, capped at max food).
    pub frames: Vec<String>,
    /// A flask's power by its frame, in place of its own `+0x1E` (Shadoworlds' fixed
    /// amounts); empty: the flask's own power.
    #[serde(default)]
    pub power_by_frame: Vec<i32>,
    /// A `nutrient` flask sets food to max food whatever its power (Shadoworlds' retail bug,
    /// kept: shadoworlds-mechanics.md, Consumables).
    #[serde(default)]
    pub nutrient_fills: bool,
    pub water: i32,
    pub force_mul: i32,
    pub heal_mul: i32,
    pub boost_div: i32,
    pub strength_ticks: u32,
    pub armour_ticks: u32,
}

/// balance.md "Torches".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Torch {
    pub fuel: Vec<i32>,
    pub burn_ticks: u32,
    /// Light intensity by fuel.
    pub intensity: Bands,
    pub lit_min_fuel: i32,
    /// Lighting and putting out change the light by this much per tick.
    pub fade_per_tick: i32,
}

/// The day phases (party.md "Day and night"; `crate::light::DayClock`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    /// Each phase's length in ticks: dawn, day, dusk, night.
    pub phase_ticks: [u32; 4],
    /// Each phase's base cell light on an outdoor level (0 dark, 1 dim, 2 bright).
    pub base_light: [u8; 4],
    /// The phase a new game starts at (at its beginning): 0 dawn, 1 day, 2 dusk, 3 night.
    pub start_phase: u8,
}

/// Items (interaction.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Items {
    /// The key code whose lock ends the game (won); −1 none.
    pub ending_key_code: i32,
    /// A container's slots.
    pub container_slots: usize,
    /// Giving between members (`World::can_give`): the largest |dx| and |dy| between giver
    /// and receiver, inclusive.
    pub give_reach: [i32; 2],
    /// Slot 16 exists and takes a shield (Shadowlands); else it takes nothing (Shadoworlds).
    pub armour_slot: bool,
    /// What a book's boxes take (Shadowlands' spell book: scrolls; Shadoworlds' medi kit,
    /// the same type: food and flasks).
    pub book_holds: Vec<crate::behaviour::ItemKind>,
    /// An altar also restores items and recharges books (Shadowlands); else it only revives
    /// (Shadoworlds' regenesis machine), ignoring anything but bones at no cost.
    pub altar_restores: bool,
    /// The types whose charges make a member's battery total (`World::battery`; Shadoworlds'
    /// battery bar).
    #[serde(default)]
    pub battery_types: Vec<String>,
    /// The types whose charge Shadoworlds' inventory screen shows after a held item's name,
    /// "cc/mm" (module `+$37` bit 5: the pistol, the gun body, the battery; `$FF04`).
    #[serde(default)]
    pub charge_shown: Vec<String>,
}

/// balance.md "Magic".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Magic {
    /// False for Shadoworlds (no spells as released).
    pub available: bool,
    pub damage_power_add: i32,
    pub damage_power_div: i32,
    pub damage_level_div: i32,
    pub area_falloff_quarters: Vec<i32>,
    pub freeze_base: i32,
    pub freeze_max: i32,
    pub freeze_mul: Bands,
    pub heal_mul_halves: Bands,
    pub heal_bonus: Range,
    pub boost_div: Bands,
    /// Bonus range by the same level bands as `boost_div`.
    pub boost_bonus: Table<Range>,
    pub boost_ticks_mul: Bands,
    /// By magic level 0..=17, clamped past 17 (D-T1).
    pub light_intensity: Table<i32>,
    pub light_duration_add: Table<i32>,
    pub light_duration_base: i32,
    pub light_duration_mul: i32,
    pub light_rise_per_tick: i32,
    pub light_fade_per_tick: i32,
    pub poison_life_mul: i32,
    pub poison_damage: i32,
    pub poison_decay: Bands,
    /// A poison cloud hurts what stands within this of it on both axes (`tpcloud+$64`).
    pub poison_reach: i32,
    /// The UNLOCK bolt opens only locks of this code (`tunlock+$84`: `$0F`).
    pub unlock_code: i32,
    /// The cast's velocity: `vec_toward(target − caster, cast_speed)` (`cmd_cast` `$137C2`).
    pub cast_speed: i32,
    /// The cast scripts, by script id.
    #[serde(rename = "script")]
    pub scripts: Vec<CastScript>,
    /// By retail spell id.
    #[serde(rename = "spell")]
    pub spells: Vec<Spell>,
}

/// A cast script (magic.md, Cast scripts): when the spell is released and the cast ends, in
/// game ticks after the tick that takes the command, and the caster's facing after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CastScript {
    /// The party animation script (`tplayer`) it plays.
    pub id: u8,
    pub release: u32,
    pub end: u32,
    /// Facing the cast direction rounded to a cardinal after it (script `$0D`), else facing 5.
    #[serde(default)]
    pub face_cast: bool,
}

/// One spell (magic.md "The spells").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spell {
    pub name: String,
    /// What it does; for the object effects, the type with that `spell_effect` it makes.
    pub effect: crate::behaviour::Effect,
    pub min_level: i32,
    /// Its cast script (`CastScript::id`, `$13E1C[spell]`).
    pub script: u8,
    /// Multiple of D per projectile; 0 for spells that don't deal D.
    #[serde(default)]
    pub damage: i32,
    #[serde(default)]
    pub damage_add: i32,
    #[serde(default = "one")]
    pub projectiles: u32,
    #[serde(default)]
    pub area: bool,
}

fn one() -> u32 {
    1
}

/// LIGHT's result: intensity and duration in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub intensity: i32,
    pub ticks: i32,
}

impl Magic {
    /// D = (power + add) / div · (level / level_div + 1) (balance.md "Magic").
    pub fn base_damage(&self, power: i32, level: i32) -> i32 {
        (power + self.damage_power_add) / self.damage_power_div
            * (level.max(0) / self.damage_level_div + 1)
    }

    /// LIGHT by caster level, clamped to level 17 (D-T1).
    pub fn light(&self, level: i32, power: i32) -> Light {
        Light {
            intensity: self.light_intensity.at(level),
            ticks: (power + self.light_duration_add.at(level) + self.light_duration_base)
                * self.light_duration_mul,
        }
    }

    /// FREEZE duration in ticks (plus the creature's own step gap).
    pub fn freeze_ticks(&self, level: i32, power: i32) -> i32 {
        (power * self.freeze_mul.get(level) + self.freeze_base).min(self.freeze_max)
    }

    /// The cast script of spell `id`.
    pub fn cast_script(&self, id: usize) -> Option<&CastScript> {
        let s = self.spells.get(id)?.script;
        self.scripts.iter().find(|c| c.id == s)
    }

    /// HEAL's hit points (before the 1..8 roll): power × the level band's halves / 2.
    pub fn heal_amount(&self, level: i32, power: i32) -> i32 {
        power * self.heal_mul_halves.get(level) / 2
    }

    /// ARMOUR and STRENGTH (`$14622`): the amount before its roll, the roll's range, and the
    /// duration in ticks, by caster level.
    pub fn boost(&self, level: i32, power: i32) -> (i32, Range, i32) {
        let band = self.boost_div.index(level);
        (
            power / self.boost_div.get(level).max(1),
            self.boost_bonus.get(band),
            power * self.boost_ticks_mul.get(level),
        )
    }

    pub fn spell_id(&self, name: &str) -> Option<usize> {
        self.spells
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
    }
}

/// balance.md "Monster melee", "Monster ranged"; monsters.md AI constants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monsters {
    /// Melee damage by damage class 0..=15.
    pub damage_class: Table<Range>,
    pub ranged_damage_add: i32,
    pub ranged_min_cells: i32,
    /// Fires when a random byte > T, by aggression, clamped past 9 (D-T2).
    pub ranged_threshold: Table<i32>,
    /// Idle AI ticks after a blow, by aggression.
    pub melee_pause: Table<i32>,
    pub melee_reach: i32,
    pub pursue_max_steps: i32,
    pub light_bypass_mask: u32,
    pub pursuit_speedup_aggression: i32,
}

impl Monsters {
    /// Chance (of 256) that a ranged roll fires at this aggression.
    pub fn ranged_fire_chance(&self, aggression: i32) -> i32 {
        255 - self.ranged_threshold.at(aggression)
    }
}

/// Head lamps (shadoworlds-mechanics.md "Head lamp"; `crate::lamp`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    /// Game ticks per charge a lit lamp takes from its battery (`party_effects_member`
    /// `$16600`: the effects counter & $7F).
    pub drain_ticks: u64,
    /// The beam (D-W19, ours): how far from its member it reaches (cells), and how far short
    /// of a wall it stops (cells).
    pub range: f32,
    pub wall_margin: f32,
    /// Its spot: the radius at the member's feet and its growth per cell of distance
    /// (cells), its power (the peak is power / radius², at most 1), and the peak from which
    /// the cell under it is bright for play.
    pub radius_at_feet: f32,
    pub widening: f32,
    pub power: f32,
    pub bright_peak: f32,
}

/// Stasis pods (shadoworlds-mechanics.md "Stasis pods"; `teggs` tick `+$A4`,
/// `World::pod_tick`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pods {
    /// Game ticks per pod tick (the pod's init sets its period `+0x10` to 1).
    pub period: u64,
    /// The dormant pod's frames, one per pod tick, in a loop (`teggs+$14C`).
    pub wobble: Vec<u16>,
    /// Consecutive lit pod ticks (its cell dim or bright) that start the hatching.
    pub lit_ticks: u8,
    /// The hatching's frames, one per pod tick after the first hatching frame
    /// (`teggs+$EC`); the last is the empty pod, which stays.
    pub hatch: Vec<u16>,
    /// The frame that starts the hatching.
    pub hatch_frame: u16,
    /// What hatches (`pod_spawn_alien` `$181BC`): its type, its offset from the pod in
    /// position units, and its record (monster params, as the bake writes them).
    pub alien: String,
    pub alien_at: [i32; 2],
    pub alien_params: serde_json::Value,
}

/// Shadoworlds guns (shadoworlds-mechanics.md "Combat and guns"; `crate::guns`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guns {
    /// By body frame (clamped past 3, D-T4), then barrel frame.
    pub body_damage: Table<[i32; 3]>,
    pub pistol_damage: i32,
    /// Charge each shot takes off the hand item (`+0x1E`, before the allocation).
    pub charge_per_shot: i32,
    /// Combat XP at each of the fire script's shot events (`$12186`), a burst's skipped ones
    /// included.
    pub xp_per_shot: i32,
    /// The pistol's fire script (`$11`) entry `+0x1D` by 8-way aim, then the same for a
    /// pistol of frame ≠ 0 (`pistol_script_pos` `$1BCAE`). Firing clears the member's facing
    /// to 0 (`$15D50`, `$13022`): the script has no `83 0`, and its poses lie past the
    /// facing tables, right only at facing 0 (shadoworlds.md, Types).
    pub pistol_entries: [u16; 16],
    /// The gun body's fire script (`$0C`) entry by aim, then the burst entries (the shot frame
    /// alone; `stock_script_pos` `$1BCBE`).
    pub body_entries: [u16; 16],
    /// The fire scripts: the pistol's and the gun body's (`cmd_attack` `$15CFE`, `$15D68`).
    pub pistol_script: u8,
    pub body_script: u8,
    /// The gun body's type (`tstock`, 65), which fires from the hand with a barrel (`tbarrel`,
    /// 66) in slot 1 (`$15CA8`–`$15CC2`).
    pub body: String,
    pub barrel: String,
    /// The projectile type by body frame (clamped past the last, D-T4), then barrel frame
    /// 0 / 1 / 2 (`gun_pick_projectile` `$1307A`).
    pub body_shots: Vec<[String; 3]>,
    /// The pistol's projectile.
    pub pistol_shot: String,
    /// (Body frame, barrel frame) pairs whose projectile starts a frame late (`+0x2A`, `$13140`).
    #[serde(default)]
    pub late_start: Vec<[i32; 2]>,
    /// The barrel frame that sets burst mode (ctrl `+0x3A` bit 3, `$13144`).
    pub burst_barrel: i32,
    /// The reload count a burst shot sets, by body frame (`gun_burst_reload` `$13182`).
    pub burst_reload: Table<u8>,
    /// The projectile's speed toward the aim (`$12F48`); halved in burst mode (`$12DC4`).
    pub shot_speed: i32,
    /// The member's tick period through a run started by the command or a re-aim (`+0x10` =
    /// `$200`: every 3rd game tick); a burst re-aim leaves it at 0 (every tick).
    pub fire_period: u8,
    /// What a recharge point refills (`twcharge+$15A`: battery, gun body, pistol).
    pub recharges: Vec<String>,
    /// Each projectile type's shot sound (`gun_sound_table` `$12F5A`): [effect, pitch slot,
    /// delay]: played `delay + 1` ticks after the shot (`gun_sound_tick` `$131AE`).
    #[serde(default)]
    pub shot_sounds: BTreeMap<String, [u8; 3]>,
    /// The sound of a projectile not in `shot_sounds` (the table's entry 8).
    pub shot_sound: [u8; 3],
}

impl Guns {
    pub fn damage(&self, body_frame: i32, barrel_frame: i32) -> i32 {
        self.body_damage.at(body_frame)[barrel_frame.clamp(0, 2) as usize]
    }

    /// The pistol's fire script entry for aim `dir` (0–7, north clockwise) and pistol frame.
    pub fn pistol_entry(&self, dir: u8, pistol_frame: u16) -> u16 {
        let k = (dir & 7) as usize + if pistol_frame != 0 { 8 } else { 0 };
        self.pistol_entries[k]
    }

    /// The gun body's fire script entry for aim `dir`, the burst one if `burst`.
    pub fn body_entry(&self, dir: u8, burst: bool) -> u16 {
        self.body_entries[(dir & 7) as usize + if burst { 8 } else { 0 }]
    }

    /// The projectile a gun body of `body_frame` fires with a barrel of `barrel_frame`.
    pub fn body_shot(&self, body_frame: i32, barrel_frame: i32) -> &str {
        let row = &self.body_shots[(body_frame.max(0) as usize).min(self.body_shots.len() - 1)];
        &row[barrel_frame.clamp(0, 2) as usize]
    }

    /// The shot sound of projectile type `ty`: (effect, pitch slot, delay).
    pub fn shot_sound(&self, ty: &str) -> [u8; 3] {
        self.shot_sounds.get(ty).copied().unwrap_or(self.shot_sound)
    }
}

impl Rules {
    /// The embedded retail rule set of a game.
    pub fn for_game(game: Game) -> Rules {
        let text = match game {
            Game::Shadowlands => SHADOWLANDS,
            Game::Shadoworlds => SHADOWORLDS,
        };
        Rules::parse(text).expect("embedded rules parse (tested)")
    }

    /// Rules from TOML text. `inherits = "<game>"` overlays the text on that game's embedded set.
    pub(crate) fn parse(text: &str) -> anyhow::Result<Rules> {
        let mut table: toml::Table = toml::from_str(text)?;
        if let Some(base) = table.remove("inherits") {
            let id = base.as_str().context("`inherits` must be a game id")?;
            let game = Game::parse(id).with_context(|| format!("unknown game {id:?}"))?;
            let base_text = match game {
                Game::Shadowlands => SHADOWLANDS,
                Game::Shadoworlds => SHADOWORLDS,
            };
            let mut base: toml::Table = toml::from_str(base_text)?;
            if base.contains_key("inherits") {
                bail!("inheritance chains aren't supported");
            }
            merge(&mut base, table);
            table = base;
        }
        let rules: Rules = toml::Value::Table(table).try_into()?;
        rules.validate()?;
        Ok(rules)
    }

    /// The game these rules are for.
    pub fn game(&self) -> Game {
        Game::parse(&self.game).expect("validated")
    }

    fn validate(&self) -> anyhow::Result<()> {
        if Game::parse(&self.game).is_none() {
            bail!("unknown game {:?}", self.game);
        }
        let tables = [
            (
                "experience.combat_to_next",
                self.experience.combat_to_next.is_empty(),
            ),
            (
                "experience.magic_to_next",
                self.experience.magic_to_next.is_empty(),
            ),
            ("bow.damage", self.bow.damage.is_empty()),
            ("bow.cost_draw", self.bow.cost_draw.is_empty()),
            ("bow.armour", self.bow.armour.is_empty()),
            ("thrown.range", self.thrown.range.is_empty()),
            ("thrown.height", self.thrown.height.is_empty()),
            ("armour.shields", self.armour.shields.is_empty()),
            ("magic.boost_bonus", self.magic.boost_bonus.is_empty()),
            (
                "magic.light_intensity",
                self.magic.light_intensity.is_empty(),
            ),
            (
                "magic.light_duration_add",
                self.magic.light_duration_add.is_empty(),
            ),
            (
                "monsters.damage_class",
                self.monsters.damage_class.is_empty(),
            ),
            (
                "monsters.ranged_threshold",
                self.monsters.ranged_threshold.is_empty(),
            ),
            ("monsters.melee_pause", self.monsters.melee_pause.is_empty()),
        ];
        for (name, empty) in tables {
            if empty {
                bail!("{name} is empty");
            }
        }
        if let Some(g) = &self.guns
            && (g.body_damage.is_empty() || g.body_shots.is_empty() || g.burst_reload.is_empty())
        {
            bail!("guns.body_damage, body_shots and burst_reload must not be empty");
        }
        if self.party.template(&self.wizard.template).is_none() {
            bail!(
                "wizard.template {:?} is no party.template",
                self.wizard.template
            );
        }
        for t in &self.party.template {
            if let Some(n) = &t.given_name
                && (n.is_empty() || n.chars().count() > 8)
            {
                bail!(
                    "party.template {:?}: given_name {n:?} must be 1-8 characters",
                    t.name
                );
            }
        }
        if self.party.quick_start.enabled && self.party.template.is_empty() {
            bail!("party.quick_start needs a party.template");
        }
        for page in self.wizard.kit.iter().flat_map(|k| &k.pages) {
            if self.magic.spell_id(page).is_none() {
                bail!("wizard.kit page {page:?} is no magic.spell");
            }
        }
        if self.to_hit.d100.len() != 256 {
            bail!("to_hit.d100 must have 256 entries (indexed by a byte)");
        }
        let bands = [
            ("to_hit.condition_bonus", &self.to_hit.condition_bonus),
            ("melee.strength_bonus", &self.melee.strength_bonus),
            ("melee.armour_cut_div", &self.melee.armour_cut_div),
            ("torch.intensity", &self.torch.intensity),
            ("magic.freeze_mul", &self.magic.freeze_mul),
            ("magic.heal_mul_halves", &self.magic.heal_mul_halves),
            ("magic.boost_div", &self.magic.boost_div),
            ("magic.boost_ticks_mul", &self.magic.boost_ticks_mul),
            ("magic.poison_decay", &self.magic.poison_decay),
            ("force.button_gain", &self.force.button_gain),
        ];
        for (name, b) in bands {
            if !b.is_sorted() {
                bail!("{name} must be non-empty with ascending thresholds");
            }
        }
        if self.magic.boost_div.0.iter().any(|b| b.1 == 0) {
            bail!("magic.boost_div has a zero divisor");
        }
        for (i, sp) in self.magic.spells.iter().enumerate() {
            if self.magic.cast_script(i).is_none() {
                bail!("magic.spell {:?}: no magic.script {}", sp.name, sp.script);
            }
        }
        if self.day.phase_ticks.contains(&0) {
            bail!("day.phase_ticks must be non-zero");
        }
        if self.day.start_phase > 3 || self.day.base_light.iter().any(|&l| l > 2) {
            bail!("day.start_phase must be 0-3, day.base_light 0-2");
        }
        if self.magic.damage_power_div == 0 || self.magic.damage_level_div == 0 {
            bail!("magic damage divisors must be non-zero");
        }
        Ok(())
    }
}

/// Deep merge of TOML tables: `over`'s keys replace `base`'s, sub-tables merge.
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

#[cfg(test)]
mod tests;
