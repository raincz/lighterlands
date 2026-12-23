//! World state and the main tick.

use crate::anim::AnimState;
use crate::behaviour::{Behaviour, Motion, Touch};
use crate::collision;
use crate::data::{GameData, ObjectFile, Scripts};
use crate::logic::{Event, Gate};
use crate::monster::MonsterAi;
use crate::rules::{GameRules, game_rules};
use crate::sound::Sound;
use crate::{Archetype, CELL, Mount, Rng};
use std::sync::Arc;

/// One map cell. Saved as an array (`TileSave`): a level has thousands.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(from = "TileSave", into = "TileSave")]
pub struct Tile {
    /// Local floor slot (→ `Level::floor_ids`); none outside the level and where the sky shows.
    pub floor: Option<u8>,
    /// Wall face on the north / west edge: local wall slot.
    pub north: Option<u8>,
    pub west: Option<u8>,
    /// Movement blocked across the north / west edge (walls, closed doors).
    pub block_north: bool,
    pub block_west: bool,
}

/// A tile as a save holds it: floor, north and west slots, and the blocked edges (bit 0
/// north, bit 1 west).
#[derive(serde::Serialize, serde::Deserialize)]
struct TileSave(Option<u8>, Option<u8>, Option<u8>, u8);

impl From<Tile> for TileSave {
    fn from(t: Tile) -> TileSave {
        TileSave(
            t.floor,
            t.north,
            t.west,
            t.block_north as u8 | (t.block_west as u8) << 1,
        )
    }
}

impl From<TileSave> for Tile {
    fn from(TileSave(floor, north, west, b): TileSave) -> Tile {
        Tile {
            floor,
            north,
            west,
            block_north: b & 1 != 0,
            block_west: b & 2 != 0,
        }
    }
}

/// A level's object. Every field is state, saved as it is (`crate::save`).
/// A travelling object's last move as drawn (the renderer's `object_drawn_at`): from where
/// it was drawn when the move came, to where it is, over `span` ticks, `age` of them gone;
/// `since` counts the ticks since its move before. A creature moves only every
/// `period + 1` ticks (its AI rate), so its glide lasts that long and it never stands
/// between steps; a move after a longer rest glides over one tick, so it doesn't lag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Glide {
    pub from: (i32, i32),
    pub span: u8,
    pub age: u8,
    pub since: u8,
}

/// The longest glide, in ticks: moves further apart than this start from a standstill.
pub const GLIDE_MAX: u8 = 4;

impl Glide {
    /// Where an object at `to` is drawn at `alpha` (0–1) into the current tick, or None
    /// when it isn't gliding (`span` 0, or the glide over).
    pub fn at(&self, to: (i32, i32), alpha: f32) -> Option<(i32, i32)> {
        if self.span == 0 {
            return None;
        }
        let t = ((self.age as f32 + alpha.clamp(0.0, 1.0)) / self.span as f32).min(1.0);
        if t >= 1.0 {
            return None;
        }
        let (fx, fy) = self.from;
        Some((
            fx + ((to.0 - fx) as f32 * t).round() as i32,
            fy + ((to.1 - fy) as f32 * t).round() as i32,
        ))
    }

    /// A tick has passed (before the object acts).
    fn tick(&mut self) {
        self.age = self.age.saturating_add(1);
        self.since = self.since.saturating_add(1);
    }

