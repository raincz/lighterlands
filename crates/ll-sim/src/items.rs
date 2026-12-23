//! Items and the inventory: what members carry and the orders that move items around
//! (docs/party.md "Inventory", "Commands and the leader", "Eating and drinking", "Torches";
//! docs/interaction.md "From click to action", "Taking, putting, throwing", "Containers",
//! locks, slots, altars and fountains; docs/movement.md "Thrown and dropped items").
//!
//! **How carried items live.** An item stays an object of its level's list wherever it is,
//! as in retail's global table: on the floor, in a member's slot, inside a container, in a
//! monster's hands or in flight. A carried item has `Object::carried` set and sits at its
//! carrier's position (carry sync, every tick: `$10A5E`), so plates weigh it and a lit torch
//! lights its carrier's cell, as in retail. A member's slots and a container's contents hold
//! indices into the list of the level the member (or container) is on. When a member changes
//! level, its items go with it (`World::carry_to_level`): each is moved into the new level's
//! list, contents with their container, and its old record stays behind as `gone`, so the
//! left level's gate indices hold (as `World::send_object` does). A level that gets back an
//! object it once held puts it back in its old record (`Level::adopt`), as retail's gates
//! find their target by id.
//!
//! **Orders** (retail's command queue, `$13492`): take, put, operate, use and examine walk
//! to the object in a straight line (no pathfinding yet: design.md, Controls), stop at the
//! first obstacle and then give up, as retail does (O11). On arrival the item script plays
//! and the action happens at its event, 7 ticks after arriving at a wall object, 10 on the
//! floor. Throwing, dropping, moving items between slots and containers, eating and drinking
//! happen at once. Departures: an order for a busy member waits and a newer one replaces it
//! (D-C5); no use request is dropped (D-G5); take, put and throw end an item's flight (D-O1);
//! an item put or dropped on a pit falls in at once (D-O9).

use crate::behaviour::{Item, ItemKind, UseOn};
use crate::collision::{self, Avoids, Blocker, Mover};
use crate::party::snap;
use crate::rules::rand_range;
use crate::sheet::{Life, Stat};
use crate::sound::Sound;
use crate::world::{Level, Object, World};
use crate::{CELL, Mount};

/// Ticks from arriving to read a sign or drink at a fountain to the action: the second tick
/// (`party_examine_tick`'s two-step toggle, `+0x2A` bit 3).
const EXAMINE_TICKS: u32 = 2;

/// Inventory slots: 0 the hand, 1–15 the pack (with the hand, a ring), 16 the armour slot
/// (absent without `Rules::items.armour_slot`: Shadoworlds).
pub const SLOTS: usize = 17;
pub const HAND: usize = 0;
pub const ARMOUR_SLOT: usize = 16;
/// The potions a flask's frame can name (`Rules::potions.frames`) that `consume` drinks;
/// any other name is an empty flask.
const POTIONS: [&str; 6] = ["water", "force", "heal", "strength", "armour", "nutrient"];
/// The ring of slots 0–15.
pub const RING: usize = 16;

/// Where a member's item sits for the inventory: one of its slots, box k of the chest or
/// book in its hand (the inventory's content boxes, interaction.md, Containers), or box k of
/// any chest or book it carries (`In(container, k)`: in a slot, or a book inside a carried
/// chest; the sheets' storage, the Enhancement CHEST STORAGE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    Slot(usize),
    Content(usize),
    In(usize, usize),
    /// Item k of the member's pocket (`Member::pocket`: its purse and keyring); as a target,
    /// any k past the end puts the item at the end.
    Pocket(usize),
}

/// How member `k` stands to the member whose inventory is shown (Shadoworlds' inventory
/// screen, `inv_member_status` `$102FE`: statuses 0–4; `World::reach`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// 0: dead (bones), or dying.
    Dead,
    /// 1: on another level than the shown member (or out of play: falling, in transit).
    Away,
    /// 2: its cell isn't in the shown member's sight.
    Unseen,
    /// 3: in sight but out of giving reach (`Rules::items.give_reach`).
    OutOfRange,
    /// 4: the shown member itself, or in sight and reach: items can be given to it.
    InRange,
}

/// What an injection did (`World::inject`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Inject {
    /// Nothing happened: not edible, an empty flask, or the member can't take it.
    Refused,
    /// Eaten: the item is gone (retail clears the cursor).
    Consumed,
    /// Drunk: an empty flask stays where the item was (retail keeps it on the cursor).
    Emptied,
}

/// A thrown item's flight (retail's thrown slot, `$358E6`: timer, velocity, thrower).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Throw {
    pub vx: i32,
    pub vy: i32,
    /// Flight ticks left: it moves on this tick and every tick down to 0, then lands.
    pub ticks: i32,
    /// Height above the floor (`+0x06`, `$DAA8` by `ticks`): 0x12 at the throw.
    pub height: i32,
    /// Where the throw started: the object scan's old position, so the thrower (and anyone
    /// overlapping it) isn't hit.
    pub from: (i32, i32),
    /// The member who threw it.
    pub thrower: Option<usize>,
}

/// What a member does when it gets there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    /// Pick the item up into the hand (`$13B96`).
    Take(usize),
    /// Put the item down at this point (`$13CA2`).
    Put(i32, i32, With),
    /// Pull a lever or brick (a use request without an item).
    Operate(usize),
    /// Use the item on a lock, slot, fountain or altar (a use request).
    Use(usize, With),
    /// Drink at a fountain, or eat or drink the item on the floor (`$1379C`).
    Examine(usize),
    /// Read a sign (command 7 on a sign): walk to it, then its message shows
    /// (`World::take_read`).
    Read(usize),
    /// Throw the item toward this point (command 5, `$135BA`): at once, no walk.
    Throw(i32, i32, With),
    /// Attack this creature (command 6, `crate::attack`): walk up and swing, or shoot.
    Attack(usize),
    /// Shoot the bow once at this floor point (command 6 without a target).
    Shoot(i32, i32),
    /// Cast a spell (command 8, `crate::magic`): at once, no walk.
    Cast(crate::magic::CastOrder),
    /// Hang the torch on a wall at this point (command 2 on a wall face, `$13CA2`):
    /// walk to `$60` in front of the face, then mount it (`WallFace`).
    Mount(i32, i32, With),
}

/// The item an act is done with: None, the hand item when it acts (retail's only way);
/// Some, that object, wherever its member carries it then: a slot or a carried container's
/// box (the use straight from the cursor, design.md, Playtest round two). Gone from the
/// member by then (given, dropped), the act is dropped.
pub type With = Option<usize>;

/// The wall face a wall torch hangs on, read from its position as retail places them
/// (engine.md, Torches): on an east-west wall's south face its point lies on the wall's line
/// (y fraction 0), on a north-south wall's west face just short of it (x fraction 0.875):
/// either way in the cell in front of the face, which its light falls on. Retail's fixed view
/// shows only those two faces; the turning view shows the other two, which mirror them
/// (D-C32): the north face at y fraction 0.875, the east face at x fraction 0. Along the wall a
/// mounted point keeps 1/8 cell off the corners (`mount_point`), so the four never collide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallFace {
    South,
    West,
    North,
    East,
}

impl WallFace {
    /// The face a torch at (x, y) hangs on (retail's two tested first, as their data has
    /// torches anywhere along the wall).
    pub fn of(x: i32, y: i32) -> Option<WallFace> {
        let (fx, fy) = (x & 0xff, y & 0xff);
        let inner = |f: i32| (0x20..=0xc0).contains(&f);
        if fy == 0 {
            Some(WallFace::South)
        } else if fx == 0xe0 {
            Some(WallFace::West)
        } else if fy == 0xe0 && inner(fx) {
            Some(WallFace::North)
        } else if fx == 0 && inner(fy) {
            Some(WallFace::East)
        } else {
            None
        }
    }

    /// On an east-west wall (drawn with a torch's x-edge frames), else north-south.
    pub fn along_x(self) -> bool {
        matches!(self, WallFace::South | WallFace::North)
    }

    /// The way out of the face, into the room in front of it.
    fn outward(self) -> (i32, i32) {
        match self {
            WallFace::South => (0, 1),
            WallFace::North => (0, -1),
            WallFace::West => (-1, 0),
            WallFace::East => (1, 0),
        }
    }

    /// The cell in front of the face and the wall's edge: the cell whose west (`true`) or
    /// north edge the wall stands on.
    fn wall_of(self, x: i32, y: i32) -> ((i32, i32), (i32, i32), bool) {
        let (cx, cy) = (x >> 8, y >> 8);
        match self {
            WallFace::South => ((cx, cy), (cx, cy), false),
            WallFace::North => ((cx, cy), (cx, cy + 1), false),
            WallFace::West => ((cx, cy), (cx + 1, cy), true),
            WallFace::East => ((cx, cy), (cx, cy), true),
        }
    }
}

/// The point a torch hung on wall edge `cell` (its west edge when `west`, else its north
/// edge) hangs at, on the face toward `from_low` (seen from the low-x or low-y side, else the
/// high side), at `along` (position units along the wall's line, kept on the 1/8 lattice and
/// 1/8 cell off the corners).
pub fn mount_point(cell: (i32, i32), west: bool, from_low: bool, along: i32) -> (i32, i32) {
    let base = if west { cell.1 } else { cell.0 } * crate::CELL;
    let along = base + snap(along - base).clamp(0x20, 0xc0);
    match (west, from_low) {
        // the west face, just short of the line; the east face, on it
        (true, true) => (cell.0 * crate::CELL - 0x20, along),
        (true, false) => (cell.0 * crate::CELL, along),
        // the north face, just short of the line; the south face, on it
        (false, true) => (along, cell.1 * crate::CELL - 0x20),
        (false, false) => (along, cell.1 * crate::CELL),
    }
}

/// An order on its way: walking to `at`, then `act`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Order {
    pub act: Act,
    /// The approach point (interaction.md, The approach point).
    pub at: (i32, i32),
    /// A wall object (its item script's event comes sooner).
    pub wall: bool,
}

impl Object {
    /// Mounted on a wall (wall decals and wall torches).
    pub fn on_wall(&self) -> bool {
        matches!(self.mount, Mount::Wall | Mount::WallUpright)
    }

    /// What kind of item it is, if it is one.
    pub fn item_kind(&self) -> Option<ItemKind> {
        self.beh.item.map(|i| i.kind)
    }

    /// In flight (thrown): pits and plates pass it by (movement.md, Height).
    pub fn airborne(&self) -> bool {
        self.thrown.is_some()
    }

    /// On an east-west wall (`WallFace::along_x`; retail: its position on a cell's north
    /// edge), else a north-south wall.
    fn north_wall(&self) -> bool {
        WallFace::of(self.x, self.y).map_or(self.y & 0xff == 0, WallFace::along_x)
    }
}

/// A torch's frame (objects.md, torch): lit, 0–3 on a north wall, 4–7 on a west wall, 8–11
/// off the wall, keeping the flame phase; unlit 12, 13, 14 likewise.
pub(crate) fn torch_frame(o: &Object) -> u16 {
    let place = if !o.on_wall() {
        2
    } else if o.north_wall() {
        0
    } else {
        1
    };
    if o.lit {
        place * 4 + (o.frame & 3)
    } else {
        12 + place
    }
}

/// `octlen`: max + min/4 (`$135E2-$135FA`).
pub(crate) fn octlen(dx: i32, dy: i32) -> i32 {
    let (a, b) = (dx.abs(), dy.abs());
    a.max(b) + a.min(b) / 4
}

impl Level {
    /// Take in an object from elsewhere: into the `gone` record it once had here (same id),
    /// else at the end. Its index.
    pub fn adopt(&mut self, o: Object) -> usize {
        if o.id != 0
            && let Some(k) = self
                .objects
                .iter()
                .position(|s| s.gone && s.id == o.id && !s.beh.missile && !s.beh.arrow)
        {
            self.objects[k] = o;
            return k;
        }
        self.objects.push(o);
        self.objects.len() - 1
    }
}

impl World {
    // ------------------------------------------------------------------------------------
    // Queries

