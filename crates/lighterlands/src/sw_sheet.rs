//! Shadoworlds' inventory sheet (design.md, Shadoworlds needs more than faithfulness: its
//! sheets; the user's plan of 2026-12-19): with CHEST STORAGE on, each member's inventory is
//! a sheet in place of its corner panel, as Shadowlands' compact sheet (`sheets.rs`, whose
//! placement, opening, dimming and targets it shares), drawn in Shadoworlds' own art (the
//! inventory screen's: `ui/party_inventory.json`; its slot frame, the members' U-shaped hand
//! and barrel boxes, the four bars, the eye and the injector, the narrow font and colours).
//!
//! The layout, ours, in retail pixels (`SIZE`): a strip across the top (the eye, the
//! injector, the name in the member's colour, the total weight); under it the pack (slots
//! 2–15 in reading order, two rows of seven) and beside it the hands (the hand and the
//! off-hand, slots 0 and 1, side by side, and the item line in two lines); below, STORAGE | MEDI KITS (a
//! row of six boxes for each crate or medi kit carried, in ring order: the expanded part;
//! three rows shown, a scrollbar beside them when there are more) and beside it the stats
//! (the COMBAT and TECH levels and the four bars as on the inventory screen, each named under
//! it).

use crate::party_screen::bar_wide;
use crate::player_panel::{OUTER_ALPHA, Rect4};
use crate::sheets::{Input, LINK, Target, storage_rows};
use crate::sw_art::{Pt, Sheet};
use ll_render::ui::{Canvas, Sprites};
use ll_sim::World;
use ll_sim::items::Place;
use ll_sim::sheet::Life;
use serde::Deserialize;
use std::path::Path;

/// The sheet's size in retail pixels.
pub const SIZE: (i32, i32) = (196, 132);
/// The frame's colours, outermost first (the inventory screen's bevel: white, light blue,
/// dark blue), and the dividers'.
const BEVEL: [[u8; 3]; 3] = [[255, 255, 255], [182, 218, 255], [72, 109, 145]];
const DIVIDER: [u8; 3] = [72, 109, 145];
/// The top strip's height.
const STRIP: i32 = 20;
/// The eye and the injector, the name (y of the strip's text line).
const EYE: Pt = [4, 2];
const INJECTOR: Pt = [26, 2];
const NAME: Pt = [46, 7];
/// The pack (slots 2–15, 7 a row: two rows), its first slot's top-left and the pitch; the
/// pack's segment ends at `PACK_W` across and `PACK_BOTTOM` down.
const PACK: Pt = [5, 23];
const PITCH: i32 = 16;
const PER_ROW: usize = 7;
const PACK_SLOTS: std::ops::Range<usize> = 2..16;
const PACK_W: i32 = 122;
const PACK_BOTTOM: i32 = 58;
/// The hands' segment (right of the pack, above the stats): the hand and the off-hand boxes
/// side by side and centred (their icons join into one gun, as on retail's strip, its
/// boxes 16 px apart), HAND right-aligned over the hand and OFF-HAND left-aligned over the
/// off-hand, `LABEL_GAP` between them; the item line in two lines under them.
const HANDS_Y: i32 = 31;
const LABEL_Y: i32 = 23;
const LABEL_GAP: i32 = 2;
const ITEM_Y: i32 = 50;
const ITEM_LINE: i32 = 8;
const HANDS_BOTTOM: i32 = 66;
/// The stats' segment (`STATS_X` across, below the hands): the levels (labels, values x),
/// the bars (first x, pitch, top) and their names under them.
const STATS_X: i32 = 106;
const LEVELS: Pt = [111, 70];
const LEVEL_VALUE_X: i32 = 159;
const LEVEL_LINE: i32 = 8;
const BARS: (i32, i32, i32) = (111, 21, 88);
/// The bars' width: retail's six-pixel lines stretched, wide enough for three digits of the
/// value inside (the user, 2026-12-19: the segment had room to spare).
const BAR_W: i32 = 16;
const BAR_NAMES: [&str; 4] = ["HP", "STR", "FOOD", "BATT"];
/// The value inside a bar: this far from its top, outlined in black over the lines.
const BAR_VALUE_Y: i32 = 2;
const BAR_VALUE_INK: [u8; 3] = [255, 255, 255];
/// STORAGE | MEDI KITS: the tabs (the second's x), as Shadowlands' STORAGE | SPELLS; the
/// first row, the rows shown, the boxes a row; the scrollbar beside them (x, width) with its
/// arrows' height.
const STORE_LABEL: Pt = [5, 61];
/// The tabs' boxes (pictures of item icons, `sheets::Tab::picture`): size and gap.
const TAB_W: i32 = 26;
const TAB_H: i32 = 18;
const TAB_GAP: i32 = 3;
const STORE_Y: i32 = 80;
pub const STORE_ROWS: usize = 3;
const STORE_BOXES: usize = 6;
const SCROLL_X: i32 = 102;
const SCROLL_W: i32 = 6;
const ARROW_H: i32 = 6;

