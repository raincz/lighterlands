//! Party members: the quick-start party of a new game (`crate::formation`), or the wizard,
//! one fixed character with special powers that drives the world while it is built
//! (design.md, Wizard mode), and as a dev aid the other quick-start members standing beside
//! it (`World::spawn_companions`). Walking follows retail
//! (movement.md, Party members: `$1028E`, step `$10B4C`, check `$98F4`); the character
//! sheet and its life are in `sheet.rs`, items and orders on objects in `items.rs`.

use crate::CELL;
use crate::behaviour::{Behaviour, ItemKind};
use crate::collision::{self, Blocker, Mover};
use crate::items::{Act, Order, SLOTS};
use crate::sheet::{Life, Sheet};
use crate::sound::Sound;
use crate::world::{Object, World};

/// What the wizard can do that a party member can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Powers {
    /// Never dies: hits still come off HP, which may go below 0 (`Sheet::hp`), and are
    /// counted in `Member::damage_taken`.
    pub invulnerable: bool,
    /// FORCE is refilled after every tick's damage, so it always soaks its share.
    pub infinite_force: bool,
    /// Its own light, a full torch's (`WIZARD_LIGHT`, in `body.glow` while `body.lit`), on
    /// top of any lit torch it carries; a party member's light comes only from its torches.
    pub light: bool,
    /// The wizard's mark: while any member has it (`World::wizard_party`), the view follows
    /// the leader to any level, whoever stays behind, and the members pass through each
    /// other; without it the lead passes to a member still standing here
    /// (`World::leader_check`) and members block each other (D-P10).
    pub view_follows: bool,
}

impl Powers {
    pub const WIZARD: Powers = Powers {
        invulnerable: true,
        infinite_force: true,
        light: true,
        view_follows: true,
    };
    /// An ordinary member's.
    pub const NONE: Powers = Powers {
        invulnerable: false,
        infinite_force: false,
        light: false,
        view_follows: false,
    };
}

/// One member.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Member {
    /// The member as an object: position, facing, frame and animation, drawn with the party
    /// sprite (`tplayer`). Not in any level's object list: members move between levels.
    pub body: Object,
    /// The level it is on.
    pub level: usize,
    /// Where it walks to (position units, on the 1/8-cell lattice), if walking.
    pub target: Option<(i32, i32)>,
    /// Walking in a direction (0 north, clockwise) while a key is held: one step per tick
    /// for as long as it is set, with no target and no lattice (design.md, Controls: direct
    /// movement). Takes precedence over `target`.
    pub heading: Option<u8>,
    pub powers: Powers,
    /// Damage taken in all, never reset: every hit as it lands, before FORCE soaks its
    /// share (`World::damage_member`). So it measures what the world dealt, the same for a
    /// mortal and an invulnerable member; what got through shows in HP and FORCE.
    pub damage_taken: u64,
    /// Its position at the start of the last tick, for drawing it in between ticks (the
    /// renderer's interpolation; play never reads it).
    pub prev: (i32, i32),
    /// Damage of this tick waiting to be applied through FORCE (ctrl `+0x44`).
    pub pending: i32,
    /// Distance per step on each axis the facing points along, in position units (retail
    /// 0x20: 1/8 cell per tick; the wizard can change it).
    pub step: i32,
    /// Falling through a pit (script `$10`): where it lands and the fall's ticks so far.
    pub fall: Option<Fall>,
    /// Climbing stairs (script `$0B`): where it lands when the climb ends.
    #[serde(default)]
    pub climb: Option<(usize, i32, i32)>,
    /// Shadoworlds' head lamp is on (ctrl `+0x2A` bit 7; `crate::lamp`).
    #[serde(default)]
    pub lamp: bool,
    /// The lamp's beam point, where it was a tick ago (the picture moves it between them),
    /// and its aim, in position units (ctrl `+0xA2`, `+0xA6`; `crate::lamp`).
    #[serde(default)]
    pub beam: (i32, i32),
    #[serde(default)]
    pub beam_prev: (i32, i32),
    #[serde(default)]
    pub aim: (i32, i32),
    /// Where the visor looks when it doesn't follow the body: at the beam, for the idle
    /// leader aiming (`beam_follow_leader` `$DE50`; not saved: set every tick).
    #[serde(skip)]
    pub visor_facing: Option<u8>,
    /// The character sheet.
    pub sheet: Sheet,
    /// Alive, dying, dead (bones) or reviving.
    pub life: Life,
    /// Asleep (record `+0x07` bit 5): the metabolism runs fast; damage through FORCE or an
    /// order wakes it.
    pub asleep: bool,
    /// Carrying more than its capacity (record `+0x07` bit 6): half step.
    pub overloaded: bool,
    /// Inventory (ctrl `+0x08..+0x28`): indices into its level's objects. Slot 0 the hand,
    /// 1–15 the pack (0–15 a ring), 16 the armour slot (`crate::items`).
    pub slots: [Option<usize>; SLOTS],
    /// Its purse and keyring (CHEST STORAGE's purse and keyring; design.md, Playtest round
    /// two): the coins and keys it put away, outside the 17 slots, indices into its level's
    /// objects as the slots'; carried, weighed and taken along as they are
    /// (`items::Place::Pocket`).
    #[serde(default)]
    pub pocket: Vec<usize>,
    /// The order it is walking to carry out (take, put, operate, use, examine).
    pub order: Option<Order>,
    /// The action under way: its event comes when the count runs out.
    pub acting: Option<(Act, u32)>,
    /// An order given while it was busy, carried out when it is free (D-C5).
    pub next: Option<Order>,
    /// The attack under way (`crate::attack`).
    pub attack: Option<crate::attack::Attack>,
    /// Damage it dealt in all with its blows, never reset (ctrl `+0x46` accumulated).
    pub damage_dealt: u64,
    /// Damage taken in this tick and in the one before (ctrl `+0x44` / `+0x48`), as the
    /// panel's damage-taken number shows it (`Member::damage_shown`).
    pub recent_taken: [u32; 2],
    /// Melee damage dealt in this tick and in the one before (ctrl `+0x46` / `+0x4A`).
    pub recent_dealt: [u32; 2],
    /// Its melee blows so far, those that hit, and its bow shots.
    pub blows: u32,
    pub hits: u32,
    pub shots: u32,
    /// The cast under way (`crate::magic`).
    pub cast: Option<crate::magic::Cast>,
    /// Its LIGHT spell, rising, holding or fading.
    pub light: Option<crate::magic::SpellLight>,
    /// Ticks its walk has waited for a creature in its way (with PATHFINDING).
    pub waited: u8,
    /// The last spot the party's follow sent it to, and the tick it did (`World::follow_tick`,
    /// D-C19): a walk there isn't given again while it walks there, nor, stopped short of
    /// it, before `formation::FOLLOW_RETRY` ticks have passed.
    pub follow_walk: Option<((i32, i32), u64)>,
    /// The party's follow walked it: when it and the leader come to rest, it takes the
    /// leader's facing, once (`World::follow_face`, D-C20).
    pub face_leader: bool,
    /// FIXED INVENTORY ORDER (`World::fixed_ring`): where the hand floats between the pack
    /// slots (just before slot `at`) and the item the ring left in it; any other hand
    /// content puts it back before the first slot (`World::ring_index`).
    #[serde(default)]
    pub ring: Ring,
    /// It followed the leader last tick: with PATHFINDING it keeps following out of the
    /// leader's sight (`World::follows`, D-C19), so a doorway's corner doesn't lose it.
    #[serde(default)]
    pub trailing: bool,
    /// The way its walk to `target` takes (`crate::path`, with PATHFINDING on): kept while
    /// `target` is its goal.
    pub route: Option<crate::path::Route>,
    /// Its last step was refused (a wall, a solid, a creature or member in the way): it
    /// stands instead of walking on the spot (a held direction, a walk waiting).
    pub stalled: bool,
    /// A transport (stairs, an exit, a pit, a teleporter) took it while it walked a held
    /// direction: the held direction is ignored until it is released, so it stands where it
    /// landed instead of walking on from there.
    pub heading_hold: bool,
    /// Shadoworlds: burst mode as its last gun shot left it (ctrl `+0x3A` bit 3) and the
    /// burst reload count (ctrl `+0x6B`); kept between volleys, as retail (`crate::guns`).
    #[serde(default)]
    pub gun_burst: bool,
    #[serde(default)]
    pub gun_reload: u8,
    /// It shows the sleep pose: sleep script `$13` looping (combat.md, Sleep; set and ended by
    /// `World::sleep_tick` as `asleep` changes).
    #[serde(default)]
    pub sleep_pose: bool,
    /// It is playing the wake (script `$13` past its loop) and does nothing else until its
    /// end.
    #[serde(default)]
    pub waking: bool,
}