    /// The object moved this tick from `prev` to `to`: glide on from where it is drawn now
    /// (a move more than a cell long, a teleport or placing, isn't smoothed).
    fn moved(&mut self, prev: (i32, i32), to: (i32, i32)) {
        let far = (to.0 - prev.0).abs() > crate::CELL || (to.1 - prev.1).abs() > crate::CELL;
        let from = self.at(prev, 0.0).unwrap_or(prev);
        *self = if far {
            Glide::default()
        } else {
            Glide {
                from,
                span: if self.since <= GLIDE_MAX {
                    self.since.max(1)
                } else {
                    1
                },
                age: 0,
                since: 0,
            }
        };
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Object {
    /// The profile's label for it: for debugging, tests and the editor. The engine branches
    /// only on `beh`.
    pub arch: Archetype,
    /// What it does (bake `types.json`).
    pub beh: Behaviour,
    pub mount: Mount,
    /// Retail type id and name: provenance for debugging only.
    pub retail_kind: u16,
    pub type_name: String,
    pub id: u16,
    /// Hidden objects (negative type in the data) are not drawn and do nothing until shown.
    pub hidden: bool,
    pub x: i32,
    pub y: i32,
    /// Its position at the start of the last tick, for drawing it in between ticks (the
    /// renderer's interpolation of monsters, missiles and thrown items; play never reads it).
    pub prev: (i32, i32),
    /// Its last move, drawn spread over the ticks it waited for it (`Glide`; play never
    /// reads it).
    #[serde(default)]
    pub glide: Glide,
    pub frame: u16,
    /// 0..7, monsters only meaningful (0 = north, clockwise in 45° steps).
    pub facing: u8,
    /// Switch/door/lever state ("on" = open for doors).
    pub on: bool,
    pub lit: bool,
    pub weight: u8,
    pub outputs: Vec<usize>,
    pub params: serde_json::Value,
    pub anim: AnimState,
    pub monster: Option<MonsterAi>,
    /// Door edge this object controls: (cell x, cell y, is_west_edge).
    pub door_edge: Option<(i32, i32, bool)>,
    pub change_requested: bool,
    /// The requested change is a gate pulse: the animation starts without a request, so
    /// without its sound (interaction.md, Gate actions).
    pub pulse: bool,
    /// A trigger touched by a mover's box since its last tick (`+0x07` bit 7).
    pub touched: bool,
    /// The input was on when the gates last collected their inputs: the first signal after
    /// it turns on queues its self-resets (`gate_signal_one` `$2B46`, `+0x15` bit 1).
    pub signalled: bool,
    /// Frame animation in progress (doors, levers, bricks): +1 / −1 frame per tick, 0 idle.
    pub door_step: i8,
    /// A stasis pod's counters (`teggs` record `+0x28`, `+0x2A`): its wobble phase, and the
    /// pod ticks its cell has been lit (while dormant) or its hatch step (while hatching).
    #[serde(default)]
    pub pod: [u8; 2],
    /// Swinging doors (tdoor): the closed frame (0: standing in the west edge, 2: in the
    /// north edge). The door swings on the hinge at its cell's corner (x, y) to the other one.
    pub door_closed: u16,
    /// Not drawn: state +0x14 bit 3, which the draw-list builder ($DE76) skips. Set at load
    /// from the saved bit (except for wall-mounted types, whose bit the engine recomputes every
    /// frame) and for types whose init sets it (destroy, texit); cleared by the "show" action,
    /// except for exits ($2C84). Examples: teleporters until a gate shows them, and the
    /// invisible pressure plates (level 1's developer shortcut).
    pub invisible: bool,
    /// Footprint half-extents (x, y) when facing north/south; swapped for east/west.
    pub extent: (i32, i32),
    /// No longer on this level: dead and freed, or moved to another level, whose object list
    /// holds it now. Kept in place (hidden) so gate object indices stay valid; skipped by
    /// everything, gate actions included (D-G1).
    pub gone: bool,
    /// Teleport transit (`+0x09`): ticks left; it counts down instead of the object's tick
    /// (`transit_countdown` `$FD3E`).
    pub transit: u8,
    /// Caught by a teleporter (`+0x14` bit 2): its next overlap sends it.
    pub tele_mark: bool,
    /// Its tick is skipped (`+0x14` bit 7): caught by a teleporter, until its transit ends.
    pub frozen: bool,
    /// Pits and plates: scans left after a touch (`+0x28`).
    pub rescan: u8,
    /// A gate hide waits for its next tick (`+0x07` bit 0; `defers_hide`).
    pub hide_pending: bool,
    /// A light emitter's record light, shining while `lit` (`crate::light`).
    pub glow: Option<crate::light::Glow>,
    /// Carried by a creature or inside a container (`+0x14` bit 0): not drawn, and pits and
    /// teleporters pass it by (it goes with its carrier); plates still weigh it
    /// (movement.md, Floor switch).
    pub carried: bool,
    /// A missile in flight or bursting (`crate::combat`).
    pub flight: Option<crate::combat::Flight>,
    /// A thrown item in flight (`crate::items`).
    pub thrown: Option<crate::items::Throw>,
    /// A container's boxes (chests, books): box k holds `contents[k]`, an index into the same
    /// level's objects, or nothing. Boxes keep their place (an item taken out leaves a gap);
    /// boxes past the end are empty, and trailing empty ones are trimmed.
    pub contents: Vec<Option<usize>>,
    /// An item's `+0x1E` / `+0x1F`: condition, charges, fuel, power or nourishment, and its
    /// maximum; an altar's uses left.
    pub charges: i32,
    pub max_charges: i32,
    /// A key's or lock's code (`+0x20`); −1 none.
    pub code: i32,
    /// A coin slot's counters still wanted: gold, silver, copper (by coin frame).
    pub coins: [i32; 3],
    /// A lit torch off its wall: game ticks to its next fuel point (`ttorch+$150`); 0 until
    /// it starts counting.
    pub burn: u32,
    /// A torch's light rising (1) after lighting, or fading (−1) after putting out.
    pub fade: i8,
    /// Bones: the member they belong to.
    pub bones_of: Option<usize>,
    /// A use request waiting for its next tick (`+0x14` bit 6, `+0x1C`): the item used, or
    /// None. Saved as `[item]` (`crate::save::opt_opt`): JSON's null alone can't tell
    /// a request without an item from no request.
    #[serde(with = "crate::save::opt_opt")]
    pub request: Option<Option<usize>>,
    /// A book's current page: which of its six slots a cast reads (`crate::magic`; retail
    /// rotates the slots into `+0x12` instead, D-S8). It skips empty slots
    /// (`World::settle_page`).
    pub page: u8,
    /// A spell's effect object (freeze ball, mine, lightning, poison cloud, UNLOCK and
    /// UNDEAD bolts): its rate, power and flight (`crate::magic`).
    pub spell: Option<crate::magic::SpellObj>,
    /// The party member it acts for: who shot the arrow or the gun's projectile, or cast
    /// the spell that made it. Display only: the damage it deals is shown as that member's
    /// (`crate::damage`).
    #[serde(default)]
    pub by: Option<usize>,
}

impl Object {
    fn from_file(o: &ObjectFile, beh: Behaviour) -> Self {
        let x = (o.x * CELL as f32).round() as i32;
        let y = (o.y * CELL as f32).round() as i32;
        let door_edge = beh.door().is_some().then(|| {
            let (fx, fy) = (x.rem_euclid(CELL), y.rem_euclid(CELL));
            // Doors sit on a cell edge: an integral x means the west edge, else the north edge.
            if !(32..=CELL - 32).contains(&fx) {
                ((x + 32).div_euclid(CELL), y.div_euclid(CELL), true)
            } else {
                let _ = fy;
                (x.div_euclid(CELL), (y + 32).div_euclid(CELL), false)
            }
        });
        let monster = beh.monster.then(|| MonsterAi::from_params(&o.params));
        Object {
            arch: o.archetype,
            beh,
            mount: o.mount,
            retail_kind: o.kind,
            type_name: o.type_name.clone(),
            id: o.id,
            hidden: o.inactive,
            x,
            y,
            frame: o.frame,
            facing: o.facing,
            on: o.on,
            lit: o.lit,
            weight: o.weight,
            outputs: o.outputs.clone(),
            params: o.params.clone(),
            anim: AnimState::default(),
            monster,
            door_edge,
            change_requested: false,
            pulse: false,
            touched: false,
            signalled: false,
            door_step: 0,
            door_closed: o.frame & 3,
            invisible: o.no_draw,
            extent: (0, 0),
            glow: o.glow,
            carried: o.carried,
            contents: o.contents.iter().map(|&c| Some(c)).collect(),
            ..Object::blank().with_params(&o.params)
        }
    }

    /// The typed state its record parameters give: charges / fuel / uses and their maximum,
    /// a key or lock code, a slot's coin counters.
    fn with_params(mut self, p: &serde_json::Value) -> Object {
        let int = |k: &str| p.get(k).and_then(|v| v.as_i64()).map(|v| v as i32);
        self.charges = int("charges").or(int("fuel")).or(int("uses")).unwrap_or(0);
        self.max_charges = int("max")
            .or(int("max_fuel"))
            .or(int("uses"))
            .unwrap_or(self.charges);
        self.code = int("key_code").unwrap_or(-1);
        if let Some(c) = p.get("coins_required").and_then(|v| v.as_array()) {
            for (k, v) in c.iter().take(3).enumerate() {
                self.coins[k] = v.as_i64().unwrap_or(0) as i32;
            }
        }
        self
    }

    /// An object with nothing set: the base the constructors fill in.
    pub fn blank() -> Object {
        Object {
            arch: Archetype::Prop,
            beh: Behaviour::default(),
            mount: Mount::Upright,
            retail_kind: 0,
            type_name: String::new(),
            id: 0,
            hidden: false,
            x: 0,
            y: 0,
            prev: (0, 0),
            glide: Glide::default(),
            frame: 0,
            facing: 0,
            on: false,
            lit: false,
            weight: 0,
            outputs: Vec::new(),
            params: serde_json::Value::Null,
            anim: AnimState::default(),
            monster: None,
            door_edge: None,
            change_requested: false,
            pulse: false,
            touched: false,
            signalled: false,
            door_step: 0,
            pod: [0, 0],
            door_closed: 0,
            invisible: false,
            extent: (0, 0),
            gone: false,
            transit: 0,
            tele_mark: false,
            frozen: false,
            rescan: 0,
            hide_pending: false,
            glow: None,
            carried: false,
            flight: None,
            thrown: None,
            contents: Vec::new(),
            charges: 0,
            max_charges: 0,
            code: -1,
            coins: [0; 3],
            burn: 0,
            fade: 0,
            bones_of: None,
            request: None,
            page: 0,
            spell: None,
            by: None,
        }
    }

    /// Made at run time (missiles, arrows, spell objects): its slot may be reused once it is
    /// gone (`World::alloc_object`).
    pub fn runtime(&self) -> bool {
        self.beh.missile
            || self.beh.arrow
            || self.beh.shot.is_some()
            || self.flight.is_some()
            || self.spell.is_some()
    }

    pub fn cell(&self) -> (i32, i32) {
        (self.x.div_euclid(CELL), self.y.div_euclid(CELL))
    }

    /// Destination of stairs/exits/teleporters/pits: (level index, x, y) in position units.
    pub fn destination(&self) -> Option<(usize, i32, i32)> {
        let p = &self.params;
        let l = p.get("dest_level")?.as_u64()? as usize;
        let x = (p.get("dest_x")?.as_f64()? * CELL as f64) as i32;
        let y = (p.get("dest_y")?.as_f64()? * CELL as f64) as i32;
        Some((l.checked_sub(1)?, x, y))
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Level {
    pub index: usize,
    pub width: i32,
    pub height: i32,
    pub palette: u16,
    pub floor_ids: [u8; 16],
    pub wall_ids: [u8; 16],
    pub tiles: Vec<Tile>,
    pub objects: Vec<Object>,
    pub gates: Vec<Gate>,
    pub events: Vec<Event>,
    /// Bumped whenever a wall is removed (destroyable walls), so renderers rebuild.
    pub walls_version: u32,
    /// Outdoors: the day phase sets the base light (the bake's `daylight`: Shadowlands'
    /// palette index 1, levels 1, 7, 13).
    pub daylight: bool,
    /// The day phase's base light (`DayClock::base_light`), kept up to date by the world;
    /// the cells' base light where `daylight`.
    pub day_light: u8,
    /// Cell light, 0 dark, 1 dim, 2 bright, row-major (`crate::light`).
    pub light: Vec<u8>,
}

impl Level {
    /// A bare level of `w`×`h` tiles, for tests.
    pub fn test_level(w: i32, h: i32, tiles: Vec<Tile>) -> Level {
        Level {
            index: 0,
            width: w,
            height: h,
            palette: 0,
            floor_ids: [0; 16],
            wall_ids: [0; 16],
            tiles,
            objects: Vec::new(),
            gates: Vec::new(),
            events: Vec::new(),
            walls_version: 0,
            daylight: false,
            day_light: 2,
            light: Vec::new(),
        }
    }

    /// What the INIT handlers do at every level entry, a re-entry included (movement.md,
    /// Pits, teleporters, floor switches; `level_enter` `$17F9A` → `objects_init_level`
    /// `$3766`): pits, plates and teleporters wake (`+0x07` bit 7), hidden ones included,
    /// so they scan on their first tick once shown.
    pub fn init(&mut self) {
        for o in &mut self.objects {
            if o.beh.touch.is_some() && !o.gone {
                o.touched = true;
            }
            // monsters present at the entry take their first tick, and its hurt-sound roll,
            // in retail's muted settle ticks (monsters.md, Top level): never heard. Ones
            // hidden until a gate shows them still grunt on their first tick.
            if !o.hidden
                && !o.gone
                && let Some(a) = o.monster.as_mut()
            {
                a.seen_hp = a.hp as u8;
            }
        }
        self.relight();
    }

    /// `triggers_arm_all` (`$FB28`): every shown trigger wakes, after a gate show or hide.
    fn arm_triggers(&mut self) {
        for o in &mut self.objects {
            if o.beh.trigger && !o.hidden && !o.gone {
                o.touched = true;
            }
        }
    }

    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| &self.tiles[(y * self.width + x) as usize])
    }
    fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| &mut self.tiles[(y * self.width + x) as usize])
    }