    /// A level by index: the current one or a stored one (None if never built).
    pub fn level_ref(&self, index: usize) -> Option<&Level> {
        if index == self.level.index {
            Some(&self.level)
        } else {
            self.stored.get(&index)
        }
    }

    /// A level by index, built if never visited.
    pub(crate) fn level_mut(&mut self, index: usize) -> &mut Level {
        if index == self.level.index {
            &mut self.level
        } else {
            self.stored
                .entry(index)
                .or_insert_with(|| Self::build_level(&self.data, index))
        }
    }

    /// The item in member `m`'s slot `s` (an index into the member's level's objects).
    pub fn slot(&self, m: usize, s: usize) -> Option<usize> {
        self.party.get(m)?.slots.get(s).copied().flatten()
    }

    /// The object of an item in member `m`'s slot `s`.
    pub fn slot_object(&self, m: usize, s: usize) -> Option<&Object> {
        let i = self.slot(m, s)?;
        self.level_ref(self.party[m].level)?.objects.get(i)
    }

    /// What container `i` (on the current level) holds, box by box, gaps left out.
    pub fn contents(&self, i: usize) -> Vec<usize> {
        self.level.objects.get(i).map_or(Vec::new(), |o| {
            o.contents.iter().flatten().copied().collect()
        })
    }

    /// Container `i`'s boxes (on the current level), gaps and all; boxes past the end are
    /// empty.
    pub fn content_slots(&self, i: usize) -> &[Option<usize>] {
        self.level
            .objects
            .get(i)
            .map_or(&[], |o| o.contents.as_slice())
    }

    /// The item in box `k` of container `i` (on the current level), if any.
    pub fn content(&self, i: usize, k: usize) -> Option<usize> {
        self.level
            .objects
            .get(i)?
            .contents
            .get(k)
            .copied()
            .flatten()
    }

    /// The chest or book in member `m`'s hand, whose boxes the inventory shows (only for
    /// those, interaction.md, Containers), on the current level.
    pub fn open_container(&self, m: usize) -> Option<usize> {
        if self.party.get(m)?.level != self.level.index {
            return None;
        }
        let c = self.slot(m, HAND)?;
        let kind = self.level.objects.get(c)?.item_kind();
        matches!(kind, Some(ItemKind::Chest | ItemKind::Book)).then_some(c)
    }

    /// Container `c` (a chest or book), if member `m` carries it here: in a slot, or (a book)
    /// inside a chest in a slot.
    pub fn carried_container(&self, m: usize, c: usize) -> Option<usize> {
        if self.party.get(m)?.level != self.level.index {
            return None;
        }
        let kind = self.level.objects.get(c)?.item_kind();
        if !matches!(kind, Some(ItemKind::Chest | ItemKind::Book)) {
            return None;
        }
        let held = self.party[m].slots[..RING]
            .iter()
            .flatten()
            .any(|&s| s == c || self.content_slots(s).contains(&Some(c)));
        held.then_some(c)
    }

    /// Where member `m` holds item `i` (on this level): its slot, else a box of the chest or
    /// book in its hand (`Content`), else a box of another container it carries (`In`).
    pub fn place_of(&self, m: usize, i: usize) -> Option<Place> {
        let mb = self.party.get(m)?;
        if let Some(s) = mb.slots.iter().position(|&s| s == Some(i)) {
            return Some(Place::Slot(s));
        }
        if let Some(k) = mb.pocket.iter().position(|&p| p == i) {
            return Some(Place::Pocket(k));
        }
        if let Some(c) = self.open_container(m)
            && let Some(k) = self.content_slots(c).iter().position(|&x| x == Some(i))
        {
            return Some(Place::Content(k));
        }
        let mut containers: Vec<usize> = mb.slots[..RING].iter().flatten().copied().collect();
        containers.extend(
            mb.slots[..RING]
                .iter()
                .flatten()
                .flat_map(|&s| self.contents(s)),
        );
        containers.into_iter().find_map(|c| {
            let k = self.content_slots(c).iter().position(|&x| x == Some(i))?;
            self.carried_container(m, c).map(|c| Place::In(c, k))
        })
    }

    /// The item at member `m`'s place `p`.
    pub fn item_at(&self, m: usize, p: Place) -> Option<usize> {
        match p {
            Place::Slot(s) => self.slot(m, s),
            Place::Content(k) => self.content(self.open_container(m)?, k),
            Place::In(c, k) => self.content(self.carried_container(m, c)?, k),
            Place::Pocket(k) => self.party.get(m)?.pocket.get(k).copied(),
        }
    }

    /// The weight member `m` carries (`$E178`), in weight units (1/4 kg): its 17 slots and
    /// what their containers hold, bones counted ×4.
    pub fn carried_weight(&self, m: usize) -> i32 {
        let Some(mb) = self.party.get(m) else {
            return 0;
        };
        let Some(lvl) = self.level_ref(mb.level) else {
            return 0;
        };
        let mul = self.rules.rules().party.bones_weight_mul;
        mb.slots
            .iter()
            .flatten()
            .chain(&mb.pocket)
            .map(|&i| item_weight(lvl, i, mul, 0))
            .sum()
    }

    /// Item `i`'s weight (current level) with what it holds, in weight units, bones counted
    /// as in `carried_weight` (the inventory's item line).
    pub fn item_weight(&self, i: usize) -> i32 {
        let mul = self.rules.rules().party.bones_weight_mul;
        item_weight(&self.level, i, mul, 0)
    }

    /// Object `i` (current level) can be taken (`order_take`): a visible item on the floor
    /// or a wall.
    pub fn can_take(&self, i: usize) -> bool {
        self.level
            .objects
            .get(i)
            .is_some_and(|o| o.beh.item.is_some() && !o.hidden && !o.gone && !o.carried)
    }

    /// Object `i` can be operated (`order_operate`): a visible lever or brick.
    pub fn can_operate(&self, i: usize) -> bool {
        self.level.objects.get(i).is_some_and(|o| {
            !o.hidden
                && !o.gone
                && o.beh.gate_input
                && o.beh.motion == Some(crate::behaviour::Motion::Toggle)
        })
    }

    /// Object `i` takes `item` (an object of the current level, or None for an empty hand)
    /// in a use (`order_use` with that item in the hand): an altar takes anything or nothing;
    /// a recharge point an item it refills (a pistol or a gun body with its barrel too, which
    /// retail's attack/use cursor would fire instead: D-C29); a lock, slot or fountain only
    /// an item that is neither a weapon nor a spell item (interaction.md, Mode 6).
    pub fn use_accepts(&self, i: usize, item: Option<usize>) -> bool {
        let Some(uses) = self
            .level
            .objects
            .get(i)
            .filter(|o| !o.hidden && !o.gone)
            .and_then(|o| o.beh.uses)
        else {
            return false;
        };
        if uses == UseOn::Recharge {
            return item
                .and_then(|k| self.level.objects.get(k))
                .is_some_and(|o| self.rechargeable(o));
        }
        uses == UseOn::Altar
            || item
                .and_then(|k| self.level.objects.get(k))
                .and_then(|o| o.beh.item)
                .is_some_and(|it| {
                    it.melee.is_none()
                        && !matches!(it.kind, ItemKind::Bow | ItemKind::Scroll | ItemKind::Book)
                })
    }

    /// Would using `item` on object `i` do anything? `use_tick`'s own tests, made before
    /// the walk: a lock with a key of its code, a slot with a coin its counters still want,
    /// a fountain with an empty flask, an altar with charges left and bones, a book with a
    /// worn page or a worn item it can restore, a recharge point with a use left and a
    /// battery or gun below full. The game's context cursor offers a use only
    /// then (deviations.md D-C11); `use_accepts` is retail's wider filter.
    pub fn use_would_act(&self, i: usize, item: Option<usize>) -> bool {
        let objs = &self.level.objects;
        let (Some(t), Some(it)) = (
            objs.get(i).filter(|o| !o.hidden && !o.gone),
            item.and_then(|k| objs.get(k)).filter(|o| !o.gone),
        ) else {
            return false;
        };
        let Some(uses) = t.beh.uses else {
            return false;
        };
        let kind = it.item_kind();
        let worn = |o: &Object| o.charges < o.max_charges;
        match uses {
            // an open lock takes no more keys (`tlock+$C2`: on, the request is skipped)
            UseOn::Key => kind == Some(ItemKind::Key) && it.code == t.code && !t.on,
            UseOn::Coins => {
                let f = it.frame as usize;
                kind == Some(ItemKind::Coin) && f < 3 && t.coins[f] > 0
            }
            UseOn::Water | UseOn::Refill => kind == Some(ItemKind::Flask) && it.frame == 0,
            UseOn::Recharge => t.charges > 0 && self.rechargeable(it) && worn(it),
            UseOn::Altar => {
                let restores = self.rules.rules().items.altar_restores;
                t.charges > 0
                    && match kind {
                        Some(ItemKind::Bones) => true,
                        _ if !restores => false,
                        Some(ItemKind::Book) => {
                            (it.contents.iter().flatten()).any(|&c| objs.get(c).is_some_and(worn))
                        }
                        _ => !it.beh.item.unwrap_or_default().no_condition && worn(it),
                    }
            }
        }
    }

    /// Object `i` can be examined (`order_examine`): a fountain to drink at, or food or a
    /// flask on the floor.
    pub fn can_examine(&self, i: usize) -> bool {
        self.level.objects.get(i).is_some_and(|o| {
            !o.hidden
                && !o.gone
                && (o.beh.uses == Some(UseOn::Water)
                    || (!o.carried
                        && matches!(o.item_kind(), Some(ItemKind::Food | ItemKind::Flask))))
        })
    }

    /// The armour of the shield member `m` wears (slot 16), by its frame.
    pub(crate) fn shield_armour(&self, m: usize) -> i32 {
        match self.slot_object(m, ARMOUR_SLOT) {
            Some(o) if o.item_kind() == Some(ItemKind::Shield) => {
                self.rules.rules().armour.shields.at(o.frame as i32)
            }
            _ => 0,
        }
    }

    /// A type (by name) whose items are of `kind`; the first by name if several.
    pub(crate) fn type_with_item(&self, kind: ItemKind) -> Option<String> {
        let mut names: Vec<&String> = self
            .data
            .types
            .iter()
            .filter(|(_, t)| t.behaviour.item.is_some_and(|i| i.kind == kind))
            .map(|(n, _)| n)
            .collect();
        names.sort();
        names.first().map(|s| s.to_string())
    }

    /// Member `m` is here and can act: alive, not falling, not in transit.
    pub(crate) fn can_act(&self, m: usize) -> bool {
        self.party.get(m).is_some_and(|mb| {
            mb.level == self.level.index
                && mb.life == Life::Alive
                && (mb.sheet.hp > 0 || mb.powers.invulnerable)
        })
    }

    // ------------------------------------------------------------------------------------
    // Orders: walk there, then act

    /// Take item `i` from the floor or a wall (command 1): the member walks to it and picks
    /// it up into its hand; the old hand item goes to the first free pack slot, or, with a
    /// full pack, where the new one was (a torch into the sconce of a wall torch).
    pub fn order_take(&mut self, m: usize, i: usize) -> bool {
        self.can_take(i) && self.order(m, Act::Take(i))
    }

    /// Put the hand item down at (x, y) (command 2): the member walks there and puts it.
    pub fn order_put(&mut self, m: usize, x: i32, y: i32) -> bool {
        self.order_put_with(m, x, y, None)
    }

    /// `order_put` with the item `with` names (`With`: the hand's, or one carried elsewhere).
    pub fn order_put_with(&mut self, m: usize, x: i32, y: i32, with: With) -> bool {
        self.act_item(m, with).is_some() && self.order(m, Act::Put(snap(x), snap(y), with))
    }