/// A fall in progress (movement.md, Landing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fall {
    /// The pit's destination: level index, x, y.
    pub dest: (usize, i32, i32),
    pub ticks: u8,
}

/// The fall script `$10` (combat.md, party scripts: `[face0] 71 72 72 72 72 [ev0] 71`): its
/// frames, one per member tick; the end event (landing) comes on the tick after the last.
const FALL_FRAMES: [u16; 5] = [71, 72, 72, 72, 72];

/// The party's stairs script (movement.md, When blocked: Stairs).
pub const CLIMB_SCRIPT: u8 = 0x0B;

/// A climbing member's spot in the stairs by stairs frame (`$10C18`), position units from the
/// stairs' point.
pub const STAIRS_SPOT: [(i32, i32); 4] = [(0x20, 0xC0), (-0xD0, 0x30), (0, -0x60), (0x70, 0x10)];

/// The wizard's light: a full torch's intensity (`$24`).
pub const WIZARD_LIGHT: u8 = 0x24;

/// Retail's step: 1/8 cell per tick on each axis (`$10C94`).
pub const RETAIL_STEP: i32 = 0x20;

/// One walk step per facing (`$10C94`): 0x20 on each axis the facing points along.
pub const STEP: [(i32, i32); 8] = [
    (0, -0x20),
    (0x20, -0x20),
    (0x20, 0),
    (0x20, 0x20),
    (0, 0x20),
    (-0x20, 0x20),
    (-0x20, 0),
    (-0x20, -0x20),
];

/// Where the hand floats (`Member::ring`; FIXED INVENTORY ORDER): just before pack slot
/// `at`, valid while the hand holds `item`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Ring {
    pub at: u8,
    pub item: Option<usize>,
}

/// Ticks a routed walk waits for a creature in its way before it goes around it.
const CREATURE_WAIT: u8 = 8;

/// Landing spot of member n inside a destination cell (`$10C10`, `$FFFC`), and its spot on
/// the start cell of a new game (`party_place_start` `$42AC`).
pub const SPOT: [(i32, i32); 4] = [(0x40, 0x40), (0xC0, 0x40), (0x40, 0xC0), (0xC0, 0xC0)];

/// The 8-way direction (0 north, clockwise) of a vector, binned as retail does
/// (`$10340-$10394`): each sector runs 45° clockwise from its direction, so dead east is
/// east but slightly north of east is north-east.
pub fn direction(dx: i32, dy: i32) -> Option<u8> {
    let (ax, ay) = (dx.abs(), dy.abs());
    Some(match (dx.signum(), dy.signum()) {
        (0, 0) => return None,
        (_, -1) if dx >= 0 && ax < ay => 0,
        (1, -1) => 1,
        (1, _) if dy >= 0 && ay < ax => 2,
        (1, 1) => 3,
        (_, 1) if dx <= 0 && ax < ay => 4,
        (-1, 1) => 5,
        (-1, _) if dy <= 0 && ay < ax => 6,
        _ => 7,
    })
}

/// Does a member facing `facing` keep it on its way to a target `dx`, `dy` away rather than
/// turn to `dir` (`direction`)? Yes when `facing` is a diagonal next to `dir` that still
/// closes on both axes: neither is lined up yet, so the diagonal is as fast and needs no
/// turn (a chase's hysteresis, `World::walk_tick`).
pub fn keeps_diagonal(facing: u8, dir: u8, dx: i32, dy: i32) -> bool {
    let (sx, sy) = STEP[facing as usize & 7];
    facing & 1 == 1
        && matches!(facing.wrapping_sub(dir) & 7, 1 | 7)
        && sx.signum() == dx.signum()
        && sy.signum() == dy.signum()
}

/// The 1/8-cell lattice that targets and steps keep to (`& $FFE0`).
pub fn snap(v: i32) -> i32 {
    v & !0x1f
}

