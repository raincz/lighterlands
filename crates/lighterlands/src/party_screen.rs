//! Shadoworlds' classic inventory screen (docs/shadoworlds-ui.md, Inventory screen), built
//! from the bake's `ui/party_inventory.json`: retail's screen, all four members at once,
//! each panel with its name, face, four bars (HP, strength, food, battery), COMBAT and TECH
//! levels, total weight and all 16 slots. Retail's side column (the formation grids B1 and
//! B2, the presets F1–F5, LOAD / SAVE and the disk) is cut off (the user, 2026-12-19: saving
//! and loading are in the game menu, the formation is to be redesigned; D-W13), so the screen
//! is the members' column alone (`MEMBERS_W`), narrower and centred.
//!
//! Opened by a right press on a living member's face on the strip (or I, for the leader),
//! closed by a right press anywhere or Esc. Ours is an overlay over the running view (retail
//! swaps the whole screen; the game keeps running under it in both), centred at the player
//! panel scale, the view around it dimmed (`DIM`) so the screen reads as the modal screen it
//! is (design.md, Shadoworlds: the classic party screens). It shows whatever the CHEST
//! STORAGE Enhancement says: that is Shadowlands' sheets'.
//!
//! What a member's panel shows depends on its status seen from the shown member
//! (`World::reach`, `$102FE`): the shown member is the one whose face was clicked, or whose
//! item was lifted last (`inv_show_member` `$108EC`); it becomes the leader when the screen
//! closes. Items lift from any living member here, in range or not; they go only to the
//! shown member's own places or to members in range (`World::move_item`; D-W11). A drop on
//! an occupied place swaps, the old item going onto the cursor (`$10C48`). The content boxes
//! exist only while a crate or medi kit is in the hand (D-W10). The injector of a member in
//! range consumes the item on the cursor (`World::inject`), the eye puts to sleep or wakes.
//!
//! Departures: the item on the cursor stays in its place until it is put down (D-C11), so
//! closing the screen with one puts it back instead of dropping it at its owner's feet
//! (D-W12); the formation grids and presets are shown but inert, the party walking in the
//! corner formation (D-C19, D-W13).

use crate::cursor::Held;
use crate::damage::{self, Badges};
use crate::sw_art::{Pt, Sheet, Zone, in_zone};
use anyhow::Result;
use ll_render::Gpu;
use ll_render::assets::Image;
use ll_render::ui::{Anchor, Backdrop, Canvas, Overlay, Sprites};
use ll_sim::World;
use ll_sim::items::{Inject, Place, Reach};
use serde::Deserialize;
use std::path::Path;

/// The view around the screen is dimmed to this alpha of black.
pub const DIM: f32 = 0.6;

/// The damage-dealt block stands this far below the hand box's top: the strip's block
/// (0, 39) by its hand box (0, 38).
const DEALT_BELOW: i32 = 1;

/// How long a member's injector shows its second frame after a use: retail's 10 passes of
/// the screen's loop, each 3 vblanks (`$105D8`), at 50 Hz.
const INJECTOR_TIME: f32 = 10.0 * 3.0 / 50.0;

// ----------------------------------------------------------------------------------------
// The layout (`ui/party_inventory.json`; importer.md)

#[derive(Deserialize)]
struct Spec {
    screen: Pt,
    member_panel: MemberPanel,
    member: MemberSpec,
}

#[derive(Deserialize)]
struct MemberPanel {
    size: Pt,
    step: Pt,
}

#[derive(Deserialize)]
struct MemberSpec {
    slot_size: Pt,
    slots: Vec<Pt>,
    slot_frames: Vec<String>,
    slot_frame: String,
    contents: Vec<Pt>,
    face_zone: Zone,
    face: Face,
    name: Text,
    bars: Vec<Bar>,
    bar_top: i32,
    bar_rows: i32,
    levels: Levels,
    weight: Weight,
    item_name: ItemName,
    eye: Toggle,
    injector: Injector,
}

#[derive(Deserialize)]
struct Face {
    at: Pt,
    image: String,
    dead: String,
}

