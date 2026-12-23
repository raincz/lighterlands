//! World behaviours as components (bake `types.json`): what a type of object does, in the
//! engine's terms. The game profile in the importer assigns them; the simulation and the
//! renderer branch only on these, never on the archetype label or a retail type.

use serde::Deserialize;

/// Everything a type does. Every part is optional; a plain prop has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Behaviour {
    /// How it moves between its states (doors, levers).
    pub motion: Option<Motion>,
    /// Its on state feeds the gates it is wired to (levers, switches, locks, slots, plates).
    pub gate_input: bool,
    /// While on, it shows frame | 1 (a pressure plate pressed down).
    pub pressed_frame: bool,
    /// Removes the wall edge it sits on when triggered, once (secret passages).
    pub removes_wall: bool,
    /// Takes whoever uses it to its destination (record `dest_level`, `dest_x`, `dest_y`).
    pub transport: bool,
    /// Runs its frames in a loop by itself.
    pub cycle: Option<Cycle>,
    /// A stasis pod (Shadoworlds' `teggs`): wobbles while dark, hatches a creature after its
    /// cell has been lit long enough (the rules' `pods`, `World::pod_tick`).
    pub pod: bool,
    /// Gives light.
    pub light: Option<Emitter>,
    /// The original never draws it: its image is a level-editor marker.
    pub never_drawn: bool,
    /// The "show" action reveals it but keeps it undrawn (exits).
    pub show_keeps_undrawn: bool,
    /// Drawn to blend into its wall (secret switches): the editor tints it with hidden things.
    pub secret: bool,
    /// Runs the monster AI and its animation scripts.
    pub monster: bool,
    /// Blocks movers whose box overlaps it (module class bit 15; movement.md, Object scans).
    pub solid: bool,
    /// Woken by a mover's box touching it (module `+0x36` bit 3: stairs, exits, pits, plates,
    /// teleporters).
    pub trigger: bool,
    /// A creature: drawn facing relative to the view (monsters, party members).
    pub creature: bool,
    /// A light sensor: on while the cell it faces (its own cell) is lit, dim or bright, off
    /// in the dark (`tlswitch`, interaction.md, Wall-mounted inputs).
    pub light_sensor: bool,
    /// What a trigger does to what touches it (movement.md, Pits, teleporters, floor
    /// switches). Movers whose record says so refuse to step onto it; any other trigger
    /// (stairs, exits) blocks every mover but party members.
    pub touch: Option<Touch>,
    /// Pits pass it by (module `+0x27` bit 3, or wall-mounted).
    pub pit_proof: bool,
    /// Teleporters pass it by (module `+0x27` bit 1, or wall-mounted).
    pub teleport_proof: bool,
    /// A gate hide leaves it shown one more tick (module `+0x27` bit 2, `evt_hide` `$2C78`).
    pub defers_hide: bool,
    /// A creature in retail's sense (module `+0x27` bit 5): a member walking into it alerts
    /// it (`monster_alert` `$1527A`); area effects and freeze apply. Rats lack it.
    pub sentient: bool,
    /// Pursuing a target unseen speeds its AI up, if aggressive enough (module `+0x36`
    /// bit 4, `$15554`).
    pub pursuit_speedup: bool,
    /// A monster's ranged attacks (module `+0x37` bits 0-2, `$14DB0`); the type it fires is
    /// its `TypeDef::fires`.
    pub attacks: Option<Attacks>,
    /// Flies on its velocity every tick until a wall, a solid or a transport blocks it, then
    /// bursts with area damage of its power at its cell (the fireball, `tfireb+$A4`).
    pub missile: bool,
    /// Flies on its velocity until a wall, a solid or a transport blocks it, then vanishes; a
    /// creature or member with HP it hits loses its power less the arrow armour table (the
    /// party bow's arrow, `tmissile`: combat.md "The arrow"). No roll, no alert.
    pub arrow: bool,
    /// A gun's projectile (Shadoworlds `tflame` … `tgrenade`, the pistol's `tmissile`): how it
    /// flies, hits and fades (`crate::guns`; shadoworlds-mechanics.md "Combat and guns").
    pub shot: Option<Shot>,
    /// A carryable item (module class bit 8) and what it is to the party (party.md,
    /// Inventory; interaction.md).
    pub item: Option<Item>,
    /// What it does with an item used on it (module class bit 9: interaction.md, Using
    /// items on objects): locks, coin slots, fountains, altars.
    pub uses: Option<UseOn>,
    /// A spell's effect object (magic.md, Effect objects): what it does in flight and on
    /// impact. The game's rules name the effect each spell makes (`rules::Spell::effect`), and
    /// the engine finds the type by this component.
    pub spell_effect: Option<Effect>,
    /// Undead (module `+0x36` bit 5): the UNDEAD bolt hurts it, where it heals other
    /// creatures, and the poison cloud passes it by (magic.md, Summary).
    pub undead: bool,
    /// Freeze passes it by (module `+0x37` bit 7, the freeze callback `$1451E`). No retail
    /// module has it.
    pub freeze_proof: bool,
    /// How fire and water treat it (module `+0x25` bits 1 and 7: the fireball and waterball
    /// callbacks `$14440`, `$14490`). No Shadowlands module has either bit.
    pub ward: Option<Ward>,
    /// How far in front of its wall face a member stands to reach it, in position units
    /// (interaction.md, The approach point: `$60`, `$C0` for altars and fountains); None for
    /// the default `$60`.
    pub approach: Option<u16>,
    /// A monster's effect ids (module `+0x38..3B`, monsters.md, Module fields; `$FF` in
    /// retail = none): the blow, the alert, the hurt and the death sound.
    pub sounds: MonsterSounds,
    /// The event its own action sounds as (`crate::sound`): a door, lever or brick starting
    /// to move, a lock or slot accepting, a plate pressed, an exit or teleporter sending, a
    /// secret wall opening.
    pub sound: Option<crate::sound::Sound>,
}

