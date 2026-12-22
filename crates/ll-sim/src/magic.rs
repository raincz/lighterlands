//! Magic (docs/magic.md): casting from scrolls and books, the spells, their effect objects,
//! the area effects' callbacks, and the members' spell light. The numbers come from the game's
//! rules (`Rules::magic`); a game whose rules say `available = false` (Shadoworlds) casts
//! nothing.
//!
//! **Casting.** Only a scroll or a book in the hand casts (`World::order_cast`, the click
//! `$AD80-$AE2A`): the clicked cell must be visible from the caster (`visibility_flood`
//! `$C3A4`, `World::visible_cells`); a book casts its current page, and a click on a page that
//! can't be cast (spent or above the caster's magic level) only turns the page. Then
//! command 8 (`cmd_cast` `$137C2`): the velocity toward the point (`vec_toward`, `$40`; the
//! caster's own spot flies south), and the cast script at tick period 2, one step every 3rd
//! game tick. At its release (event 1, `$13F8C`) an empty hand casts nothing; a book in the
//! hand turns a page; the spell's handler runs (`$13FE8`). A spell that works spends the
//! scroll (power 1) and gives magic XP of its power + 20. A target spell without a party
//! member as its target costs nothing.
//!
//! **Effect objects** (types with the `spell_effect` component) tick at retail's object rate
//! (`+0x10`/`+0x11`: a countdown reloaded from a period): fireballs and waterballs fly in
//! `crate::combat`; freeze balls, mines, lightning, poison clouds, UNLOCK and UNDEAD bolts here.
//!
//! Departures (docs/deviations.md): a cast for a busy member waits (D-C5); the release casts
//! only the scroll the order named, still in the hand and not spent (D-S5); the area effect
//! hits only this level (D-S1); MULTI balls always fly (no object limit, D-M9, so D-S3 can't
//! arise); each boost and light timer runs on its own (D-S4); UNLOCK's side test reads the
//! target (D-S6); the UNDEAD bolt heals a creature up to its starting HP (D-S7); a poison
//! cloud never heals (D-T7); LIGHT's tables are clamped at level 17 (D-T1); a HEAL during the
//! death animation cancels the death (D-F4); a book's slots stay put and its page skips the empty
//! ones, and an empty book does nothing (D-S8).

use crate::behaviour::{Effect, ItemKind, UseOn};
use crate::collision::{self, Avoids, Blocker, Mover};
use crate::combat::{Area, Flight, missile_facing, vec_toward, volley_spread};
use crate::items::{Act, HAND};
use crate::light::Glow;
use crate::monster::dir4;
use crate::party::snap;
use crate::rules::rand_range;
use crate::sheet::{Life, Stat};
use crate::sound::Sound;
use crate::world::{Object, World};

/// What is under the cursor for a cast (`ui_pick_target_object` `$B284`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CastTarget {
    /// A party member (retail objects 0–3).
    Member(usize),
    /// An object of the current level: a creature, or an altar, fountain, lock or slot.
    Object(usize),
}

/// What a cast click did (`World::order_cast`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastClick {
    /// The cast is ordered: now, or once the member is free (D-C5).
    Ordered,
    /// The book's current page can't be cast (spent, or above the caster's magic level):
    /// the page was turned instead.
    PageTurned,
    /// The cursor was on an altar: the spell item is used on it (command 4).
    Altar,
    /// Nothing happened: no spell item in the hand, a spent or unreadable scroll, an empty
    /// book, a cell the caster can't see, a game without magic, or a member that can't act.
    Refused,
}

/// What a cast click comes to (`World::cast_plan`).
enum Plan {
    Refused,
    /// Use the item on this altar.
    Altar(usize),
    /// Turn this book's page.
    TurnPage(usize),
    /// Cast this scroll.
    Cast(usize),
}

/// Command 8's fields: the scroll cast, the clicked floor point and the object under the
/// cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CastOrder {
    /// The scroll, an object of the caster's level (a page of a book in the hand, or the hand
    /// item itself).
    pub scroll: usize,
    pub point: (i32, i32),
    pub target: Option<CastTarget>,
    /// What it is cast from (`items::With`): the hand item (retail), or a scroll or book
    /// carried elsewhere (the use straight from the cursor).
    #[serde(default)]
    pub from: crate::items::With,
}

/// A cast under way (ctrl's casting bits: the stored target, scroll and velocity).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cast {
    pub order: CastOrder,
    /// The spell (retail id, the scroll's `spell`).
    pub spell: usize,
    /// The spell's velocity (ctrl `+0x66`/`+0x68`).
    pub v: (i32, i32),
    /// Game ticks since the command was taken: the script steps at 0, 3, 6…, the release
    /// and the end come at the cast script's ticks.
    pub t: u32,
}

/// A member's LIGHT (ctrl `+0x6C` and the light bits of `+0x2A`): it rises to its intensity,
/// holds it for its duration, then fades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpellLight {
    /// The light now (`$1418A` once risen).
    pub intensity: i32,
    /// The intensity it rises to.
    pub full: i32,
    /// Retail ticks of full light still to run (counted once the rise is over), run down at
    /// the player's LIGHT rate (`World::balance`, `World::light_tick`).
    pub hold: u32,
    pub fading: bool,
    /// The LIGHT rate's remainder towards the next tick of `hold` (in torch burn steps).
    #[serde(default)]
    pub carry: u32,
    /// Paused by DOUSE LIGHT (D-C40): the light fades to nothing and the hold stands still
    /// until the member relights it (`World::douse`) or a recast does.
    #[serde(default)]
    pub paused: bool,
}

/// A spell effect object's own state (its record's `+0x10`/`+0x11` rate, power `+0x1E`,
/// velocity, a poison cloud's flight `+0x12` and decay `+0x25`). Fireballs and waterballs fly
/// as `Object::flight` instead (`crate::combat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpellObj {
    pub power: i32,
    pub vx: i32,
    pub vy: i32,
    /// The object tick rate: it ticks when `countdown` is 0, which then reloads from
    /// `period` (`$FAB4-$FAC0`).
    pub period: u8,
    pub countdown: u8,
    /// A poison cloud: object ticks of flight left; below 0 it dissipates.
    pub fly: i32,
    /// A poison cloud's decay per tick.
    pub decay: i32,
    /// Hit something: bursting.
    pub burst: bool,
}