    fn set_door(&mut self, i: usize, open: bool) {
        self.objects[i].on = open;
        self.set_door_edge(i, open);
    }

    /// Unblock (open) or block a door's edge without changing its on/off state.
    fn set_door_edge(&mut self, i: usize, open: bool) {
        if let Some((cx, cy, west)) = self.objects[i].door_edge
            && let Some(t) = self.tile_mut(cx, cy)
        {
            if west {
                t.block_west = !open || t.west.is_some();
            } else {
                t.block_north = !open || t.north.is_some();
            }
        }
    }
}

pub struct World {
    pub data: Arc<GameData>,
    pub level: Level,
    /// Levels visited and left, as they were left: objects, walls, gates and pending events
    /// (frozen until the level is entered again; party.md, Level persistence; D-G2).
    pub stored: std::collections::HashMap<usize, Level>,
    /// The party: the quick-start members of a new game (`World::new_game`), or the wizard
    /// (design.md, Wizard mode) and with `World::spawn_companions` the other quick-start
    /// members.
    pub party: Vec<crate::party::Member>,
    /// The leader (retail's `party_leader`): the member the orders are for, whose level the
    /// game shows. The front end sets it with `World::set_leader`; `World::leader_check`
    /// hands it on when the leader leaves the level (`crate::formation`).
    pub leader: usize,
    /// The tick of the last member's death event (for the game over's wait).
    pub last_death: Option<u64>,
    pub tick: u64,
    pub rng: Rng,
    /// The game's rules (`rules/<game>.toml`) and the per-game formulas over them.
    pub rules: Box<dyn GameRules>,
    /// Use requests made this tick (target, item), reaching their targets after the object
    /// loop (`$2D70`; unbounded: D-G5).
    pub uses: Vec<(usize, Option<usize>)>,
    /// The ending's lock was opened (party.md, Winning).
    pub won: bool,
    /// Members whose cast is released this tick, after the object loop (`crate::magic`).
    pub(crate) released: Vec<usize>,
    /// The party follows the leader (retail's formation-leader bit, `+0x14` bit 5: party.md,
    /// Formations; D-C19): while set, every tick each member free to walk takes its spot
    /// around the leader's current position (`World::follow_tick`). The left leg's press and
    /// cursor, and the held keys with it chosen, set it; the right leg, the left leg let go
    /// (the front end's), a leader change and the leader's death clear it.
    pub follow: bool,
    /// The formation: presets, the one in use, its facing (`crate::formation::Formation`).
    pub formation: crate::formation::Formation,
    /// The day clock (`crate::light::DayClock`): runs on every level, lights only the
    /// outdoor ones.
    pub day: crate::light::DayClock,
    /// Effects requested since the front end last took them (`crate::sound`).
    pub(crate) sounds: Vec<crate::sound::Cue>,
    /// Hits since the front end last took them (`crate::damage`; not saved).
    pub(crate) marks: Vec<crate::damage::Mark>,
    /// Ticks left of the settling mute after a level entry (`crate::sound`).
    pub(crate) sound_mute: u8,
    /// A gun shot's sound waiting to play (`crate::guns`; not saved: at most 4 ticks).
    pub(crate) gun_sound: Option<crate::guns::ShotSound>,
    /// The leader's footsteps sound (retail key F, on at start: party.md, Keys).
    pub footsteps: bool,
    /// The party's walks find their way (`crate::path`, the PATHFINDING Enhancement, D-C3);
    /// off, they go straight as retail's.
    pub pathfinding: bool,
    /// The player's balancing (the front end's BALANCING page): retail's at the defaults.
    pub balance: Balance,
    /// FIXED INVENTORY ORDER (an Enhancement; off here, retail's, unless the front end sets
    /// it): the pack never shifts; the hand takes items from their slots and puts them back
    /// (`World::rotate_ring`, `World::hand_out`).
    pub fixed_ring: bool,
    /// The leader's cursor is in an aiming mode (examine, attack/use): its head lamp's beam
    /// follows the pointer (`World::aim_lamp`; set by the front end, not saved).
    pub lamp_aiming: bool,
    /// DOUSE LIGHT (an Enhancement; off here, retail's, unless the front end sets it): the
    /// light button held with no torch in hand puts out the member's own lights
    /// (`World::light_button`, `World::douse`, D-C40).
    pub douse_light: bool,
    /// The game's highest raw danger values (`crate::danger`), found on first use.
    pub(crate) danger_top: std::sync::OnceLock<crate::danger::Raw>,
    /// A sign whose message a read reached (`World::order_read`, `take_read`).
    pub(crate) read: Option<usize>,
}

/// One balancing knob: retail's rule, a period of the player's, or never.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rate {
    /// The rules' period.
    #[default]
    Retail,
    /// One point every this many game ticks (awake; asleep in retail's ratio).
    Every(u32),
    /// Never (a troubleshooting aid).
    Never,
}

impl Rate {
    /// The period for the rules' `period`, whose awake value is `awake` (so an asleep period
    /// keeps retail's ratio to it); None: never.
    pub fn period(self, period: u32, awake: u32) -> Option<u32> {
        match self {
            Rate::Retail => Some(period.max(1)),
            Rate::Every(n) => {
                Some(((period as u64 * n as u64) / awake.max(1) as u64).max(1) as u32)
            }
            Rate::Never => None,
        }
    }
}

/// The player's balancing knobs (the front end's BALANCING page), retail's by default. Not
/// saved with a game: the front end sets them from its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Balance {
    /// Food lost, 1 per period (`World::metabolism`).
    pub food: Rate,
    /// Water lost, 1 per period (where it drains at all).
    pub water: Rate,
    /// A torch's fuel burnt, 1 per period; the LIGHT spell's hold in step with it
    /// (`World::torch_tick`, `World::member_spell`, `World::light_tick`).
    pub light: Rate,
}

/// The settling mute after a level entry, in ticks: the rest of the entering tick and the
/// next one. Retail mutes while it runs undrawn settle ticks (`level_settle_ticks` `$182AE`,
/// sound.md); we run none, so the mute covers the first ticks of the level, in which the
/// monsters present take their first tick (and its hurt-sound roll, monsters.md) and plates
/// re-weigh.
const SETTLE_MUTE: u8 = 2;

impl World {
    pub fn new(data: Arc<GameData>, level: usize) -> Self {
        let lvl = Self::build_level(&data, level);
        Self::with_level(data, lvl)
    }

    /// A world on a level built elsewhere (synthetic test levels).
    pub fn with_level(data: Arc<GameData>, level: Level) -> Self {
        let rules = game_rules(data.game);
        let day = crate::light::DayClock::new_game(&rules.rules().day);
        let mut w = World {
            data,
            level,
            stored: Default::default(),
            party: Vec::new(),
            leader: 0,
            last_death: None,
            tick: 0,
            rng: Rng(0x2b41_1d87),
            rules,
            uses: Vec::new(),
            won: false,
            released: Vec::new(),
            follow: false,
            formation: crate::formation::Formation::default(),
            day,
            sounds: Vec::new(),
            marks: Vec::new(),
            sound_mute: SETTLE_MUTE,
            gun_sound: None,
            footsteps: true,
            pathfinding: true,
            balance: Balance::default(),
            fixed_ring: false,
            lamp_aiming: false,
            douse_light: false,
            danger_top: std::sync::OnceLock::new(),
            read: None,
        };
        w.sync_day_light();
        w.level.init();
        w
    }

    /// The current level's base light from the day clock.
    fn sync_day_light(&mut self) {
        self.level.day_light = self.day.base_light(&self.rules.rules().day);
    }

    /// Set the clock to the beginning of phase `p` (wizard mode, `--time`), and relight.
    pub fn set_time(&mut self, p: crate::light::Phase) {
        self.day = crate::light::DayClock::at(&self.rules.rules().day, p);
        self.sync_day_light();
        self.relight_all();
    }