impl Member {
    /// The wizard with sheet `sheet`, standing at (x, y) on `level`, facing south, with
    /// nothing in its hands (`World::spawn_wizard` gives it its kit).
    pub fn wizard(sheet: Sheet, level: usize, x: i32, y: i32, extent: (i32, i32)) -> Member {
        let body = Object {
            beh: Behaviour {
                creature: true,
                solid: true,
                ..Default::default()
            },
            type_name: "tplayer".into(),
            x: snap(x),
            y: snap(y),
            facing: 4,
            // tplayer +0x26 (movement.md, Pits, teleporters, floor switches)
            weight: 90,
            extent,
            // it carries a light as a full torch does (fuel 36: intensity $24; party.md,
            // Torches), so play treats its surroundings as lit, as the picture shows them
            lit: true,
            glow: Some(crate::light::Glow {
                intensity: WIZARD_LIGHT,
                mark: 0,
            }),
            ..Object::blank()
        };
        Member {
            body,
            level,
            target: None,
            heading: None,
            powers: Powers::WIZARD,
            damage_taken: 0,
            prev: (snap(x), snap(y)),
            pending: 0,
            step: RETAIL_STEP,
            fall: None,
            climb: None,
            lamp: false,
            beam: (0, 0),
            beam_prev: (0, 0),
            aim: (0, 0),
            visor_facing: None,
            sheet,
            life: Life::Alive,
            asleep: false,
            overloaded: false,
            slots: [None; SLOTS],
            pocket: Vec::new(),
            order: None,
            acting: None,
            next: None,
            attack: None,
            damage_dealt: 0,
            recent_taken: [0; 2],
            recent_dealt: [0; 2],
            blows: 0,
            hits: 0,
            shots: 0,
            cast: None,
            light: None,
            waited: 0,
            follow_walk: None,
            route: None,
            stalled: false,
            heading_hold: false,
            face_leader: false,
            trailing: false,
            ring: Ring::default(),
            gun_burst: false,
            gun_reload: 0,
            sleep_pose: false,
            waking: false,
        }
    }

    /// An ordinary member: mortal, no FORCE refill, no light of its own.
    pub fn mortal(sheet: Sheet, level: usize, x: i32, y: i32, extent: (i32, i32)) -> Member {
        let mut m = Member::wizard(sheet, level, x, y, extent);
        m.powers = Powers::NONE;
        m.body.lit = false;
        m.body.glow = None;
        m
    }

    /// Alive in the AI's sense (HP ≠ 0, `$1543E`): not dying, dead or at HP 0. An
    /// invulnerable member counts as alive at any HP.
    /// Its box where it stands (centre, half-extents), for routes around it.
    pub fn box_here(&self) -> crate::path::BoxAt {
        (
            (self.body.x, self.body.y),
            collision::half_extents(&self.body),
        )
    }

    pub fn alive(&self) -> bool {
        matches!(self.life, Life::Alive | Life::Reviving(_))
            && (self.sheet.hp > 0 || self.powers.invulnerable)
    }

    /// The damage numbers its panel shows: taken and dealt (`portrait_dmg_display` `$12274`,
    /// `$121D8`; ui.md, Overlays). Each is this tick's if any, else the last tick's, so a
    /// hit shows for two ticks (retail: two redraws, one per main-loop pass), then goes.
    /// Retail's rule; the game shows the hits longer and in more places, from the damage
    /// marks (`crate::damage`, D-V21).
    pub fn damage_shown(&self) -> (Option<u32>, Option<u32>) {
        let shown = |r: [u32; 2]| Some(if r[0] != 0 { r[0] } else { r[1] }).filter(|&v| v != 0);
        (shown(self.recent_taken), shown(self.recent_dealt))
    }

    /// Busy with something that holds its orders: acting, swinging, casting, falling,
    /// climbing, dying, reviving.
    pub fn busy(&self) -> bool {
        self.acting.is_some()
            || self.cast.is_some()
            || self.attack.is_some_and(|a| a.swing.is_some())
            || self.passing()
            || self.life != Life::Alive
    }

    /// On its way to another place through a pit or stairs: falling or climbing.
    pub fn passing(&self) -> bool {
        self.fall.is_some() || self.climb.is_some()
    }
}

impl World {
    /// Put the wizard at (x, y) on `level` (entering it), replacing any party: its sheet
    /// from the rules' wizard template, its kit (`Rules::wizard`) in its slots.
    pub fn spawn_wizard(&mut self, level: usize, x: i32, y: i32) {
        self.enter_level(level);
        self.party = vec![self.new_wizard(level, x, y)];
        let wizard = self.rules.rules().wizard.clone();
        if let Some(l) = wizard.magic_level {
            self.party[0].sheet.magic_level = l;
        }
        // the game's scroll type, for book pages
        let mut scrolls: Vec<&String> = (self.data.types.iter())
            .filter(|(_, t)| t.behaviour.item.map(|i| i.kind) == Some(ItemKind::Scroll))
            .map(|(n, _)| n)
            .collect();
        scrolls.sort();
        let scroll = scrolls.first().map(|s| s.to_string());
        for k in wizard.kit {
            let mut params = serde_json::json!({"frame": k.frame});
            if let Some(c) = k.charges {
                params["charges"] = c.into();
                params["max"] = c.into();
            }
            let Some(item) = self.give_new_item(0, &k.type_name, k.slot, params) else {
                continue;
            };
            let power = k.charges.unwrap_or(1);
            for page in &k.pages {
                let (Some(ty), Some(spell)) = (&scroll, self.rules.rules().magic.spell_id(page))
                else {
                    continue;
                };
                let (x, y) = (self.party[0].body.x, self.party[0].body.y);
                let p = serde_json::json!({"spell": spell, "charges": power, "max": power});
                let s = self.place(ty, x, y, p);
                self.level.objects[s].carried = true;
                self.level.objects[item].contents.push(Some(s));
            }
        }
        self.carry_sync();
    }

    /// The other quick-start members (party.md, The template party: every rules template but
    /// the wizard's) join the wizard as ordinary living members with empty slots, each on the
    /// nearest free spot beside the party, on the leader's level. They do what a retail member
    /// who isn't leader does unordered: stand. A dev aid for trying several members' sheets
    /// and giving (design.md, Front ends). The number that joined.
    pub fn spawn_companions(&mut self) -> usize {
        let Some(lead) = self.party.get(self.leader).or(self.party.first()) else {
            return 0;
        };
        let (level, x, y) = (lead.level, lead.body.x, lead.body.y);
        if level != self.level.index {
            return 0;
        }
        let r = self.rules.rules().clone();
        let mut n = 0;
        for t in r.party.template.iter() {
            if t.name.eq_ignore_ascii_case(&r.wizard.template) {
                continue;
            }
            let taken: Vec<(i32, i32)> =
                self.members_here().map(|m| (m.body.x, m.body.y)).collect();
            let Some((px, py)) = self.free_spot_avoiding(x, y, &taken) else {
                break;
            };
            // under the template's own name: wizard mode keeps retail's professions
            let mut m = self.new_member(t, level, px, py);
            m.sheet = Sheet::from_template(&r, t, &t.name);
            self.party.push(m);
            n += 1;
        }
        self.carry_sync();
        n
    }