/// A fireball's light while bursting, by burst step (`tfireb+$DE`), then out.
const FIREBALL_BURST_LIGHT: [u8; 5] = [0x80, 0x40, 0x30, 0x20, 0x10];
/// The UNDEAD bolt's light by frame while bursting (`tnonmat+$1B8`; 0 out, the 2 at frame 10
/// a dim one-cell mark).
const UNDEAD_BURST_LIGHT: [u8; 12] = [0, 8, 8, 8, 8, 8, 8, 0, 0, 0, 2, 0];
/// Lightning's light by frame (`tlightin+$114`, after the increment): 0 a one-cell bright
/// mark, 0xFF out.
const LIGHTNING_LIGHT: [u8; 14] = [
    0x1C, 0x28, 0x28, 0x28, 0x20, 0x18, 0x10, 0x08, 0x08, 0, 0, 0xFF, 0xFF, 0xFF,
];
/// The lightning strikes on its 3rd object tick and is removed at frame 13.
const LIGHTNING_STRIKE: u16 = 3;
const LIGHTNING_END: u16 = 13;
/// A mine arms through frames 0–3, bursts at 4 and is removed at 15 (`mine+$BC`).
const MINE_ARMED: u16 = 3;
const MINE_BURST: u16 = 4;
const MINE_END: u16 = 15;
/// Its trigger box (`$9B2A`: the other's box + `$40`).
const MINE_BOX: i32 = 0x40;
/// The freeze ball's frames: 0–3 in flight, 4–6 bursting, removed at 7. Its box is the
/// module's (`$40`): the `$20` that `freeze+$BA` loads into d2/d3 is overwritten by api `$FE`
/// (`box_check_obj` `$992C` reads the mover's module `+0x1E`/`+0x20`).
const FREEZE_BURST: u16 = 4;
const FREEZE_END: u16 = 7;
/// The UNLOCK bolt's wall and target box (`tunlock+$84`), its burst frames 1–6, removed at 7.
const UNLOCK_BOX: i32 = 0x20;
const UNLOCK_END: u16 = 7;
/// The UNDEAD bolt: frames 0/1 in flight, 2–11 bursting, removed at 12.
const UNDEAD_BURST: u16 = 2;
const UNDEAD_END: u16 = 12;
/// A poison cloud's wall box in flight (`tpcloud+$64`) and its dissipation frames.
const CLOUD_BOX: i32 = 0x40;
/// The dissipation frames by `!fly − 1` (`tpcloud+$BC`: `00 01 00 03`).
const CLOUD_FADE_FRAMES: [u16; 4] = [0, 1, 0, 3];
/// Spawn rates (`+0x10`): period and countdown.
const RATE_EVERY_TICK: (u8, u8) = (0, 0);
const RATE_FREEZE: (u8, u8) = (1, 1);
const RATE_MINE: (u8, u8) = (4, 0);
const RATE_LIGHTNING: (u8, u8) = (1, 1);
const RATE_CLOUD: (u8, u8) = (2, 2);

impl Object {
    /// The spell a scroll holds (record `+0x29`), if it is one.
    pub fn spell(&self) -> Option<usize> {
        (self.item_kind() == Some(ItemKind::Scroll))
            .then(|| self.params.get("spell")?.as_u64())
            .flatten()
            .map(|s| s as usize)
    }

    /// A spent scroll: power 1 (a cast sets it; magic.md, Summary).
    pub fn spent(&self) -> bool {
        self.charges <= 1
    }
}

/// `octlen`: max + min/4.
fn octlen(dx: i32, dy: i32) -> i32 {
    let (a, b) = (dx.abs(), dy.abs());
    a.max(b) + a.min(b) / 4
}

/// How far (cells, on both axes) a click reaches with a clear line of sight: twice retail's
/// visible cells' 6 (the user, 2026-12-20; D-C37).
pub const CLICK_RANGE: i32 = 12;

impl World {
    // ------------------------------------------------------------------------------------
    // Queries for the front end

    /// The cells visible from member `m`'s cell (`visibility_flood` `$C3A4`; party.md,
    /// Visibility): the clicks retail accepts. Empty if the member isn't on the current level.
    pub fn visible_cells(&self, m: usize) -> Vec<(i32, i32)> {
        match self.party.get(m) {
            Some(mb) if mb.level == self.level.index => {
                crate::light::visible_cells(&self.level, mb.body.cell())
            }
            _ => Vec::new(),
        }
    }

    /// The cells member `m`'s clicks take (D-C37): retail's visible cells (`visible_cells`),
    /// and every cell within `CLICK_RANGE` (both axes) with a clear line of sight from the
    /// member's cell (`light::line_of_sight`, walls cutting it). Retail's 6 cells were its
    /// whole screen; our view shows more. Empty if the member isn't on the current level.
    pub fn clickable_cells(&self, m: usize) -> Vec<(i32, i32)> {
        let mut cells = self.visible_cells(m);
        let Some(mb) = self.party.get(m).filter(|mb| mb.level == self.level.index) else {
            return cells;
        };
        let from = mb.body.cell();
        let r = CLICK_RANGE;
        for y in from.1 - r..=from.1 + r {
            for x in from.0 - r..=from.0 + r {
                let c = (x, y);
                if self.level.tile(x, y).is_some()
                    && !cells.contains(&c)
                    && crate::light::line_of_sight(&self.level, from, c, 0).is_some()
                {
                    cells.push(c);
                }
            }
        }
        cells
    }

    /// Is the floor point (x, y) in a cell member `m`'s clicks take (`clickable_cells`)?
    pub fn point_visible(&self, m: usize, x: i32, y: i32) -> bool {
        let c = (x.div_euclid(crate::CELL), y.div_euclid(crate::CELL));
        self.clickable_cells(m).contains(&c)
    }