    /// How bright the current level's base light is for the picture, 0 (night, or any
    /// dungeon) to 1 (day), `alpha` of the way to the next tick: outdoors it follows the day
    /// clock, blending smoothly through dawn and dusk (eased over the phase) rather than in
    /// the play light's one dim step (D-L6).
    pub fn daylight(&self, alpha: f32) -> f32 {
        if !self.level.daylight {
            return 0.0;
        }
        let day = &self.rules.rules().day;
        let p = self.day.progress(day, alpha);
        let ease = p * p * (3.0 - 2.0 * p);
        let full = |l: u8| l as f32 / 2.0;
        let i = self.day.phase.index();
        let next = crate::light::Phase::from_index(i + 1).index();
        match self.day.phase {
            // the cross-fades: from this phase's neighbours' light, through its own
            crate::light::Phase::Dawn | crate::light::Phase::Dusk => {
                let prev = (i + 3) % 4;
                full(day.base_light[prev])
                    + (full(day.base_light[next]) - full(day.base_light[prev])) * ease
            }
            _ => full(day.base_light[i]),
        }
    }

    /// Put a new object of type `type_name` at (x, y) on the current level, after the
    /// level's own objects (so gate indices stay valid); its index. `params` as in the bake's
    /// `objects/NN.json` (a monster's `hp`, `home`, `range`, `avoid_pits`, `carries`…;
    /// `carried` for an item a creature carries). For wizard mode
    /// and tests.
    pub fn place(&mut self, type_name: &str, x: i32, y: i32, params: serde_json::Value) -> usize {
        let def = self.data.types.get(type_name);
        let beh = def.map(|t| t.behaviour).unwrap_or_default();
        let arch = def
            .and_then(|t| serde_json::from_value(serde_json::json!(t.archetype)).ok())
            .unwrap_or(Archetype::Prop);
        // a light emitter's record light (and its lit bit) from `params.glow`
        let glow = params
            .get("glow")
            .and_then(|g| serde_json::from_value(g.clone()).ok());
        // a new object weighs what its module says (`objects_setup_level` `$3734`)
        let weight = def.map_or(0, |t| t.weight);
        let mut o = Object {
            arch,
            beh,
            type_name: type_name.into(),
            x,
            y,
            lit: glow.is_some(),
            glow,
            weight,
            carried: params.get("carried").and_then(|v| v.as_bool()) == Some(true),
            monster: beh.monster.then(|| MonsterAi::from_params(&params)),
            ..Object::blank().with_params(&params)
        };
        o.params = params;
        if let Some(Some(st)) = self.data.sprites.get(type_name)
            && let Some([ex, ey]) = st.extent
        {
            o.extent = (ex as i32, ey as i32);
        }
        // its INIT, as at level entry (a monster counts as settled: `Level::init`)
        o.touched = beh.touch.is_some();
        if let Some(a) = o.monster.as_mut() {
            a.seen_hp = a.hp as u8;
        }
        self.level.objects.push(o);
        self.level.relight();
        self.level.objects.len() - 1
    }

    pub(crate) fn build_level(data: &GameData, index: usize) -> Level {
        let lf = &data.levels[index];
        let (w, h) = (lf.width as i32, lf.height as i32);
        let slot = |v: i8| (v >= 0).then_some(v as u8);
        let tiles = (0..(w * h) as usize)
            .map(|i| Tile {
                floor: u8::try_from(lf.floor[i]).ok(),
                north: slot(lf.north[i]),
                west: slot(lf.west[i]),
                block_north: lf.north[i] >= 0,
                block_west: lf.west[i] >= 0,
            })
            .collect();
        let objects: Vec<Object> = data.objects[index]
            .iter()
            .map(|f| {
                let beh = data
                    .types
                    .get(&f.type_name)
                    .map(|t| t.behaviour)
                    .unwrap_or_default();
                let mut o = Object::from_file(f, beh);
                // Retail data bug fix: level 1 (64×34) stores two "<--" signs at y 34.5 and
                // 51.5, past the map, so the original never shows them. Their x is exactly
                // the east boundary wall; wrapped by 32 rows they hang on it at 2.5 and 19.5.
                // Only these two records in the game are out of bounds.
                while o.y >= h * CELL && o.y >= 32 * CELL {
                    o.y -= 32 * CELL;
                }
                if let Some(Some(st)) = data.sprites.get(&o.type_name) {
                    if let Some([ex, ey]) = st.extent {
                        o.extent = (ex as i32, ey as i32);
                    }
                    // wall-mounted types (class bit 11) have their draw bit recomputed every
                    // frame, so their saved value means nothing
                    if st.class & 0x0800 != 0 {
                        o.invisible = false;
                    }
                }
                if o.beh.never_drawn || f.undrawn {
                    o.invisible = true;
                }
                o
            })
            .collect();
        let gates = data.logic[index].iter().cloned().map(Gate::new).collect();
        let mut level = Level {
            index,
            width: w,
            height: h,
            palette: lf.palette,
            floor_ids: lf.floor_ids,
            wall_ids: lf.wall_ids,
            tiles,
            objects,
            gates,
            events: Vec::new(),
            walls_version: 0,
            daylight: lf.daylight,
            day_light: 2,
            light: Vec::new(),
        };
        for i in 0..level.objects.len() {
            if let Some(m) = level.objects[i].beh.door() {
                let o = &mut level.objects[i];
                // frame bit 2 is the outline (cutaway) version, a view concern, not state
                o.frame = m.rest_frame(o.frame, o.on);
                if let Some(Motion::Slide { path, .. }) = o.beh.motion {
                    slide_door(o, &path);
                }
                if !level.objects[i].hidden {
                    let open = level.objects[i].on;
                    level.set_door(i, open);
                }
            }
        }
        level
    }

    /// Switch to another level (debug traversal / transports). The level left is kept as it
    /// is, with its pending events frozen; a level visited before comes back as it was left.
    pub fn enter_level(&mut self, index: usize) {
        if index == self.level.index {
            return;
        }
        let next = self
            .stored
            .remove(&index)
            .unwrap_or_else(|| Self::build_level(&self.data, index));
        let left = std::mem::replace(&mut self.level, next);
        self.stored.insert(left.index, left);
        self.sound_mute = SETTLE_MUTE;
        // a gun shot's sound still pending is dropped (D-W8)
        self.gun_sound = None;
        self.sync_day_light();
        self.level.init();
    }

    pub fn scripts(&self, type_name: &str) -> Option<&Scripts> {
        self.data.sprites.get(type_name)?.as_ref()?.scripts.as_ref()
    }

    /// Debug: toggle the input object (lever, switch…) closest to a point, within one cell.
    /// The message object `i` shows when read (signs, scrolls…): its lines of text.
    pub fn message(&self, i: usize) -> Option<&[String]> {
        let o = self.level.objects.get(i)?;
        self.data.text.get(&o.id).map(Vec::as_slice)
    }

    /// Operate object `i` (debug: no party, no reach check) if it is a lever, switch, lock,
    /// slot, brick, door or destroyable wall. Returns whether it was.
    pub fn debug_use(&mut self, i: usize) -> bool {
        let Some(o) = self.level.objects.get_mut(i) else {
            return false;
        };
        if o.hidden || !o.beh.operable() {
            return false;
        }
        o.change_requested = true;
        true
    }