    /// Can `item` hang on a wall at (x, y) (`mount_point`)? Retail's put on a wall face
    /// (`ui_mode_put_throw` `$B50A`–`$B52C`): only a wall-mountable item (module `+0x24`
    /// bit 3: the torch), and not where another wall object hangs at exactly that point
    /// (`find_wall_item_at` `$13B62`). Also: a wall stands there and the cell in front is
    /// floor (retail's click guarantees both).
    pub fn can_mount(&self, item: usize, x: i32, y: i32) -> bool {
        let Some(o) = self.level.objects.get(item) else {
            return false;
        };
        if o.item_kind() != Some(ItemKind::Torch) {
            return false;
        }
        let Some(face) = WallFace::of(x, y) else {
            return false;
        };
        let (front, wall, west) = face.wall_of(x, y);
        let lvl = &self.level;
        let walled = lvl.tile(wall.0, wall.1).is_some_and(|t| {
            if west {
                t.west.is_some() || t.block_west
            } else {
                t.north.is_some() || t.block_north
            }
        });
        let floor = lvl
            .tile(front.0, front.1)
            .is_some_and(|t| t.floor.is_some());
        let taken = lvl.objects.iter().enumerate().any(|(j, p)| {
            j != item && p.on_wall() && !p.gone && !p.carried && (p.x, p.y) == (x, y)
        });
        walled && floor && !taken
    }

    /// Hang the hand torch on a wall at (x, y) (`mount_point`; command 2 on a wall face,
    /// `party_put_down` `$13CA2` with ctrl `+0x2A` bit 1 or 2): the member walks to `$60` in
    /// front of the face, then mounts it, lit or not; there it never burns. Refused unless
    /// `can_mount`.
    pub fn order_mount(&mut self, m: usize, x: i32, y: i32) -> bool {
        self.order_mount_with(m, x, y, None)
    }

    /// `order_mount` with the item `with` names (`With`).
    pub fn order_mount_with(&mut self, m: usize, x: i32, y: i32, with: With) -> bool {
        self.act_item(m, with)
            .is_some_and(|i| self.can_mount(i, x, y))
            && self.order(m, Act::Mount(x, y, with))
    }

    /// Pull lever or brick `i` (command 3).
    pub fn order_operate(&mut self, m: usize, i: usize) -> bool {
        self.can_operate(i) && self.order(m, Act::Operate(i))
    }

    /// Use the hand item on `i` (command 4): an altar takes anything (or nothing); a lock,
    /// slot or fountain only an item that is neither a weapon nor a spell item
    /// (interaction.md, Mode 6).
    pub fn order_use(&mut self, m: usize, i: usize) -> bool {
        self.order_use_with(m, i, None)
    }

    /// `order_use` with the item `with` names (`With`).
    pub fn order_use_with(&mut self, m: usize, i: usize, with: With) -> bool {
        let item = self.act_item(m, with);
        self.party.get(m).is_some()
            && (with.is_none() || item.is_some())
            && self.use_accepts(i, item)
            && self.order(m, Act::Use(i, with))
    }

    /// Examine `i` (command 7): drink at a fountain, or eat or drink food or a flask lying
    /// on the floor.
    pub fn order_examine(&mut self, m: usize, i: usize) -> bool {
        self.can_examine(i) && self.order(m, Act::Examine(i))
    }

    /// Read sign `i` (command 7 on a sign): walk to the point in front of it, then its
    /// message is for the front end to show (`World::take_read`).
    pub fn order_read(&mut self, m: usize, i: usize) -> bool {
        self.level
            .objects
            .get(i)
            .is_some_and(|o| !o.hidden && !o.gone)
            && self.message(i).is_some()
            && self.order(m, Act::Read(i))
    }

    /// The sign whose message a member's read reached since the last call
    /// (`World::order_read`).
    pub fn take_read(&mut self) -> Option<usize> {
        self.read.take()
    }

    /// Throw the hand item toward (x, y) (command 5): at once, from where the member stands.
    pub fn order_throw(&mut self, m: usize, x: i32, y: i32) -> bool {
        self.order_throw_with(m, x, y, None)
    }

    /// `order_throw` with the item `with` names (`With`).
    pub fn order_throw_with(&mut self, m: usize, x: i32, y: i32, with: With) -> bool {
        self.act_item(m, with).is_some() && self.order(m, Act::Throw(x, y, with))
    }

    /// The items member `m`'s orders are given with (`With`), its order walking there, the
    /// one waiting, the action under way and its cast: the sheet draws them as taken out.
    pub fn committed_items(&self, m: usize) -> Vec<usize> {
        let Some(mb) = self.party.get(m) else {
            return Vec::new();
        };
        let named = |a: Act| match a {
            Act::Put(.., w) | Act::Use(_, w) | Act::Throw(.., w) | Act::Mount(.., w) => w,
            Act::Cast(c) => c.from,
            _ => None,
        };
        let acts = [
            mb.order.map(|o| o.act),
            mb.next.map(|o| o.act),
            mb.acting.map(|(a, _)| a),
        ];
        acts.into_iter()
            .flatten()
            .filter_map(named)
            .chain(mb.cast.and_then(|c| c.order.from))
            .collect()
    }

    /// The item act `with` is done with, if member `m` still carries it (`With`): the hand
    /// item, or the named one in any slot or carried container's box (`place_of`).
    pub(crate) fn act_item(&self, m: usize, with: With) -> Option<usize> {
        match with {
            None => self.slot(m, HAND),
            Some(i) => self.place_of(m, i).map(|_| i),
        }
    }

    /// Take the item act `with` names out of member `m`'s things as it is spent (put down,
    /// thrown, hung): the hand item as retail's (`hand_out`: its shift, or the fixed ring's
    /// eviction); any other from its own slot or box, everything else staying where it is.
    fn take_out(&mut self, m: usize, with: With) -> Option<usize> {
        let i = self.act_item(m, with)?;
        match self.place_of(m, i)? {
            Place::Slot(HAND) => self.hand_out(m),
            Place::Slot(s) => self.party[m].slots[s].take(),
            Place::Pocket(k) => Some(self.party[m].pocket.remove(k)),
            Place::Content(_) | Place::In(..) => {
                for o in &mut self.level.objects {
                    for c in o.contents.iter_mut().filter(|c| **c == Some(i)) {
                        *c = None;
                    }
                }
                Some(i)
            }
        }
    }

    /// Give member `m` an order: now, or once its current action is done (D-C5; a newer
    /// order replaces a waiting one). An order wakes a sleeper (every panel button does).
    pub(crate) fn order(&mut self, m: usize, act: Act) -> bool {
        if !self.can_act(m) {
            return false;
        }
        let Some(o) = self.make_order(act) else {
            return false;
        };
        let swinging = self.swinging(m);
        let mb = &mut self.party[m];
        mb.asleep = false;
        if swinging
            || mb.cast.is_some()
            || mb.acting.is_some()
            || mb.passing()
            || mb.body.transit != 0
            || mb.body.frozen
        {
            mb.next = Some(o);
        } else {
            self.start_order(m, o);
        }
        true
    }

    /// Where member `m` would walk to carry out `act` given now: its approach point; None
    /// for what is done from where it stands (a throw, a shot, a cast, an attack with a bow
    /// or gun or on a creature already in reach) or can't be given. For the front end's route
    /// preview; it doesn't check whether the order would be accepted.
    pub fn walk_goal(&self, m: usize, act: Act) -> Option<(i32, i32)> {
        match act {
            Act::Throw(..) | Act::Shoot(..) | Act::Cast(_) => None,
            Act::Attack(i) => {
                let ranged = matches!(
                    self.wield(m),
                    crate::attack::Wield::Bow | crate::attack::Wield::Gun
                );
                if ranged || self.in_melee_reach(m, i) {
                    return None;
                }
                let o = self.level.objects.get(i).filter(|o| o.attackable())?;
                Some((snap(o.x), snap(o.y)))
            }
            _ => self.make_order(act).map(|o| o.at),
        }
    }

    /// The approach point of an act.
    fn make_order(&self, act: Act) -> Option<Order> {
        let (at, wall) = match act {
            Act::Take(i) | Act::Operate(i) | Act::Use(i, _) | Act::Examine(i) | Act::Read(i) => {
                self.approach(i)?
            }
            Act::Put(x, y, _) | Act::Throw(x, y, _) | Act::Shoot(x, y) => ((x, y), false),
            Act::Mount(x, y, _) => {
                let (dx, dy) = WallFace::of(x, y)?.outward();
                ((x + dx * 0x60, y + dy * 0x60), true)
            }
            Act::Cast(c) => (c.point, false),
            // a creature that died or went meanwhile drops the order that waited for it
            Act::Attack(i) => {
                let o = self.level.objects.get(i).filter(|o| o.attackable())?;
                ((o.x, o.y), false)
            }
        };
        Some(Order { act, at, wall })
    }

    /// The floor point a click on object `i` stands for (interaction.md, The approach point):
    /// a floor object's position, or for a wall-mounted one the point in front of its face,
    /// in the cell a click on that face picks (`ui_wall_click`). Its cell must be visible for
    /// a click to take the object (`ll_input::Sight`).
    pub fn reach_point(&self, i: usize) -> Option<(i32, i32)> {
        self.approach(i).map(|(at, _)| at)
    }

    /// Where a member stands to reach object `i` (interaction.md, The approach point): on
    /// the floor, its position on the 1/8-cell lattice; on a wall, `$60` (`$C0` for altars
    /// and fountains) in front of the face.
    fn approach(&self, i: usize) -> Option<((i32, i32), bool)> {
        let o = self.level.objects.get(i)?;
        if !o.on_wall() {
            return Some(((snap(o.x), snap(o.y)), false));
        }
        let d = o.beh.approach.unwrap_or(0x60) as i32;
        // a wall torch: out of its face, whichever of the four (D-C32)
        if o.mount == Mount::WallUpright
            && let Some(face) = WallFace::of(o.x, o.y)
        {
            let (dx, dy) = face.outward();
            return Some(((snap(o.x + dx * d), snap(o.y + dy * d)), true));
        }
        let at = if o.north_wall() {
            (snap(o.x), snap(o.y + d))
        } else {
            (snap(o.x - d), snap(o.y))
        };
        Some((at, true))
    }

    fn start_order(&mut self, m: usize, o: Order) {
        match o.act {
            Act::Throw(x, y, with) => {
                self.party[m].attack = None;
                self.throw_item(m, with, x, y);
                return;
            }
            Act::Attack(_) | Act::Shoot(..) => {
                self.start_attack(m, o.act);
                return;
            }
            Act::Cast(c) => {
                self.start_cast(m, c);
                return;
            }
            _ => {}
        }
        let mb = &mut self.party[m];
        mb.attack = None;
        mb.order = Some(o);
        mb.target = Some(o.at);
        mb.route = None;
        mb.heading = None;
    }

    /// Start an order that waited (D-C5), re-aimed: the object may have moved meanwhile.
    pub(crate) fn restart_order(&mut self, m: usize, next: Order) {
        if let Some(o) = self.make_order(next.act) {
            self.start_order(m, o);
        }
    }

    /// Member `m`'s order this tick, before it walks: the action counting down to its event,
    /// or the walk toward the object, which follows it and is given up when the object is
    /// gone. True while the member is busy acting (it doesn't walk).
    pub(crate) fn order_tick(&mut self, m: usize) -> bool {
        if let Some((act, t)) = self.party[m].acting {
            self.member_script_step(m);
            if t > 1 {
                self.party[m].acting = Some((act, t - 1));
                return true;
            }
            self.party[m].acting = None;
            self.perform(m, act);
            if let Some(next) = self.party[m].next.take() {
                self.restart_order(m, next);
            }
            return true;
        }
        // an order that waited for a fall, a transit or an action to end (one waiting for a
        // swing's end starts there: `World::attack_tick`)
        if self.party[m].order.is_none()
            && !self.swinging(m)
            && let Some(next) = self.party[m].next.take()
        {
            self.restart_order(m, next);
        }
        let Some(mut o) = self.party[m].order else {
            return false;
        };
        // the item it was given with no longer carried (given away, dropped): dropped
        if let Act::Put(.., Some(i)) | Act::Use(_, Some(i)) | Act::Mount(.., Some(i)) = o.act
            && self.place_of(m, i).is_none()
        {
            self.party[m].order = None;
            self.party[m].target = None;
            return false;
        }
        // the target object: cancelled when it is gone, hidden, or (to take) carried; a
        // loose object is followed (`$102E6`)
        if let Act::Take(i) | Act::Operate(i) | Act::Use(i, _) | Act::Examine(i) | Act::Read(i) =
            o.act
        {
            let valid = self.level.objects.get(i).is_some_and(|t| {
                !t.gone
                    && !t.hidden
                    && !(t.carried && matches!(o.act, Act::Take(_) | Act::Examine(_)))
            });
            if !valid {
                self.party[m].order = None;
                return false;
            }
            if let Some((at, _)) = self.approach(i)
                && at != o.at
            {
                o.at = at;
                let mb = &mut self.party[m];
                mb.order = Some(o);
                if mb.target.is_some() {
                    mb.target = Some(at);
                }
            }
        }
        false
    }