    /// What a cast click at (x, y) has under the cursor (`ui_pick_target_object` `$B284` with
    /// a spell item in the hand): scanning from the highest object down, the first creature,
    /// or altar, fountain, lock or slot, then party member (retail objects 0–3), on this level
    /// and within `max + min/4 ≤ $80` of the point. Dead members (bones) aren't members to it;
    /// dying ones are.
    pub fn cast_target_at(&self, x: i32, y: i32) -> Option<CastTarget> {
        let near = |o: &Object| octlen(o.x - x, o.y - y) <= 0x80;
        let objects = &self.level.objects;
        if let Some(j) = (0..objects.len()).rev().find(|&j| {
            let o = &objects[j];
            !o.hidden
                && !o.gone
                && !o.carried
                && (o.beh.sentient || o.beh.uses.is_some())
                && near(o)
        }) {
            return Some(CastTarget::Object(j));
        }
        (0..self.party.len())
            .rev()
            .find(|&m| {
                let mb = &self.party[m];
                mb.level == self.level.index
                    && !mb.body.hidden
                    && mb.life != Life::Dead
                    && near(&mb.body)
            })
            .map(CastTarget::Member)
    }

    /// The page a book shows (`+0x12`): the scroll in its current slot, if any (none only
    /// for an empty book: the page skips empty slots, D-S8).
    pub fn book_page(&self, book: usize) -> Option<usize> {
        let o = self.level.objects.get(book)?;
        self.content(book, o.page as usize)
    }

    /// Turn book `book`'s page: the next of its six slots that holds a scroll, wrapping
    /// (retail rotates the slots, `+12 <- +18 <- … <- old +12`, and turns onto empty ones
    /// too; D-S8). A book with one page stays on it; an empty one doesn't turn.
    pub fn turn_page(&mut self, book: usize) {
        self.next_page(book, 1);
    }

    /// A book whose current slot is empty (its scroll taken out) turns to its next page
    /// (D-S8); an empty book keeps its slot. Run after every change to a container.
    pub(crate) fn settle_page(&mut self, book: usize) {
        if self.book_page(book).is_none() {
            self.next_page(book, 0);
        }
    }

    /// Book `book`'s page to the first slot holding a scroll, `from` slots after the
    /// current one onward (wrapping).
    fn next_page(&mut self, book: usize, from: usize) {
        let n = self.rules.rules().items.container_slots.max(1);
        let Some(o) = self.level.objects.get(book) else {
            return;
        };
        if o.item_kind() != Some(ItemKind::Book) {
            return;
        }
        let page = o.page as usize;
        let next = (from..from + n)
            .map(|d| (page + d) % n)
            .find(|&k| self.content(book, k).is_some());
        if let Some(k) = next {
            self.level.objects[book].page = k as u8;
        }
    }

    /// The scroll a cast click by member `m` would cast (the hand scroll, or its book's
    /// current page) and whether it can be cast now: not spent, and within the member's magic
    /// level. None without a spell item in the hand, or a book on an empty page.
    pub fn hand_spell(&self, m: usize) -> Option<(usize, bool)> {
        let hand = self.slot(m, HAND)?;
        let scroll = match self.level.objects.get(hand)?.item_kind()? {
            ItemKind::Book => self.book_page(hand)?,
            ItemKind::Scroll => hand,
            _ => return None,
        };
        Some((scroll, self.castable(m, scroll)))
    }

    /// Scroll `s` can be cast by member `m`: a scroll with a spell of the rules, not spent,
    /// and the member's magic level reaches the spell's (`$13E2C`).
    fn castable(&self, m: usize, s: usize) -> bool {
        let magic = &self.rules.rules().magic;
        let Some(o) = self.level.objects.get(s).filter(|o| !o.gone) else {
            return false;
        };
        let level = self.party.get(m).map_or(0, |mb| mb.sheet.magic_level);
        o.spell()
            .and_then(|id| magic.spells.get(id))
            .is_some_and(|sp| !o.spent() && sp.min_level <= level)
    }

    /// Is member `m` casting?
    pub fn casting(&self, m: usize) -> bool {
        self.party.get(m).is_some_and(|mb| mb.cast.is_some())
    }

    // ------------------------------------------------------------------------------------
    // The click

    /// Member `m` (the leader) clicks the floor point (x, y) with a scroll or book in its hand
    /// (magic.md, The click; cursor mode 6): `target` is what is under the cursor
    /// (`cast_target_at`). An altar there gets the item used on it (command 4). Otherwise the
    /// point's cell must be visible from the member; then a book's unusable page is turned,
    /// and a castable scroll or page is ordered cast (command 8).
    pub fn order_cast(
        &mut self,
        m: usize,
        x: i32,
        y: i32,
        target: Option<CastTarget>,
    ) -> CastClick {
        self.order_cast_with(m, x, y, target, None)
    }

    /// `order_cast` with the scroll or book `from` names (`items::With`: the hand's, or one
    /// carried elsewhere).
    pub fn order_cast_with(
        &mut self,
        m: usize,
        x: i32,
        y: i32,
        target: Option<CastTarget>,
        from: crate::items::With,
    ) -> CastClick {
        let Some(hand) = self.act_item(m, from) else {
            return CastClick::Refused;
        };
        match self.cast_plan(m, hand, x, y, target) {
            Plan::Refused => CastClick::Refused,
            Plan::Altar(i) => {
                if self.order_use_with(m, i, from) {
                    CastClick::Altar
                } else {
                    CastClick::Refused
                }
            }
            Plan::TurnPage(book) => {
                self.turn_page(book);
                CastClick::PageTurned
            }
            Plan::Cast(scroll) => {
                let order = CastOrder {
                    scroll,
                    point: (x, y),
                    target,
                    from,
                };
                if self.order(m, Act::Cast(order)) {
                    CastClick::Ordered
                } else {
                    CastClick::Refused
                }
            }
        }
    }

    /// What `order_cast` would do now, without doing it (the front end's pointer): with
    /// `item` in member `m`'s hand (the hand item, or the item on the cursor that a click puts
    /// there first). `Ordered` means the click passes the click's checks.
    pub fn cast_click(
        &self,
        m: usize,
        item: usize,
        x: i32,
        y: i32,
        target: Option<CastTarget>,
    ) -> CastClick {
        match self.cast_plan(m, item, x, y, target) {
            Plan::Refused => CastClick::Refused,
            Plan::Altar(_) => CastClick::Altar,
            Plan::TurnPage(_) => CastClick::PageTurned,
            Plan::Cast(_) => CastClick::Ordered,
        }
    }

