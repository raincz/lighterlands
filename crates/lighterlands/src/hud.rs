//! The game's panels over the view: the character panel (top left, or right of the player
//! panel's corner when the bake has one: `player_panel.rs`), the inventory panel (under it,
//! toggled), the WIZARD panel (top right), the item on the cursor and the message plaque.
//! Our own panels in the plaque style (`ll_render::ui`), not retail's screen art, laid out
//! after retail's: the member panel's hand and shield boxes beside the stats, the
//! inventory screen's ring of slots, worn shield, container boxes and sheet (party.md,
//! Inventory; interaction.md, Containers). Items show as retail's 16×16 inventory icons
//! (`ll_sim::icon`), or as their world sprite when their type has none.
//!
//! The panels only show the world and say where a click landed (`Zone`); main.rs turns
//! clicks into the member's commands.

use anyhow::Result;
use ll_render::Gpu;
use ll_render::ui::{self, Anchor, Canvas, Font, Overlay, PLAQUE_DARK, PLAQUE_INK, Signs, Sprites};
use ll_sim::World;
use ll_sim::behaviour::ItemKind;
use ll_sim::items::{ARMOUR_SLOT, HAND};
use ll_sim::sheet::Life;
use std::path::Path;

/// Where a click on a panel landed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    /// One of the member's 17 inventory slots (0 the hand, 16 the worn shield).
    Slot(usize),
    /// Box `k` of the container (chest or book) in the hand.
    Content(usize),
    /// The character itself (name and bars): eats or drinks the item on the cursor (retail's
    /// mouth zone), else opens or closes the inventory.
    Body,
    /// Rotate the ring of slots 0–15 by this many steps (retail's panel buttons 0 and 1).
    Rotate(i32),
    /// Eat or drink the hand item (panel button 6).
    Eat,
    /// Light or put out the torch in the hand (panel button 3 held).
    Torch,
    /// Go to sleep, or wake up.
    Sleep,
    /// A line of the WIZARD panel: row and text column.
    Menu(usize, Option<usize>),
}