    pub fn debug_use_near(&mut self, x: i32, y: i32) -> Option<usize> {
        let best = self
            .level
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.hidden && (o.beh.gate_input || o.beh.door().is_some()))
            .map(|(i, o)| (i, (o.x - x).pow(2) + (o.y - y).pow(2)))
            .filter(|&(_, d)| d < CELL * CELL)
            .min_by_key(|&(_, d)| d)?
            .0;
        self.level.objects[best].change_requested = true;
        Some(best)
    }

    /// A destroyable wall (secret passage) removes its wall when triggered, once (destroy
    /// module: init sets the sub-cell position, tick latches state +0x15 bit 1 and hands the
    /// map cell to the engine). Frames 0–3 sit on an x-edge and remove the north wall of
    /// their cell; frames 4–7 sit at x.875 and remove the west wall of the next cell.
    fn destroy_wall(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.on {
            return;
        }
        o.on = true;
        let (cx, cy, west) = if o.frame & 4 == 0 {
            (
                o.x.div_euclid(CELL),
                (o.y + CELL / 2).div_euclid(CELL),
                false,
            )
        } else {
            (
                (o.x + CELL / 2).div_euclid(CELL),
                o.y.div_euclid(CELL),
                true,
            )
        };
        if let Some(t) = self.level.tile_mut(cx, cy) {
            if west {
                t.west = None;
                t.block_west = false;
            } else {
                t.north = None;
                t.block_north = false;
            }
            self.level.walls_version += 1;
        }
        let o = &self.level.objects[i];
        if let Some(snd) = o.beh.sound {
            let at = (o.x, o.y);
            self.sound(snd, at);
        }
    }

    /// One tick of a door animation (the module tick routines of tsdoor/tsdoor1 and tnsdoor).
    /// The edge is passable whenever the frame is not 0; the on/off state flips when the
    /// animation stops.
    fn step_door(&mut self, i: usize) {
        self.step_motion(i);
        // when its animation stops, a lever or door re-arms the gate that targets it, if that
        // gate has no delay/revert trailer (interaction.md; a brick re-arms its own gate too,
        // where retail clears the next gate's: D-G6)
        if self.level.objects[i].door_step == 0
            && let Some(g) = self
                .level
                .gates
                .iter_mut()
                .find(|g| g.def.target == Some(i))
            && !g.has_trailer()
        {
            g.fired = false;
        }
    }

    fn step_motion(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let Some(motion) = o.beh.motion else {
            o.door_step = 0;
            return;
        };
        if motion == Motion::Toggle {
            // tlever / tbrick tick: one frame per tick, stop on an even frame; on at frame 2
            o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
            if o.frame & 1 == 0 {
                o.door_step = 0;
            }
            o.on = o.frame & 3 == 2;
            return;
        }
        if motion == Motion::Swing {
            self.step_swing_door(i);
            return;
        }
        let open = if let Motion::Slide { path, .. } = motion {
            o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
            slide_door(o, &path);
            if o.frame & 1 == 0 {
                o.door_step = 0;
                o.on = o.frame & 3 == 2;
            }
            o.frame & 3 != 0
        } else {
            o.frame = (o.frame & !3) | ((o.frame as i16 + o.door_step as i16) as u16 & 3);
            if matches!(o.frame & 3, 0 | 3) {
                o.door_step = 0;
                o.on = o.frame & 3 == 3;
            }
            o.frame & 3 != 0
        };
        self.level.set_door_edge(i, open);
    }

    /// One tick of a swinging door (tdoor tick, +0xB8). It steps one frame per tick and stops
    /// on an even frame: frame 0 stands in the west edge of its cell, frame 2 in the north edge,
    /// 1 and 3 are halfway, swinging on the hinge at the cell's corner (x, y). Its position
    /// follows (table at +0xB0), and each edge blocks only while the door stands in it: the
    /// west edge at frame 0, the north edge at frame 2 (a wall there blocks regardless).
    fn step_swing_door(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
        let f = o.frame & 3;
        let (cx, cy) = match o.door_edge {
            Some((cx, cy, _)) => (cx, cy),
            None => return,
        };
        let (lx, ly) = if f == 2 { (0x80, 0x00) } else { (0x00, 0x80) };
        o.x = cx * CELL + lx;
        o.y = cy * CELL + ly;
        if f & 1 == 0 {
            o.door_step = 0;
            o.on = f != o.door_closed;
        }
        if let Some(t) = self.level.tile_mut(cx, cy) {
            t.block_west = f == 0 || t.west.is_some();
            t.block_north = f == 2 || t.north.is_some();
        }
    }

    /// Advance one tick, in retail's order (`game_tick_objects` `$FA52`, then the main
    /// loop's damage, use queue, events and gates): the members' life (metabolism,
    /// level-ups, boosts, encumbrance, dying), the members' orders and walks, thrown items,
    /// the object loop, the use queue, the gates, then the members' pending damage.
    pub fn step(&mut self) {
        self.tick += 1;
        self.sound_mute = self.sound_mute.saturating_sub(1);
        self.gun_sound_tick();
        // the day clock (`$B608`, at the start of every game tick, on any level); a phase
        // change sets retail's `light_dirty`, but the light is recomputed every tick anyway
        // (D-L5)
        if self.day.tick(&self.rules.rules().day) {
            self.sync_day_light();
        }
        for mb in &mut self.party {
            mb.recent_taken = [0, mb.recent_taken[0]];
            mb.recent_dealt = [0, mb.recent_dealt[0]];
        }
        self.relight_all();
        for o in &mut self.level.objects {
            o.prev = (o.x, o.y);
            o.glide.tick();
        }
        self.party_life_tick();
        self.party_tick();
        self.lamp_tick();
        self.carry_sync();
        self.thrown_tick();
        self.update_objects();
        self.release_casts();
        self.carry_sync();
        self.drain_uses();
        self.run_logic();
        self.apply_damage();
        // what travelled this tick glides there in the picture (`Glide`)
        for o in &mut self.level.objects {
            let travels = o.beh.monster || o.flight.is_some() || o.thrown.is_some();
            if travels && (o.x, o.y) != o.prev && !o.carried {
                o.glide.moved(o.prev, (o.x, o.y));
            }
        }
        // a leader who left hands on the lead, or the game follows the party
        self.leader_check();
    }

    /// Recompute the current level's light: the base light, its emitters, and the party's
    /// light (`World::light_sources`).
    fn relight_all(&mut self) {
        let s = self.light_sources();
        self.level.relight_from(&s);
    }

    /// Every light source on the current level, the one list play's cell light and the
    /// picture's light field are both computed from (design.md, Light: one model for play
    /// and picture): the level's shining objects (`Level::sources`; carried torches among
    /// them, at their carrier), then the party's light: the wizard's own, and LIGHT spells
    /// (`light_sources` `$B646`: a member here, not in transit, lights its cell with the
    /// spell's current intensity).
    pub fn light_sources(&self) -> Vec<crate::light::LightSource> {
        use crate::light::{Glow, LightKind, LightOwner, LightSource};
        let mut out = self.level.sources();
        for (k, m) in self.party.iter().enumerate() {
            if m.level != self.level.index || m.body.hidden {
                continue;
            }
            let b = &m.body;
            if let Some(g) = b.glow.filter(|_| b.lit) {
                out.push(LightSource::new(
                    b.x,
                    b.y,
                    g,
                    LightKind::Magic,
                    LightOwner::Member(k),
                ));
            }
            if let Some(l) = m.light.filter(|l| l.intensity > 0 && b.transit == 0) {
                let g = Glow {
                    intensity: l.intensity.clamp(0, 255) as u8,
                    mark: 0,
                };
                out.push(LightSource::new(
                    b.x,
                    b.y,
                    g,
                    LightKind::Magic,
                    LightOwner::Spell(k),
                ));
            }
        }
        // the head lamps' beams (`crate::lamp`)
        self.lamp_lights(&mut out);
        out
    }

    fn update_objects(&mut self) {
        let scripts: Vec<Option<Scripts>> = self
            .level
            .objects
            .iter()
            .map(|o| self.scripts(&o.type_name).cloned())
            .collect();
        for i in 0..self.level.objects.len() {
            // the object loop (`$FA96-$FAB2`): an object in teleport transit counts it down
            // instead of ticking; one caught by a teleporter doesn't tick
            let o = &mut self.level.objects[i];
            if o.hidden || o.gone {
                continue;
            }
            if o.transit != 0 {
                transit_step(o);
                continue;
            }
            if o.frozen {
                continue;
            }
            // a light sensor follows the light of its cell (its tick reads the map's light
            // bits; the field is recomputed at the start of the tick)
            if o.beh.light_sensor {
                let (cx, cy) = o.cell();
                let lit = self.level.light(cx, cy) != 0;
                self.level.objects[i].on = lit;
            }
            // a door's tick runs every 3rd game tick (sliding doors, portcullises), a swinging
            // door's every 2nd (record +0x10 = 2 / 1: objects.md, Doors, Tick rate): it starts
            // a requested move and steps its motion only then; levers and bricks every tick
            let door_turn = match self.level.objects[i].beh.motion {
                Some(Motion::Slide { .. } | Motion::Lift) => self.tick.is_multiple_of(3),
                Some(Motion::Swing) => self.tick.is_multiple_of(2),
                _ => true,
            };
            // switches / levers / doors: apply requested state changes
            if door_turn && self.level.objects[i].change_requested {
                self.level.objects[i].change_requested = false;
                let pulse = std::mem::take(&mut self.level.objects[i].pulse);
                let o = &mut self.level.objects[i];
                if o.beh.removes_wall {
                    self.destroy_wall(i);
                } else if let Some(m) = o.beh.motion {
                    // a door, lever or brick sounds as it starts on a request (`tsdoor+$11A`,
                    // `tdoor+$C6`, `tlever+$D0`, `tbrick+$EA`); a gate pulse is silent
                    if let Some(snd) = o.beh.sound.filter(|_| !pulse) {
                        let at = (o.x, o.y);
                        self.sound(snd, at);
                    }
                    let o = &mut self.level.objects[i];
                    o.door_step = match m {
                        // portcullis: up from closed, back down from anywhere else
                        Motion::Lift if o.frame & 3 != 0 => -1,
                        // sliding and swinging doors, levers and bricks: one phase per tick
                        // through 0 → 1 → 2 (open, on) → 3 → 0
                        _ => 1,
                    };
                } else if o.beh.gate_input {
                    o.on = !o.on;
                    if o.beh.pressed_frame {
                        // the floor switch shows frame 1 while pressed (tfswitch tick)
                        o.frame = (o.frame & !1) | o.on as u16;
                    }
                }
            }
            if door_turn && self.level.objects[i].door_step != 0 {
                self.step_door(i);
            }
            if self.level.objects[i].request.is_some() {
                self.use_tick(i);
            }
            if self.level.objects[i].item_kind() == Some(crate::behaviour::ItemKind::Torch) {
                self.torch_tick(i);
            }
            match self.level.objects[i].beh.touch {
                Some(Touch::Drop) => self.pit_tick(i),
                Some(Touch::Send) => self.teleporter_tick(i),
                Some(Touch::Weigh) => self.plate_tick(i),
                None => {}
            }
            let o = &self.level.objects[i];
            if o.hidden || o.gone {
                continue;
            }
            if o.beh.shot.is_some() {
                self.shot_tick(i);
                continue;
            }
            if o.beh.missile || o.flight.is_some() && !o.beh.arrow {
                self.missile_tick(i);
                continue;
            }
            if o.spell.is_some() {
                self.spell_tick(i);
                continue;
            }
            if o.beh.arrow {
                self.arrow_tick(i);
                continue;
            }
            if let Some(ai) = self.level.objects[i].monster.as_mut() {
                // the rate (`$FA96`): the AI runs when the countdown `+0x11` is 0, which then
                // reloads from the period `+0x10`
                if ai.countdown != 0 {
                    ai.countdown -= 1;
                    continue;
                }
                ai.countdown = ai.period;
                self.monster_tick(i, scripts[i].as_ref());
            } else if self.level.objects[i].beh.pod {
                self.pod_tick(i);
            } else if let Some(c) = self.level.objects[i].beh.cycle {
                // frame loops: torch flames, teleporters, fountains, altar bowls
                let o = &mut self.level.objects[i];
                let phase = (o.frame & 3) as u8;
                if let Some([first, last]) = c.span {
                    if self.tick.is_multiple_of(c.period.max(1) as u64)
                        && (first..=last).contains(&o.frame)
                    {
                        o.frame = if o.frame >= last { first } else { o.frame + 1 };
                    }
                } else if self.tick.is_multiple_of(c.period.max(1) as u64)
                    && (!c.when_lit || o.lit)
                    && c.below_frame.is_none_or(|b| o.frame < b)
                    && c.stop_phase != Some(phase)
                {
                    o.frame = (o.frame & !3) | ((phase + 1) % c.len.max(1)) as u16;
                }
            }
        }
    }

    /// A stasis pod's tick (`teggs+$A4`; the rules' `pods`), every `period` game ticks.
    /// Empty (the last hatch frame): nothing. Hatching: the next hatch frame; at the empty
    /// one the hatch sound and the alien (`pod_spawn_alien` `$181BC`). Dormant: the next
    /// wobble frame, and the lit count: up by one while its cell is dim or bright, else back
    /// to 0; reaching `lit_ticks` it starts hatching.
    fn pod_tick(&mut self, i: usize) {
        let Some(p) = self.rules.rules().pods.clone() else {
            return;
        };
        if !self.tick.is_multiple_of(p.period.max(1)) {
            return;
        }
        let empty = p.hatch.last().copied().unwrap_or(p.hatch_frame);
        let o = &mut self.level.objects[i];
        if o.frame == empty {
            return;
        }
        if o.frame >= p.hatch_frame {
            let k = o.pod[1] as usize;
            o.frame = p.hatch.get(k).copied().unwrap_or(empty);
            o.pod[1] = o.pod[1].saturating_add(1);
            if o.frame == empty {
                let (x, y) = (o.x, o.y);
                self.sound(Sound::PodHatch, (x, y));
                self.place(
                    &p.alien,
                    x + p.alien_at[0],
                    y + p.alien_at[1],
                    p.alien_params.clone(),
                );
            }
            return;
        }
        o.pod[0] = (o.pod[0] + 1) % p.wobble.len().max(1) as u8;
        o.frame = p.wobble.get(o.pod[0] as usize).copied().unwrap_or(0);
        let (cx, cy) = (o.x.div_euclid(CELL), o.y.div_euclid(CELL));
        let lit = self.level.light(cx, cy) != 0;
        let o = &mut self.level.objects[i];
        o.pod[1] = if lit { o.pod[1].saturating_add(1) } else { 0 };
        if o.pod[1] >= p.lit_ticks {
            o.pod[1] = 0;
            o.frame = p.hatch_frame;
        }
    }

    fn run_logic(&mut self) {
        let lvl = &mut self.level;
        // 1. inputs: every gate starts empty, inputs that are on set their bit. The first
        //    signal after an input turns on queues a toggle on itself for every gate entry
        //    with a self-reset delay (raw ticks; `$2B46`); toggles due in the same pass merge
        //    into one state change.
        for g in &mut lvl.gates {
            g.inputs = 0;
        }
        for (oi, o) in lvl.objects.iter_mut().enumerate() {
            let on = !o.hidden && o.on && o.beh.gate_input;
            let first = on && !o.signalled;
            o.signalled = on;
            if !on {
                continue;
            }
            for &gi in &o.outputs {
                let Some(g) = lvl.gates.get_mut(gi) else {
                    continue;
                };
                let Some(bit) = g.def.inputs.iter().position(|inp| inp.object == Some(oi)) else {
                    continue;
                };
                g.inputs |= 1 << bit;
                let delay = g.def.inputs[bit].reset_delay;
                if first && delay != 0 {
                    lvl.events.push(Event {
                        remaining: delay as u32,
                        target: oi,
                        action: 0,
                        gate: None,
                        retry: false,
                    });
                }
            }
        }
        // 2. the event pass: due events run, the rest count down
        let mut shown = Vec::new();
        let mut i = 0;
        while i < lvl.events.len() {
            if lvl.events[i].remaining > 0 {
                lvl.events[i].remaining -= 1;
                i += 1;
                continue;
            }
            // a released gate's inverse waits for a door still moving or about to (`Event::retry`)
            if lvl.events[i].retry
                && lvl.objects.get(lvl.events[i].target).is_some_and(|o| {
                    o.beh.door().is_some() && (o.door_step != 0 || o.change_requested)
                })
            {
                i += 1;
                continue;
            }
            let e = lvl.events.remove(i);
            if apply_action(lvl, e.target, e.action) {
                shown.push(e.target);
            }
            if e.action & crate::logic::REARM != 0
                && let Some(g) = e.gate.and_then(|gi| lvl.gates.get_mut(gi))
            {
                g.latched = false;
            }
        }
        // 3. the gate pass: events queued here run from the next tick's pass
        for (gi, g) in lvl.gates.iter_mut().enumerate() {
            g.evaluate(gi, &mut lvl.events);
        }
        for t in shown {
            let o = &self.level.objects[t];
            let at = (o.x, o.y);
            self.sound(Sound::GateShow, at);
        }
    }
}