#[derive(Deserialize)]
struct Text {
    at: Pt,
    colour: String,
}

#[derive(Deserialize)]
struct Bar {
    name: String,
    x: i32,
    image: String,
    max: Option<i32>,
}

#[derive(Deserialize)]
struct Levels {
    at: Pt,
    line: i32,
    labels: Vec<String>,
    values_x: i32,
}

#[derive(Deserialize)]
struct Weight {
    at: Pt,
    label: String,
    unit: String,
}

#[derive(Deserialize)]
struct ItemName {
    at: Pt,
    charge_x: i32,
}

#[derive(Deserialize)]
struct Toggle {
    at: Pt,
    zone: Zone,
    image: String,
    asleep: String,
}

#[derive(Deserialize)]
struct Injector {
    at: Pt,
    zone: Zone,
    image: String,
    used: String,
}

// ----------------------------------------------------------------------------------------
// The open screen's state (the App's: it is the game's, not the window's)

/// The screen while it is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    /// The shown member (`$101AE`, `$3ED28`): statuses are seen from it.
    pub shown: usize,
    /// Each member's injector animation: seconds left (`$101B8`).
    injector: [f32; 4],
}

impl Open {
    /// The screen opened on member `shown` (a right press on its face).
    pub fn new(shown: usize) -> Open {
        Open {
            shown,
            injector: [0.0; 4],
        }
    }

    /// Time passes (the play clock): the injectors' animations run down.
    pub fn tick(&mut self, dt: f32) {
        for t in &mut self.injector {
            *t = (*t - dt).max(0.0);
        }
    }
}

/// What a window pixel is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// Member `m`'s place: a slot, or a box of the crate or medi kit in its hand.
    Place(usize, Place),
    /// Member `m`'s face: a click shows that member.
    Face(usize),
    Eye(usize),
    Injector(usize),
    /// The screen, where nothing acts.
    Nothing,
}

/// A left press on `t` (`inv_input` `$107A0`, by what is held). With nothing held: a place's
/// item is lifted from a living member here, making it the shown member (`inv_pick`
/// `$10AA2`); a living member's face here shows it; the eye toggles sleep (`$10936`; retail's
/// disk, opening its save and load, is cut off with the side column). With an item held:
/// its own place puts it back; another place takes it (`World::move_item`: the shown
/// member's own places, or a member in range; a box only what its container holds),
/// swapping, the old item going onto the cursor (`inv_drop` `$10BBE`); the injector
/// consumes it (`World::inject`, `inv_mode1` `$10994`): food is gone, a flask empties and
/// stays on the cursor.
pub fn click(world: &mut World, open: &mut Open, held: &mut Held, t: Target) {
    match (t, *held) {
        (Target::Place(m, p), None) => {
            if world.can_lift(m) && world.item_at(m, p).is_some() {
                *held = Some((m, p));
                open.shown = m;
            }
        }
        (Target::Place(m, p), Some(h)) if h == (m, p) => *held = None,
        (Target::Place(m, p), Some(h)) => {
            let occupied = world.item_at(m, p).is_some();
            if world.move_item(h, (m, p)) {
                *held = occupied.then_some(h);
            }
        }
        // a member standing on this level only: the shown member leads when the screen
        // closes, and a dead or away one would close it at once and lead nobody
        (Target::Face(m), None)
            if world
                .party
                .get(m)
                .is_some_and(|mb| mb.alive() && mb.level == world.level.index) =>
        {
            open.shown = m
        }
        (Target::Eye(m), None) => {
            let r = world.reach(open.shown, m);
            if !matches!(r, Reach::Dead | Reach::Away) {
                let asleep = world.party[m].asleep;
                world.set_asleep(m, !asleep);
            }
        }
        (Target::Injector(m), Some(h)) => match world.inject(m, h) {
            Inject::Refused => {}
            Inject::Consumed => {
                *held = None;
                open.injector[m.min(3)] = INJECTOR_TIME;
            }
            Inject::Emptied => open.injector[m.min(3)] = INJECTOR_TIME,
        },
        _ => {}
    }
}