/// What the panels show besides the world: the front end's state.
pub struct View<'a> {
    /// The member shown (the wizard).
    pub member: Option<usize>,
    pub inventory: bool,
    /// The slot whose item is on the cursor.
    pub held: Option<usize>,
    /// The WIZARD panel's lines and look.
    pub menu: Option<(&'a [String], ui::Style)>,
    /// A message (sign, inspection) in the middle of the view, and how it is shown (a sign:
    /// retail's box in the level's colours, `Hud::sign_style`).
    pub message: Option<(&'a [String], ui::Style)>,
    pub cursor: Option<(f32, f32)>,
    /// The window x of the character and inventory panels' left edge.
    pub left: i32,
}

type Rect = (i32, i32, i32, i32);

// Panel pixels are retail pixels (`ui`): a glyph of the small font 5×5 in a 6×6 cell (the
// 8×8 font's where the bake has no small font), an icon pixel one. The layouts follow the
// font's metrics (`Metrics`).

/// An item box: 1 px bevels around 16×16 (a 16×16 icon at 1:1).
const BOX: i32 = 18;
const GAP: i32 = 1;
const MARGIN: i32 = 5;

/// The panels' measures from the font: its advance and cell height.
#[derive(Clone, Copy)]
struct Metrics {
    adv: i32,
    th: i32,
}

impl Metrics {
    fn of(font: Option<&Font>) -> Metrics {
        font.map_or(Metrics { adv: 6, th: 6 }, |f| Metrics {
            adv: f.advance(),
            th: f.height(),
        })
    }

    /// The panels' width: room for 30 characters a line.
    fn w(self) -> i32 {
        30 * self.adv + 2 * MARGIN
    }

    /// A text line's pitch in the panels: the cell and a row (the small font: 5 rows of
    /// letters, 2 between).
    fn row(self) -> i32 {
        self.th + 1
    }

    /// The character panel's hand and worn boxes' pitch: room for a 4-letter label under
    /// each.
    fn labelled(self) -> i32 {
        4 * self.adv + 6
    }

    /// A raised button's height: a face row above the glyph's cell (whose last row is
    /// blank) and the bevels.
    fn button(self) -> i32 {
        self.th + 3
    }

    fn width(self, text: &str) -> i32 {
        text.chars().count() as i32 * self.adv
    }
}

const BOX_FILL: [u8; 3] = [92, 44, 12];
/// The hand's box, and a book's current page.
const HAND_FILL: [u8; 3] = [150, 76, 24];
const HP: [u8; 3] = [200, 40, 30];
const FORCE: [u8; 3] = [70, 100, 230];
const FOOD: [u8; 3] = [110, 170, 40];
const WATER: [u8; 3] = [70, 180, 220];

pub struct Hud {
    font: Option<Font>,
    /// The bake's sign message colours (None: our orange plaque).
    signs: Option<Signs>,
    sprites: Sprites,
    sheet: Overlay,
    inv: Overlay,
    menu: Overlay,
    held: Overlay,
    message: Overlay,
    sheet_zones: Vec<(Rect, Zone)>,
    inv_zones: Vec<(Rect, Zone)>,
    /// The member whose inventory is shown (open chests and books show open).
    shown: Option<usize>,
}

impl Hud {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Hud> {
        let overlay = |anchor| -> Result<Overlay> {
            let mut o = Overlay::new(gpu, dir, format)?;
            o.anchor = anchor;
            Ok(o)
        };
        Ok(Hud {
            font: Font::load(dir),
            signs: Signs::load(dir),
            sprites: Sprites::new(dir),
            sheet: overlay(Anchor::TopLeft)?,
            inv: overlay(Anchor::TopLeft)?,
            menu: overlay(Anchor::TopRight)?,
            held: overlay(Anchor::TopLeft)?,
            message: overlay(Anchor::Center)?,
            sheet_zones: Vec::new(),
            inv_zones: Vec::new(),
            shown: None,
        })
    }

    /// Draw every panel at `scale` screen pixels per panel pixel (the plaque scale,
    /// `settings::Scales`).
    pub fn set_scale(&mut self, scale: u32) {
        for o in [
            &mut self.sheet,
            &mut self.inv,
            &mut self.menu,
            &mut self.held,
            &mut self.message,
        ] {
            o.scale = Some(scale as f32);
        }
    }

    /// Compose the panels for this frame (a panel is uploaded only when it changed).
    pub fn update(&mut self, gpu: &Gpu, world: &World, v: &View, size: (u32, u32), zoom: f32) {
        let (w, h) = size;
        let hovered = v.cursor.and_then(|c| self.zone_at(c, size, zoom));
        let m = v.member.filter(|&m| m < world.party.len());
        self.shown = m.filter(|_| v.inventory);
        self.sheet.anchor = Anchor::At(v.left, 8);
        if let Some(m) = m {
            let (c, z) = self.compose_sheet(world, m, v.held);
            self.sheet.set_canvas(gpu, Some(&c));
            self.sheet_zones = z;
        } else {
            self.sheet.set_canvas(gpu, None);
            self.sheet_zones.clear();
        }
        match m.filter(|_| v.inventory) {
            Some(m) => {
                let (c, z) = self.compose_inventory(world, m, v.held, hovered);
                self.inv.set_canvas(gpu, Some(&c));
                self.inv_zones = z;
                let below = self.sheet.rect(w, h, zoom).map_or(8.0, |r| r.1 + r.3 + 6.0);
                self.inv.anchor = Anchor::At(v.left, below as i32);
            }
            None => {
                self.inv.set_canvas(gpu, None);
                self.inv_zones.clear();
            }
        }
        self.menu.set_message(gpu, v.menu);
        // the item on the cursor, beside the pointer
        let held = m
            .zip(v.held)
            .zip(v.cursor)
            .and_then(|((m, s), c)| Some((self.item_box(world, m, s)?, c)));
        match held {
            Some((c, p)) => {
                self.held.anchor = Anchor::At(p.0 as i32 + 12, p.1 as i32 + 12);
                self.held.set_canvas(gpu, Some(&c));
            }
            None => self.held.set_canvas(gpu, None),
        }
        self.message.set_message(gpu, v.message);
    }

    /// How a sign's message is shown on a level in `palette`: retail's box in that palette's
    /// colours, all dark when the sign's cell is (docs/ui.md, Messages).
    pub fn sign_style(&self, palette: u16, dark: bool) -> ui::Style {
        Signs::style(self.signs.as_ref(), palette, dark)
    }

    /// Draw the panels over the finished frame.
    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32, z: f32) {
        for o in [
            &self.sheet,
            &self.inv,
            &self.menu,
            &self.held,
            &self.message,
        ] {
            o.draw(gpu, view, w, h, z);
        }
    }

    /// Is window pixel `p` on a panel (so a click there isn't a click on the world)?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32), zoom: f32) -> bool {
        [&self.sheet, &self.inv, &self.menu]
            .iter()
            .any(|o| o.contains(p, w, h, zoom))
    }

    /// The panel zone under window pixel `p`.
    pub fn zone_at(&self, p: (f32, f32), (w, h): (u32, u32), zoom: f32) -> Option<Zone> {
        if self.menu.contains(p, w, h, zoom) {
            return Some(Zone::Menu(
                self.menu.line_at(p, w, h, zoom)?,
                self.menu.column_at(p, w, h, zoom),
            ));
        }
        for (o, zones) in [
            (&self.inv, &self.inv_zones),
            (&self.sheet, &self.sheet_zones),
        ] {
            if let Some((x, y)) = o.point_at(p, w, h, zoom) {
                return zones
                    .iter()
                    .find(|((zx, zy, zw, zh), _)| {
                        x >= *zx && y >= *zy && x < zx + zw && y < zy + zh
                    })
                    .map(|&(_, z)| z);
            }
        }
        None
    }

    /// The item's inventory icon (16×16 at 1:1, as retail draws it), or its world sprite (the
    /// frame the world draws, in the level's palette) if its type has no icon.
    fn draw_item(&mut self, c: &mut Canvas, world: &World, i: usize, r: Rect) {
        let Some(o) = world.level.objects.get(i) else {
            return;
        };
        if let Some(k) = world.item_icon(i, self.shown)
            && let Some(img) = self.sprites.icon(&o.type_name, k)
        {
            c.image_in(img, r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2);
            return;
        }
        let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
            return;
        };
        let pal = world.data.levels[world.level.index].palette;
        let f = st.facing(o.facing as usize);
        let mut frame = o.frame as usize;
        if self.sprites.get(&o.type_name, f, frame, pal).is_none() {
            frame = 0;
        }
        if let Some(img) = self.sprites.get(&o.type_name, f, frame, pal) {
            c.image_in(img, r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2);
        }
    }

    /// An item box at (x, y) showing member `m`'s slot `s`; `light` for the hand.
    #[allow(clippy::too_many_arguments)]
    fn slot_box(
        &mut self,
        c: &mut Canvas,
        world: &World,
        m: usize,
        s: usize,
        (x, y): (i32, i32),
        held: Option<usize>,
        zones: &mut Vec<(Rect, Zone)>,
    ) {
        let fill = if held == Some(s) {
            PLAQUE_INK
        } else if s == HAND {
            HAND_FILL
        } else {
            BOX_FILL
        };
        c.sunken(x, y, BOX, BOX, fill);
        if let Some(i) = world.slot(m, s) {
            self.draw_item(c, world, i, (x, y, BOX, BOX));
        }
        zones.push(((x, y, BOX, BOX), Zone::Slot(s)));
    }

    /// The character panel: name and state, the hand and worn-shield boxes, HP, FORCE, food
    /// and water as numbers and bars.
    fn compose_sheet(
        &mut self,
        world: &World,
        m: usize,
        held: Option<usize>,
    ) -> (Canvas, Vec<(Rect, Zone)>) {
        let (mb, r) = (&world.party[m], &world.rules.rules().party);
        let sh = &mb.sheet;
        let font = self.font.take();
        let f = font.as_ref();
        let mt = Metrics::of(f);
        let w = mt.w();
        // the boxes under the name, their labels under them; the stats beside, a row each
        let top = 3 + mt.th + 2;
        let label_y = top + BOX + 2;
        let stat = mt.row();
        let h = (label_y + mt.th).max(top + 4 * stat) + 3;
        let mut c = Canvas::plaque(w as u32, h as u32);
        let mut zones = Vec::new();
        c.text(f, MARGIN, 3, &sh.name, PLAQUE_INK);
        let state = match mb.life {
            Life::Dying(_) => "DYING",
            Life::Dead => "DEAD",
            Life::Reviving(_) => "REVIVING",
            Life::Alive if mb.asleep => "ASLEEP",
            Life::Alive if mb.overloaded => "OVERLOADED",
            Life::Alive if mb.attack.is_some() => "ATTACKING",
            Life::Alive => "",
        };
        c.text(f, w - MARGIN - mt.width(state), 3, state, PLAQUE_DARK);
        for (k, (s, label)) in [(HAND, "HAND"), (ARMOUR_SLOT, "WORN")]
            .into_iter()
            .enumerate()
        {
            let x = MARGIN + k as i32 * mt.labelled();
            self.slot_box(&mut c, world, m, s, (x, top), held, &mut zones);
            c.text(f, x + 1, label_y, label, PLAQUE_INK);
        }
        let frac = |v: i32, max: i32| v as f32 / max.max(1) as f32;
        let rows = [
            (
                "HP",
                format!("{}/{}", sh.hp, sh.max_hp),
                frac(sh.hp, sh.max_hp),
                HP,
            ),
            (
                "FORCE",
                sh.force.to_string(),
                frac(sh.force, r.max_force),
                FORCE,
            ),
            ("FOOD", sh.food.to_string(), frac(sh.food, r.max_food), FOOD),
            (
                "WATER",
                sh.water.to_string(),
                frac(sh.water, r.max_water),
                WATER,
            ),
        ];
        let x0 = MARGIN + 2 * mt.labelled() + 4;
        for (k, (label, value, frac, col)) in rows.into_iter().enumerate() {
            let y = top + k as i32 * stat;
            c.text(f, x0, y, label, PLAQUE_INK);
            c.text(f, x0 + 6 * mt.adv, y, &value, PLAQUE_INK);
            let bx = x0 + 15 * mt.adv;
            c.bar(bx, y, w - MARGIN - bx, mt.th - 1, frac, col);
        }
        self.font = font;
        // everything but the boxes is the character
        zones.push(((0, 0, w, h), Zone::Body));
        (c, zones)
    }

    /// The inventory panel: the ring of slots 0–15 (the hand first, highlighted) with its
    /// rotate buttons, the worn shield, the hand container's six boxes, the sheet, the
    /// buttons, and what the item under the pointer (or on the cursor, or in the hand) is.
    fn compose_inventory(
        &mut self,
        world: &World,
        m: usize,
        held: Option<usize>,
        hovered: Option<Zone>,
    ) -> (Canvas, Vec<(Rect, Zone)>) {
        let mb = &world.party[m];
        let (sh, rules) = (&mb.sheet, world.rules.rules());
        let font = self.font.take();
        let f = font.as_ref();
        let mt = Metrics::of(f);
        let (w, bh) = (mt.w(), mt.button());
        // the heights: title, ring, worn and container boxes, sheet lines, buttons, item line
        // (kept tight: at 1280×720, 3X, the two panels end above a bottom-row member panel)
        let ring = 3 + mt.th + 3;
        let worn = ring + 2 * (BOX + GAP) + 2;
        let sheet = worn + BOX + mt.th + 3;
        let buttons = sheet + 4 * mt.row();
        let rule = buttons + bh + 2;
        let h = rule + 2 + mt.th + 2;
        let mut c = Canvas::plaque(w as u32, h as u32);
        let mut zones = Vec::new();
        c.text(f, MARGIN, 3, "INVENTORY", PLAQUE_INK);
        for (k, (label, n)) in [("<", -1), (">", 1)].into_iter().enumerate() {
            let x = w - MARGIN - 2 * (bh + 1) + k as i32 * (bh + 1);
            c.raised(x, 2, bh, bh);
            c.text(f, x + (bh - mt.adv + 2) / 2, 4, label, PLAQUE_INK);
            zones.push(((x, 2, bh, bh), Zone::Rotate(n)));
        }
        for s in 0..16 {
            let (col, row) = (s as i32 % 8, s as i32 / 8);
            let p = (MARGIN + col * (BOX + GAP), ring + row * (BOX + GAP));
            self.slot_box(&mut c, world, m, s, p, held, &mut zones);
        }
        let y = worn;
        self.slot_box(&mut c, world, m, ARMOUR_SLOT, (MARGIN, y), held, &mut zones);
        c.text(f, MARGIN + 1, y + BOX + 1, "WORN", PLAQUE_INK);
        // the hand container's boxes (only a chest or a book opens: interaction.md)
        let container = world
            .slot_object(m, HAND)
            .and_then(|o| o.item_kind())
            .filter(|k| matches!(k, ItemKind::Chest | ItemKind::Book));
        if container.is_some() {
            let inside = world.slot(m, HAND).map(|i| world.contents(i).to_vec());
            let inside = inside.unwrap_or_default();
            let n = rules.items.container_slots;
            // a book's current page (the one a cast reads): its box in the hand's colour,
            // marked by a bar above it (an icon covers the box)
            let page = world
                .slot_object(m, HAND)
                .filter(|_| container == Some(ItemKind::Book))
                .map(|o| o.page as usize);
            for k in 0..n {
                let x = MARGIN + (k as i32 + 2) * (BOX + GAP);
                let fill = if page == Some(k) { HAND_FILL } else { BOX_FILL };
                c.sunken(x, y, BOX, BOX, fill);
                if page == Some(k) {
                    c.fill(x, y - 2, BOX, 1, PLAQUE_INK);
                }
                if let Some(&i) = inside.get(k) {
                    self.draw_item(&mut c, world, i, (x, y, BOX, BOX));
                }
                zones.push(((x, y, BOX, BOX), Zone::Content(k)));
            }
            let label = if container == Some(ItemKind::Book) {
                "PAGES"
            } else {
                "IN THE CHEST"
            };
            c.text(
                f,
                MARGIN + 2 * (BOX + GAP) + 1,
                y + BOX + 1,
                label,
                PLAQUE_INK,
            );
        }
        let xp = &rules.experience;
        let weight = world.carried_weight(m) as f32 / rules.party.weight_units_per_kg as f32;
        let cap = rules.party.capacity(sh.strength) as f32 / rules.party.weight_units_per_kg as f32;
        let lines = [
            format!(
                "COMBAT LVL {:<2} XP {}/{}",
                sh.combat_level,
                sh.combat_xp,
                xp.combat_to_next(sh.combat_level)
            ),
            format!(
                "MAGIK  LVL {:<2} XP {}/{}",
                sh.magic_level,
                sh.magic_xp,
                xp.magic_to_next(sh.magic_level)
            ),
            format!(
                "STRENGTH {}/{}  ARMOUR {}",
                sh.strength,
                sh.max_strength,
                world.armour(m)
            ),
            format!("WEIGHT {weight:.2}/{cap:.2} KG"),
        ];
        for (k, l) in lines.iter().enumerate() {
            c.text(f, MARGIN, sheet + k as i32 * mt.row(), l, PLAQUE_INK);
        }
        let y = buttons;
        let mut x = MARGIN;
        for (label, z) in [
            ("EAT", Zone::Eat),
            ("LIGHT", Zone::Torch),
            (if mb.asleep { "WAKE" } else { "SLEEP" }, Zone::Sleep),
        ] {
            let bw = mt.width(label) + 5;
            c.raised(x, y, bw, bh);
            c.text(f, x + 3, y + 2, label, PLAQUE_INK);
            zones.push(((x, y, bw, bh), z));
            x += bw + 3;
        }
        // what the item under the pointer is (else the one on the cursor, else the hand's)
        let shown = match hovered {
            Some(Zone::Slot(s)) => world.slot(m, s),
            Some(Zone::Content(k)) => world
                .slot(m, HAND)
                .and_then(|i| world.contents(i).get(k).copied()),
            _ => held.or(Some(HAND)).and_then(|s| world.slot(m, s)),
        };
        if let Some(text) = shown.map(|i| describe_item(world, m, i)) {
            c.text(f, MARGIN, rule + 2, &text, PLAQUE_INK);
        }
        c.fill(BX_RULE, rule, w - 2 * BX_RULE, 1, PLAQUE_DARK);
        self.font = font;
        (c, zones)
    }

    /// A box with the item in member `m`'s slot `s`, for the cursor.
    fn item_box(&mut self, world: &World, m: usize, s: usize) -> Option<Canvas> {
        let i = world.slot(m, s)?;
        // just the item, no box: it is being moved, not shown in a slot
        let mut c = Canvas::new(BOX as u32, BOX as u32);
        self.draw_item(&mut c, world, i, (0, 0, BOX, BOX));
        Some(c)
    }
}