/// Teleport transit on one level (`ttele+$216`): 22 ticks hidden and frozen.
const TRANSIT: u8 = 22;

impl World {
    /// Move object `i` of the current level to (x, y) on `level`. To another level it goes
    /// with that level (built now if never visited): a copy is appended to that level's
    /// objects and the original stays in place as `gone`, so neither level's gate indices
    /// change.
    /// A creature's carried item goes with it (`api_86`). A missile or spell object sent to
    /// another level is destroyed (movement.md, Teleporter).
    pub fn send_object(&mut self, i: usize, level: usize, x: i32, y: i32) {
        if level == self.level.index {
            let o = &mut self.level.objects[i];
            o.x = x;
            o.y = y;
            self.carry_follow(i);
            return;
        }
        if self.level.objects[i].runtime() {
            let o = &mut self.level.objects[i];
            o.gone = true;
            o.hidden = true;
            return;
        }
        let here = self.level.index;
        let carried = self.level.objects[i]
            .monster
            .as_ref()
            .and_then(|a| a.carries);
        // the object and what it holds (`contents_follow` `$13D4A`); a thrown item's flight
        // ends (its slot is cancelled)
        let Some(k) = self.transfer(i, here, level) else {
            return;
        };
        let item = carried.and_then(|c| self.transfer(c, here, level));
        let dest = self.level_mut(level);
        let o = &mut dest.objects[k];
        o.x = x;
        o.y = y;
        o.thrown = None;
        if let Some(a) = o.monster.as_mut() {
            a.carries = item;
        }
        if let Some(c) = item {
            let it = &mut dest.objects[c];
            it.x = x;
            it.y = y;
        }
        for c in dest.objects[k].contents.clone().into_iter().flatten() {
            let it = &mut dest.objects[c];
            it.x = x;
            it.y = y;
        }
    }