/// Where the damage taken goes: left-aligned here, centred on the levels' lines (right of
/// their values; the bars fill the segment's width).
const TAKEN_X: i32 = 167;

/// Where a sheet's damage numbers go (`sheets::Sheets::compose`): the hand box's top-left
/// (the damage dealt over it) and the point the damage taken is centred on (by the bars).
pub struct Marks {
    pub hand: (i32, i32),
    pub taken: (i32, i32),
}

/// Is retail pixel (x, y) of a sheet over its storage (the wheel scrolls it there)?
pub fn over_storage(x: i32, y: i32) -> bool {
    x < STATS_X && y >= STORE_LABEL[1] - 4
}

#[derive(Deserialize)]
struct Spec {
    member: MemberSpec,
}

#[derive(Deserialize)]
struct MemberSpec {
    bar_rows: i32,
    bars: Vec<BarSpec>,
    slot_frame: String,
    slot_frames: Vec<String>,
    eye: EyeSpec,
    injector: InjectorSpec,
}

#[derive(Deserialize)]
struct BarSpec {
    name: String,
    image: String,
    max: Option<i32>,
}

#[derive(Deserialize)]
struct EyeSpec {
    image: String,
    asleep: String,
}

#[derive(Deserialize)]
struct InjectorSpec {
    image: String,
}

/// The Shadoworlds sheet's art and layout.
pub struct SwSheet {
    art: Sheet,
    spec: Spec,
}

impl SwSheet {
    /// The sheet, if the bake has Shadoworlds' inventory art.
    pub fn load(dir: &Path) -> Option<SwSheet> {
        let (art, spec) = Sheet::load::<Spec>(dir, "party_inventory")?;
        Some(SwSheet { art, spec })
    }

    /// The ground colour (the sheet's black, for its backdrop).
    pub fn clear(&self) -> [u8; 3] {
        self.art.colour("clear", 0)
    }