    /// The wizard as a member (no kit), at (x, y) on `level`.
    pub fn new_wizard(&self, level: usize, x: i32, y: i32) -> Member {
        let extent = self
            .data
            .sprites
            .get("tplayer")
            .and_then(|s| s.as_ref())
            .and_then(|s| s.extent)
            .map_or((0x40, 0x40), |[ex, ey]| (ex as i32, ey as i32));
        let mut m = Member::wizard(Sheet::wizard(self.rules.rules()), level, x, y, extent);
        m.body.weight = self.rules.rules().party.body_weight.clamp(0, 255) as u8;
        m
    }

    /// Order member `m` to walk to (x, y): with PATHFINDING it finds its way (`crate::path`,
    /// D-C3), else it goes in a straight line and stops at the first obstacle, as in retail.
    /// It ends an attack (D-C6), after the swing under way.
    ///
    /// With PATHFINDING a goal the member's box can't stand on for walls (a click near a
    /// wall, in a corridor cell's outer quarter, an item on a cell edge) moves to the nearest
    /// point within a cell where it can (`wall_clear_near`): a route needs an end the walk
    /// can reach. Objects at the goal stay (stairs, a pit, an item walked onto on purpose).
    pub fn order_walk(&mut self, m: usize, x: i32, y: i32) {
        self.end_attack_for_walk(m);
        let mut goal = (snap(x), snap(y));
        if self.pathfinding
            && let Some(mb) = self.party.get(m)
            && mb.level == self.level.index
        {
            let half = collision::half_extents(&mb.body);
            goal = wall_clear_near(&self.level, goal, half).unwrap_or(goal);
        }
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = Some(goal);
            mb.route = None;
            mb.heading = None;
            mb.order = None;
            mb.next = None;
            mb.asleep = false;
        }
    }

    /// Walk member `m` in direction `dir` (0 north, clockwise) until told otherwise; None
    /// stops it. Keyboard walking: it turns toward the direction first, as any walk does.
    pub fn order_heading(&mut self, m: usize, dir: Option<u8>) {
        // after a transport the held keys must come up first (`Member::heading_hold`)
        if let Some(mb) = self.party.get_mut(m)
            && mb.heading_hold
        {
            if dir.is_none() {
                mb.heading_hold = false;
            }
            return;
        }
        if dir.is_some() {
            self.end_attack_for_walk(m);
        }
        if let Some(mb) = self.party.get_mut(m) {
            mb.heading = dir;
            if dir.is_some() {
                mb.target = None;
                mb.order = None;
                mb.next = None;
                mb.asleep = false;
            }
        }
    }

    /// Stop member `m` where it is (an attack after the swing under way).
    pub fn order_stop(&mut self, m: usize) {
        self.end_attack_for_walk(m);
        if let Some(mb) = self.party.get_mut(m) {
            mb.target = None;
            mb.heading = None;
            mb.heading_hold = false;
            mb.order = None;
            mb.next = None;
        }
    }

    /// Put member `m` to sleep, or wake it (the inventory's eye button, `$E250`): asleep its
    /// metabolism runs fast and it takes no orders until woken.
    pub fn set_asleep(&mut self, m: usize, asleep: bool) {
        if let Some(mb) = self.party.get_mut(m)
            && (!asleep || mb.alive())
        {
            mb.asleep = asleep;
            if asleep {
                mb.target = None;
                mb.heading = None;
                mb.order = None;
                mb.attack = None;
            }
        }
    }

    /// One tick of every member on the current level (members tick first, as objects 0–3 do).
    /// A member in teleport transit counts it down instead, and one caught by a teleporter
    /// (frozen) doesn't tick (`$FA96-$FAB2`).
    pub(crate) fn party_tick(&mut self) {
        for mb in &mut self.party {
            mb.prev = (mb.body.x, mb.body.y);
        }
        self.follow_tick();
        for m in 0..self.party.len() {
            if self.party[m].level != self.level.index {
                continue;
            }
            let body = &mut self.party[m].body;
            if body.transit != 0 {
                crate::world::transit_step(body);
                continue;
            }
            if body.frozen {
                continue;
            }
            if self.party[m].fall.is_some() {
                self.fall_tick(m);
                continue;
            }
            if self.party[m].climb.is_some() {
                self.climb_tick(m);
                continue;
            }
            if !matches!(self.party[m].life, Life::Alive) {
                continue;
            }
            if self.sleep_tick(m) {
                continue;
            }
            if self.cast_tick(m) {
                continue;
            }
            if self.order_tick(m) {
                continue;
            }
            if self.attack_tick(m) {
                continue;
            }
            self.walk_tick(m);
            if self.party[m].climb.is_some() {
                continue; // walked into stairs: the climb runs from the next tick
            }
            self.order_arrival(m);
            if self.party[m].acting.is_some() {
                continue; // its item script started on arrival
            }
            let mb = &mut self.party[m];
            // walking (standing while its steps are refused)
            let script = if (mb.target.is_some() || mb.heading.is_some()) && !mb.stalled {
                1
            } else {
                0
            };
            mb.body.anim.start(script);
            self.member_script_step(m);
            // the leader's footstep: walk-script event 3 (`$FEE8`), while footsteps are on
            if script == 1
                && m == self.leader
                && self.footsteps
                && self.party[m].body.anim.events & 8 != 0
            {
                self.member_sound(m, Sound::Footstep);
            }
        }
        self.follow_face();
    }

    /// Member `m`'s sleep pose (combat.md, Sleep: script `$13`, the tick period `$22`): put to
    /// sleep it turns to facing 0 and loops the script's sleep frames (Shadowlands 101–102,
    /// lying; Shadoworlds 74, sitting), a step every 35 game ticks; woken (by damage, an
    /// order, a button) it plays the bytes after the loop (entry 6: Shadowlands 103–104,
    /// Shadoworlds 74, 7) to its event 0, then stands. True while either holds it.
    fn sleep_tick(&mut self, m: usize) -> bool {
        const SLEEP: u8 = 0x13;
        const WAKE_ENTRY: u16 = 6;
        const PERIOD: u64 = 0x22 + 1;
        let (asleep, pose) = (self.party[m].asleep, self.party[m].sleep_pose);
        if asleep && !pose {
            self.party[m].sleep_pose = true;
            self.party[m].waking = false;
            self.start_member_script_at(m, SLEEP, 0);
            self.member_script_step(m);
            return true;
        }
        if asleep {
            if self.tick.is_multiple_of(PERIOD) {
                self.member_script_step(m);
            }
            return true;
        }
        if pose {
            self.party[m].sleep_pose = false;
            self.party[m].waking = true;
            self.start_member_script_at(m, SLEEP, WAKE_ENTRY);
        }
        if self.party[m].waking {
            self.member_script_step(m);
            if self.party[m].body.anim.events & 1 != 0 {
                self.party[m].waking = false;
            }
            return true;
        }
        false
    }

    /// One step of member `m`'s animation script: its frame, and its facing ops (`83 f`,
    /// `88`/`89`), which retail applies to the member's real facing. The swing and item
    /// scripts show their frames in image set 7 and set the facing back at their end
    /// (combat.md, Party animation scripts).
    pub(crate) fn member_script_step(&mut self, m: usize) {
        let Some(s) = self.scripts("tplayer").cloned() else {
            return;
        };
        let mb = &mut self.party[m];
        let out = mb.body.anim.step(&s, &mut self.rng);
        if let Some(f) = out.frame {
            mb.body.frame = f as u16;
        }
        if let Some(f) = out.facing {
            mb.body.facing = f & 7;
        }
        mb.body.facing = (mb.body.facing as i8 + out.turn).rem_euclid(8) as u8;
    }

    /// Start member `m`'s script `script` at its directional entry: scripts with four
    /// entries (`83 f 84 d` each) are entered at `+0x1D` = (facing & 6) · 2, the entry for
    /// the quarter the member faces (`$10560`, `party_bow_reaim` `$1074A`).
    pub(crate) fn start_member_script(&mut self, m: usize, script: u8, directional: bool) {
        let entry = if directional {
            (self.party[m].body.facing & 6) as u16 * 2
        } else {
            0
        };
        self.start_member_script_at(m, script, entry);
    }

    /// Start member `m`'s script `script` at byte `entry` (retail `+0x1D`).
    pub(crate) fn start_member_script_at(&mut self, m: usize, script: u8, entry: u16) {
        let mb = &mut self.party[m];
        mb.body.anim.script = script;
        mb.body.anim.pos = entry;
        mb.body.anim.wait = 0;
    }

    /// Member `m` starts falling through a pit (`tpit+$110-$142`): it stops, stands at the
    /// pit's position and plays the fall; it lands at `dest` when the fall ends.
    pub(crate) fn start_fall(&mut self, m: usize, pit: (i32, i32), dest: (usize, i32, i32)) {
        self.member_sound(m, Sound::PitFall);
        let mb = &mut self.party[m];
        mb.target = None;
        mb.body.x = pit.0;
        mb.body.y = pit.1;
        mb.body.facing = 0;
        mb.fall = Some(Fall { dest, ticks: 0 });
    }

    /// One tick of a fall; at its end the member lands (`party_land` `$FF84`): fall damage
    /// `rand_range(5, 20)` (combat.md, Damage sources), then the landing spot at the pit's
    /// destination.
    fn fall_tick(&mut self, m: usize) {
        let mb = &mut self.party[m];
        let Some(f) = mb.fall.as_mut() else { return };
        f.ticks += 1;
        if let Some(&frame) = FALL_FRAMES.get(f.ticks as usize - 1) {
            mb.body.frame = frame;
            return;
        }
        let (level, x, y) = f.dest;
        mb.fall = None;
        mb.body.frame = 0;
        let [lo, hi] = self.rules.rules().falls.pit_damage;
        let d = crate::rules::rand_range(&self.rng, lo, hi);
        self.damage_member(m, d.max(0) as u32);
        self.place_member(m, level, x, y);
    }

    /// Member `m` walked into stairs `i` (movement.md, When blocked: Stairs; `$10C18`): it
    /// stops, stands in the stairs at its frame's spot, faces frame × 2 and plays the climb,
    /// script `$0B` entered at `+0x1D` = frame × 2 (one entry per stairs frame: up from
    /// behind, down from the front). It lands at the destination when the climb ends.
    pub(crate) fn start_climb(&mut self, m: usize, i: usize, dest: (usize, i32, i32)) {
        let o = &self.level.objects[i];
        let f = (o.frame & 3) as usize;
        let (x, y) = (o.x + STAIRS_SPOT[f].0, o.y + STAIRS_SPOT[f].1);
        let mb = &mut self.party[m];
        mb.target = None;
        mb.heading = None;
        mb.body.x = x;
        mb.body.y = y;
        mb.body.facing = (f * 2) as u8;
        mb.climb = Some(dest);
        self.start_member_script_at(m, CLIMB_SCRIPT, (f * 2) as u16);
    }

    /// One tick of a climb: a step of the climb script; its end event lands the member
    /// (`party_land` `$FF6A` → `$FF84`).
    fn climb_tick(&mut self, m: usize) {
        self.member_script_step(m);
        if self.party[m].body.anim.events & 1 == 0 {
            return;
        }
        let Some((level, x, y)) = self.party[m].climb.take() else {
            return;
        };
        self.start_member_script_at(m, 0, 0);
        self.place_member(m, level, x, y);
    }

    /// Retail walking (`$1028E`): turn 45° toward the target or take one step, never both.
    fn walk_tick(&mut self, m: usize) {
        let div = self.rules.rules().party.overload_speed_div.max(1);
        // where the walk heads: the target, or with PATHFINDING the end of the route's
        // stretch under way (`crate::path`)
        let aim = if self.party[m].heading.is_none() {
            let Some(aim) = self.steer(m) else { return };
            Some(aim)
        } else {
            None
        };
        let routed = aim.is_some() && self.pathfinding;
        let mb = &mut self.party[m];
        let (x, y) = (mb.body.x, mb.body.y);
        // overloaded, half the step (`$10CEE`)
        let step = if mb.overloaded {
            (mb.step / div).max(1)
        } else {
            mb.step
        };
        let (dir, to) = if let Some(d) = mb.heading {
            // a held direction: a full step on each axis it points along
            let (sx, sy) = STEP[d as usize & 7];
            (d & 7, (x + sx.signum() * step, y + sy.signum() * step))
        } else {
            let Some((tx, ty)) = aim else { return };
            let Some(dir) = direction(tx - x, ty - y) else {
                mb.target = None; // arrived
                mb.route = None;
                return;
            };
            // one step on each axis the facing points along, never past the target (a step
            // size other than retail's 0x20 doesn't divide the distance)
            let (sx, sy) = STEP[dir as usize];
            let clamp = |s: i32, left: i32| s.signum() * step.min(left.abs());
            (dir, (x + clamp(sx, tx - x), y + clamp(sy, ty - y)))
        };
        let facing = mb.body.facing & 7;
        // a moving target (a creature attacked, a follower's spot) near a diagonal: the
        // binning flips between the diagonal and its neighbour every tick or two, and each
        // flip is a tick spent turning, not stepping (a chase at half speed). With
        // PATHFINDING a member walking a diagonal keeps it while it closes on both axes and
        // the step is free of walls, solids, pits and teleporters (`keeps_diagonal`; D-C3)
        let chasing = mb.attack.is_some() || (self.follow && m != self.leader);
        let (dir, to) = match aim {
            Some((tx, ty)) if routed && chasing && keeps_diagonal(facing, dir, tx - x, ty - y) => {
                let (sx, sy) = STEP[facing as usize];
                let clamp = |s: i32, left: i32| s.signum() * step.min(left.abs());
                let p = (x + clamp(sx, tx - x), y + clamp(sy, ty - y));
                let half = collision::half_extents(&mb.body);
                let lvl = &self.level;
                let mut trap = false;
                let blocked = collision::probe(
                    lvl,
                    &self.party,
                    Mover::Member(m),
                    p,
                    (x, y),
                    half,
                    |_, _| true,
                    |i| {
                        trap |= matches!(
                            lvl.objects[i].beh.touch,
                            Some(crate::behaviour::Touch::Drop | crate::behaviour::Touch::Send)
                        )
                    },
                );
                if blocked.is_none() && !trap {
                    (facing, p)
                } else {
                    (dir, to)
                }
            }
            _ => (dir, to),
        };
        let mb = &mut self.party[m];
        mb.stalled = false;
        if dir != facing {
            // an opposite direction turns clockwise
            let d = facing.wrapping_sub(dir) & 7;
            mb.body.facing = if d & 4 != 0 {
                (facing + 1) & 7
            } else {
                (facing + 7) & 7
            };
            return;
        }
        let half = collision::half_extents(&mb.body);
        // a step longer than retail's (the wizard's speeds) goes in retail-sized parts, each
        // tested, so it can't jump past a wall edge or a pit; one stopped after the first
        // part ends where the last free one did (a transport still takes the member)
        let parts = ((to.0 - x).abs().max((to.1 - y).abs()) + RETAIL_STEP - 1) / RETAIL_STEP;
        let parts = parts.max(1);
        let (mut at, mut blocked) = ((x, y), None);
        for k in 1..=parts {
            let p = (x + (to.0 - x) * k / parts, y + (to.1 - y) * k / parts);
            blocked =
                collision::step_check(&mut self.level, &self.party, Mover::Member(m), p, at, half);
            if blocked.is_some() {
                break;
            }
            at = p;
        }
        let transport =
            matches!(blocked, Some(Blocker::Object(i)) if self.level.objects[i].beh.transport);
        if at != (x, y) && !transport {
            blocked = None;
        }
        let to = at;
        match blocked {
            None => {
                let mb = &mut self.party[m];
                mb.body.x = to.0;
                mb.body.y = to.1;
                mb.waited = 0;
            }
            Some(Blocker::Object(i)) if self.level.objects[i].beh.transport => {
                // stairs: the member climbs, landing when the climb ends; an exit takes it
                // at once; a leader the party follows takes the followers along (D-C19)
                self.party[m].target = None;
                // only exits sound (`$10BC2`); stairs are silent
                if let Some(snd) = self.level.objects[i].beh.sound {
                    self.member_sound(m, snd);
                }
                self.follow_to_transport(m, i);
                if let Some(dest) = self.level.objects[i].destination() {
                    let climbs = self.level.objects[i].arch == crate::Archetype::Stairs
                        && self.scripts("tplayer").is_some_and(|s| {
                            s.offsets
                                .get(CLIMB_SCRIPT as usize)
                                .is_some_and(|&o| o != 0)
                        });
                    if climbs {
                        self.start_climb(m, i, dest);
                    } else {
                        self.place_member(m, dest.0, dest.1, dest.2);
                    }
                }
            }
            Some(b) => {
                self.party[m].stalled = true;
                // a wall or a solid object: the member stops walking (a held direction
                // stays, and keeps pressing, standing); walking into a creature alerts it
                // (`party_bump_creature` `$10CB4`, `monster_alert`). With PATHFINDING a
                // creature that isn't the one attacked is waited for, then gone around; a
                // wall or furniture the route didn't foresee plans it again from here.
                let creature = match b {
                    Blocker::Object(i) if self.level.objects[i].beh.monster => Some(i),
                    _ => None,
                };
                let attacked = self.party[m].attack.and_then(|a| a.target);
                let first = self.party[m].waited == 0;
                if let Blocker::Object(i) = b
                    && self.level.objects[i].beh.sentient
                    && (first || !routed)
                {
                    self.monster_alert(i, m);
                }
                // a melee attacker on its way to its side of the creature it attacks goes
                // around it at once (`World::attack_side`)
                let to_side = self.party[m].attack.is_some_and(|a| a.side.is_some());
                match creature {
                    Some(i) if routed && attacked == Some(i) && to_side => {
                        let o = &self.level.objects[i];
                        let around = [((o.x, o.y), collision::half_extents(o))];
                        self.reroute(m, &around);
                    }
                    Some(i) if routed && attacked != Some(i) => {
                        let mb = &mut self.party[m];
                        mb.waited = mb.waited.saturating_add(1);
                        if mb.waited > CREATURE_WAIT {
                            mb.waited = 0;
                            let o = &self.level.objects[i];
                            let around = [((o.x, o.y), collision::half_extents(o))];
                            self.reroute(m, &around);
                        }
                    }
                    None if routed => {
                        self.reroute(m, &[]);
                    }
                    _ => self.party[m].target = None,
                }
                // an attack walk gets on toward its creature where it can (D-C15)
                if let Some(p) = self.attack_closer(m, (x, y), to, step) {
                    let mb = &mut self.party[m];
                    mb.body.x = p.0;
                    mb.body.y = p.1;
                    mb.stalled = false;
                }
            }
        }
    }

    /// Put member `m` at its landing spot in the cell of (x, y) on `level`, entering that
    /// level when it is another one.
    pub fn move_member(&mut self, m: usize, level: usize, x: i32, y: i32) {
        self.place_member(m, level, x, y);
        self.enter_level(level);
    }

    /// Where member `m` lands on `level` for retail's landing spot `spot` (D-P12): there if
    /// its box is clear of walls, solid objects and the other members standing there, else
    /// the nearest clear lattice point within a cell. Retail's spots are 0x40 from the cell
    /// edges, so a box of 0x40 there touches a west or south wall, which the wall test counts
    /// as crossing it: it could step only away from the wall. A level not yet visited is
    /// built (it is entered as built).
    fn landing_spot(&mut self, m: usize, level: usize, spot: (i32, i32)) -> (i32, i32) {
        let avoid: Vec<(i32, i32)> = self
            .party
            .iter()
            .enumerate()
            .filter(|&(k, mb)| k != m && mb.level == level && !mb.body.hidden && mb.alive())
            .map(|(_, mb)| (mb.body.x, mb.body.y))
            .collect();
        let lvl = if level == self.level.index {
            &self.level
        } else {
            let data = &self.data;
            self.stored
                .entry(level)
                .or_insert_with(|| Self::build_level(data, level))
        };
        // only spots a straight walk from the landing point reaches: never through a wall
        // into a locked room or out into space (an elevator two members fit in, taken by
        // the other two, landed them there); failing that, the point itself, overlapping
        // whoever stands there (members pass through each other, D-P10: kept apart only so
        // they don't land stacked)
        free_spot_on(lvl, spot.0, spot.1, &avoid, 8, true)
            .or_else(|| free_spot_on(lvl, spot.0, spot.1, &[], 8, true))
            .unwrap_or(spot)
    }

    /// Put member `m` at its landing spot in the cell of (x, y) on `level`, without entering
    /// that level: the view follows at the end of the tick (`World::step`).
    pub fn place_member(&mut self, m: usize, level: usize, x: i32, y: i32) {
        let (sx, sy) = SPOT[m % 4];
        let spot = ((x & !(CELL - 1)) | sx, (y & !(CELL - 1)) | sy);
        let (px, py) = self.landing_spot(m, level, spot);
        let from = self.party[m].level;
        self.carry_to_level(m, from, level);
        let mb = &mut self.party[m];
        mb.body.x = px;
        mb.body.y = py;
        mb.level = level;
        mb.target = None;
        // a held direction doesn't walk it on from where it lands: the keys must come up
        // first (`Member::heading_hold`)
        mb.heading_hold |= mb.heading.take().is_some();
        mb.attack = None;
        // whatever it was doing or about to do points at objects where it was: dropped
        // (retail clears the command queue at a level change, party.md, Level entry)
        mb.order = None;
        mb.next = None;
        mb.acting = None;
        mb.cast = None;
        self.sync_member_items(m);
    }

    /// The nearest lattice point to (x, y) on the current level where a member's box is free
    /// of walls and solid objects (searched in growing squares, up to 16 cells out).
    pub fn free_spot_near(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        self.free_spot_avoiding(x, y, &[])
    }

    /// `free_spot_near`, also clear of member boxes centred at `avoid`.
    fn free_spot_avoiding(&self, x: i32, y: i32, avoid: &[(i32, i32)]) -> Option<(i32, i32)> {
        free_spot_on(&self.level, x, y, avoid, 16 * 8, false)
    }

    /// Teleport member `m` to exactly (x, y) on `level` (snapped to the lattice), entering
    /// that level when it is another one. Wizard mode.
    pub fn move_member_to(&mut self, m: usize, level: usize, x: i32, y: i32) {
        let from = self.party[m].level;
        self.carry_to_level(m, from, level);
        let mb = &mut self.party[m];
        mb.body.x = snap(x);
        mb.body.y = snap(y);
        mb.level = level;
        mb.target = None;
        mb.attack = None;
        // whatever it was doing or about to do points at objects where it was: dropped
        // (retail clears the command queue at a level change, party.md, Level entry)
        mb.order = None;
        mb.next = None;
        mb.acting = None;
        mb.cast = None;
        self.sync_member_items(m);
        self.enter_level(level);
    }

    /// What decides whether member `m` walks, for the wizard's INSPECT tool (a debug aid):
    /// where it is and how it steps, its walk (target, held heading, route), what keeps it
    /// busy (order, the order waiting, action, attack, cast), its states, and the next step
    /// toward where it heads: free, or what refuses it (walls; solid objects, carried ones
    /// included, and members, overlapping the step but not where it stands).
    pub fn describe_member(&self, m: usize) -> Vec<String> {
        let Some(mb) = self.party.get(m) else {
            return Vec::new();
        };
        let r = self.rules.rules();
        let kg = |u: i32| u as f32 / r.party.weight_units_per_kg as f32;
        let cells = |v: i32| v as f32 / CELL as f32;
        let b = &mb.body;
        let mut out = vec![
            format!("{} (MEMBER {m}) LEVEL {}", mb.sheet.name, mb.level + 1).to_uppercase(),
            format!(
                "AT {:.3},{:.3} FACING {} STEP {:X}{}",
                cells(b.x),
                cells(b.y),
                b.facing,
                mb.step,
                if mb.overloaded { " HALVED" } else { "" }
            ),
            format!(
                "WEIGHT {:.2}/{:.2} KG{}",
                kg(self.carried_weight(m)),
                kg(r.party.capacity(mb.sheet.strength)),
                if mb.overloaded { " OVERLOADED" } else { "" }
            ),
        ];
        let pt = |p: Option<(i32, i32)>| {
            p.map_or("-".to_string(), |(x, y)| {
                format!("{:.3},{:.3}", cells(x), cells(y))
            })
        };
        out.push(format!("TARGET {} HEADING {:?}", pt(mb.target), mb.heading).to_uppercase());
        if let Some(rt) = &mb.route {
            out.push(format!(
                "ROUTE TO {} AIM {} {} STRETCHES{} FROM {}",
                pt(Some(rt.goal)),
                pt(Some(rt.aim())),
                rt.points.len() + 1,
                if rt.found { "" } else { " (NO WAY: STRAIGHT)" },
                pt(Some(rt.from))
            ));
        }
        let busy = [
            mb.order.map(|o| format!("ORDER {:?}", o.act)),
            mb.next.map(|o| format!("WAITING {:?}", o.act)),
            mb.acting.map(|(a, t)| format!("ACTING {a:?} {t}")),
            mb.attack.map(|_| "ATTACKING".to_string()),
            mb.cast.as_ref().map(|_| "CASTING".to_string()),
        ];
        let busy: Vec<String> = busy.into_iter().flatten().collect();
        out.push(if busy.is_empty() {
            "NOT BUSY".to_string()
        } else {
            busy.join(" ").to_uppercase()
        });
        let states = [
            (mb.life != Life::Alive, format!("{:?}", mb.life)),
            (mb.asleep, "ASLEEP".into()),
            (b.frozen, "FROZEN".into()),
            (b.transit != 0, format!("TRANSIT {}", b.transit)),
            (mb.fall.is_some(), "FALLING".into()),
            (mb.climb.is_some(), "CLIMBING".into()),
            (b.hidden, "HIDDEN".into()),
            (mb.waited > 0, format!("WAITED {}", mb.waited)),
        ];
        let states: Vec<String> = states.into_iter().filter(|s| s.0).map(|s| s.1).collect();
        if !states.is_empty() {
            out.push(states.join(" ").to_uppercase());
        }
        // the next step toward where it heads
        let from = (b.x, b.y);
        let aim = mb.route.as_ref().map(|r| r.aim()).or(mb.target);
        let dir = match (mb.heading, aim) {
            (Some(d), _) => Some(d),
            (None, Some((x, y))) => direction(x - from.0, y - from.1),
            _ => None,
        };
        let half = collision::half_extents(b);
        let inside: Vec<String> = (self.level.objects.iter().enumerate())
            .filter(|(_, o)| o.beh.solid && !o.hidden && !o.gone)
            .filter(|(_, o)| collision::overlap(from, half, (o.x, o.y), collision::half_extents(o)))
            .map(|(i, o)| {
                format!(
                    "{} {i}{}",
                    o.type_name,
                    if o.carried { " CARRIED" } else { "" }
                )
            })
            .collect();
        if !inside.is_empty() {
            out.push(format!("STANDS IN {}", inside.join(", ")).to_uppercase());
        }
        if let Some(d) = dir {
            // the step it takes: halved while overloaded (`walk_tick`)
            let div = r.party.overload_speed_div.max(1);
            let step = if mb.overloaded {
                (mb.step / div).max(1)
            } else {
                mb.step
            };
            let (sx, sy) = STEP[d as usize & 7];
            let to = (from.0 + sx.signum() * step, from.1 + sy.signum() * step);
            let mut why = Vec::new();
            if !collision::wall_free(&self.level, to.0, to.1, half.0, half.1) {
                why.push("WALL".to_string());
            }
            for (i, o) in self.level.objects.iter().enumerate() {
                let oh = collision::half_extents(o);
                if o.beh.solid
                    && !o.hidden
                    && !o.gone
                    && collision::overlap(to, half, (o.x, o.y), oh)
                    && !collision::overlap(from, half, (o.x, o.y), oh)
                {
                    let c = if o.carried { " CARRIED" } else { "" };
                    why.push(format!("{} {i}{c}", o.type_name));
                }
            }
            for (k, other) in self.party.iter().enumerate() {
                let oh = collision::half_extents(&other.body);
                if k != m
                    && other.level == mb.level
                    && !other.body.hidden
                    && collision::overlap(to, half, (other.body.x, other.body.y), oh)
                    && !collision::overlap(from, half, (other.body.x, other.body.y), oh)
                {
                    why.push(format!("MEMBER {k}"));
                }
            }
            out.push(if why.is_empty() {
                format!("NEXT STEP {d} FREE")
            } else {
                format!("NEXT STEP {d} BLOCKED BY {}", why.join(", ")).to_uppercase()
            });
        }
        out
    }

    /// The members on the current level.
    pub fn members_here(&self) -> impl Iterator<Item = &Member> {
        self.party.iter().filter(|m| m.level == self.level.index)
    }
}