/// A monster's own sound effects (`crate::sound`), each an effect id or none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MonsterSounds {
    pub blow: Option<u8>,
    pub alert: Option<u8>,
    pub hurt: Option<u8>,
    pub death: Option<u8>,
}

/// A carryable item (party.md, Inventory; objects.md, Other types). Its record's `+0x1E` /
/// `+0x1F` (`Object::charges`, `max_charges`) are its condition, charges, fuel, power or
/// nourishment, by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    pub kind: ItemKind,
    /// A melee weapon's damage range (module class bit 0, `+0x28`/`+0x2A`): swung from the
    /// hand, worn 1 in 4 swings (combat.md, Weapons). Torches are weapons too.
    pub melee: Option<[i32; 2]>,
    /// Nothing for an altar to restore or the FORCE button to drain (module `+0x36` bit 0:
    /// chests, coins, flasks, keys, shields).
    pub no_condition: bool,
}

/// What an item is to the party. The game profile assigns it per type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// Nothing special: weapons (by `Item::melee`), staffs, sticks, and the types no profile
    /// names.
    #[default]
    Plain,
    /// Worn in the armour slot (slot 16): armour by frame (`Rules::armour.shields`).
    Shield,
    /// Opens a lock of its record's code (`+0x20`); consumed.
    Key,
    /// Paid into a coin slot; its frame is its coin type (0 gold, 1 silver, 2 copper).
    Coin,
    /// Eaten: food + its `+0x1E`, then destroyed.
    Food,
    /// Drunk: its frame is the potion (`Rules::potions.frames`); drinking leaves an empty
    /// flask (frame 0), which a fountain refills.
    Flask,
    /// Burns fuel (`+0x1E`) while lit and off a wall; its light follows the fuel.
    Torch,
    /// Holds up to 6 items, anything that isn't a chest itself; puts out a torch.
    Chest,
    /// Holds up to 6 scrolls (its pages); casting casts the current page (`Object::page`).
    Book,
    /// A spell (record `spell`, 0–14) and its power (`+0x1E`; 1 is spent): cast from the
    /// hand (magic.md, Casting; `crate::magic`).
    Scroll,
    /// A bow: fires its type's `fires` (an `arrow`) at 1–3 charges a shot (combat.md, Ranged
    /// attacks).
    Bow,
    /// A dead member's remains: they carry the member along, weigh ×4, and an altar revives
    /// the member.
    Bones,
}