    /// The click's checks (`$AD80-$AE2A`) with `hand` in member `m`'s hand.
    fn cast_plan(&self, m: usize, hand: usize, x: i32, y: i32, target: Option<CastTarget>) -> Plan {
        if !self.rules.rules().magic.available || !self.can_act(m) {
            return Plan::Refused;
        }
        let kind = self.level.objects.get(hand).and_then(|o| o.item_kind());
        if !matches!(kind, Some(ItemKind::Book | ItemKind::Scroll)) {
            return Plan::Refused;
        }
        // retail takes only a click on a visible cell, ours one in line of sight within
        // `CLICK_RANGE` (D-C37); a spell that flies needs only a direction, so it takes any
        // point (D-C31)
        let visible = self.point_visible(m, x, y);
        if let Some(CastTarget::Object(i)) = target
            && self.level.objects.get(i).and_then(|o| o.beh.uses) == Some(UseOn::Altar)
        {
            return if visible {
                Plan::Altar(i)
            } else {
                Plan::Refused
            };
        }
        let plan = if kind == Some(ItemKind::Book) {
            match self.book_page(hand) {
                Some(s) if self.castable(m, s) => Plan::Cast(s),
                Some(_) => Plan::TurnPage(hand),
                // an empty book does nothing (D-S8)
                None => Plan::Refused,
            }
        } else if self.castable(m, hand) {
            Plan::Cast(hand)
        } else {
            Plan::Refused
        };
        match plan {
            Plan::Cast(s) if !visible && self.spell_effect_of(s).is_none_or(|e| !e.flies()) => {
                Plan::Refused
            }
            Plan::TurnPage(_) if !visible => Plan::Refused,
            p => p,
        }
    }

    /// The effect of the spell on scroll `s`.
    pub fn spell_effect_of(&self, s: usize) -> Option<Effect> {
        let spell = self.level.objects.get(s)?.spell()?;
        Some(self.rules.rules().magic.spells.get(spell)?.effect)
    }

    /// The flying spell a cast click with `item` in member `m`'s hand would cast now
    /// (`cast_plan`'s cast, a spell that flies: `Effect::flies`), for the aiming line.
    pub fn flying_spell(&self, m: usize, item: usize) -> Option<Effect> {
        let kind = self.level.objects.get(item)?.item_kind()?;
        let s = match kind {
            ItemKind::Book => self.book_page(item)?,
            ItemKind::Scroll => item,
            _ => return None,
        };
        if !self.rules.rules().magic.available || !self.can_act(m) || !self.castable(m, s) {
            return None;
        }
        self.spell_effect_of(s).filter(|e| e.flies())
    }

    /// Every scroll member `m` carries, loose or in a carried book or chest, back to its full
    /// power: a wizard power for testing (design.md, Wizard mode), not retail. The number of
    /// scrolls recharged.
    pub fn recharge_scrolls(&mut self, m: usize) -> usize {
        let Some(mb) = self.party.get(m).filter(|mb| mb.level == self.level.index) else {
            return 0;
        };
        let mut items: Vec<usize> = mb.slots.iter().flatten().copied().collect();
        let inside: Vec<usize> = items.iter().flat_map(|&i| self.contents(i)).collect();
        items.extend(inside);
        let mut n = 0;
        for i in items {
            let o = &mut self.level.objects[i];
            if o.item_kind() == Some(ItemKind::Scroll) && o.charges < o.max_charges {
                o.charges = o.max_charges;
                n += 1;
            }
        }
        n
    }

    /// Command 8 is taken (`cmd_cast` `$137C2`): the velocity toward the point, the cast
    /// script started (at its directional entry for script `$0D`). A waiting cast whose
    /// scroll was spent or left the hand meanwhile is dropped.
    pub(crate) fn start_cast(&mut self, m: usize, order: CastOrder) {
        let hand = self.act_item(m, order.from);
        let in_hand = hand == Some(order.scroll)
            || hand.is_some_and(|h| self.level.objects[h].contents.contains(&Some(order.scroll)));
        if !in_hand || !self.castable(m, order.scroll) {
            return;
        }
        let Some(spell) = self.level.objects[order.scroll].spell() else {
            return;
        };
        let speed = self.rules.rules().magic.cast_speed;
        let Some(script) = self.rules.rules().magic.cast_script(spell).cloned() else {
            return;
        };
        let mb = &mut self.party[m];
        let (x, y) = (mb.body.x, mb.body.y);
        let v = vec_toward(order.point.0 - x, order.point.1 - y, speed);
        mb.attack = None;
        mb.order = None;
        mb.target = None;
        mb.heading = None;
        mb.cast = Some(Cast {
            order,
            spell,
            v,
            t: 0,
        });
        mb.body.anim.script = script.id;
        mb.body.anim.pos = if script.face_cast {
            dir4(v.0, v.1) as u16
        } else {
            0
        };
        mb.body.anim.wait = 0;
    }

    /// Member `m`'s cast this tick (before its orders): the script steps every 3rd tick
    /// (tick period 2); the release is queued for after the object loop; at the end the
    /// member takes its final facing and is free again. True while it casts.
    pub(crate) fn cast_tick(&mut self, m: usize) -> bool {
        let Some(mut c) = self.party[m].cast else {
            return false;
        };
        let Some(script) = self.rules.rules().magic.cast_script(c.spell).cloned() else {
            self.party[m].cast = None;
            return false;
        };
        if c.t.is_multiple_of(3) {
            self.member_script_step(m);
        }
        if c.t == script.release {
            self.released.push(m);
        }
        if c.t >= script.end {
            let mb = &mut self.party[m];
            mb.cast = None;
            mb.body.facing = if script.face_cast {
                dir4(c.v.0, c.v.1)
            } else {
                5
            };
            mb.body.frame = 0;
            mb.body.anim.start(0);
            if let Some(next) = mb.next.take() {
                self.restart_order(m, next);
            }
            return true;
        }
        c.t += 1;
        self.party[m].cast = Some(c);
        true
    }

    // ------------------------------------------------------------------------------------
    // The release

    /// The releases due this tick, after the object loop, so what they make first ticks on
    /// the next tick (a fireball blocked at once bursts the tick after its release: S2).
    pub(crate) fn release_casts(&mut self) {
        for m in std::mem::take(&mut self.released) {
            self.release(m);
        }
    }