// ----------------------------------------------------------------------------------------
// The screen on the window

pub struct Screen {
    sheet: Sheet,
    spec: Spec,
    overlay: Overlay,
    sprites: Sprites,
    /// The damage displays' art (the strip's, `crate::damage`).
    badges: Option<damage::Art>,
}

impl Screen {
    /// The screen, if the bake has it (Shadoworlds).
    pub fn new(
        gpu: &Gpu,
        dir: &Path,
        format: ll_render::wgpu::TextureFormat,
    ) -> Result<Option<Screen>> {
        let Some((sheet, spec)) = Sheet::load::<Spec>(dir, "party_inventory") else {
            return Ok(None);
        };
        let mut overlay = Overlay::new(gpu, dir, format)?;
        overlay.anchor = Anchor::Center;
        Ok(Some(Screen {
            sheet,
            spec,
            overlay,
            sprites: Sprites::new(dir),
            badges: damage::Art::load(dir),
        }))
    }

    /// Compose the screen for `open` at `scale` (shrunk to fit the window), the view around
    /// it dimmed, each member's damage numbers `damage[m]` (`crate::damage`); None hides it.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        open: Option<&Open>,
        held: Held,
        damage: &[Badges],
        size: (u32, u32),
        scale: u32,
    ) {
        let Some(open) = open else {
            self.overlay.set_canvas(gpu, None);
            return;
        };
        self.overlay.scale = Some(scale as f32);
        let c = self.compose(world, open, held, damage);
        self.overlay.set_canvas(gpu, Some(&c));
        let (w, h) = (size.0 as f32, size.1 as f32);
        self.overlay.backdrop = Some(Backdrop {
            colour: [0, 0, 0],
            alpha: DIM,
            solid: [w, h, w, h],
            fade: [0.0; 4],
        });
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.overlay.draw(gpu, view, w, h, 1.0);
    }

    /// What window pixel `p` is on (None: off the screen). Zones as retail's tables, tested
    /// in its order: the slots, the content boxes (only while a crate or medi kit is in the
    /// hand: D-W10), the faces, the eyes, the injectors.
    pub fn hit(&self, world: &World, p: (f32, f32), (w, h): (u32, u32)) -> Option<Target> {
        let at = self.overlay.point_at(p, w, h, 1.0)?;
        let s = &self.spec.member;
        let [sw, sh] = s.slot_size;
        let [step_x, step_y] = self.spec.member_panel.step;
        for m in 0..world.party.len().min(4) {
            let o = (step_x * m as i32, step_y * m as i32);
            if let Some(k) = s
                .slots
                .iter()
                .position(|q| in_zone([q[0], q[1], sw, sh], o, at))
            {
                return Some(Target::Place(m, Place::Slot(k)));
            }
            if world.open_container(m).is_some()
                && let Some(k) =
                    (s.contents.iter()).position(|q| in_zone([q[0], q[1], sw, sh], o, at))
            {
                return Some(Target::Place(m, Place::Content(k)));
            }
            if in_zone(s.face_zone, o, at) {
                return Some(Target::Face(m));
            }
            if in_zone(s.eye.zone, o, at) {
                return Some(Target::Eye(m));
            }
            if in_zone(s.injector.zone, o, at) {
                return Some(Target::Injector(m));
            }
        }
        Some(Target::Nothing)
    }

    /// The pointer on this screen (the arrow, in the inventory palette) and its hotspot.
    pub fn pointer(&mut self) -> Option<(&Image, (u16, u16))> {
        self.sheet.image("pointer_arrow", 0).map(|i| (i, (0, 0)))
    }

    /// A piece at `at` moved by `o`.
    fn put(&mut self, c: &mut Canvas, name: &str, m: usize, o: (i32, i32), at: Pt) {
        if let Some(img) = self.sheet.image(name, m) {
            c.image(img, o.0 + at[0], o.1 + at[1]);
        }
    }

    /// Item `i`'s inventory icon at (x, y).
    fn icon(&mut self, c: &mut Canvas, world: &World, i: usize, x: i32, y: i32) {
        let Some(o) = world.level.objects.get(i) else {
            return;
        };
        if let Some(k) = world.item_icon(i, None)
            && let Some(img) = self.sprites.icon(&o.type_name, k)
        {
            c.image(img, x, y);
        }
    }

    /// The screen in retail pixels, in retail's drawing order (`inv_draw_all` `$10F7E`).
    fn compose(&mut self, world: &World, open: &Open, held: Held, damage: &[Badges]) -> Canvas {
        let [_, h] = self.spec.screen;
        let mut c = Canvas::new(MEMBERS_W as u32, h as u32);
        self.put(&mut c, "background", 0, (0, 0), [0, 0]);
        for m in 0..world.party.len().min(4) {
            self.member(&mut c, world, open, held, m);
            // a member the shown one can't give to (out of sight or reach): its panel in
            // grey, so it reads as out of reach rather than broken (D-W16)
            if matches!(
                world.reach(open.shown, m),
                Reach::OutOfRange | Reach::Unseen
            ) {
                let [sx, sy] = self.spec.member_panel.step;
                let [pw, ph] = self.spec.member_panel.size;
                // the eye and the injector stand right of the panel's size, its border past
                // them
                let s = &self.spec.member;
                let right = (s.eye.zone[0] + s.eye.zone[2])
                    .max(s.injector.zone[0] + s.injector.zone[2])
                    .max(pw)
                    + GREY_BORDER;
                grey(&mut c, (sx * m as i32, sy * m as i32, right, ph));
            }
            let d = damage.get(m).copied().unwrap_or_default();
            self.damage(&mut c, world, m, d);
        }
        c
    }

    /// Member `m`'s panel.
    fn member(&mut self, c: &mut Canvas, world: &World, open: &Open, held: Held, m: usize) {
        let [sx, sy] = self.spec.member_panel.step;
        let o = (sx * m as i32, sy * m as i32);
        let mb = &world.party[m];
        let art = world.member_look(m).min(3);
        let status = world.reach(open.shown, m);
        let here = mb.level == world.level.index;
        let container = world.open_container(m);
        let s = &self.spec.member;
        let (face, dead, fat) = (s.face.image.clone(), s.face.dead.clone(), s.face.at);
        // the name, always
        let ink = self.sheet.colour(&s.name.colour.clone(), art);
        let at = s.name.at;
        let name: String = mb.sheet.name.to_uppercase().chars().take(8).collect();
        self.sheet.text(c, &name, o.0 + at[0], o.1 + at[1], ink);
        // the face (or the skull), unless away or a container's boxes stand there
        match status {
            Reach::Dead => self.put(c, &dead, art, o, fat),
            Reach::Away => {}
            _ if container.is_none() => self.put(c, &face, art, o, fat),
            _ => {}
        }
        self.bars(c, world, m, o);
        self.levels(c, world, m, o);
        // the eye and the injector, alive and not away
        if !matches!(status, Reach::Dead | Reach::Away) {
            let s = &self.spec.member;
            let eye = if mb.asleep {
                &s.eye.asleep
            } else {
                &s.eye.image
            };
            let (eye, eat) = (eye.clone(), s.eye.at);
            let used = open.injector.get(m).is_some_and(|&t| t > 0.0);
            let inj = if used {
                &s.injector.used
            } else {
                &s.injector.image
            };
            let (inj, iat) = (inj.clone(), s.injector.at);
            self.put(c, &eye, art, o, eat);
            self.put(c, &inj, art, o, iat);
        }
        // the weight, or in the panel the held item came from its name and charge
        if here {
            match held.filter(|&(hm, _)| hm == m) {
                Some((hm, p)) => self.held_line(c, world, hm, p, o),
                None => self.weight(c, world, m, o),
            }
        }
        // the slot frames (retail: status 4 only; ours for every member here, its panel in
        // grey below when out of reach: D-W16), the icons (any member here), the held one
        // lifted
        let s = &self.spec.member;
        let (slots, frames, frame) = (s.slots.clone(), s.slot_frames.clone(), s.slot_frame.clone());
        let contents = s.contents.clone();
        let framed = matches!(status, Reach::InRange | Reach::OutOfRange | Reach::Unseen);
        if framed {
            for (k, q) in slots.iter().enumerate() {
                let f = frames.get(k).unwrap_or(&frame).clone();
                self.put(c, &f, art, o, *q);
            }
        }
        if here {
            for (k, q) in slots.iter().enumerate() {
                let Some(i) = world.slot(m, k) else { continue };
                if held != Some((m, Place::Slot(k))) {
                    self.icon(c, world, i, o.0 + q[0], o.1 + q[1]);
                }
            }
        }
        // a crate's or medi kit's boxes, over the face
        if let Some(ct) = container {
            for (k, q) in contents.iter().enumerate() {
                if framed {
                    self.put(c, &frame, art, o, *q);
                }
                if let Some(i) = world.content(ct, k)
                    && held != Some((m, Place::Content(k)))
                {
                    self.icon(c, world, i, o.0 + q[0], o.1 + q[1]);
                }
            }
        }
    }

    /// Member `m`'s damage numbers (ours: retail shows them on the face, `$147B2`): the
    /// damage it dealt on the strip's block over its hand and slot-1 boxes, where the strip
    /// puts it by them; the damage it took in the strip's reticle, the ring just left of the
    /// HP bar (over the face's edge: the red number reads there, not on the bars), centred
    /// on the bar's height. Not for a dead member, as on the strip.
    fn damage(&mut self, c: &mut Canvas, world: &World, m: usize, d: Badges) {
        if world.party[m].life == ll_sim::sheet::Life::Dead {
            return;
        }
        let [sx, sy] = self.spec.member_panel.step;
        let o = (sx * m as i32, sy * m as i32);
        let s = &self.spec.member;
        let hand = s.slots.first().copied().unwrap_or([0, 0]);
        let hp = s.bars.iter().find(|b| b.name == "hp");
        let hp_x = hp.map_or(0, |b| b.x);
        let (top, rows) = (s.bar_top, s.bar_rows);
        let pal = world.data.levels[world.level.index].palette;
        let Some(art) = self.badges.as_mut() else {
            return;
        };
        if let Some(b) = d.dealt
            && let Some(img) = art.badge(false, b.amount, pal)
        {
            let (x, y) = (o.0 + hand[0], o.1 + hand[1] + DEALT_BELOW);
            damage::blend(c, &img, x, y, b.opacity());
        }
        if let Some(b) = d.taken
            && let Some(img) = art.badge(true, b.amount, pal)
        {
            let right = damage::opaque_columns(&img).map_or(img.w, |(_, r)| r + 1);
            let x = o.0 + hp_x - right;
            let y = o.1 + top + (rows - img.h) / 2;
            damage::blend(c, &img, x, y, b.opacity());
        }
    }

    /// The four bars (`inv_draw_bars` `$11470`): q = ((v·16/max)·22 + 8)/16, capped at 21;
    /// q + 1 rows of the lit art from the bottom; nothing at v = 0.
    fn bars(&mut self, c: &mut Canvas, world: &World, m: usize, o: (i32, i32)) {
        let sh = &world.party[m].sheet;
        let max_food = world.rules.rules().party.max_food;
        let (top, rows) = (self.spec.member.bar_top, self.spec.member.bar_rows);
        let bars: Vec<(String, i32, i32, i32)> = (self.spec.member.bars.iter())
            .map(|b| {
                let (v, max) = match b.name.as_str() {
                    "hp" => (sh.hp, sh.max_hp),
                    "strength" => (sh.strength, sh.max_strength),
                    "food" => (sh.food, b.max.unwrap_or(max_food)),
                    "battery" => world.battery(m),
                    _ => (0, 0),
                };
                (b.image.clone(), b.x, v, max)
            })
            .collect();
        for (img, x, v, max) in bars {
            if let Some(img) = self.sheet.image(&img, 0) {
                bar(c, img, (o.0 + x, o.1 + top), rows, v, max);
            }
        }
    }

    /// COMBAT LVL and TECH LVL, their values in two digits (`$11386`).
    fn levels(&mut self, c: &mut Canvas, world: &World, m: usize, o: (i32, i32)) {
        let sh = &world.party[m].sheet;
        let l = &self.spec.member.levels;
        let (labels, [x, y], line, vx) = (l.labels.clone(), l.at, l.line, l.values_x);
        let (label, value) = (self.sheet.colour("label", 0), self.sheet.colour("value", 0));
        for (k, (t, v)) in labels
            .iter()
            .zip([sh.combat_level, sh.magic_level])
            .enumerate()
        {
            let y = o.1 + y + k as i32 * line;
            self.sheet.text(c, t, o.0 + x, y, label);
            self.sheet
                .text(c, &format!("{:02}", v.clamp(0, 99)), o.0 + vx, y, value);
        }
    }

    /// "TOTAL WEIGHT:000.00 KG." (`inv_draw_weight` `$FEA0`): the label in the label colour,
    /// the value's while overloaded; the figure in quarter kilograms.
    fn weight(&mut self, c: &mut Canvas, world: &World, m: usize, o: (i32, i32)) {
        let w = &self.spec.member.weight;
        let (label, unit, [x, y]) = (w.label.clone(), w.unit.clone(), w.at);
        let value = self.sheet.colour("value", 0);
        let ink = if world.party[m].overloaded {
            value
        } else {
            self.sheet.colour("label", 0)
        };
        let q = world.carried_weight(m).max(0);
        let figure = format!(
            "{:03}.{}{}",
            (q / 4).min(999),
            ["00", "25", "50", "75"][(q % 4) as usize],
            unit
        );
        let x = self.sheet.text(c, &label, o.0 + x, o.1 + y, ink);
        self.sheet.text(c, &figure, x, o.1 + y, value);
    }

    /// The held item's name (`$FEB0`), and its charge "cc/mm" for the types that show one
    /// (`Rules::items.charge_shown`; `$FF04`: full in the value colour, else the label's).
    fn held_line(&mut self, c: &mut Canvas, world: &World, m: usize, p: Place, o: (i32, i32)) {
        let Some(i) = world.item_at(m, p) else { return };
        let n = &self.spec.member.item_name;
        let ([x, y], cx) = (n.at, n.charge_x);
        let name = world
            .name_of(i)
            .unwrap_or_else(|| "UNKNOWN".into())
            .to_uppercase();
        let ink = self.sheet.colour("item_name", 0);
        self.sheet.text(c, &name, o.0 + x, o.1 + y, ink);
        let ob = &world.level.objects[i];
        let shown = (world.rules.rules().items.charge_shown).contains(&ob.type_name);
        if shown {
            let full = ob.charges >= ob.max_charges;
            let ink = self.sheet.colour(if full { "value" } else { "label" }, 0);
            // "COLT :50/50", "BATTERY:50/50": the colon a glyph before the figure
            let t = format!(
                ":{:02}/{:02}",
                ob.charges.clamp(0, 99),
                ob.max_charges.min(99)
            );
            let colon = self.sheet.text_width(":");
            self.sheet.text(c, &t, o.0 + cx - colon, o.1 + y, ink);
        }
    }
}