    /// After member `m`'s walk this tick: arrived at its order's approach point, the item
    /// script starts (the action comes at its event); stopped anywhere else, the order is
    /// cancelled (O11).
    pub(crate) fn order_arrival(&mut self, m: usize) {
        let mb = &mut self.party[m];
        let Some(o) = mb.order else { return };
        if mb.target.is_some() {
            return;
        }
        mb.order = None;
        if (mb.body.x, mb.body.y) != o.at {
            return; // blocked on the way: the action is cancelled
        }
        // examining what isn't food or a flask (a sign, a fountain: module `+0x25` bit 5
        // clear) plays no script (`party_arrive_action` `$104C2`–`$104DA`: script 0): the
        // member turns to the wall (facing 0 at a north wall, else 2) and acts on the second
        // tick (`party_examine_tick` `$10866`–`$10888`, the two-step toggle `+0x2A` bit 3)
        if let Act::Examine(i) | Act::Read(i) = o.act {
            let consumable =
                self.level.objects.get(i).is_some_and(|t| {
                    matches!(t.item_kind(), Some(ItemKind::Food | ItemKind::Flask))
                });
            if !consumable {
                let north = self.level.objects.get(i).is_some_and(|t| t.frame & 4 == 0);
                let mb = &mut self.party[m];
                mb.acting = Some((o.act, EXAMINE_TICKS));
                mb.body.facing = if north { 0 } else { 2 };
                self.start_member_script(m, 0, false);
                return;
            }
        }
        let p = &self.rules.rules().party;
        let t = if o.wall {
            p.action_ticks_wall
        } else {
            p.action_ticks_floor
        };
        self.party[m].acting = Some((o.act, t.max(1)));
        // the item script (`party_arrive_action` `$104BE`), by the wall side of the target
        // (ctrl `+0x2A` bits 1/2: a wall decal's frames 0–3 stand on a north edge, 4–7 on the
        // other wall): 7 north, 8 the other; on the floor 9 to take, 10 to put, else 7. Its
        // event 1 is the action, 7 ticks in at a wall and 10 on the floor.
        let side = match o.act {
            Act::Take(i) | Act::Operate(i) | Act::Use(i, _) | Act::Examine(i) | Act::Read(i)
                if o.wall =>
            {
                Some(self.level.objects.get(i).is_some_and(|t| t.frame & 4 != 0))
            }
            _ => None,
        };
        // a mount: by the face's wall (D-C32's two new faces take the same two poses)
        let side = match o.act {
            Act::Mount(x, y, _) => WallFace::of(x, y).map(|f| !f.along_x()),
            _ => side,
        };
        let script = match (side, o.act) {
            (Some(false), _) => 7,
            (Some(true), _) => 8,
            // food or a flask on the floor is examined (eaten, drunk) with the take's pose
            (None, Act::Take(_) | Act::Examine(_)) => 9,
            (None, Act::Put(..)) => 10,
            _ => 7,
        };
        self.start_member_script(m, script, false);
    }

    /// The action at the item script's event: with things as they are now, distance not
    /// re-checked (interaction.md, Arrival and the action).
    fn perform(&mut self, m: usize, act: Act) {
        match act {
            Act::Take(i) => self.pickup(m, i),
            Act::Put(x, y, with) => {
                if let Some(i) = self.take_out(m, with) {
                    self.lay_down(i, x, y);
                }
            }
            Act::Operate(i) => self.uses.push((i, None)),
            Act::Use(i, with) => {
                let item = self.act_item(m, with);
                // a named item no longer carried: nothing is used
                if with.is_none() || item.is_some() {
                    self.uses.push((i, item));
                }
            }
            Act::Examine(i) => self.examine(m, i),
            Act::Read(i) => self.read = Some(i),
            Act::Throw(x, y, with) => self.throw_item(m, with, x, y),
            Act::Mount(x, y, with) => self.mount_item(m, with, x, y),
            // attacks and casts run in their own ticks, never as an item action
            Act::Attack(_) | Act::Shoot(..) | Act::Cast(_) => {}
        }
    }

    /// Take item `i` (`party_pickup` `$13B96`), keeping the hand (D-C25): into the hand only
    /// when it is empty, else into the first free pack slot; with a full pack retail's swap,
    /// the new item into the hand and the old hand item where the new one was (a torch into
    /// the sconce of the wall torch it replaces). Retail always puts it into the hand, the
    /// old hand item into the first free pack slot.
    fn pickup(&mut self, m: usize, i: usize) {
        let Some(o) = self.level.objects.get(i) else {
            return;
        };
        // a failed take changes nothing (D-P4)
        if o.gone || o.hidden || o.carried || o.beh.item.is_none() {
            return;
        }
        let (from, mount, was_wall) = ((o.x, o.y), o.mount, o.on_wall());
        let o = &mut self.level.objects[i];
        o.carried = true;
        o.thrown = None; // D-O1
        o.frozen = false;
        o.tele_mark = false;
        if was_wall {
            o.mount = Mount::Upright;
            o.burn = 0;
        }
        if o.item_kind() == Some(ItemKind::Torch) {
            o.frame = torch_frame(o);
        }
        let mb = &mut self.party[m];
        let free = (1..RING).find(|&s| mb.slots[s].is_none());
        let old = match (mb.slots[HAND], free) {
            (None, _) => {
                mb.slots[HAND] = Some(i);
                None
            }
            (Some(_), Some(s)) => {
                mb.slots[s] = Some(i);
                None
            }
            (Some(_), None) => mb.slots[HAND].replace(i),
        };
        // a full pack: the old hand item goes where the new one was; a torch into the
        // sconce of the wall torch it replaces
        if let Some(old) = old {
            let torch = self.level.objects[old].item_kind() == Some(ItemKind::Torch);
            if was_wall && torch {
                let o = &mut self.level.objects[old];
                o.carried = false;
                o.mount = mount;
                o.x = from.0;
                o.y = from.1;
                o.frame = torch_frame(o);
            } else if was_wall {
                let b = &self.party[m].body;
                let (x, y) = (b.x, b.y);
                self.lay_down(old, x, y);
            } else {
                self.lay_down(old, from.0, from.1);
            }
        }
        self.carry_sync();
    }

    /// Take the hand item out of the ring, as it is spent (put down, hung, thrown, dropped):
    /// retail's shift (`shift_out`), or with FIXED INVENTORY ORDER an eviction: the next
    /// item in line comes into the hand, its slot left empty (`ring_evict`).
    fn hand_out(&mut self, m: usize) -> Option<usize> {
        if !self.fixed_ring {
            return self.shift_out(m);
        }
        // where the hand is, read while it still holds the item the ring left in it
        let at = self.ring_index(m);
        let i = self.party.get_mut(m)?.slots[HAND].take()?;
        self.ring_evict(m, at);
        Some(i)
    }

    /// The first pack slot of the fixed ring: 1, or 2 where slot 1 is an off-hand
    /// (Shadoworlds: a gun's barrel goes there, `crate::guns`).
    fn ring_first(&self) -> usize {
        if self.rules.rules().guns.is_some() {
            2
        } else {
            1
        }
    }

    /// Where the hand points in the fixed ring (`Member::ring`; the user, 2026-12-20): the
    /// carried things are 16 cells in a fixed order, the hand a pointer to one of them, the
    /// pack drawing the others in order. Kept as the slot after the hand, `first..=RING`:
    /// `first` the first cell (the default), `RING` the last (after pack slot 15). Pack
    /// slots before the hand hold the cells before it, the rest their own. The hand goes
    /// back to the first cell when it holds anything else than the ring left in it (any
    /// handling of it with the mouse): every pack slot keeps what it shows, the cells
    /// renumbered around it.
    pub fn ring_index(&self, m: usize) -> usize {
        let first = self.ring_first();
        self.party.get(m).map_or(first, |mb| {
            let at = mb.ring.at as usize;
            if mb.slots[HAND] == mb.ring.item && (first..=RING).contains(&at) {
                at
            } else {
                first
            }
        })
    }

    /// Where the hand sits between the pack slots, for the sheet's marker (FIXED INVENTORY
    /// ORDER): the slot before it and the slot after it (none at either end).
    pub fn ring_gap(&self, m: usize) -> Option<(Option<usize>, Option<usize>)> {
        if !self.fixed_ring || m >= self.party.len() {
            return None;
        }
        let at = self.ring_index(m);
        let first = self.ring_first();
        Some(((at > first).then(|| at - 1), (at < RING).then_some(at)))
    }

    /// The hand's item and place as the ring left them (`ring_index`).
    fn ring_set(&mut self, m: usize, at: usize) {
        let mb = &mut self.party[m];
        mb.ring = crate::party::Ring {
            at: at as u8,
            item: mb.slots[HAND],
        };
    }

    /// The pointer one cell on (`dir` +1) or back: the hand item swaps with the pack slot
    /// it passes; from the last cell on to the first (or back), the hand passes everything,
    /// so every slot takes its neighbour's item and the pack is as it was at the first cell.
    /// The new place.
    fn ring_move(&mut self, m: usize, at: usize, dir: i32) -> usize {
        let first = self.ring_first();
        let mb = &mut self.party[m];
        let cells: Vec<usize> = std::iter::once(HAND).chain(first..RING).collect();
        if dir >= 0 {
            if at < RING {
                mb.slots.swap(HAND, at);
                return at + 1;
            }
            // last cell to first: hand <- first slot, each slot <- the next, last <- hand
            let items: Vec<_> = cells.iter().map(|&s| mb.slots[s]).collect();
            for (k, &s) in cells.iter().enumerate() {
                mb.slots[s] = items[(k + 1) % items.len()];
            }
            first
        } else {
            if at > first {
                mb.slots.swap(HAND, at - 1);
                return at - 1;
            }
            // first cell back to last: the inverse
            let items: Vec<_> = cells.iter().map(|&s| mb.slots[s]).collect();
            let n = items.len();
            for (k, &s) in cells.iter().enumerate() {
                mb.slots[s] = items[(k + n - 1) % n];
            }
            RING
        }
    }

    /// The hand emptied as its item was spent: the pointer moves on to the next carried
    /// item (empty cells passed); the cell left empty shows as an empty pack slot. None
    /// left, the hand stays empty.
    fn ring_evict(&mut self, m: usize, at: usize) {
        let mut at = at;
        for _ in self.ring_first()..=RING {
            at = self.ring_move(m, at, 1);
            if self.party[m].slots[HAND].is_some() {
                break;
            }
        }
        self.ring_set(m, at);
    }

    /// One arrow step of the fixed ring (`dir` +1 right, −1 left): the pointer to the next
    /// carried item that way (`ring_move`, empty cells passed). The cells keep their order,
    /// so a full round brings every item back to the slot it started in.
    fn ring_step(&mut self, m: usize, dir: i32) {
        let mut at = self.ring_index(m);
        for _ in self.ring_first()..=RING {
            at = self.ring_move(m, at, dir);
            if self.party[m].slots[HAND].is_some() {
                break;
            }
        }
        self.ring_set(m, at);
    }

    /// Take the hand item out of the ring (`inv_shift_out` `$13DE8`): slots 1–15 move up,
    /// so slot 1 becomes the hand.
    fn shift_out(&mut self, m: usize) -> Option<usize> {
        let mb = self.party.get_mut(m)?;
        let i = mb.slots[HAND]?;
        mb.slots.copy_within(1..RING, 0);
        mb.slots[RING - 1] = None;
        Some(i)
    }