    /// The release (`$13F8C`): an empty hand casts nothing; a book in the hand turns a page;
    /// the scroll the order named must still be in the hand and unspent (D-S5); then the
    /// spell's handler. One that works spends the scroll and gives magic XP p + 20.
    fn release(&mut self, m: usize) {
        let Some(c) = self.party.get(m).and_then(|mb| mb.cast) else {
            return;
        };
        if self.party[m].level != self.level.index {
            return;
        }
        let Some(hand) = self.act_item(m, c.order.from) else {
            return;
        };
        let book = self.level.objects[hand].item_kind() == Some(ItemKind::Book);
        if book {
            self.turn_page(hand);
        }
        let s = c.order.scroll;
        let in_hand = hand == s || (book && self.level.objects[hand].contents.contains(&Some(s)));
        let Some(o) = self.level.objects.get(s) else {
            return;
        };
        if !in_hand || o.gone || o.spent() {
            return;
        }
        let p = o.charges;
        if self.spell_effect(m, &c, p) {
            self.level.objects[s].charges = 1;
            let xp = p + self.rules.rules().experience.magic_per_cast;
            let sh = &mut self.party[m].sheet;
            sh.magic_xp = sh.magic_xp.saturating_add(xp);
        }
    }

    /// The spell's handler (`$13FE8[spell]`) for member `m` casting `c` at power `p`. False
    /// when it gives up (no party member as the target spell's target, or no type for the
    /// object): nothing is spent.
    fn spell_effect(&mut self, m: usize, c: &Cast, p: i32) -> bool {
        let r = self.rules.rules();
        let Some(sp) = r.magic.spells.get(c.spell).cloned() else {
            return false;
        };
        let level = self.party[m].sheet.magic_level;
        let damage = self.rules.spell_damage(c.spell, p, level).unwrap_or(0);
        let (x, y) = (self.party[m].body.x, self.party[m].body.y);
        let (vx, vy) = c.v;
        if sp.effect.on_member() {
            let here = self.level.index;
            let Some(CastTarget::Member(k)) = c.order.target else {
                return false;
            };
            if self
                .party
                .get(k)
                .is_none_or(|t| t.life == Life::Dead || t.level != here)
            {
                return false;
            }
            self.member_spell(sp.effect, k, level, p);
            return true;
        }
        let obj = |power: i32, rate: (u8, u8)| SpellObj {
            power,
            vx,
            vy,
            period: rate.0,
            countdown: rate.1,
            fly: 0,
            decay: 0,
            burst: false,
        };
        match sp.effect {
            Effect::Fireball | Effect::Waterball => {
                let flight = Flight {
                    vx,
                    vy,
                    power: damage,
                    shooter: None,
                    wait: 0,
                    ..Flight::default()
                };
                let Some(first) = self.spawn_effect(
                    sp.effect,
                    (x, y),
                    missile_facing(vx, vy),
                    None,
                    Some(flight),
                    m,
                ) else {
                    return false;
                };
                // the MULTIs: two copies of the first ball (its facing too), spread ±8°
                // (`$14900`); there is no object limit (D-M9), so all three fly (D-S3)
                if sp.projectiles > 1 {
                    for (vx, vy) in volley_spread(vx, vy) {
                        let mut ball = self.level.objects[first].clone();
                        ball.flight = Some(Flight { vx, vy, ..flight });
                        self.alloc_object(ball);
                    }
                }
                true
            }
            Effect::Freeze => {
                let power = r.magic.freeze_ticks(level, p);
                self.spawn_effect(
                    sp.effect,
                    (x, y),
                    missile_facing(vx, vy),
                    Some(obj(power, RATE_FREEZE)),
                    None,
                    m,
                )
                .is_some()
            }
            Effect::Mine => {
                let at = (snap(c.order.point.0), snap(c.order.point.1));
                self.spawn_effect(sp.effect, at, 0, Some(obj(damage, RATE_MINE)), None, m)
                    .is_some()
            }
            Effect::Lightning => {
                let Some(i) = self.spawn_effect(
                    sp.effect,
                    c.order.point,
                    0,
                    Some(obj(damage, RATE_LIGHTNING)),
                    None,
                    m,
                ) else {
                    return false;
                };
                let o = &mut self.level.objects[i];
                o.lit = true;
                o.glow = Some(Glow {
                    intensity: 0x10,
                    mark: 0,
                });
                true
            }
            Effect::PoisonCloud => {
                let decay = r.magic.poison_decay.get(level);
                let mut s = obj(p * r.magic.poison_life_mul, RATE_CLOUD);
                s.decay = decay;
                s.fly = octlen(x - c.order.point.0, y - c.order.point.1) >> 6;
                self.spawn_effect(sp.effect, (x, y), 0, Some(s), None, m)
                    .is_some()
            }
            Effect::Unlock => self
                .spawn_effect(
                    sp.effect,
                    (x, y),
                    missile_facing(vx, vy),
                    Some(obj(0, RATE_EVERY_TICK)),
                    None,
                    m,
                )
                .is_some(),
            Effect::UndeadBolt => {
                let Some(i) = self.spawn_effect(
                    sp.effect,
                    (x, y),
                    missile_facing(vx, vy),
                    Some(obj(damage, RATE_EVERY_TICK)),
                    None,
                    m,
                ) else {
                    return false;
                };
                let o = &mut self.level.objects[i];
                o.lit = true;
                o.glow = Some(Glow {
                    intensity: 5,
                    mark: 1,
                });
                true
            }
            // the member spells are handled above
            Effect::Light | Effect::Armour | Effect::Strength | Effect::Heal | Effect::Darkness => {
                false
            }
        }
    }