/// The nearest lattice point to `p` within a cell (8 lattice steps) where a box `half` is
/// clear of walls (`p` itself if it is), nearest first, then lowest y, x; None if none is.
fn wall_clear_near(
    lvl: &crate::world::Level,
    p: (i32, i32),
    half: (i32, i32),
) -> Option<(i32, i32)> {
    let clear = |q: (i32, i32)| collision::wall_free(lvl, q.0, q.1, half.0, half.1);
    if clear(p) {
        return Some(p);
    }
    let r = 8;
    (-r..=r)
        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| (dx * dx + dy * dy, (p.0 + dx * 0x20, p.1 + dy * 0x20)))
        .filter(|&(_, q)| clear(q))
        .min_by_key(|&(d, q)| (d, q.1, q.0))
        .map(|(_, q)| q)
}

/// The nearest lattice point to (x, y) on `lvl`, at most `reach` lattice steps (1/8 cell) out,
/// where a member's box is free of walls and solid objects and of member boxes centred at
/// `avoid` (searched in growing squares).
/// Does a straight walk on `lvl` from `from` to `to` (8-way steps, a member's box) meet no
/// wall?
fn straight_reach(lvl: &crate::world::Level, from: (i32, i32), to: (i32, i32)) -> bool {
    let half = (0x40, 0x40);
    let mut p = from;
    let far = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    for _ in 0..far / 0x20 + 2 {
        let Some(dir) = direction(to.0 - p.0, to.1 - p.1) else {
            return true;
        };
        let (sx, sy) = STEP[dir as usize];
        let clamp = |s: i32, left: i32| s.signum() * s.abs().min(left.abs());
        let next = (p.0 + clamp(sx, to.0 - p.0), p.1 + clamp(sy, to.1 - p.1));
        if !collision::wall_free(lvl, next.0, next.1, half.0, half.1) {
            return false;
        }
        p = next;
    }
    p == to
}