    /// An item comes to rest on the floor at (x, y) (on the 1/8-cell lattice): not carried,
    /// off any wall; a pit under it takes it at once (D-O9).
    fn lay_down(&mut self, i: usize, x: i32, y: i32) {
        let Some(o) = self.level.objects.get_mut(i) else {
            return;
        };
        o.carried = false;
        o.x = snap(x);
        o.y = snap(y);
        if o.on_wall() {
            o.mount = Mount::Upright;
        }
        if o.item_kind() == Some(ItemKind::Torch) {
            o.frame = torch_frame(o);
        }
        let (at, half) = ((o.x, o.y), collision::half_extents(o));
        for p in &mut self.level.objects {
            if p.beh.touch == Some(crate::behaviour::Touch::Drop)
                && !p.hidden
                && !p.gone
                && collision::overlap(at, half, (p.x, p.y), collision::half_extents(p))
            {
                p.touched = true;
            }
        }
        self.carry_sync();
    }

    /// Hang the item member `m`'s act names (`With`) on the wall at (x, y) (`Act::Mount`),
    /// if it still can (`can_mount`, things as they are now); else nothing.
    fn mount_item(&mut self, m: usize, with: With, x: i32, y: i32) {
        match self.act_item(m, with) {
            Some(i) if self.can_mount(i, x, y) => {}
            _ => return,
        }
        let Some(i) = self.take_out(m, with) else {
            return;
        };
        let o = &mut self.level.objects[i];
        o.carried = false;
        o.thrown = None;
        o.x = x;
        o.y = y;
        o.mount = Mount::WallUpright;
        o.burn = 0;
        o.frame = torch_frame(o);
        self.carry_sync();
    }

    /// Drop the item in slot `s` at member `m`'s feet, at once: closing the inventory with
    /// an item on the cursor (`$E8B6`, P14). Snapped to 1/8 cell and nudged off walls, as a
    /// monster's loot (`drop_nudge` `$9860`).
    pub fn drop_slot(&mut self, m: usize, s: usize) -> bool {
        if !self.can_act(m) || s >= SLOTS {
            return false;
        }
        let i = if s == HAND {
            self.hand_out(m)
        } else {
            self.party[m].slots[s].take()
        };
        let Some(i) = i else { return false };
        let b = &self.party[m].body;
        let (x, y) = nudge(&self.level, &self.level.objects[i], b.x, b.y, b.facing);
        self.lay_down(i, x, y);
        true
    }

    /// Swap the items in slots `a` and `b` of member `m` (the inventory screen). The armour
    /// slot takes only a shield, and nothing in a game without it (`has_armour_slot`).
    pub fn move_slot(&mut self, m: usize, a: usize, b: usize) -> bool {
        if !self.can_act(m) || a >= SLOTS || b >= SLOTS || a == b {
            return false;
        }
        if !self.has_armour_slot() && (a == ARMOUR_SLOT || b == ARMOUR_SLOT) {
            return false;
        }
        let (ia, ib) = (self.party[m].slots[a], self.party[m].slots[b]);
        let shield = |i: Option<usize>| {
            i.is_none_or(|i| self.level.objects[i].item_kind() == Some(ItemKind::Shield))
        };
        if (b == ARMOUR_SLOT && !shield(ia)) || (a == ARMOUR_SLOT && !shield(ib)) {
            return false;
        }
        self.party[m].slots.swap(a, b);
        true
    }

    /// Can member `from` give an item to member `to` (interaction.md, Containers, giving,
    /// FORCE: `$E4F2`)? Both here and alive, `to` on a cell `from` sees (the visibility
    /// flood from `from`'s cell; retail tests the view's, deviations.md D-C16) and within
    /// `Rules::items.give_reach` on each axis, inclusive (retail `$C0` across, `$100` down;
    /// ours 3 cells both ways, so a spread formation can trade: D-C16). Never to oneself. Live: the front end asks every frame (retail
    /// only on a redraw).
    pub fn can_give(&self, from: usize, to: usize) -> bool {
        if from == to || !self.can_act(from) || !self.can_act(to) {
            return false;
        }
        let (a, b) = (&self.party[from].body, &self.party[to].body);
        let [rx, ry] = self.rules.rules().items.give_reach;
        (b.x - a.x).abs() <= rx
            && (b.y - a.y).abs() <= ry
            && crate::light::visible_cells(&self.level, a.cell()).contains(&b.cell())
    }

    /// Does the game have the armour slot, slot 16 (`Rules::items.armour_slot`)? Shadoworlds
    /// has none: slot 16 takes nothing.
    pub fn has_armour_slot(&self) -> bool {
        self.rules.rules().items.armour_slot
    }

    /// Does a book's box take items of `kind` (`Rules::items.book_holds`)?
    pub fn book_holds(&self, kind: ItemKind) -> bool {
        self.rules.rules().items.book_holds.contains(&kind)
    }

    /// How member `k` stands to member `shown`, whose inventory is shown (Shadoworlds'
    /// inventory screen, `inv_member_status` `$102FE`, from the shown member, not the
    /// leader): dead; away (not on the current level, or out of play); the shown member
    /// itself is in range; else unseen (its cell not in `shown`'s sight: the visibility flood
    /// from `shown`'s cell, `$DD34`), out of range, or in range, by `can_give(shown, k)`'s
    /// tests (ours: `Rules::items.give_reach`, D-C16). Only a member in range takes items
    /// (`move_item`) or an injection (`inject`).
    pub fn reach(&self, shown: usize, k: usize) -> Reach {
        let Some(mb) = self.party.get(k) else {
            return Reach::Away;
        };
        if matches!(mb.life, Life::Dead | Life::Dying(_)) {
            return Reach::Dead;
        }
        if mb.level != self.level.index || !self.can_act(k) {
            return Reach::Away;
        }
        if k == shown {
            return Reach::InRange;
        }
        let Some(s) = self.party.get(shown).filter(|_| self.can_act(shown)) else {
            return Reach::Unseen;
        };
        let (a, b) = (&s.body, &mb.body);
        if !crate::light::visible_cells(&self.level, a.cell()).contains(&b.cell()) {
            return Reach::Unseen;
        }
        let [rx, ry] = self.rules.rules().items.give_reach;
        if (b.x - a.x).abs() <= rx && (b.y - a.y).abs() <= ry {
            Reach::InRange
        } else {
            Reach::OutOfRange
        }
    }

    /// Can an item be lifted from member `m`'s slots or boxes (Shadoworlds' `inv_pick`
    /// `$10AA2`)? Only alive and here: its reach from the shown member isn't tested, so a
    /// teammate's items can be lifted even out of range or sight. Where the item may then go
    /// is `move_item`'s (into `m`'s own places, or to a member in range of `m`) or `inject`'s.
    pub fn can_lift(&self, m: usize) -> bool {
        self.can_act(m)
    }

    /// Member `m`'s battery total (Shadoworlds' battery bar, `battery_totals` `$1651A`): the
    /// charges and the maximum charges (`+0x1E` / `+0x1F`) summed over the items of
    /// `Rules::items.battery_types` in slots 0–15; not those inside containers. (0, 0) for
    /// none.
    pub fn battery(&self, m: usize) -> (i32, i32) {
        let Some(mb) = self.party.get(m) else {
            return (0, 0);
        };
        let Some(lvl) = self.level_ref(mb.level) else {
            return (0, 0);
        };
        let types = &self.rules.rules().items.battery_types;
        mb.slots[..RING]
            .iter()
            .flatten()
            .filter_map(|&i| lvl.objects.get(i))
            .filter(|o| !o.gone && types.contains(&o.type_name))
            .fold((0, 0), |(c, mx), o| (c + o.charges, mx + o.max_charges))
    }

    /// Inject member `k` with the item at member `from`'s place (Shadoworlds' injector,
    /// `inv_mode1` `$10994` → `party_consume` `$12350` for `k`): `k` must be `from` itself
    /// or in range of it (`reach(from, k)`, `from` being the shown member after a lift) and
    /// the item edible (food or a flask: module `+$25` bit 5). Food adds its nourishment and
    /// is gone; a flask's potion takes effect (`Rules::potions`) and leaves an EMPTY flask
    /// where it was; an empty flask does nothing. A sleeper isn't woken (retail's injector
    /// doesn't). The front end plays the injector's animation unless `Refused`.
    pub fn inject(&mut self, k: usize, from: (usize, Place)) -> Inject {
        let (fm, fp) = from;
        if !self.can_act(k) || !self.can_lift(fm) || self.reach(fm, k) != Reach::InRange {
            return Inject::Refused;
        }
        let Some(i) = self.item_at(fm, fp) else {
            return Inject::Refused;
        };
        if !self.consumable(i) {
            return Inject::Refused;
        }
        let food = self.level.objects[i].item_kind() == Some(ItemKind::Food);
        match (self.eat_or_drink(k, i), food) {
            (false, _) => Inject::Refused,
            (true, true) => Inject::Consumed,
            (true, false) => Inject::Emptied,
        }
    }

    /// Move the item in member `from`'s slot `from_slot` into member `to`'s slot `to_slot`,
    /// swapping with what is there (`move_slot`'s rules: the armour slot takes only a shield,
    /// either way; a container takes its contents along). Retail gives only into the hand,
    /// swapping (into the hand this is that give); any slot is ours (D-C17). Refused unless
    /// `can_give`; with `from == to` it is `move_slot`.
    pub fn give(&mut self, from: usize, from_slot: usize, to: usize, to_slot: usize) -> bool {
        if from == to {
            return self.move_slot(from, from_slot, to_slot);
        }
        self.move_item((from, Place::Slot(from_slot)), (to, Place::Slot(to_slot)))
    }

    /// One step of the FORCE button (interaction.md, Containers, giving, FORCE: `$EBA6`) on
    /// member `m`'s hand item; retail runs it once a frame while the button is held. A book:
    /// +1 charge to each scroll in it that isn't full, −1 FORCE each, until FORCE runs out. A
    /// scroll: +1 charge, −1 FORCE. Anything else with a condition (not `no_condition`) above
    /// 1: −1 condition and FORCE + `Rules::force.button_gain` by magic level, capped at max
    /// FORCE; nothing at max FORCE. Whether anything changed.
    pub fn force_button(&mut self, m: usize) -> bool {
        if !self.can_act(m) {
            return false;
        }
        let Some(i) = self.slot(m, HAND) else {
            return false;
        };
        let r = self.rules.rules();
        let max_force = r.party.max_force;
        let gain = r
            .force
            .button_gain
            .get(self.party[m].sheet.magic_level.min(10));
        // retail tests `!=` the maximum; `<` keeps an overfull scroll from growing
        let not_full = |o: &Object| o.charges < o.max_charges;
        let o = &self.level.objects[i];
        let Some(item) = o.beh.item else {
            return false;
        };
        match item.kind {
            ItemKind::Book => {
                let mut changed = false;
                for c in o.contents.clone().into_iter().flatten() {
                    if !self.level.objects.get(c).is_some_and(not_full) {
                        continue;
                    }
                    let sh = &mut self.party[m].sheet;
                    if sh.force <= 0 {
                        break;
                    }
                    sh.force -= 1;
                    self.level.objects[c].charges += 1;
                    changed = true;
                }
                changed
            }
            ItemKind::Scroll => {
                let sh = &mut self.party[m].sheet;
                if !not_full(o) || sh.force <= 0 {
                    return false;
                }
                sh.force -= 1;
                self.level.objects[i].charges += 1;
                true
            }
            // retail stops at exactly 1 (a 0 would wrap); we stop at 1 and below
            _ if o.charges <= 1 || item.no_condition => false,
            _ => {
                let sh = &mut self.party[m].sheet;
                if sh.force >= max_force {
                    return false;
                }
                sh.force = (sh.force + gain).min(max_force);
                self.level.objects[i].charges -= 1;
                true
            }
        }
    }

    /// Rotate member `m`'s ring (slots 0–15, empty ones too) by `steps`: positive moves
    /// every item one slot down, so slot 1 becomes the hand (panel buttons 0 and 1). With
    /// FIXED INVENTORY ORDER the pack stays put: a step per `steps` of the fixed ring
    /// (`ring_step`).
    pub fn rotate_ring(&mut self, m: usize, steps: i32) {
        if self.fixed_ring {
            if m < self.party.len() {
                for _ in 0..steps.unsigned_abs() {
                    self.ring_step(m, steps.signum());
                }
            }
            return;
        }
        if let Some(mb) = self.party.get_mut(m) {
            let n = steps.rem_euclid(RING as i32) as usize;
            mb.slots[..RING].rotate_left(n);
        }
    }