    /// A new effect object of the type whose `spell_effect` is `effect`, at `at`, cast by
    /// member `by`; its index. None if the game has no such type.
    fn spawn_effect(
        &mut self,
        effect: Effect,
        at: (i32, i32),
        facing: u8,
        spell: Option<SpellObj>,
        flight: Option<Flight>,
        by: usize,
    ) -> Option<usize> {
        let mut names: Vec<&String> = self
            .data
            .types
            .iter()
            .filter(|(_, t)| t.behaviour.spell_effect == Some(effect))
            .map(|(n, _)| n)
            .collect();
        names.sort();
        let name = names.first()?.to_string();
        let def = &self.data.types[&name];
        // a new object starts from its module's values, its weight included (D-O6)
        let mut o = Object {
            beh: def.behaviour,
            weight: def.weight,
            type_name: name.clone(),
            x: at.0,
            y: at.1,
            facing,
            spell,
            flight,
            by: Some(by),
            ..Object::blank()
        };
        if effect == Effect::Fireball {
            // in flight it marks its cell bright (`projectile_launch` `$140B2`, `$B7B8`)
            o.lit = true;
            o.glow = Some(Glow {
                intensity: 5,
                mark: 2,
            });
        }
        if let Some(Some(st)) = self.data.sprites.get(&name)
            && let Some([ex, ey]) = st.extent
        {
            o.extent = (ex as i32, ey as i32);
        }
        Some(self.alloc_object(o))
    }

    /// LIGHT, ARMOUR, STRENGTH, HEAL or DARKNESS on member `k`, cast at level `level` and
    /// power `p`.
    fn member_spell(&mut self, effect: Effect, k: usize, level: i32, p: i32) {
        let magic = self.rules.rules().magic.clone();
        match effect {
            Effect::Light => {
                // intensity by level, duration by power; a recast adds the duration and only
                // ever raises the intensity, and one during the fade rises again (magic.md)
                let l = magic.light(level, p);
                // retail ticks: `light_tick` runs them down at the player's LIGHT rate
                let ticks = l.ticks.max(0) as u32;
                let mb = &mut self.party[k];
                mb.light = Some(match mb.light {
                    Some(s) => SpellLight {
                        full: s.full.max(l.intensity),
                        hold: s.hold + ticks,
                        fading: false,
                        paused: false,
                        ..s
                    },
                    None => SpellLight {
                        intensity: 0,
                        full: l.intensity,
                        hold: ticks,
                        fading: false,
                        carry: 0,
                        paused: false,
                    },
                });
            }
            Effect::Armour | Effect::Strength => {
                let (base, [lo, hi], ticks) = magic.boost(level, p);
                let amount = base + rand_range(&self.rng, lo, hi);
                let stat = if effect == Effect::Armour {
                    Stat::Armour
                } else {
                    Stat::Strength
                };
                self.add_boost(k, stat, amount, ticks.max(1) as u32);
            }
            Effect::Heal => {
                let [lo, hi] = magic.heal_bonus;
                let amount = magic.heal_amount(level, p) + rand_range(&self.rng, lo, hi);
                self.heal_member(k, amount);
            }
            Effect::Darkness => {
                // the member's spell light ends; every lit torch in its slots goes out
                // (only the lit bit: the fuel stays), torches in containers stay lit (S7)
                self.party[k].light = None;
                for s in self.party[k].slots.into_iter().flatten() {
                    let o = &mut self.level.objects[s];
                    if o.item_kind() == Some(ItemKind::Torch) && o.lit {
                        o.lit = false;
                        o.fade = 0;
                        o.frame = crate::items::torch_frame(o);
                    }
                }
            }
            _ => {}
        }
    }

    /// Member `k` gets `amount` HP, up to its max. A member in its death animation is brought
    /// back: the death is cancelled (D-F4).
    pub(crate) fn heal_member(&mut self, k: usize, amount: i32) {
        let mb = &mut self.party[k];
        if mb.life == Life::Dead {
            return;
        }
        if matches!(mb.life, Life::Dying(_)) {
            mb.life = Life::Alive;
            mb.sheet.hp = mb.sheet.hp.max(0);
        }
        mb.sheet.hp = (mb.sheet.hp + amount.max(0)).min(mb.sheet.max_hp.max(mb.sheet.hp));
    }

    /// Member `m`'s LIGHT each tick: it rises by `light_rise_per_tick` to its intensity, holds
    /// it for its duration, then fades by `light_fade_per_tick` and ends at 0 (magic.md,
    /// Sequence). The hold runs at the player's LIGHT rate, in step with a torch's fuel: at a
    /// rate of 1 per `n` ticks, `burn / n` retail ticks a tick, read every tick so a change
    /// applies to a running spell (off: it holds). The boost timers run on their own (D-S4).
    pub(crate) fn light_tick(&mut self, m: usize) {
        let magic = &self.rules.rules().magic;
        let (rise, fade) = (magic.light_rise_per_tick, magic.light_fade_per_tick);
        let burn = self.rules.rules().torch.burn_ticks.max(1);
        let period = self.balance.light.period(burn, burn);
        let mb = &mut self.party[m];
        let Some(mut l) = mb.light else { return };
        if l.paused {
            l.intensity = (l.intensity - fade.max(1)).max(0);
        } else if l.fading {
            l.intensity -= fade.max(1);
            if l.intensity <= 0 {
                mb.light = None;
                return;
            }
        } else if l.intensity < l.full {
            l.intensity = (l.intensity + rise.max(1)).min(l.full);
        } else if let Some(n) = period {
            if l.hold > 0 {
                // `burn` steps a tick, one retail tick of the hold per `n` of them
                let steps = l.carry as u64 + burn as u64;
                let n = n.max(1) as u64;
                l.hold = (l.hold as u64).saturating_sub(steps / n) as u32;
                l.carry = (steps % n) as u32;
                if l.hold == 0 {
                    l.fading = true;
                }
            } else {
                l.fading = true;
            }
        }
        // LIGHT off (no period): it holds
        mb.light = Some(l);
    }

    // ------------------------------------------------------------------------------------
    // Effect objects