    /// Member `m`'s sheet in retail pixels, its zones and where its damage numbers go
    /// (`hovered`: what the pointer is on; `first`: the first storage row shown; `tab`: the
    /// tab shown (STORAGE, MEDI KITS, or the pocket's CARDS: `sheets::Tab`), `pockets`
    /// whether CARDS is offered; `dimmed`: out of reach, nothing lights).
    ///
    /// While an item is carried, the place under the pointer lights (its frame in the lit
    /// label colour), and a container and its storage row link (in `LINK`, one way as
    /// Shadowlands': a container's slot hovered lights its row, a box hovered its container's
    /// slot).
    #[allow(clippy::too_many_arguments)]
    pub fn compose(
        &mut self,
        world: &World,
        m: usize,
        input: &Input,
        hovered: Option<Target>,
        first: usize,
        (tab, pockets): (crate::sheets::Tab, bool),
        dimmed: bool,
        sprites: &mut Sprites,
    ) -> (Canvas, Vec<(Rect4, Target)>, Marks) {
        use crate::sheets::Tab;
        let medi = tab == Tab::Spells;
        // CARDS: Shadoworlds' coins and keycards, both cards, in one list (`sheets::Tab::kinds`)
        let cards = tab
            .kinds(true)
            .map(|kinds| crate::sheets::pocket_rows(world, m, kinds));
        let (w, h) = SIZE;
        let mut c = Canvas::new(w as u32, h as u32);
        let clear = self.clear();
        c.fill(0, 0, w, h, clear);
        for y in 0..h {
            for x in 0..w {
                c.set_alpha(x, y, OUTER_ALPHA);
            }
        }
        let art = world.member_look(m).min(3);
        // the member's number, large and faint across the ground (as Shadowlands' sheet:
        // `sheets::Draw::watermark`)
        let digit = (m + 1).to_string();
        let (tw, th) = (self.art.text_width(&digit).max(1), 12);
        let mut mask = Canvas::new(tw as u32, th as u32);
        self.art.text(&mut mask, &digit, 0, 0, [255; 3]);
        let drawn: Vec<i32> = (0..th)
            .filter(|&y| (0..tw).any(|x| mask.pixel(x, y)[3] >= 128))
            .collect();
        let (top, rows) = match (drawn.first(), drawn.last()) {
            (Some(&a), Some(&b)) => (a, b - a + 1),
            _ => (0, 1),
        };
        let scale = (h * crate::sheets::WATERMARK_HEIGHT / 100 / rows).max(1);
        let ink = self.art.colour("member", art);
        c.mix_mask(
            &mask,
            ((w - tw * scale) / 2, (h - rows * scale) / 2 - top * scale),
            ink,
            (scale, crate::sheets::WATERMARK_MIX),
        );
        let mut zones = Vec::new();
        let mb = &world.party[m];
        let here = mb.level == world.level.index;
        let held = input.held.filter(|&(hm, _)| hm == m).map(|(_, p)| p);
        let lit_ink = self.art.colour("label_lit", 0);
        let lit = |t: Target| input.held.is_some() && !dimmed && hovered == Some(t);
        // the storage's rows (the crates, or the medi kits, those in crates included, at the
        // crate's place in the ring: `sheets::storage_rows`) and the pointer's link
        let rows = if cards.is_some() {
            Vec::new()
        } else {
            storage_rows(world, m, medi)
        };
        let linked_row = |ct: usize, slot: usize| {
            matches!(hovered, Some(Target::Slot(s)) if s == slot)
                || matches!(hovered, Some(Target::Store(c, _)) if c == ct)
        };
        let linked_slot = match hovered {
            Some(Target::Store(c, _)) => rows.iter().find(|&&(r, _)| r == c).map(|&(_, s)| s),
            _ => None,
        };
        let tint = |s: usize| -> Option<[u8; 3]> {
            if lit(Target::Slot(s)) {
                Some(lit_ink)
            } else if linked_slot == Some(s) {
                Some(LINK)
            } else {
                None
            }
        };
        let (label, value, member) = (
            self.art.colour("label", 0),
            self.art.colour("value", 0),
            self.art.colour("member", art),
        );
        // the frame and the dividers: under the top strip, the pack's and the hands'
        // segments, between the columns (the pack wider than the storage below it)
        for (k, ink) in BEVEL.iter().enumerate() {
            let k = k as i32;
            frame(&mut c, k, k, w - 2 * k, h - 2 * k, *ink);
        }
        c.fill(3, STRIP, w - 6, 1, DIVIDER);
        c.fill(PACK_W, STRIP, 1, HANDS_BOTTOM - STRIP, DIVIDER);
        c.fill(3, PACK_BOTTOM, PACK_W - 3, 1, DIVIDER);
        c.fill(STATS_X, HANDS_BOTTOM, w - STATS_X - 3, 1, DIVIDER);
        c.fill(STATS_X, PACK_BOTTOM, 1, h - PACK_BOTTOM - 3, DIVIDER);
        // the top strip: the eye (sleep), the injector (eat or drink), the name, the weight
        let eye = if mb.asleep {
            self.spec.member.eye.asleep.clone()
        } else {
            self.spec.member.eye.image.clone()
        };
        if let Some(img) = self.art.image(&eye, art) {
            c.image(img, EYE[0], EYE[1]);
        }
        zones.push(((EYE[0], EYE[1], 20, 16), Target::Sleep));
        let inj = self.spec.member.injector.image.clone();
        if let Some(img) = self.art.image(&inj, art) {
            c.image(img, INJECTOR[0], INJECTOR[1]);
        }
        zones.push(((INJECTOR[0], INJECTOR[1], 16, 16), Target::Mouth));
        let name: String = mb.sheet.name.to_uppercase();
        let end = self.art.text(&mut c, &name, NAME[0], NAME[1], member);
        let state = match mb.life {
            Life::Dying(_) => "DYING",
            Life::Dead => "DEAD",
            Life::Alive if !here => "AWAY",
            Life::Alive if mb.asleep => "ASLEEP",
            _ => "",
        };
        self.art.text(&mut c, state, end + 6, NAME[1], label);
        zones.push(((NAME[0] - 2, 2, 80, STRIP - 3), Target::Member));
        let p = &world.rules.rules().party;
        let kg = world.carried_weight(m) as f32 / p.weight_units_per_kg as f32;
        let weight = format!("{kg:06.2} KG");
        let ww = self.art.text_width(&weight);
        self.art.text(&mut c, &weight, w - 5 - ww, NAME[1], value);
        // the pack: slots 2–15 in reading order, two rows of seven
        let frame_img = self.spec.member.slot_frame.clone();
        for (n, s) in PACK_SLOTS.enumerate() {
            let at = (
                PACK[0] + PITCH * (n % PER_ROW) as i32,
                PACK[1] + PITCH * (n / PER_ROW) as i32,
            );
            let ink = tint(s);
            self.slot(
                &mut c, world, m, s, at, &frame_img, art, held, sprites, here, ink,
            );
            zones.push(((at.0, at.1, PITCH, PITCH), Target::Slot(s)));
        }
        // the hands: centred in their segment, the labels out to each side
        let mid = (PACK_W + w - 3) / 2;
        let hand = (mid - PITCH, HANDS_Y);
        let off = (mid, HANDS_Y);
        let hw = self.art.text_width("HAND");
        self.art
            .text(&mut c, "HAND", mid - LABEL_GAP - hw, LABEL_Y, label);
        self.art
            .text(&mut c, "OFF-HAND", mid + LABEL_GAP, LABEL_Y, label);
        for (s, at) in [(0, hand), (1, off)] {
            let fr = self
                .spec
                .member
                .slot_frames
                .get(s)
                .cloned()
                .unwrap_or_default();
            let ink = tint(s);
            self.slot(&mut c, world, m, s, at, &fr, art, held, sprites, here, ink);
            zones.push(((at.0, at.1, PITCH, PITCH), Target::Slot(s)));
        }
        // the item line, in two lines: the item under the pointer, else the hand's (none
        // when away: its slots index another level's objects)
        let shown = match hovered {
            Some(Target::Slot(s)) => world.slot(m, s),
            Some(Target::Store(ct, k)) => world.content(ct, k),
            Some(Target::Pocket(Some(k))) => world.item_at(m, ll_sim::items::Place::Pocket(k)),
            _ => None,
        }
        .or_else(|| world.slot(m, 0))
        .filter(|_| here);
        if let Some(Target::Tab(t)) = hovered {
            // a tab pointed at: its name, as a hint
            let ink = self.art.colour("item_name", 0);
            let name = t.sw_name();
            let x = (mid - self.art.text_width(name) / 2).max(PACK_W + 3);
            self.art.text(&mut c, name, x, ITEM_Y, ink);
        } else if let Some(i) = shown {
            let (n, detail) = crate::sheets::describe_parts(world, m, i);
            let ink = self.art.colour("item_name", 0);
            for (k, t) in [n, detail].iter().enumerate() {
                let tw = self.art.text_width(t);
                let x = (mid - tw / 2).max(PACK_W + 3);
                self.art
                    .text(&mut c, t, x, ITEM_Y + ITEM_LINE * k as i32, ink);
            }
        }
        // STORAGE | MEDI KITS: a row of six boxes for each crate (or medi kit) carried, in
        // ring order, three shown from `first`, a scrollbar beside them when there are more
        // the tabs: pictures of item icons in boxes (as Shadowlands' compact sheet), the shown
        // one's box lit; their names on the item line when pointed at
        let [mut tx, ty] = STORE_LABEL;
        for t in Tab::ALL.into_iter().filter(|t| t.offered(true, pockets)) {
            // an item carried onto CARDS lights it: dropped there, it is put away
            let on = t == tab || (t == Tab::Purse && lit(Target::Tab(t)));
            let ink = if on { lit_ink } else { DIVIDER };
            c.fill(tx, ty, TAB_W, 1, ink);
            c.fill(tx, ty + TAB_H - 1, TAB_W, 1, ink);
            c.fill(tx, ty, 1, TAB_H, ink);
            c.fill(tx + TAB_W - 1, ty, 1, TAB_H, ink);
            for &(name, k, (dx, dy)) in t.picture(true) {
                if let Some(img) = sprites.icon(name, k) {
                    c.image(img, tx + 1 + dx, ty + 1 + dy);
                }
            }
            zones.push(((tx, ty, TAB_W, TAB_H), Target::Tab(t)));
            tx += TAB_W + TAB_GAP;
        }
        // CARDS: a row per kind, its newest's icon in a box and "2X GOLD CARD" beside it; a
        // click takes the newest out; an item carried anywhere on the list is put away
        if let Some(cards) = cards.as_ref().filter(|_| here) {
            let held_item = held.and_then(|p| world.item_at(m, p));
            let ink = self.art.colour("item_name", 0);
            let width = SCROLL_X - PACK[0] - 2;
            if cards.is_empty() {
                self.art
                    .text(&mut c, "NO CARDS PUT AWAY", PACK[0], STORE_Y + 4, label);
            }
            for (row, &(k, n)) in cards.iter().skip(first).take(STORE_ROWS).enumerate() {
                let at = (PACK[0], STORE_Y + PITCH * row as i32);
                self.frame(&mut c, &frame_img, art, at, None);
                if let Some(i) = world.item_at(m, ll_sim::items::Place::Pocket(k))
                    && let Some(o) = world.level.objects.get(i)
                {
                    if let Some(ic) = world.item_icon(i, None)
                        && let Some(img) = sprites.icon(&o.type_name, ic)
                        && held_item != Some(i)
                    {
                        c.image(img, at.0, at.1);
                    }
                    let name = world.name_of(i).unwrap_or_default().to_uppercase();
                    self.art.text(
                        &mut c,
                        &format!("{n}X {name}"),
                        at.0 + PITCH + 3,
                        at.1 + 4,
                        ink,
                    );
                }
                zones.push(((at.0, at.1, width, PITCH), Target::Pocket(Some(k))));
            }
            // the list's area, after the rows (the first zone under the pointer wins)
            zones.push((
                (PACK[0], STORE_Y, width, PITCH * STORE_ROWS as i32),
                Target::Pocket(None),
            ));
        }
        for (row, &(ct, slot)) in rows.iter().skip(first).take(STORE_ROWS).enumerate() {
            let y = STORE_Y + PITCH * row as i32;
            let link = linked_row(ct, slot);
            for k in 0..STORE_BOXES {
                let at = (PACK[0] + PITCH * k as i32, y);
                let ink = if lit(Target::Store(ct, k)) {
                    Some(lit_ink)
                } else if link {
                    Some(LINK)
                } else {
                    None
                };
                self.frame(&mut c, &frame_img, art, at, ink);
                if let Some(i) = world.content(ct, k)
                    && let Some(o) = world.level.objects.get(i)
                    && let Some(ic) = world.item_icon(i, None)
                    && let Some(img) = sprites.icon(&o.type_name, ic)
                {
                    c.image(img, at.0, at.1);
                }
                zones.push(((at.0, at.1, PITCH, PITCH), Target::Store(ct, k)));
            }
        }
        let count = cards.as_ref().map_or(rows.len(), Vec::len);
        if count > STORE_ROWS {
            let (top, len) = (STORE_Y, PITCH * STORE_ROWS as i32);
            let track = len - 2 * ARROW_H;
            c.fill(SCROLL_X, top, SCROLL_W, len, DIVIDER);
            // the arrows' ends and the thumb, its length the share of the rows shown
            let light = BEVEL[1];
            c.fill(SCROLL_X, top, SCROLL_W, ARROW_H - 1, light);
            c.fill(
                SCROLL_X,
                top + len - ARROW_H + 1,
                SCROLL_W,
                ARROW_H - 1,
                light,
            );
            let n = count as i32;
            let thumb = (track * STORE_ROWS as i32 / n).max(3);
            let at =
                top + ARROW_H + (track - thumb) * first as i32 / (n - STORE_ROWS as i32).max(1);
            c.fill(SCROLL_X + 1, at, SCROLL_W - 2, thumb, BEVEL[0]);
            let half = len / 2;
            zones.push(((SCROLL_X, top, SCROLL_W, half), Target::Scroll(-1)));
            zones.push((
                (SCROLL_X, top + half, SCROLL_W, len - half),
                Target::Scroll(1),
            ));
        }
        // the stats: the levels, and the bars, tilted as on the inventory screen, each named
        // under it
        let sh = &mb.sheet;
        for (k, (t, v)) in [
            ("COMBAT LVL:", sh.combat_level),
            ("TECH   LVL:", sh.magic_level),
        ]
        .into_iter()
        .enumerate()
        {
            let y = LEVELS[1] + LEVEL_LINE * k as i32;
            self.art.text(&mut c, t, LEVELS[0], y, label);
            let v = format!("{:02}", v.clamp(0, 99));
            self.art.text(&mut c, &v, LEVEL_VALUE_X, y, value);
        }
        let bar_rows = self.spec.member.bar_rows;
        let max_food = p.max_food;
        let (bx, pitch, top) = BARS;
        let bars: Vec<(String, i32, i32)> = (self.spec.member.bars.iter())
            .map(|b| {
                let (v, max) = match b.name.as_str() {
                    "hp" => (sh.hp, sh.max_hp),
                    "strength" => (sh.strength, sh.max_strength),
                    "food" => (sh.food, b.max.unwrap_or(max_food)),
                    "battery" => world.battery(m),
                    _ => (0, 0),
                };
                (b.image.clone(), v, max)
            })
            .collect();
        for (k, (img, v, max)) in bars.into_iter().enumerate() {
            let x = bx + pitch * k as i32;
            let mid = x + BAR_W / 2;
            if let Some(img) = self.art.image(&img, 0) {
                bar_wide(&mut c, img, (x, top), BAR_W, bar_rows, v, max);
            }
            // the value inside, near the top, as Shadowlands' sheet numbers its bars
            let t = v.clamp(0, 999).to_string();
            let tw = self.art.text_width(&t);
            let (tx, ty) = (mid - tw / 2, top + BAR_VALUE_Y);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)] {
                self.art.text(&mut c, &t, tx + dx, ty + dy, [0, 0, 0]);
            }
            self.art.text(&mut c, &t, tx, ty, BAR_VALUE_INK);
            if let Some(n) = BAR_NAMES.get(k) {
                let nw = self.art.text_width(n);
                self.art
                    .text(&mut c, n, mid - nw / 2, top + bar_rows + 2, label);
            }
        }
        let marks = Marks {
            hand,
            taken: (TAKEN_X, LEVELS[1] + LEVEL_LINE - 1),
        };
        (c, zones, marks)
    }

    /// Frame `name` (in member look `art`) at `at`, all its pixels in `ink` when given (lit
    /// or linked).
    fn frame(
        &mut self,
        c: &mut Canvas,
        name: &str,
        art: usize,
        at: (i32, i32),
        ink: Option<[u8; 3]>,
    ) {
        let Some(img) = self.art.image(name, art) else {
            return;
        };
        match ink {
            None => c.image(img, at.0, at.1),
            Some(ink) => {
                let w = img.w as i32;
                for y in 0..img.h as i32 {
                    for x in 0..w {
                        if img.rgba[((y * w + x) * 4 + 3) as usize] >= 128 {
                            c.put(at.0 + x, at.1 + y, ink);
                        }
                    }
                }
            }
        }
    }

    /// Member `m`'s slot `s` at `at`: its frame, and its item (a flat silhouette while it is
    /// on the cursor).
    #[allow(clippy::too_many_arguments)]
    fn slot(
        &mut self,
        c: &mut Canvas,
        world: &World,
        m: usize,
        s: usize,
        at: (i32, i32),
        frame: &str,
        art: usize,
        held: Option<Place>,
        sprites: &mut Sprites,
        here: bool,
        ink: Option<[u8; 3]>,
    ) {
        self.frame(c, frame, art, at, ink);
        if !here {
            return;
        }
        // FIXED INVENTORY ORDER: the hand floats between two pack slots; their sides facing
        // it are drawn light
        if let Some((before, after)) = world.ring_gap(m).filter(|_| s > 1) {
            if before == Some(s) {
                c.fill(at.0 + PITCH - 2, at.1, 2, PITCH, HOME_INK);
            }
            if after == Some(s) {
                c.fill(at.0, at.1, 2, PITCH, HOME_INK);
            }
        }
        let Some(i) = world.slot(m, s) else { return };
        let Some(o) = world.level.objects.get(i) else {
            return;
        };
        let Some(ic) = world.item_icon(i, None) else {
            return;
        };
        if let Some(img) = sprites.icon(&o.type_name, ic) {
            if held == Some(Place::Slot(s)) {
                crate::sw_art::silhouette(c, img, at.0, at.1, [255, 255, 255]);
            } else {
                c.image(img, at.0, at.1);
            }
        }
    }
}

/// The sides of the two pack slots the hand floats between (FIXED INVENTORY ORDER).
const HOME_INK: [u8; 3] = [170, 220, 170];

/// A one-pixel rectangle outline.
fn frame(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3]) {
    c.fill(x, y, w, 1, ink);
    c.fill(x, y + h - 1, w, 1, ink);
    c.fill(x, y, 1, h, ink);
    c.fill(x + w - 1, y, 1, h, ink);
}