impl ItemKind {
    /// Holds other items (chests and books).
    pub fn is_container(self) -> bool {
        matches!(self, ItemKind::Chest | ItemKind::Book)
    }
}

/// What an object does with an item used on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UseOn {
    /// A lock (`tlock`): a key with its code is consumed and the lock is on for ever.
    Key,
    /// A coin slot (`tslot`): counters per coin type; on for ever when all are 0.
    Coins,
    /// A fountain: examining it sets water to full; an empty flask used on it is filled.
    Water,
    /// An altar: one charge per use restores an item, recharges a book's pages or revives
    /// the member whose bones are used.
    Altar,
    /// A recharge point (Shadoworlds `twcharge`): one charge per use refills an item the
    /// rules name (`Guns::recharges`) to its maximum; spent, it goes dark (`crate::guns`).
    Recharge,
    /// A nutrient dispenser (Shadoworlds' black wall screen, type 38, `fountain+$E8`): an
    /// empty flask (frame 0) used on it becomes frame 1 (NUTRIENT); nothing else, and it can't
    /// be examined.
    Refill,
}

/// A gun projectile's module tick (`tflame+$B4`, `tmiss1+$194`, `tlaser+$214`,
/// `tfraz+$314`, `tfraz1+$AC`, `tflame1+$214`, `tlaser1+$254`, `tgrenade+$394`; the
/// pistol's `tmissile+$194` is `tmiss1`'s code). Every game tick: a wait at frame 0, then
/// flight through the object scan by its velocity, its frame cycling; blocked, a direct hit
/// (its power less the arrow table at the blocker's defence / 10) or an area burst, then its
/// fade frames until it is removed. Frames are the record's `+0x0A`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    /// Game ticks at frame 0 before it flies: the gun's launch countdown `+0x29` (3), or 1
    /// (frame 0 → 1 on its first tick); 0 flies at frame 0 from the first tick.
    pub wait: u8,
    /// It takes its first step in the tick its wait runs out (`tmiss1`), not the next.
    pub step_at_launch: bool,
    /// The frames it cycles through in flight, advancing before each step; one frame
    /// (first = last) stays.
    pub fly: [u16; 2],
    /// Its frame after the impact tick; the fade then advances a frame a tick.
    pub hit: u16,
    /// Removed when its frame reaches this.
    pub end: u16,
    /// An area burst (sfx and `area_effect` with the mine callback at its cell) instead of a
    /// direct hit.
    pub area: bool,
    /// A direct hit does at least 1 (`tflame`, `tfraz1`); otherwise nothing when ≤ 0.
    pub min_one: bool,
    /// A stream (`tflame`, `tfraz1`): fired in burst mode its frame climbs every tick in
    /// flight too and it is removed at `end` (its range); otherwise it flies at frame 0,
    /// and a hit moves it to frame 1, from which it may fly and hit once more (D-W6: never
    /// the same blocker), then fades from frame 2.
    pub stream: bool,
    /// The light of an area burst by fade frame (`hit` …), set each tick before the frame
    /// advances (`+0x23`, module tables `tflame1+$2C8`, `tlaser1+$312`, `tgrenade+$44D`).
    pub light: [u8; 4],
    /// Its spawn offset from the shooter by 8-way aim (N, NE … NW), in position units (gun
    /// muzzle tables `$12E30`–`$12F20`, one per projectile type).
    pub muzzle: [[i8; 2]; 8],
}