    /// An effect object's tick at its rate (`+0x10`/`+0x11`): the freeze ball, mine,
    /// lightning, poison cloud, UNLOCK and UNDEAD bolt.
    pub(crate) fn spell_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let Some(s) = o.spell.as_mut() else { return };
        if s.countdown > 0 {
            s.countdown -= 1;
            return;
        }
        s.countdown = s.period;
        match o.beh.spell_effect {
            Some(Effect::Freeze) => self.freeze_tick(i),
            Some(Effect::Mine) => self.mine_tick(i),
            Some(Effect::Lightning) => self.lightning_tick(i),
            Some(Effect::PoisonCloud) => self.cloud_tick(i),
            Some(Effect::Unlock) => self.unlock_tick(i),
            Some(Effect::UndeadBolt) => self.undead_tick(i),
            _ => {}
        }
    }

    fn remove(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        o.gone = true;
        o.hidden = true;
        o.lit = false;
    }

    fn set_rate(&mut self, i: usize, rate: (u8, u8)) {
        if let Some(s) = self.level.objects[i].spell.as_mut() {
            (s.period, s.countdown) = rate;
        }
    }

    /// `freeze+$7C`: flight frames 0–3, a full velocity step per object tick (every 2nd game
    /// tick) through the object scan with the module's `$40` box; blocked, it steps half a velocity and
    /// freezes the creatures around its cell (`$1451E`); frames 4–6, removed at 7.
    fn freeze_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.frame >= FREEZE_BURST {
            o.frame += 1;
            if o.frame >= FREEZE_END {
                self.remove(i);
            }
            return;
        }
        let s = o.spell.expect("a spell object");
        o.frame = (o.frame + 1) & 3;
        let (from, to) = ((o.x, o.y), (o.x + s.vx, o.y + s.vy));
        let mover = Mover::Other {
            me: Some(i),
            avoids: Avoids::default(),
        };
        let half = collision::half_extents(o);
        if collision::step_check(&mut self.level, &self.party, mover, to, from, half).is_none() {
            let o = &mut self.level.objects[i];
            (o.x, o.y) = to;
            return;
        }
        let o = &mut self.level.objects[i];
        o.x += s.vx >> 1;
        o.y += s.vy >> 1;
        o.facing = 0;
        o.frame = FREEZE_BURST;
        let cell = o.cell();
        self.set_rate(i, RATE_FREEZE);
        let by = self.level.objects[i].by;
        self.area_effect(cell, s.power, Area::Freeze, by);
    }

    /// `mine+$BC`: arming frames 0→3 (one per 5 game ticks), then every tick a look for a
    /// party member or creature whose box comes within `$40` of it (`$9B2A`, no HP test): it
    /// bursts, area damage at its cell (`$144F0`, no ward), frames 4–14 every 3rd tick.
    fn mine_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.frame != MINE_ARMED {
            o.frame += 1;
            if o.frame >= MINE_END {
                self.remove(i);
            }
            return;
        }
        let (at, power, cell) = ((o.x, o.y), o.spell.map_or(0, |s| s.power), o.cell());
        self.set_rate(i, (1, 0));
        let here = self.level.index;
        let touches = |p: (i32, i32), h: (i32, i32)| {
            (p.0 - at.0).abs() < h.0 + MINE_BOX && (p.1 - at.1).abs() < h.1 + MINE_BOX
        };
        let member = self.party.iter().any(|mb| {
            mb.level == here
                && !mb.body.hidden
                && mb.life != Life::Dead
                && touches((mb.body.x, mb.body.y), collision::half_extents(&mb.body))
        });
        let creature = self.level.objects.iter().any(|c| {
            !c.hidden
                && !c.gone
                && !c.carried
                && c.beh.sentient
                && touches((c.x, c.y), collision::half_extents(c))
        });
        if member || creature {
            self.set_rate(i, (2, 0));
            self.level.objects[i].frame = MINE_BURST;
            let by = self.level.objects[i].by;
            self.area_effect(cell, power, Area::Mine, by);
        }
    }

    /// `tlightin+$AC` (every 2nd game tick): its light by frame; on its 3rd tick the strike,
    /// fire area damage at its own cell (`$14440`); removed at frame 13.
    fn lightning_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        o.frame += 1;
        match LIGHTNING_LIGHT
            .get(o.frame as usize)
            .copied()
            .unwrap_or(0xFF)
        {
            0xFF => o.lit = false,
            0 => {
                o.lit = true;
                o.glow = Some(Glow {
                    intensity: 0,
                    mark: 2,
                });
            }
            l => {
                o.lit = true;
                o.glow = Some(Glow {
                    intensity: l,
                    mark: 0,
                });
            }
        }
        let (frame, cell, power) = (o.frame, o.cell(), o.spell.map_or(0, |s| s.power));
        if frame == LIGHTNING_STRIKE {
            let o = &self.level.objects[i];
            let (at, by) = ((o.x, o.y), o.by);
            self.sound(Sound::LightningStrike, at); // `tlightin+$DA`
            self.area_effect(cell, power, Area::Fire, by);
        }
        if frame >= LIGHTNING_END {
            self.remove(i);
        }
    }

    /// `tpcloud+$64` (every 3rd game tick): it drifts toward the clicked point for its
    /// flight ticks (walls only, `$40` box); then each tick its life goes down by the decay,
    /// and every member and creature on this level within `poison_reach` on both axes (no wall
    /// or HP test; undead and non-creatures spared) is hurt by `(rng & 1) + 4 − decay`, never
    /// below 0 (D-T7). When its life runs out it dissipates over 4 or 5 ticks.
    fn cloud_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let mut s = o.spell.expect("a spell object");
        if s.fly > 0 {
            s.fly -= 1;
            o.frame = (o.frame + 1) & 1;
            let to = (o.x + s.vx, o.y + s.vy);
            if collision::wall_free(&self.level, to.0, to.1, CLOUD_BOX, CLOUD_BOX) {
                let o = &mut self.level.objects[i];
                (o.x, o.y) = to;
            } else {
                s.fly = 0;
            }
            self.level.objects[i].spell = Some(s);
            return;
        }
        if s.fly < 0 {
            let k = (!s.fly - 1).clamp(0, 3) as usize;
            o.frame = CLOUD_FADE_FRAMES[k];
            s.fly += 1;
            o.spell = Some(s);
            if s.fly == 0 {
                self.remove(i);
            }
            return;
        }
        o.frame = ((o.frame + 1) & 1) | 2;
        s.power -= s.decay;
        if s.power < 0 {
            s.fly = if o.frame == 3 { -4 } else { -5 };
        }
        o.spell = Some(s);
        let at = (o.x, o.y);
        let base = self.rules.rules().magic.poison_damage;
        let reach = self.rules.rules().magic.poison_reach;
        let d = ((self.rng.next_u32() & 1) as i32 + base - s.decay).max(0);
        if d == 0 {
            return;
        }
        let near = |x: i32, y: i32| (x - at.0).abs() < reach && (y - at.1).abs() < reach;
        let here = self.level.index;
        let members: Vec<usize> = (0..self.party.len())
            .filter(|&m| {
                let mb = &self.party[m];
                mb.level == here && !mb.body.hidden && near(mb.body.x, mb.body.y)
            })
            .collect();
        let by = self.level.objects[i].by;
        for m in members {
            self.damage_member_by(m, d as u32, by);
        }
        let creatures: Vec<usize> = (0..self.level.objects.len())
            .filter(|&j| {
                let c = &self.level.objects[j];
                !c.hidden && !c.gone && c.beh.sentient && !c.beh.undead && near(c.x, c.y)
            })
            .collect();
        for j in creatures {
            self.damage_monster_by(j, d as u32, by);
        }
    }

    /// `tunlock+$84` (every tick): it flies (walls only, `$20` box; a wall removes it) until
    /// its box meets a lever or a lock. From the side the target faces (D-S6), a lever gets a
    /// toggle request, a lock of the unlock code opens without a key, anything else removes
    /// it; then it bursts in place, frames 1–6, removed at 7.
    fn unlock_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.frame != 0 {
            o.frame += 1;
            if o.frame >= UNLOCK_END {
                self.remove(i);
            }
            return;
        }
        let s = o.spell.expect("a spell object");
        let (pos, to) = ((o.x, o.y), (o.x + s.vx, o.y + s.vy));
        if !collision::wall_free(&self.level, to.0, to.1, UNLOCK_BOX, UNLOCK_BOX) {
            self.remove(i);
            return;
        }
        let hit = self.level.objects.iter().position(|t| {
            let lever = t.beh.gate_input
                && t.beh.motion == Some(crate::behaviour::Motion::Toggle)
                && !t.beh.secret;
            let lock = t.beh.uses == Some(UseOn::Key);
            let (bx, by) = collision::half_extents(t);
            !t.hidden
                && !t.gone
                && (lever || lock)
                && (t.x - to.0).abs() < bx + UNLOCK_BOX
                && (t.y - to.1).abs() < by + UNLOCK_BOX
        });
        let Some(j) = hit else {
            let o = &mut self.level.objects[i];
            (o.x, o.y) = to;
            return;
        };
        // the side test, on the target (D-S6): the bolt must be on the side the target faces.
        // On a west wall (y off the cell edge) that is west of the wall line (retail's `<=`
        // would let a bolt in the cell behind the wall through); on a north wall it is the
        // target's row or south of it
        let t = &self.level.objects[j];
        let cell = |v: i32| v.div_euclid(crate::CELL);
        let front = if t.y & 0xff != 0 {
            cell(pos.0) < cell(t.x)
        } else {
            cell(pos.1) >= cell(t.y)
        };
        if !front {
            self.remove(i);
            return;
        }
        if t.beh.uses == Some(UseOn::Key) {
            let code = t.code;
            if code != self.rules.rules().magic.unlock_code {
                self.remove(i);
                return;
            }
            self.level.objects[j].on = true;
            if code == self.rules.rules().items.ending_key_code {
                self.won = true;
            }
        } else {
            self.level.objects[j].change_requested = true;
        }
        let o = &mut self.level.objects[i];
        o.frame = 1;
        o.facing = 0;
    }

    /// `tnonmat+$A4` (every tick): flight frames 0/1 through the object scan; a wall removes
    /// it with no effect. An object it hits: a member gains d/2 HP (up to its max), an undead
    /// creature loses d, any other creature gains d (up to its starting HP, D-S7), anything
    /// else nothing. Then it bursts in place, frames 2–11 every 2nd tick, removed at 12.
    fn undead_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.frame >= UNDEAD_BURST {
            let l = UNDEAD_BURST_LIGHT
                .get(o.frame as usize)
                .copied()
                .unwrap_or(0);
            match (l, o.glow.map_or(0, |g| g.mark)) {
                (0, _) => {
                    o.lit = false;
                    o.glow = Some(Glow {
                        intensity: 0,
                        mark: 1,
                    });
                }
                (l, mark) => {
                    o.lit = true;
                    o.glow = Some(Glow { intensity: l, mark });
                }
            }
            o.frame += 1;
            if o.frame >= UNDEAD_END {
                self.remove(i);
            }
            return;
        }
        let s = o.spell.expect("a spell object");
        o.frame = (o.frame + 1) & 1;
        let (from, to) = ((o.x, o.y), (o.x + s.vx, o.y + s.vy));
        let half = collision::half_extents(o);
        let mover = Mover::Other {
            me: Some(i),
            avoids: Avoids::default(),
        };
        let hit = match collision::step_check(&mut self.level, &self.party, mover, to, from, half) {
            None => {
                let o = &mut self.level.objects[i];
                (o.x, o.y) = to;
                return;
            }
            Some(Blocker::Wall) => {
                self.remove(i);
                return;
            }
            Some(b) => b,
        };
        let d = s.power;
        match hit {
            Blocker::Member(k) => self.heal_member(k, d / 2),
            Blocker::Object(j) => {
                let c = &self.level.objects[j];
                if c.beh.sentient && c.monster.is_some() {
                    if c.beh.undead {
                        let by = self.level.objects[i].by;
                        self.damage_monster_by(j, d.max(0) as u32, by);
                    } else if let Some(a) = self.level.objects[j].monster.as_mut() {
                        let cap = a.max_hp.max(a.hp) as i32;
                        a.hp = (a.hp as i32 + d.max(0)).min(cap) as u16;
                    }
                }
            }
            Blocker::Wall => {}
        }
        let o = &mut self.level.objects[i];
        o.facing = 0;
        o.frame = UNDEAD_BURST;
        o.lit = true;
        o.glow = Some(Glow {
            intensity: 8,
            mark: 0,
        });
        self.set_rate(i, (1, 1));
    }

    /// The fireball's light as it bursts (`tfireb+$A4`): by the burst step before the frame
    /// advances, `$80` down to `$10`, then out.
    pub(crate) fn fireball_burst_light(o: &mut Object) {
        let k = o.frame.saturating_sub(crate::combat::BURST_FIRST) as usize;
        match FIREBALL_BURST_LIGHT.get(k) {
            Some(&l) => {
                o.lit = true;
                o.glow = Some(Glow {
                    intensity: l,
                    mark: 0,
                });
            }
            None => o.lit = false,
        }
    }
}