/// Rows `r0..r1` of `img` with its top-left at (x, y): the rows keep their place.
/// A bar (`inv_draw_bars` `$11470`) of `rows` rows at (x, y) for `v` of `max`: retail lights
/// q + 1 rows of the art from the bottom, q = ((v·16/max)·rows + 8)/16 capped at rows − 1, and
/// shows nothing at v = 0, so a low bar reads as thinner lines, not a shorter bar. Ours (the
/// user, 2026-12-19; D-W17) draws every line, the unlit ones in grey (`BAR_GREY` of their
/// brightness), and the bottom double line, zero, always in the bar's colour.
pub(crate) fn bar(c: &mut Canvas, img: &Image, (x, y): (i32, i32), rows: i32, v: i32, max: i32) {
    bar_wide(c, img, (x, y), img.w as i32, rows, v, max);
}

/// `bar`, its lines stretched (or shrunk) to `width` pixels across: the art's opaque columns
/// sampled nearest (Shadoworlds' sheet's wider bars).
pub(crate) fn bar_wide(
    c: &mut Canvas,
    img: &Image,
    (x, y): (i32, i32),
    width: i32,
    rows: i32,
    v: i32,
    max: i32,
) {
    let lit = if v > 0 && max > 0 {
        (((v.min(max) * 16 / max) * rows + 8) / 16).min(rows - 1) + 1
    } else {
        0
    }
    .max(BAR_BASE);
    let w = img.w as i32;
    // the art's drawn width (its lines start at column 0), and the column a pixel samples
    let drawn = (0..w)
        .rev()
        .find(|&px| (0..img.h as i32).any(|r| img.rgba[((r * w + px) * 4 + 3) as usize] >= 128))
        .map_or(w, |px| px + 1);
    let (drawn, width) = if width == w { (w, w) } else { (drawn, width) };
    for r in 0..rows.min(img.h as i32) {
        for px in 0..width {
            let i = ((r * w + px * drawn / width) * 4) as usize;
            if img.rgba[i + 3] < 128 {
                continue;
            }
            let p = [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]];
            let ink = if r < rows - lit {
                let l =
                    (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) * BAR_GREY;
                let l = l.round() as u8;
                [l, l, l]
            } else {
                p
            };
            c.put(x + px, y + r, ink);
        }
    }
}