    /// A pit's tick (`tpit+$58`): after a touch it scans for 4 ticks, with a 0x60 box against
    /// each object's own box. A member there starts its fall; anything else is moved to the
    /// pit's destination, a creature with HP 0 (movement.md, Pit). Skipped: hidden objects,
    /// objects in transit, falling members, and pit-proof types.
    fn pit_tick(&mut self, i: usize) {
        let pit = &mut self.level.objects[i];
        if std::mem::take(&mut pit.touched) {
            pit.rescan = 4;
        } else if pit.rescan == 0 {
            return;
        }
        pit.rescan -= 1;
        let (at, half) = ((pit.x, pit.y), (0x60, 0x60));
        let Some(dest) = pit.destination() else {
            return;
        };
        let here = self.level.index;
        for m in 0..self.party.len() {
            let mb = &self.party[m];
            if mb.level == here
                && !mb.body.hidden
                && mb.body.transit == 0
                && !mb.passing()
                && collision::overlap(
                    at,
                    half,
                    (mb.body.x, mb.body.y),
                    collision::half_extents(&mb.body),
                )
            {
                self.start_fall(m, at, dest);
            }
        }
        for j in 0..self.level.objects.len() {
            let o = &mut self.level.objects[j];
            if j == i
                || o.hidden
                || o.gone
                || o.carried
                || o.airborne()
                || o.transit != 0
                || o.beh.pit_proof
            {
                continue;
            }
            if !collision::overlap(at, half, (o.x, o.y), collision::half_extents(o)) {
                continue;
            }
            if let Some(ai) = o.monster.as_mut() {
                ai.hp = 0;
            }
            self.sound(Sound::PitMove, at);
            self.send_object(j, dest.0, dest.1, dest.2);
        }
    }

    /// A teleporter's tick (`ttele+$88`). After a touch it scans with a 0x40 box against each
    /// object's own box, staying awake while anything overlaps. A first overlap catches the
    /// object (marked and frozen); the next one sends it (movement.md, Teleporter). A pending
    /// gate hide hides it instead and sends only what it had already caught.
    fn teleporter_tick(&mut self, i: usize) {
        let t = &mut self.level.objects[i];
        let hiding = std::mem::take(&mut t.hide_pending);
        if hiding {
            t.hidden = true;
        } else if !std::mem::take(&mut t.touched) {
            return;
        }
        let (at, half) = ((t.x, t.y), (0x40, 0x40));
        let Some(dest) = t.destination() else {
            return;
        };
        let here = self.level.index;
        for m in 0..self.party.len() {
            let mb = &mut self.party[m];
            let b = &mut mb.body;
            if mb.level != here
                || b.hidden
                || !collision::overlap(at, half, (b.x, b.y), collision::half_extents(b))
            {
                continue;
            }
            if !hiding {
                self.level.objects[i].touched = true;
            }
            if b.tele_mark {
                self.object_sound(i); // `ttele+$26C`, at the teleporter
                self.teleport_member(m, dest);
            } else if !hiding {
                b.tele_mark = true;
                b.frozen = true;
            }
        }
        for j in 0..self.level.objects.len() {
            let o = &mut self.level.objects[j];
            if j == i || o.hidden || o.gone || o.carried || o.beh.teleport_proof {
                continue;
            }
            if !collision::overlap(at, half, (o.x, o.y), collision::half_extents(o)) {
                continue;
            }
            if !hiding {
                self.level.objects[i].touched = true;
            }
            let o = &mut self.level.objects[j];
            if o.tele_mark {
                self.object_sound(i); // `ttele+$26C`, at the teleporter
                self.teleport_object(j, dest);
            } else if !hiding {
                o.tele_mark = true;
                o.frozen = true;
            }
        }
    }

    /// Send a caught object (`ttele+$210`): on this level it is hidden for the transit at the
    /// destination; to another level it goes at once. A creature landing outside its
    /// territory gets an 8×8 one there (`api_3a` `$FC72`).
    fn teleport_object(&mut self, j: usize, (level, x, y): (usize, i32, i32)) {
        let o = &mut self.level.objects[j];
        if let Some(ai) = o.monster.as_mut() {
            ai.land_at(x, y);
        }
        if level == self.level.index {
            o.invisible = true;
            o.transit = TRANSIT;
            o.x = x;
            o.y = y;
            self.carry_follow(j);
        } else {
            o.transit = 0;
            o.frozen = false;
            o.invisible = false;
            o.tele_mark = false;
            self.send_object(j, level, x, y);
        }
    }

    /// Send a caught member: to its landing spot in the destination cell (`ttele+$24C`), its
    /// walk cancelled; on this level after the transit, to another level at once (the view
    /// follows at the end of the tick).
    fn teleport_member(&mut self, m: usize, (level, x, y): (usize, i32, i32)) {
        self.place_member(m, level, x, y);
        let b = &mut self.party[m].body;
        if level == self.level.index {
            b.invisible = true;
            b.transit = TRANSIT;
        } else {
            b.transit = 0;
            b.frozen = false;
            b.invisible = false;
            b.tele_mark = false;
        }
    }

    /// A weight plate's tick (`tfswitch+$60`). After a touch it weighs for 4 ticks: the
    /// weight of everything overlapping its 0x40 box (party members ×4), skipping objects in
    /// transit and, unlike retail, wall-mounted ones (D-O15: a wall torch beside a plate);
    /// it is on while `weight_min <= sum <= weight_max`. Otherwise it keeps its state
    /// (movement.md, Floor switch; D-O8 open).
    fn plate_tick(&mut self, i: usize) {
        let p = &mut self.level.objects[i];
        if std::mem::take(&mut p.touched) {
            p.rescan = 4;
        } else if p.rescan == 0 {
            return;
        }
        p.rescan -= 1;
        let (at, half) = ((p.x, p.y), (0x40, 0x40));
        let range = |k: &str| p.params.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
        let (lo, hi) = (range("weight_min"), range("weight_max"));
        let here = self.level.index;
        let on = |o: &Object| {
            !o.hidden
                && !o.gone
                && o.transit == 0
                && !o.airborne()
                && collision::overlap(at, half, (o.x, o.y), collision::half_extents(o))
        };
        let p = &self.rules.rules().party;
        let (member_mul, bones_mul) = (p.plate_weight_mul as u64, p.bones_weight_mul as u64);
        let members: u64 = self
            .party
            .iter()
            .filter(|m| m.level == here && on(&m.body))
            .map(|m| m.body.weight as u64 * member_mul)
            .sum();
        // carried items count where their carrier stands (they sit at its position)
        let objects: u64 = self
            .level
            .objects
            .iter()
            .enumerate()
            .filter(|&(j, o)| j != i && !o.on_wall() && on(o))
            .map(|(_, o)| {
                o.weight as u64
                    * if o.item_kind() == Some(crate::behaviour::ItemKind::Bones) {
                        bones_mul
                    } else {
                        1
                    }
            })
            .sum();
        let sum = members + objects;
        let p = &mut self.level.objects[i];
        let was = p.on;
        p.on = (lo..=hi).contains(&sum);
        p.frame = (p.frame & !1) | p.on as u16;
        // pressed (`tfswitch+$E6`)
        if p.on && !was {
            let (at, snd) = ((p.x, p.y), p.beh.sound);
            if let Some(snd) = snd {
                self.sound(snd, at);
            }
        }
    }
}

/// Sliding doors move along their edge as they open: the tick routine sets the low bytes of
/// the position (sub-cell x, y) from a table per direction (record +0x08) and frame & 3:
/// the motion's `path`.
/// tsdoor (in a y-edge) slides along y, tsdoor1 (in an x-edge) along x; direction 1 slides
/// the other way, so tsdoor1's two wings part. Frame 2 (open) has no image.
fn slide_door(o: &mut Object, path: &[[[u8; 2]; 4]; 2]) {
    let [lx, ly] = path[(o.facing & 1) as usize][(o.frame & 3) as usize];
    o.x = (o.x & !0xff) | lx as i32;
    o.y = (o.y & !0xff) | ly as i32;
}