    /// A ring arrow on a panel or sheet: `forward` the one that brings retail's slot 1 into
    /// the hand (the pack sliding toward it). With FIXED INVENTORY ORDER the pack stands
    /// still and the hand's pointer travels across it, so the arrows read the other way: the
    /// forward arrow takes the previous item (the user, 2026-12-20). The keys PREVIOUS /
    /// NEXT ITEM mean pack order and call `rotate_ring` straight.
    pub fn ring_arrow(&mut self, m: usize, forward: bool) {
        let step = if forward == self.fixed_ring { -1 } else { 1 };
        self.rotate_ring(m, step);
    }

    /// What ring arrow `forward` brings into the hand, for its hint (`ring_arrow`).
    pub fn ring_arrow_hint(&self, forward: bool) -> &'static str {
        if forward == self.fixed_ring {
            "PREVIOUS ITEM"
        } else {
            "NEXT ITEM"
        }
    }

    /// Put the item in pack slot `s` into the first empty box of the container in member
    /// `m`'s hand (`move_item`'s rules). For setting up a kit; the inventory puts an item
    /// into the box it is dropped on.
    pub fn slot_to_container(&mut self, m: usize, s: usize) -> bool {
        let Some(c) = self.open_container(m) else {
            return false;
        };
        let n = self.rules.rules().items.container_slots;
        let Some(k) = (0..n).find(|&k| self.content(c, k).is_none()) else {
            return false;
        };
        self.move_item((m, Place::Slot(s)), (m, Place::Content(k)))
    }

    /// Move the item at member `from`'s place into member `to`'s place, swapping with what
    /// is there, as the inventory moves items between slots and the boxes of a chest or book
    /// in the hand, which act alike (the user's call, 2026-12-09: retail's content boxes take
    /// an item out of any box and put one into any box, swapping, interaction.md, Containers).
    /// Each item must fit where it goes: the armour slot takes only a shield (nothing in a
    /// game without it); a box exists only while its member's hand holds a chest or book, and
    /// only `Rules::items.container_slots` of them; a chest's box takes anything but a chest,
    /// and a torch put in goes out (P3); a book's only a scroll (Shadoworlds' medi kit food
    /// and flasks: `Rules::items.book_holds`); a container never goes into its own box. So
    /// no box exists for any other hand item: Shadoworlds' content-box bug can't happen
    /// (D-W10).
    /// Between two members only within `can_give` (D-C16, D-C17); with nothing at `from`, or
    /// `from == to`, nothing happens. A book whose current page went empty turns to its next
    /// page (D-S8).
    pub fn move_item(&mut self, from: (usize, Place), to: (usize, Place)) -> bool {
        let ((fm, fp), (tm, tp)) = (from, to);
        if from == to || fm >= self.party.len() || tm >= self.party.len() {
            return false;
        }
        // within one member's pocket nothing moves (its order is the order put away)
        if fm == tm && matches!((fp, tp), (Place::Pocket(_), Place::Pocket(_))) {
            return false;
        }
        let allowed = if fm == tm {
            self.can_act(fm)
        } else {
            self.can_give(fm, tm)
        };
        if !allowed {
            return false;
        }
        let Some(i) = self.item_at(fm, fp) else {
            return false;
        };
        let j = self.item_at(tm, tp);
        // a container's own box can't hold it, nor swap it out of the hand
        let inside_self =
            |p: Place, q: Place| matches!((p, q), (Place::Slot(HAND), Place::Content(_)));
        if fm == tm && (inside_self(fp, tp) || inside_self(tp, fp)) {
            return false;
        }
        let (Some(fc), Some(tc)) = (self.box_of(fm, fp), self.box_of(tm, tp)) else {
            return false;
        };
        // nor into a box of its own (a book's box, the book being moved into it), nor swapped
        // into the container it comes out of
        if tc == Some(i) || (j.is_some() && fc == j) {
            return false;
        }
        if !self.fits(i, tp, tc) || j.is_some_and(|j| !self.fits(j, fp, fc)) {
            return false;
        }
        self.set_place(tm, tp, tc, Some(i));
        self.set_place(fm, fp, fc, j);
        for (item, p, c) in [(Some(i), tp, tc), (j, fp, fc)] {
            let (Some(item), Place::Content(_) | Place::In(..), Some(c)) = (item, p, c) else {
                continue;
            };
            let chest = self.level.objects[c].item_kind() == Some(ItemKind::Chest);
            let o = &mut self.level.objects[item];
            if chest && o.item_kind() == Some(ItemKind::Torch) {
                // a lit torch put in a chest goes out at once (P3)
                o.lit = false;
                o.fade = 0;
                o.frame = torch_frame(o);
            }
        }
        for c in [fc, tc].into_iter().flatten() {
            self.settle_page(c);
        }
        self.carry_sync();
        true
    }

    /// The container whose box place `p` of member `m` is: Some(None) for a slot,
    /// Some(Some(c)) for a box of container c, None for a box that doesn't exist.
    fn box_of(&self, m: usize, p: Place) -> Option<Option<usize>> {
        match p {
            Place::Slot(s) => (s < SLOTS).then_some(None),
            Place::Pocket(_) => Some(None),
            Place::Content(k) => {
                let n = self.rules.rules().items.container_slots;
                (k < n).then(|| self.open_container(m)).flatten().map(Some)
            }
            Place::In(c, k) => {
                let n = self.rules.rules().items.container_slots;
                (k < n)
                    .then(|| self.carried_container(m, c))
                    .flatten()
                    .map(Some)
            }
        }
    }

    /// Does item `i` fit place `p` (in container `c`, for a box)?
    /// The armour slot takes a shield, or nothing without one (`has_armour_slot`); a chest
    /// anything but a chest; a book what `Rules::items.book_holds` names (Shadowlands' spell
    /// book scrolls, Shadoworlds' medi kit food and flasks).
    fn fits(&self, i: usize, p: Place, c: Option<usize>) -> bool {
        let kind = self.level.objects[i].item_kind();
        match (p, c) {
            (Place::Slot(ARMOUR_SLOT), _) => {
                self.has_armour_slot() && kind == Some(ItemKind::Shield)
            }
            (Place::Slot(_), _) => true,
            // the purse and keyring: coins and keys only
            (Place::Pocket(_), _) => matches!(kind, Some(ItemKind::Coin | ItemKind::Key)),
            (Place::Content(_) | Place::In(..), Some(c)) => match self.level.objects[c].item_kind()
            {
                Some(ItemKind::Chest) => kind != Some(ItemKind::Chest),
                Some(ItemKind::Book) => kind.is_some_and(|k| self.book_holds(k)),
                _ => false,
            },
            (Place::Content(_) | Place::In(..), None) => false,
        }
    }

    /// Put `i` at member `m`'s place `p` (container `c` for a box), its old item out.
    fn set_place(&mut self, m: usize, p: Place, c: Option<usize>, i: Option<usize>) {
        match (p, c) {
            (Place::Slot(s), _) => self.party[m].slots[s] = i,
            (Place::Pocket(k), _) => {
                let pocket = &mut self.party[m].pocket;
                match i {
                    Some(i) if k < pocket.len() => pocket[k] = i,
                    Some(i) => pocket.push(i),
                    None if k < pocket.len() => {
                        pocket.remove(k);
                    }
                    None => {}
                }
            }
            (Place::Content(k) | Place::In(_, k), Some(c)) => {
                set_box(&mut self.level.objects[c], k, i)
            }
            (Place::Content(_) | Place::In(..), None) => {}
        }
    }

    /// Eat or drink the item in slot `s` now (panel button 6 with the hand item, or the
    /// inventory's mouth zone): food adds its nourishment and is gone; a flask's potion
    /// takes effect and leaves an empty flask (party.md, Eating and drinking).
    pub fn consume(&mut self, m: usize, s: usize) -> bool {
        self.consume_at(m, Place::Slot(s))
    }

    /// Eat or drink the item at member `m`'s place `p` (a slot or a box of the chest in its
    /// hand), as `consume`.
    pub fn consume_at(&mut self, m: usize, p: Place) -> bool {
        if !self.can_act(m) {
            return false;
        }
        let Some(i) = self.item_at(m, p) else {
            return false;
        };
        self.party[m].asleep = false;
        self.eat_or_drink(m, i)
    }

    /// Would item `i` be eaten or drunk (`consume`)? Food, or a flask holding a potion
    /// (an empty flask is not).
    pub fn consumable(&self, i: usize) -> bool {
        let Some(o) = self.level.objects.get(i) else {
            return false;
        };
        match o.item_kind() {
            Some(ItemKind::Food) => true,
            Some(ItemKind::Flask) => self
                .rules
                .rules()
                .potions
                .frames
                .get(o.frame as usize)
                .is_some_and(|s| POTIONS.contains(&s.as_str())),
            _ => false,
        }
    }

    fn eat_or_drink(&mut self, m: usize, i: usize) -> bool {
        let o = &self.level.objects[i];
        let (kind, power, frame) = (o.item_kind(), o.charges, o.frame);
        let r = self.rules.rules();
        let p = &r.party;
        match kind {
            Some(ItemKind::Food) => {
                let sh = &mut self.party[m].sheet;
                sh.food = (sh.food + power).min(p.max_food);
                self.consume_item(i);
                self.member_sound(m, Sound::Eat);
                true
            }
            Some(ItemKind::Flask) => {
                let pot = r.potions.clone();
                let (max_force, max_water, max_food) = (p.max_force, p.max_water, p.max_food);
                let what = pot
                    .frames
                    .get(frame as usize)
                    .map_or("empty", |s| s.as_str());
                // Shadoworlds' fixed amounts by frame, else the flask's own power
                let power = pot
                    .power_by_frame
                    .get(frame as usize)
                    .copied()
                    .unwrap_or(power);
                let sh = &mut self.party[m].sheet;
                match what {
                    "water" => sh.water = pot.water.min(max_water),
                    // food + power, capped; Shadoworlds' retail bug fills it (`$1239C`)
                    "nutrient" if pot.nutrient_fills => sh.food = max_food,
                    "nutrient" => sh.food = (sh.food + power).min(max_food),
                    "force" => sh.force = (sh.force + power * pot.force_mul).min(max_force),
                    "heal" => {
                        if sh.hp < sh.max_hp {
                            sh.hp = (sh.hp + power * pot.heal_mul).min(sh.max_hp);
                        }
                    }
                    "strength" => self.add_boost(
                        m,
                        Stat::Strength,
                        power / pot.boost_div.max(1),
                        pot.strength_ticks,
                    ),
                    "armour" => self.add_boost(
                        m,
                        Stat::Armour,
                        power / pot.boost_div.max(1),
                        pot.armour_ticks,
                    ),
                    _ => return false,
                }
                self.level.objects[i].frame = 0;
                self.member_sound(m, Sound::Drink);
                true
            }
            _ => false,
        }
    }

    /// Command 7 at its event: a fountain fills the member's water; food or a flask lying
    /// there is eaten or drunk.
    fn examine(&mut self, m: usize, i: usize) {
        let Some(o) = self.level.objects.get(i).filter(|o| !o.gone && !o.hidden) else {
            return;
        };
        if o.beh.uses == Some(UseOn::Water) {
            let w = self.rules.rules().party.max_water;
            self.party[m].sheet.water = w;
            self.member_sound(m, Sound::Drink);
        } else if !o.carried {
            self.eat_or_drink(m, i);
        }
    }

    /// Light or put out the torch in member `m`'s hand (panel button 3 held, `$A88E`):
    /// lighting sets it lit with no light and raises it by 16 a tick; putting out lowers it
    /// by 16 a tick, then it is out. A torch at fuel 1 can't be lit.
    pub fn toggle_torch(&mut self, m: usize) -> bool {
        if !self.can_act(m) {
            return false;
        }
        let Some(i) = self.slot(m, HAND) else {
            return false;
        };
        let min_fuel = self.rules.rules().torch.lit_min_fuel;
        let o = &mut self.level.objects[i];
        if o.item_kind() != Some(ItemKind::Torch) {
            return false;
        }
        if o.lit && o.fade >= 0 {
            o.fade = -1;
        } else if !o.lit {
            if o.charges < min_fuel {
                return false;
            }
            o.lit = true;
            o.fade = 1;
            o.glow = Some(crate::light::Glow {
                intensity: 0,
                mark: 0,
            });
            o.frame = torch_frame(o);
        } else {
            o.fade = 1;
        }
        true
    }

    /// The light button held for member `m` (panel button 3 held, or its key): a torch in
    /// the hand is lit or put out (`toggle_torch`); with none there and DOUSE LIGHT on
    /// (`World::douse_light`, D-C40) the member's own lights are put out (`douse`).
    pub fn light_button(&mut self, m: usize) -> bool {
        let torch = self
            .slot_object(m, HAND)
            .is_some_and(|o| o.item_kind() == Some(ItemKind::Torch));
        if torch {
            self.toggle_torch(m)
        } else if self.douse_light {
            self.douse(m)
        } else {
            false
        }
    }

    /// Put out member `m`'s own lights, or relight its paused LIGHT (D-C40): a paused LIGHT
    /// spell rises again with the time it had left; otherwise a running one is paused (it
    /// fades to nothing, its time kept: `SpellLight::paused`) and every lit torch in its 16
    /// slots fades out as one put out by hand (torches in containers stay lit, as DARKNESS
    /// leaves them). A light of its own (the wizard's) stays. False when there was nothing
    /// to do or the member can't act.
    pub fn douse(&mut self, m: usize) -> bool {
        if !self.can_act(m) {
            return false;
        }
        if let Some(l) = self.party[m].light.as_mut()
            && l.paused
        {
            l.paused = false;
            return true;
        }
        let mut any = false;
        if let Some(l) = self.party[m].light.as_mut()
            && !l.fading
        {
            l.paused = true;
            any = true;
        }
        for s in self.party[m].slots.into_iter().flatten() {
            let o = &mut self.level.objects[s];
            if o.item_kind() == Some(ItemKind::Torch) && o.lit && o.fade >= 0 {
                o.fade = -1;
                any = true;
            }
        }
        any
    }

    // ------------------------------------------------------------------------------------
    // Throwing (movement.md, Thrown and dropped items)

    /// `cmd_throw` (`$135BA`): face the point, take the hand item out of the ring and send
    /// it at 0x40 a tick for `octlen(d) >> 6` ticks, capped by strength and weight.
    fn throw_item(&mut self, m: usize, with: With, x: i32, y: i32) {
        let Some(i) = self.take_out(m, with) else {
            return;
        };
        let (bx, by) = (self.party[m].body.x, self.party[m].body.y);
        let (dx, dy) = (x - bx, y - by);
        let r = self.rules.rules();
        let t = &r.thrown;
        let (vx, vy) = crate::combat::vec_toward(dx, dy, t.speed);
        let weight = self.level.objects[i].weight as i32;
        let ticks = t.flight_ticks(
            octlen(dx, dy),
            self.party[m].sheet.strength,
            weight,
            r.party.weight_units_per_kg,
        );
        if dx != 0 || dy != 0 {
            self.party[m].body.facing = crate::combat::missile_facing(dx, dy);
        }
        let o = &mut self.level.objects[i];
        o.carried = false;
        o.x = bx;
        o.y = by;
        if o.on_wall() {
            o.mount = Mount::Upright;
        }
        if o.item_kind() == Some(ItemKind::Torch) {
            o.frame = torch_frame(o);
        }
        self.member_sound(m, Sound::Throw);
        let o = &mut self.level.objects[i];
        o.thrown = Some(Throw {
            vx,
            vy,
            ticks,
            height: 0x12,
            from: (bx, by),
            thrower: Some(m),
        });
    }

    /// `thrown_items_tick` (`$D96A`), before the object loop: each flying item steps by its
    /// velocity through the object scan with a 0x40 box (marking the triggers it crosses,
    /// stopping at walls, solids, members, stairs and exits; flying over pits, plates and
    /// teleporters). A creature or member it hits takes 1–4 (1 for an item under 1 kg); a
    /// hit or a wall stops it and caps its time at 8. When its time runs out it lands on the
    /// 1/8-cell lattice. An item frozen by a teleporter waits.
    pub(crate) fn thrown_tick(&mut self) {
        for i in 0..self.level.objects.len() {
            let o = &self.level.objects[i];
            let Some(f) = o.thrown else { continue };
            if o.hidden || o.gone || o.frozen {
                continue;
            }
            let mut f = f;
            if f.vx != 0 || f.vy != 0 {
                let to = (o.x + f.vx, o.y + f.vy);
                let mover = Mover::Other {
                    me: Some(i),
                    avoids: Avoids::default(),
                };
                let hit = collision::step_check(
                    &mut self.level,
                    &self.party,
                    mover,
                    to,
                    f.from,
                    (0x40, 0x40),
                );
                match hit {
                    None => {
                        let o = &mut self.level.objects[i];
                        o.x = to.0;
                        o.y = to.1;
                    }
                    Some(b) => {
                        self.thrown_hit(i, b, f.thrower);
                        f.vx = 0;
                        f.vy = 0;
                        f.ticks = f.ticks.min(self.rules.rules().thrown.hit_ticks);
                    }
                }
            }
            let o = &mut self.level.objects[i];
            if f.ticks <= 0 {
                o.thrown = None;
                o.x = snap(o.x);
                o.y = snap(o.y);
                let at = (o.x, o.y);
                self.sound(Sound::ThrownLands, at);
                continue;
            }
            f.height = self.rules.rules().thrown.height.at(f.ticks);
            f.ticks -= 1;
            o.thrown = Some(f);
        }
    }

    /// What a thrown item's blocked step hits: a creature with HP loses 1–4, a member takes
    /// 1–4 into its pending damage (1 for a light item). `by`: the thrower
    /// (`crate::damage`).
    fn thrown_hit(&mut self, i: usize, b: Blocker, by: Option<usize>) {
        let t = self.rules.rules().thrown.clone();
        let units = self.rules.rules().party.weight_units_per_kg as f32;
        let light = (self.level.objects[i].weight as f32) < t.light_under_kg * units;
        let creature = match b {
            Blocker::Object(j) => self.level.objects[j]
                .monster
                .as_ref()
                .is_some_and(|a| a.hp != 0),
            Blocker::Member(_) => true,
            Blocker::Wall => false,
        };
        if !creature {
            return;
        }
        let d = if light {
            t.light_damage
        } else {
            self.rng.next_u32();
            rand_range(&self.rng, t.damage[0], t.damage[1])
        };
        match b {
            Blocker::Object(j) => {
                self.damage_monster_by(j, d.max(0) as u32, by);
            }
            Blocker::Member(k) => self.damage_member_by(k, d.max(0) as u32, by),
            Blocker::Wall => {}
        }
    }

    // ------------------------------------------------------------------------------------
    // Torches

    /// A torch's tick (`ttorch`): the light rising or fading after lighting or putting out,
    /// and burning while lit and off a wall: 1 fuel per `burn_ticks`; its light follows the
    /// fuel, and at fuel 1 it goes out (party.md, Torches).
    pub(crate) fn torch_tick(&mut self, i: usize) {
        let tr = &self.rules.rules().torch;
        // at the player's LIGHT rate (`World::balance`; off: it never burns down)
        let burn_ticks = self.balance.light.period(tr.burn_ticks, tr.burn_ticks);
        let (step, min_fuel) = (tr.fade_per_tick, tr.lit_min_fuel);
        let o = &self.level.objects[i];
        if !o.lit {
            return;
        }
        let mut fuel = o.charges;
        let mut burn = o.burn;
        if let Some(burn_ticks) = burn_ticks.filter(|_| !o.on_wall()) {
            if burn == 0 {
                burn = burn_ticks.max(1);
            }
            burn -= 1;
            if burn == 0 {
                fuel = (fuel - 1).max(1);
            }
        }
        let target = tr.intensity.get(fuel).clamp(0, 255);
        let o = &mut self.level.objects[i];
        o.burn = burn;
        o.charges = fuel;
        let g = o.glow.get_or_insert(crate::light::Glow {
            intensity: target as u8,
            mark: 0,
        });
        let mut now = g.intensity as i32;
        match o.fade {
            1 => {
                now = (now + step).min(target);
                if now >= target {
                    o.fade = 0;
                }
            }
            -1 => {
                now -= step;
                if now <= 0 {
                    now = 0;
                    o.lit = false;
                    o.fade = 0;
                }
            }
            _ => now = target,
        }
        g.intensity = now.clamp(0, 255) as u8;
        if fuel < min_fuel {
            o.lit = false;
            o.fade = 0;
        }
        if !o.lit {
            o.frame = torch_frame(o);
        }
    }

    // ------------------------------------------------------------------------------------
    // Use requests (interaction.md, Wall-mounted inputs; Altars and fountains)

    /// The use queue (`$2D70`), after the object loop: each request reaches its target,
    /// which reacts on its next tick. A request without an item pulls a lever or brick.
    pub(crate) fn drain_uses(&mut self) {
        for (t, item) in std::mem::take(&mut self.uses) {
            let Some(o) = self.level.objects.get_mut(t).filter(|o| !o.gone) else {
                continue;
            };
            if o.beh.uses.is_some() {
                o.request = Some(item);
            } else if item.is_none() && o.beh.operable() {
                o.change_requested = true;
            }
        }
    }

    /// A use request reaches object `i` on its tick: a lock takes a key of its code (the
    /// key is consumed; on for ever), a slot a coin its counters still want (consumed; on
    /// when all are paid), a fountain fills an empty flask, an altar spends a charge on the
    /// item. Anything else is refused and kept.
    pub(crate) fn use_tick(&mut self, i: usize) {
        let Some(item) = self.level.objects[i].request.take() else {
            return;
        };
        let Some(uses) = self.level.objects[i].beh.uses else {
            return;
        };
        let Some(it) = item.filter(|&k| {
            self.level
                .objects
                .get(k)
                .is_some_and(|o| !o.gone && o.beh.item.is_some())
        }) else {
            return;
        };
        let kind = self.level.objects[it].item_kind();
        match uses {
            UseOn::Key => {
                // an open lock skips the request: the key is kept (`tlock+$C2`, `btst #4`)
                let (code, open) = (self.level.objects[i].code, self.level.objects[i].on);
                if !open && kind == Some(ItemKind::Key) && self.level.objects[it].code == code {
                    self.consume_item(it);
                    self.level.objects[i].on = true;
                    self.object_sound(i);
                    if code == self.rules.rules().items.ending_key_code {
                        self.won = true;
                    }
                }
            }
            UseOn::Coins => {
                let f = self.level.objects[it].frame as usize;
                let lock = &mut self.level.objects[i];
                if kind == Some(ItemKind::Coin) && f < 3 && lock.coins[f] > 0 {
                    lock.coins[f] -= 1;
                    if lock.coins.iter().all(|&c| c == 0) {
                        lock.on = true;
                    }
                    self.consume_item(it);
                    self.object_sound(i);
                }
            }
            UseOn::Water => {
                let o = &mut self.level.objects[it];
                let full = self
                    .rules
                    .rules()
                    .potions
                    .frames
                    .iter()
                    .position(|s| s == "water")
                    .unwrap_or(1) as u16;
                if kind == Some(ItemKind::Flask) && o.frame == 0 {
                    o.frame = full;
                }
            }
            UseOn::Refill => {
                // `fountain+$FC`–`+$108`: a flask (type 30) at frame 0 becomes frame 1
                let o = &mut self.level.objects[it];
                if kind == Some(ItemKind::Flask) && o.frame == 0 {
                    o.frame = 1;
                }
            }
            UseOn::Altar => self.altar(i, it),
            UseOn::Recharge => self.recharge(i, it),
        }
    }

    /// An altar's use (`altar`, interaction.md): bones revive their member; a book's spent
    /// pages are recharged, a charge each; an item with nothing to restore is ignored at no
    /// cost (D-O14: retail spends the charge on a full item, and on a book's full pages);
    /// anything else is restored to its maximum. Spent, it goes dark and ignores every use.
    /// Without
    /// `Rules::items.altar_restores` (Shadoworlds' regenesis machine) it takes only bones,
    /// ignoring anything else at no cost.
    fn altar(&mut self, i: usize, it: usize) {
        if self.level.objects[i].charges <= 0 {
            return;
        }
        let item: Item = self.level.objects[it].beh.item.unwrap_or_default();
        if item.kind != ItemKind::Bones && !self.rules.rules().items.altar_restores {
            return;
        }
        match item.kind {
            ItemKind::Bones => {
                self.revive(it);
                self.level.objects[i].charges -= 1;
            }
            ItemKind::Book => {
                for c in self.level.objects[it]
                    .contents
                    .clone()
                    .into_iter()
                    .flatten()
                {
                    if self.level.objects[i].charges <= 0 {
                        break;
                    }
                    // every spent page, a charge each; a full one costs nothing (D-O14;
                    // retail: "every non-empty page recharged", full or not)
                    let p = &mut self.level.objects[c];
                    if p.charges >= p.max_charges {
                        continue;
                    }
                    p.charges = p.max_charges;
                    self.level.objects[i].charges -= 1;
                }
            }
            _ if item.no_condition => return,
            // nothing to restore: no cost (D-O14)
            _ if self.level.objects[it].charges >= self.level.objects[it].max_charges => return,
            _ => {
                let o = &mut self.level.objects[it];
                o.charges = o.max_charges;
                self.level.objects[i].charges -= 1;
            }
        }
        let a = &mut self.level.objects[i];
        if a.charges <= 0 {
            a.frame = (a.frame & !3) | 3;
            a.lit = false;
        }
    }

    /// An item is used up (`object_consume` `$2EF4`, `api_9e`): out of any slot or container
    /// that held it, its record freed (kept in place as `gone`, so events aimed at it are
    /// skipped: D-G1).
    pub(crate) fn consume_item(&mut self, i: usize) {
        // with FIXED INVENTORY ORDER a hand item used up is spent: the hand moves on to the
        // next item (`ring_evict`), where it stood read before it is cleared
        let spent: Option<(usize, usize)> = self
            .fixed_ring
            .then(|| {
                (0..self.party.len())
                    .find(|&m| {
                        self.party[m].level == self.level.index
                            && self.party[m].slots[HAND] == Some(i)
                    })
                    .map(|m| (m, self.ring_index(m)))
            })
            .flatten();
        // slots index their member's own level: only members here can hold object i
        let here = self.level.index;
        for mb in self.party.iter_mut().filter(|mb| mb.level == here) {
            for s in mb.slots.iter_mut() {
                if *s == Some(i) {
                    *s = None;
                }
            }
            mb.pocket.retain(|&p| p != i);
        }
        let holders: Vec<usize> = (0..self.level.objects.len())
            .filter(|&c| self.level.objects[c].contents.contains(&Some(i)))
            .collect();
        for c in holders {
            let o = &mut self.level.objects[c];
            if let Some(k) = o.contents.iter().position(|&b| b == Some(i)) {
                set_box(o, k, None);
            }
            self.settle_page(c);
        }
        if let Some(o) = self.level.objects.get_mut(i) {
            o.gone = true;
            o.hidden = true;
            o.carried = false;
            o.contents.clear();
        }
        if let Some((m, at)) = spent {
            self.ring_evict(m, at);
        }
    }

    // ------------------------------------------------------------------------------------
    // Carrying

    /// Carry sync (`$10A5E`): every item a member on this level carries, and the contents
    /// of every container, take their carrier's position.
    pub(crate) fn carry_sync(&mut self) {
        let here = self.level.index;
        for mb in &self.party {
            if mb.level != here {
                continue;
            }
            for &i in mb.slots.iter().flatten().chain(&mb.pocket) {
                place_at(&mut self.level, i, mb.body.x, mb.body.y, 0);
            }
        }
        for i in 0..self.level.objects.len() {
            let o = &self.level.objects[i];
            if o.contents.iter().any(Option::is_some) && !o.gone {
                let (x, y) = (o.x, o.y);
                place_at(&mut self.level, i, x, y, 0);
            }
        }
    }

    /// Member `m`'s items take its position, on whichever level it is (after a move).
    pub(crate) fn sync_member_items(&mut self, m: usize) {
        let mb = &self.party[m];
        let (l, x, y, slots) = (mb.level, mb.body.x, mb.body.y, mb.slots);
        let pocket = mb.pocket.clone();
        let lvl = self.level_mut(l);
        for i in slots.into_iter().flatten().chain(pocket) {
            place_at(lvl, i, x, y, 0);
        }
    }

    /// Member `m`'s items go with it from level `from` to level `to` (party.md, Levels).
    pub(crate) fn carry_to_level(&mut self, m: usize, from: usize, to: usize) {
        if from == to {
            return;
        }
        for s in 0..SLOTS {
            if let Some(i) = self.party[m].slots[s] {
                self.party[m].slots[s] = self.transfer(i, from, to);
            }
        }
        let pocket = std::mem::take(&mut self.party[m].pocket);
        self.party[m].pocket = pocket
            .into_iter()
            .filter_map(|i| self.transfer(i, from, to))
            .collect();
    }

    /// Everything in member `m`'s pocket out of it (CHEST STORAGE, whose purse and keyring
    /// it is, turned off): into free pack slots, and what doesn't fit dropped at its feet; a member on
    /// another level keeps what doesn't fit until it is here and this is called again.
    /// Whether anything moved.
    pub fn empty_pocket(&mut self, m: usize) -> bool {
        let Some(mb) = self.party.get(m) else {
            return false;
        };
        if mb.pocket.is_empty() {
            return false;
        }
        let here = mb.level == self.level.index && self.can_act(m);
        let mut moved = false;
        let mut keep = Vec::new();
        for i in std::mem::take(&mut self.party[m].pocket) {
            let free = (1..RING).find(|&s| self.party[m].slots[s].is_none());
            if let Some(s) = free {
                self.party[m].slots[s] = Some(i);
                moved = true;
            } else if here {
                let b = &self.party[m].body;
                let (x, y) = nudge(&self.level, &self.level.objects[i], b.x, b.y, b.facing);
                self.lay_down(i, x, y);
                moved = true;
            } else {
                keep.push(i);
            }
        }
        self.party[m].pocket = keep;
        moved
    }

    /// Move object `i` from level `from` to level `to`, its contents with it: its old record
    /// stays behind as `gone`; bones take their dead member along. Its new index.
    pub(crate) fn transfer(&mut self, i: usize, from: usize, to: usize) -> Option<usize> {
        if from == to {
            return Some(i);
        }
        let src = self.level_mut(from);
        let o = src.objects.get_mut(i).filter(|o| !o.gone)?;
        let mut copy = o.clone();
        o.gone = true;
        o.hidden = true;
        let contents = std::mem::take(&mut copy.contents);
        copy.contents = contents
            .into_iter()
            .map(|c| c.and_then(|c| self.transfer(c, from, to)))
            .collect();
        if let Some(d) = copy.bones_of
            && let Some(mb) = self.party.get_mut(d)
        {
            mb.level = to;
        }
        Some(self.level_mut(to).adopt(copy))
    }

    /// The dead member's inventory laid out in its cell (`$1004C`): x low bytes 0x60..0xC0,
    /// y 0x40..0xA0, row by row by slot.
    pub(crate) fn spill_inventory(&mut self, m: usize) {
        let p = &self.rules.rules().party;
        let ([x0, x1], [y0, y1], st) = (p.death_layout_x, p.death_layout_y, p.death_layout_step);
        let st = st.max(1);
        let cols = ((x1 - x0) / st + 1).max(1);
        let rows = ((y1 - y0) / st + 1).max(1);
        let b = &self.party[m].body;
        let (cx, cy) = (b.x & !(CELL - 1), b.y & !(CELL - 1));
        for s in 0..SLOTS {
            let Some(i) = self.party[m].slots[s].take() else {
                continue;
            };
            let k = s as i32;
            let (x, y) = (
                cx + x0 + (k % cols) * st,
                cy + y0 + ((k / cols) % rows) * st,
            );
            self.lay_down(i, x, y);
        }
        // the purse and keyring after the slots, in the same rows
        for (n, i) in std::mem::take(&mut self.party[m].pocket)
            .into_iter()
            .enumerate()
        {
            let k = (SLOTS + n) as i32;
            let (x, y) = (
                cx + x0 + (k % cols) * st,
                cy + y0 + ((k / cols) % rows) * st,
            );
            self.lay_down(i, x, y);
        }
    }

    /// A new item of `type_name` straight into member `m`'s slot `slot` (the wizard's kit),
    /// on the member's level, at its position. Its index, or None if the type is unknown,
    /// not an item, or the slot is taken.
    pub fn give_new_item(
        &mut self,
        m: usize,
        type_name: &str,
        slot: usize,
        params: serde_json::Value,
    ) -> Option<usize> {
        let def = self.data.types.get(type_name)?;
        def.behaviour.item?;
        let mb = self.party.get(m)?;
        if slot >= SLOTS || mb.slots[slot].is_some() || mb.level != self.level.index {
            return None;
        }
        if slot == ARMOUR_SLOT && !self.has_armour_slot() {
            return None;
        }
        let (x, y) = (mb.body.x, mb.body.y);
        let frame = params.get("frame").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
        let i = self.place(type_name, x, y, params);
        let o = &mut self.level.objects[i];
        o.carried = true;
        o.frame = frame;
        if o.item_kind() == Some(ItemKind::Torch) {
            o.frame = torch_frame(o);
        }
        self.party[m].slots[slot] = Some(i);
        Some(i)
    }
}