/// The nearest lattice point to (x, y) on `lvl`, up to `reach` steps out, where a member's
/// box is clear of walls, solid objects and member boxes centred at `avoid`; with `walk`,
/// only points a straight walk from (x, y) reaches (`straight_reach`: not beyond a wall).
fn free_spot_on(
    lvl: &crate::world::Level,
    x: i32,
    y: i32,
    avoid: &[(i32, i32)],
    reach: i32,
    walk: bool,
) -> Option<(i32, i32)> {
    let half = (0x40, 0x40);
    let from = (snap(x), snap(y));
    let free = |px: i32, py: i32| {
        avoid
            .iter()
            .all(|&(ax, ay)| (ax - px).abs() >= 2 * half.0 || (ay - py).abs() >= 2 * half.1)
            && collision::wall_free(lvl, px, py, half.0, half.1)
            && lvl.objects.iter().all(|o| {
                o.hidden
                    || !o.beh.solid
                    || (o.x - px).abs() >= half.0 + collision::half_extents(o).0
                    || (o.y - py).abs() >= half.1 + collision::half_extents(o).1
            })
            && (!walk || straight_reach(lvl, from, (px, py)))
    };
    let (x, y) = (snap(x), snap(y));
    for r in 0..=reach {
        let mut best: Option<(i32, i32, i32)> = None;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let (px, py) = (x + dx * 0x20, y + dy * 0x20);
                let d = dx * dx + dy * dy;
                if best.is_none_or(|b| d < b.2) && free(px, py) {
                    best = Some((px, py, d));
                }
            }
        }
        if let Some((px, py, _)) = best {
            return Some((px, py));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::direction;

    /// movement.md, Direction: sectors run 45° clockwise from their direction.
    #[test]
    fn direction_binning() {
        assert_eq!(direction(1, 0), Some(2), "dead east");
        assert_eq!(direction(100, -1), Some(1), "slightly north of east");
        assert_eq!(direction(0, 1), Some(4), "dead south");
        assert_eq!(direction(1, 100), Some(3), "slightly east of south");
        assert_eq!(direction(0, -5), Some(0));
        assert_eq!(direction(5, -5), Some(1));
        assert_eq!(direction(5, 5), Some(3));
        assert_eq!(direction(-5, 5), Some(5));
        assert_eq!(direction(-5, 0), Some(6));
        assert_eq!(direction(-5, -5), Some(7));
        assert_eq!(direction(-1, -100), Some(7), "slightly west of north");
        assert_eq!(direction(0, 0), None);
    }
}