/// The rule above the item line: inset from the panel's edges.
const BX_RULE: i32 = 2;

/// A scroll's spell and power for member `m`: the spell's name if `m` has the magic level
/// for it, else "SCROLL" (as retail names it, `$1902`), then its power, or SPENT.
fn describe_scroll(world: &World, m: usize, i: usize) -> String {
    let Some(o) = world.level.objects.get(i) else {
        return String::new();
    };
    let magic = &world.rules.rules().magic;
    let level = world.party.get(m).map_or(0, |mb| mb.sheet.magic_level);
    let name = o
        .spell()
        .and_then(|s| magic.spells.get(s))
        .filter(|sp| sp.min_level <= level)
        .map_or("SCROLL", |sp| sp.name.as_str());
    if o.spent() {
        format!("{name} SPENT")
    } else {
        format!("{name} {}/{}", o.charges, o.max_charges)
    }
}

/// One line about an item (member `m`'s, shown in its inventory): its type and what its
/// numbers mean for its kind. A scroll: its spell and power; a book: its current page (of
/// its six) and that page's scroll.
pub fn describe_item(world: &World, m: usize, i: usize) -> String {
    let Some(o) = world.level.objects.get(i) else {
        return String::new();
    };
    match o.item_kind() {
        Some(ItemKind::Scroll) => return describe_scroll(world, m, i),
        Some(ItemKind::Book) => {
            let page = match world.book_page(i) {
                Some(s) => describe_scroll(world, m, s),
                None => "EMPTY".to_string(),
            };
            return format!("BOOK P{} {page}", o.page + 1);
        }
        _ => {}
    }
    let name = o.type_name.to_uppercase();
    let it = o.beh.item;
    let detail = match it.map(|it| it.kind) {
        Some(ItemKind::Torch) => format!("FUEL {}{}", o.charges, if o.lit { " LIT" } else { "" }),
        Some(ItemKind::Food) => format!("FOOD +{}", o.charges),
        Some(ItemKind::Flask) => {
            let pot = &world.rules.rules().potions.frames;
            let what = pot.get(o.frame as usize).map_or("?", String::as_str);
            format!("{} {}", what.to_uppercase(), o.charges)
        }
        Some(ItemKind::Key) => format!("CODE {}", o.code),
        Some(ItemKind::Coin) => ["GOLD", "SILVER", "COPPER"]
            .get(o.frame as usize)
            .map_or(String::new(), |s| s.to_string()),
        Some(ItemKind::Shield) => format!(
            "ARMOUR {}",
            world.rules.rules().armour.shields.at(o.frame as i32)
        ),
        Some(ItemKind::Bow) => format!("CHARGES {}", o.charges),
        Some(ItemKind::Chest | ItemKind::Book) => format!("HOLDS {}", o.contents.len()),
        _ if it.and_then(|it| it.melee).is_some() => format!("CONDITION {}", o.charges),
        _ => String::new(),
    };
    if detail.is_empty() {
        name
    } else {
        format!("{name}  {detail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    /// The item line names a scroll by its spell (or SCROLL, beyond the member's magic
    /// level, as retail), with its power or SPENT; a book by its current page.
    #[test]
    fn scrolls_and_books_described() {
        let Some(mut w) = common::kitted_wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let book = w.slot(0, 13).unwrap();
        assert_eq!(describe_item(&w, 0, book), "BOOK P1 FIREBALL 50/50");
        w.level.objects[book].page = 4;
        assert_eq!(describe_item(&w, 0, book), "BOOK P5 FREEZE 50/50");
        let freeze = w.contents(book)[4];
        w.level.objects[freeze].charges = 1;
        assert_eq!(describe_item(&w, 0, freeze), "FREEZE SPENT");
        w.party[0].sheet.magic_level = 1;
        assert_eq!(describe_item(&w, 0, freeze), "SCROLL SPENT");
        let last = w.slot(0, 15).unwrap();
        w.level.objects[last].page = 5;
        assert_eq!(describe_item(&w, 0, last), "BOOK P6 EMPTY");
    }
}