/// An item's weight with what it holds; bones ×`mul` (`$E178`).
fn item_weight(lvl: &Level, i: usize, mul: i32, depth: u32) -> i32 {
    let Some(o) = lvl.objects.get(i).filter(|o| !o.gone) else {
        return 0;
    };
    let own = o.weight as i32
        * if o.item_kind() == Some(ItemKind::Bones) {
            mul
        } else {
            1
        };
    if depth > 8 {
        return own;
    }
    own + o
        .contents
        .iter()
        .flatten()
        .map(|&c| item_weight(lvl, c, mul, depth + 1))
        .sum::<i32>()
}

/// Put `i` (or nothing) into box `k` of container `o`, keeping the other boxes where they
/// are; trailing empty boxes are trimmed.
fn set_box(o: &mut Object, k: usize, i: Option<usize>) {
    if o.contents.len() <= k {
        o.contents.resize(k + 1, None);
    }
    o.contents[k] = i;
    while o.contents.last() == Some(&None) {
        o.contents.pop();
    }
}

/// Put object `i` and everything it holds at (x, y).
fn place_at(lvl: &mut Level, i: usize, x: i32, y: i32, depth: u32) {
    let Some(o) = lvl.objects.get_mut(i) else {
        return;
    };
    o.x = x;
    o.y = y;
    if depth > 8 {
        return;
    }
    for c in o.contents.clone().into_iter().flatten() {
        place_at(lvl, c, x, y, depth + 1);
    }
}

/// `drop_nudge` (`$9860`): (x, y) snapped to 1/8 cell, then moved 0x20 off any wall a thin
/// probe finds north, east, south and west of the item's box (swapped by `facing`).
pub(crate) fn nudge(lvl: &Level, item: &Object, x: i32, y: i32, facing: u8) -> (i32, i32) {
    let (hx, hy) = if facing & 2 != 0 {
        (item.extent.1, item.extent.0)
    } else {
        item.extent
    };
    let (mut x, mut y) = (snap(x), snap(y));
    if !collision::wall_free(lvl, x, y - 0x20, 2, hy) {
        y += 0x20;
    }
    if !collision::wall_free(lvl, x + 0x20, y, hx, 2) {
        x -= 0x20;
    }
    if !collision::wall_free(lvl, x, y + 0x20, 2, hy) {
        y -= 0x20;
    }
    if !collision::wall_free(lvl, x - 0x20, y, hx, 2) {
        x += 0x20;
    }
    (x, y)
}