/// The bars' unlit lines: this much of their brightness, grey.
const BAR_GREY: f32 = 0.45;
/// The bottom double line of a bar (zero), always lit.
const BAR_BASE: i32 = 2;

/// The members' column of retail's screen, its border included (x 0–258; the side column
/// from x 263 is cut off).
const MEMBERS_W: i32 = 259;

/// How far the member panel's border reaches past its eye and injector (retail pixels).
const GREY_BORDER: i32 = 3;

/// The canvas's pixels in `(x, y, w, h)` turned to grey (their luma), alpha kept.
fn grey(c: &mut Canvas, (x0, y0, w, h): (i32, i32, i32, i32)) {
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let p = c.pixel(x, y);
            if p[3] == 0 {
                continue;
            }
            let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).round() as u8;
            c.put(x, y, [l, l, l]);
            c.set_alpha(x, y, p[3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    /// The bar's rows (`inv_bar` `$114C4`): half of the maximum lights 12 of 22 rows (q 11),
    /// the maximum all 22 (q capped at 21).
    #[test]
    fn bar_rows() {
        let q = |v: i32, max: i32| (((v * 16 / max) * 22 + 8) / 16).min(21) + 1;
        assert_eq!(q(10, 20), 12);
        assert_eq!(q(20, 20), 22);
        assert_eq!(q(1, 70), 1);
    }

    /// The layout reads, and the screen's clicks follow retail: lifting another member's
    /// item makes it the shown member; a drop on an occupied slot swaps, the old item on
    /// the cursor; the item's own slot puts it back.
    #[test]
    fn lift_swap_and_put_back() {
        let Some(dir) = common::bake("shadoworlds") else {
            return;
        };
        assert!(Sheet::load::<Spec>(&dir, "party_inventory").is_some());
        let Some(mut w) = common::wizard_in("......\n......\n......", 0.5, 0.5) else {
            return;
        };
        let a = common::give(&mut w, 0, "tfood", 3, serde_json::json!({}));
        let b = common::give(&mut w, 0, "tfood", 5, serde_json::json!({}));
        let mut open = Open::new(0);
        let mut held = None;
        let slot = |k| Target::Place(0, Place::Slot(k));
        click(&mut w, &mut open, &mut held, slot(3));
        assert_eq!(held, Some((0, Place::Slot(3))));
        click(&mut w, &mut open, &mut held, slot(5));
        assert_eq!((w.slot(0, 5), w.slot(0, 3)), (Some(a), Some(b)));
        assert_eq!(
            held,
            Some((0, Place::Slot(3))),
            "the swapped-out item on the cursor"
        );
        click(&mut w, &mut open, &mut held, slot(3));
        assert_eq!(held, None, "put back");
    }
}