/// What a spell does (magic.md, The spells, Effect objects). The object effects are also
/// the `spell_effect` component of the types that carry them; the rest act on a party member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Flies until blocked, then bursts with fire area damage (`tfireb`).
    Fireball,
    /// As the fireball, with water area damage (`twaterb`).
    Waterball,
    /// Flies at half speed until blocked, then freezes the creatures around (`freeze`).
    Freeze,
    /// Lies on the floor, arms, then bursts when a member or creature steps on it (`mine`).
    Mine,
    /// Strikes the clicked cell with fire area damage (`tlightin`).
    Lightning,
    /// Drifts to the clicked point, then hurts every living thing near it (`tpcloud`).
    PoisonCloud,
    /// Flies until a wall or a lever or lock: pulls the lever, opens a lock of the unlock code
    /// (`tunlock`).
    Unlock,
    /// Flies until blocked: hurts the undead, heals everything else (`tnonmat`).
    UndeadBolt,
    /// The member's own light (LIGHT).
    Light,
    /// An armour boost (ARMOUR).
    Armour,
    /// A strength boost (STRENGTH).
    Strength,
    /// Hit points back (HEAL).
    Heal,
    /// Puts out the member's light and torches (DARKNESS).
    Darkness,
}

impl Effect {
    /// Flies off from the caster in the cast's direction until something stops it: the
    /// click sets only a direction, so it may be anywhere on the map (D-C31).
    pub fn flies(self) -> bool {
        matches!(
            self,
            Effect::Fireball
                | Effect::Waterball
                | Effect::Freeze
                | Effect::Unlock
                | Effect::UndeadBolt
        )
    }

    /// Acts on a party member (the object under the cursor), making no object.
    pub fn on_member(self) -> bool {
        matches!(
            self,
            Effect::Light | Effect::Armour | Effect::Strength | Effect::Heal | Effect::Darkness
        )
    }
}

/// Module `+0x25` bits 1 and 7: fire takes e/2, e/4 or nothing; water e + e/4, e + e/2 or 2e
/// (magic.md, Callbacks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ward {
    /// Bit 1.
    Half,
    /// Bit 7.
    Quarter,
    /// Both bits.
    Full,
}

/// The ranged attacks a monster picks from (monsters.md, State 8): the draw starts at one
/// of them and takes the first it has, in this order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Attacks {
    /// One fireball at the target (`$155C2`).
    pub single: bool,
    /// A lightning strike placed at the target (`$15620`; no retail module has it).
    pub strike: bool,
    /// Three fireballs in one tick, the side ones spread (`$1569C`).
    pub volley: bool,
}

/// What a trigger does to what touches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Touch {
    /// A pit (`tpit`): drops what stands on it to its destination.
    Drop,
    /// A teleporter (`ttele`): sends what stands on it to its destination.
    Send,
    /// A weight plate (`tfswitch`): on while the weight on it is in its record's range.
    Weigh,
}

/// How an object moves between its two states. Frames come in sets of 4 (frame & 3 is the
/// phase; bit 2 is the cutaway outline version, bit 3 a second orientation set).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Motion {
    /// One phase per tick through 0 → 1 → 2 (on) → 3 → 0, resting on even phases
    /// (levers, wall bricks).
    Toggle,
    /// A door sliding along its edge: phases as `Toggle`, open at 2 (slid into the wall, no
    /// image). Its sub-cell position follows `path[direction & 1][phase]` (x, y low bytes).
    /// `pair`: one wing of a double door, standing 1/16 inside its cell. `fade`: drawn
    /// fading out in place instead of sliding (Shadoworlds' force fields, deviations.md D-W9).
    /// `outline`: the frame bit of the cutaway outline version (`Motion::outline_bit`).
    Slide {
        path: [[[u8; 2]; 4]; 2],
        #[serde(default)]
        pair: bool,
        #[serde(default)]
        fade: bool,
        #[serde(default = "outline_bit_4")]
        outline: u16,
    },
    /// A portcullis: up 0 → 3 (open) and back down, one phase per tick.
    Lift,
    /// A door swinging 90° on the hinge at its cell's corner: phase 0 stands in the west
    /// edge, 2 in the north edge; it rests on the one it was placed at (closed) or the other.
    Swing,
}