/// Apply a gate action to object `target`; true when a show revealed an item or a wall
/// object, which sounds (`$2CA2..$2CBE`: module class bit 8 or 11).
fn apply_action(lvl: &mut Level, target: usize, action: u16) -> bool {
    let Some(o) = lvl.objects.get_mut(target) else {
        return false;
    };
    if o.gone {
        return false; // a freed or moved record (D-G1)
    }
    match action & 0xf {
        0 | 1 => o.change_requested = true,
        2 => {
            // `evt_hide` `$2C52`: refused for a carried or hidden object; wakes every trigger
            // first; a teleporter stays shown one more tick (`defers_hide`)
            if o.hidden || o.carried {
                return false;
            }
            lvl.arm_triggers();
            let o = &mut lvl.objects[target];
            if o.beh.defers_hide {
                o.hide_pending = true;
            } else {
                o.hidden = true;
            }
        }
        3 => {
            // "show" also clears the don't-draw bit, except for exits ($2C84)
            if !o.beh.show_keeps_undrawn {
                o.invisible = false;
            }
            if o.hidden {
                o.hidden = false;
                // a pending hide is cancelled only by a show of the hidden object
                o.hide_pending = false;
                let sounds = o.beh.item.is_some() || o.on_wall();
                if o.door_edge.is_some() {
                    let open = o.on;
                    lvl.set_door(target, open);
                }
                lvl.arm_triggers();
                return sounds;
            }
        }
        // on / off request a change; the pulses (6, 7) start it without a request
        4 | 6 => {
            if !o.on {
                o.change_requested = true;
                o.pulse = action & 0xf == 6;
            }
        }
        _ => {
            if o.on {
                o.change_requested = true;
                o.pulse = action & 0xf == 7;
            }
        }
    }
    false
}

/// One tick of teleport transit (`transit_countdown` `$FD3E`): at 2 the object shows again and
/// ticks; at 0 its teleporter mark clears.
pub(crate) fn transit_step(o: &mut Object) {
    if o.transit == 2 {
        o.frozen = false;
        o.invisible = false;
    }
    o.transit = o.transit.saturating_sub(1);
    if o.transit == 0 {
        o.tele_mark = false;
    }
}

/// The name of a gate action (logic.md, Event queue).
pub fn action_name(action: u16) -> &'static str {
    match action & 0xf {
        0 | 1 => "TOGGLE",
        2 => "HIDE",
        3 => "SHOW",
        4 => "ON",
        5 => "OFF",
        6 => "PULSE IF OFF",
        7 => "PULSE IF ON",
        _ => "?",
    }
}

impl World {
    /// What object `i` is and does, as short upper-case lines for an inspect panel: type and
    /// id, position, state, parameters, its gate wiring and its pending events.
    pub fn describe(&self, i: usize) -> Vec<String> {
        let Some(o) = self.level.objects.get(i) else {
            return Vec::new();
        };
        let mut out = vec![
            format!("{} {}  (OBJECT {i})", o.type_name.to_uppercase(), o.id),
            format!(
                "{:?} AT {:.2},{:.2}",
                o.arch,
                o.x as f32 / CELL as f32,
                o.y as f32 / CELL as f32
            )
            .to_uppercase(),
        ];
        let mut state = vec![if o.on { "ON" } else { "OFF" }.to_string()];
        if o.hidden {
            state.push("HIDDEN".into());
        }
        if o.invisible {
            state.push("UNDRAWN".into());
        }
        if o.lit {
            state.push("LIT".into());
        }
        if o.carried {
            state.push("CARRIED".into());
        }
        state.push(format!("FRAME {} FACING {}", o.frame, o.facing));
        out.push(state.join(" "));
        if let Some(m) = &o.monster {
            out.push(format!(
                "HP {} STATE {} COUNT {} PERIOD {}",
                m.hp, m.state, m.counter, m.period
            ));
            if let Some(t) = m.target {
                out.push(format!("TARGET {t} SCAN IN {}", m.scan));
            }
        }
        if let Some((l, x, y)) = o.destination() {
            out.push(format!(
                "TO LEVEL {} AT {:.2},{:.2}",
                l + 1,
                x as f32 / CELL as f32,
                y as f32 / CELL as f32
            ));
        }
        if let serde_json::Value::Object(p) = &o.params {
            let skip = [
                "dest_level",
                "dest_x",
                "dest_y",
                "hp",
                "period",
                "home",
                "range",
            ];
            // a plate's weights in kg, as the items' (retail counts quarter kilograms)
            let per_kg = self.rules.rules().party.weight_units_per_kg.max(1) as f64;
            let rest: Vec<String> = p
                .iter()
                .filter(|(k, v)| !skip.contains(&k.as_str()) && !v.is_null())
                .map(|(k, v)| match v.as_f64() {
                    Some(n) if k.starts_with("weight_") => {
                        format!("{k} {:.2} KG", n / per_kg).to_uppercase()
                    }
                    _ => format!("{k} {v}").to_uppercase(),
                })
                .collect();
            for chunk in rest.chunks(3) {
                out.push(chunk.join("  "));
            }
        }
        for &gi in &o.outputs {
            if let Some(g) = self.level.gates.get(gi) {
                let target = g
                    .def
                    .target
                    .and_then(|t| self.level.objects.get(t))
                    .map_or("-".into(), |t| t.id.to_string());
                out.push(format!(
                    "INPUT OF GATE {gi}: {} {target}",
                    action_name(g.def.action_code)
                ));
            }
        }
        for (gi, g) in self.level.gates.iter().enumerate() {
            if g.def.target == Some(i) {
                let inputs: Vec<String> = g
                    .def
                    .inputs
                    .iter()
                    .filter_map(|inp| inp.object.and_then(|j| self.level.objects.get(j)))
                    .map(|s| s.id.to_string())
                    .collect();
                let mut flags = Vec::new();
                if g.def.all_inputs {
                    flags.push("ALL".to_string());
                }
                if g.def.revert_on_release {
                    flags.push("REVERT ON RELEASE".into());
                }
                if g.def.delay_ticks != 0 {
                    flags.push(format!("DELAY {}", g.def.delay_ticks));
                }
                if g.def.revert_after_ticks != 0 {
                    flags.push(format!("REVERT {}", g.def.revert_after_ticks));
                }
                if g.fired {
                    flags.push("FIRED".into());
                }
                if g.latched {
                    flags.push("LATCHED".into());
                }
                out.push(format!(
                    "GATE {gi} {} FROM {}",
                    action_name(g.def.action_code),
                    inputs.join(",")
                ));
                if !flags.is_empty() {
                    out.push(format!("  {}", flags.join(" ")));
                }
            }
        }
        for e in self.level.events.iter().filter(|e| e.target == i) {
            out.push(format!(
                "PENDING {} IN {} TICKS",
                action_name(e.action),
                e.remaining + 1
            ));
        }
        out
    }
}

#[cfg(test)]
mod glide_tests {
    use super::*;

    /// A creature stepping every third tick glides each step over those three ticks, so it
    /// never stands between steps; its first step after a rest takes one tick; a jump over a
    /// cell isn't smoothed.
    #[test]
    fn a_glide_spans_the_wait_for_the_move() {
        let mut g = Glide::default();
        let mut pos = (0x100, 0x100);
        let tick = |g: &mut Glide, pos: &mut (i32, i32), step: bool| {
            g.tick();
            if step {
                let prev = *pos;
                pos.0 += 0x20;
                g.moved(prev, *pos);
            }
        };
        // a rest, then the first step: over one tick
        for _ in 0..10 {
            tick(&mut g, &mut pos, false);
        }
        tick(&mut g, &mut pos, true);
        assert_eq!(g.span, 1);
        assert_eq!(g.at(pos, 0.5), Some((0x110, 0x100)));
        // then a step every third tick: each over three ticks, drawn moving every frame
        let mut drawn = Vec::new();
        for k in 0..9 {
            tick(&mut g, &mut pos, k % 3 == 2);
            for a in [0.0, 0.5] {
                drawn.push(g.at(pos, a).unwrap_or(pos).0);
            }
        }
        assert_eq!(g.span, 3);
        assert!(drawn.windows(2).all(|w| w[1] >= w[0]), "{drawn:x?}");
        // (until its second step it waits as retail's creature does, once moving it glides)
        let stands = drawn[6..].windows(2).filter(|w| w[0] == w[1]).count();
        assert_eq!(stands, 0, "it never stands between steps: {drawn:x?}");
        // a teleport
        g.tick();
        g.moved(pos, (pos.0 + 0x300, pos.1));
        assert_eq!(g, Glide::default());
    }
}