fn outline_bit_4() -> u16 {
    4
}

impl Motion {
    /// Doors stand in a cell edge and block it while closed.
    pub fn is_door(self) -> bool {
        !matches!(self, Motion::Toggle)
    }

    /// The frame bit that picks a door's cutaway outline version: bit 2 in Shadowlands'
    /// sets of 4; Shadoworlds' sliding doors have sets of 8 (0–3 sliding open, 4 open, 5–7
    /// closing), so bit 3, and their second orientation set at bit 4.
    pub fn outline_bit(self) -> u16 {
        match self {
            Motion::Slide { outline, .. } => outline,
            _ => 4,
        }
    }

    /// The frame that shows a door's state (the cutaway outline bit cleared: a level may
    /// hold a door saved while cut).
    pub fn rest_frame(self, frame: u16, open: bool) -> u16 {
        let base = frame & !self.outline_bit();
        match self {
            // closed at 0 (west edge) or 2 (north edge); open is the other one
            Motion::Swing => {
                if open {
                    base ^ 2
                } else {
                    base
                }
            }
            Motion::Toggle | Motion::Slide { .. } => (base & !3) | if open { 2 } else { 0 },
            Motion::Lift => (base & !3) | if open { 3 } else { 0 },
        }
    }
}

/// A loop of frames: phase (frame & 3) advances by one every `period` ticks, wrapping at `len`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cycle {
    pub len: u8,
    #[serde(default = "one")]
    pub period: u8,
    /// Only while lit (torches).
    #[serde(default)]
    pub when_lit: bool,
    /// A phase that stops the loop (a dry fountain, an unlit bowl).
    #[serde(default)]
    pub stop_phase: Option<u8>,
    /// Frames from this one on don't loop (a burnt-out torch).
    #[serde(default)]
    pub below_frame: Option<u16>,
    /// Loop only frames `first..=last`, from the last back to the first; any other frame
    /// stands still (Shadoworlds' specimen tanks, `tcolumn` frames 9–11, among still
    /// furniture of the same type). Without it the loop runs in the frame's low two bits.
    #[serde(default)]
    pub span: Option<[u16; 2]>,
}

fn one() -> u8 {
    1
}

/// A light source: shines while lit, with the record's `light` intensity or this default.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    pub intensity: f32,
}

impl Behaviour {
    /// Something a click or a gate can operate: inputs, doors, removable walls.
    pub fn operable(&self) -> bool {
        self.gate_input || self.door().is_some() || self.removes_wall
    }

    /// The door motion, if it is a door.
    pub fn door(&self) -> Option<Motion> {
        self.motion.filter(|m| m.is_door())
    }
}

/// A type's entry in `types.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct TypeDef {
    /// The profile's word for it (`ll_sim::Archetype`, snake_case): a label for debugging
    /// and tests.
    pub archetype: String,
    #[serde(default)]
    pub behaviour: Behaviour,
    /// The type a monster's ranged attacks spawn (a `missile`), or a bow shoots (an `arrow`).
    #[serde(default)]
    pub fires: Option<String>,
    /// The module's weight (`+0x26`), in 1/4 kg: what retail writes into every record of the
    /// type at level setup (movement.md, Pits, teleporters, floor switches), and what a new
    /// object of the type weighs.
    #[serde(default)]
    pub weight: u8,
    /// Its inventory icons and the rule that picks one (`crate::icon`); None for types
    /// without (non-items), which show their world sprite.
    #[serde(default)]
    pub icon: Option<crate::icon::IconRule>,
}
