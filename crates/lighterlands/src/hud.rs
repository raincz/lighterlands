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
use ll_render::ui::{
    self, Anchor, Canvas, Font, GLYPH_W, Overlay, PLAQUE_DARK, PLAQUE_INK, PLAQUE_LIGHT, Sprites,
};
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
    /// A message (sign, inspection) in the middle of the view.
    pub message: Option<&'a [String]>,
    pub cursor: Option<(f32, f32)>,
    /// The window x of the character and inventory panels' left edge.
    pub left: i32,
}

type Rect = (i32, i32, i32, i32);

/// An item box: 2 px bevels around 32×32 (a 16×16 sprite at 2×).
const BOX: i32 = 36;
const GAP: i32 = 2;
/// The panels' width, in panel pixels.
const W: i32 = 322;
const MARGIN: i32 = 9;
/// Stat lines' pitch.
const ROW: i32 = 18;

const BOX_FILL: [u8; 3] = [92, 44, 12];
const HP: [u8; 3] = [200, 40, 30];
const FORCE: [u8; 3] = [70, 100, 230];
const FOOD: [u8; 3] = [110, 170, 40];
const WATER: [u8; 3] = [70, 180, 220];

pub struct Hud {
    font: Option<Font>,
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
        self.message
            .set_message(gpu, v.message.map(|m| (m, ui::Style::Plaque)));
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

    /// The item's inventory icon (16×16, each pixel 2×2 panel pixels: 32×32, two text lines
    /// tall, as retail's icon is two lines of its 8×8 font), or its world sprite (the frame
    /// the world draws, in the level's palette) if its type has no icon.
    fn draw_item(&mut self, c: &mut Canvas, world: &World, i: usize, r: Rect) {
        let Some(o) = world.level.objects.get(i) else {
            return;
        };
        if let Some(k) = world.item_icon(i, self.shown)
            && let Some(img) = self.sprites.icon(&o.type_name, k)
        {
            c.image_in(img, r.0 + 2, r.1 + 2, r.2 - 4, r.3 - 4);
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
            c.image_in(img, r.0 + 2, r.1 + 2, r.2 - 4, r.3 - 4);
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
            [150, 76, 24]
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
        let mut c = Canvas::plaque(W as u32, 104);
        let mut zones = Vec::new();
        let font = self.font.take();
        let f = font.as_ref();
        c.text(f, MARGIN + 1, 6, &sh.name, PLAQUE_INK);
        let state = match mb.life {
            Life::Dying(_) => "DYING",
            Life::Dead => "DEAD",
            Life::Reviving(_) => "REVIVING",
            Life::Alive if mb.asleep => "ASLEEP",
            Life::Alive if mb.overloaded => "OVERLOADED",
            Life::Alive if mb.attack.is_some() => "ATTACKING",
            Life::Alive => "",
        };
        let sw = state.len() as i32 * GLYPH_W;
        c.text(f, W - MARGIN - 1 - sw, 6, state, PLAQUE_DARK);
        for (k, (s, label)) in [(HAND, "HAND"), (ARMOUR_SLOT, "WORN")]
            .into_iter()
            .enumerate()
        {
            let x = MARGIN + k as i32 * (BOX + 4);
            self.slot_box(&mut c, world, m, s, (x, 26), held, &mut zones);
            c.text(f, x + 2, 66, label, PLAQUE_INK);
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
        let x0 = MARGIN + 2 * BOX + 4 + 10;
        for (k, (label, value, frac, col)) in rows.into_iter().enumerate() {
            let y = 26 + k as i32 * ROW;
            c.text(f, x0, y, label, PLAQUE_INK);
            c.text(f, x0 + 6 * GLYPH_W, y, &value, PLAQUE_INK);
            let bx = x0 + 16 * GLYPH_W;
            c.bar(bx, y + 2, W - MARGIN - bx, 12, frac, col);
        }
        self.font = font;
        // everything but the boxes is the character
        zones.push(((0, 0, W, 104), Zone::Body));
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
        const H: i32 = 298;
        let mut c = Canvas::plaque(W as u32, H as u32);
        let mut zones = Vec::new();
        let font = self.font.take();
        let f = font.as_ref();
        c.text(f, MARGIN + 1, 6, "INVENTORY", PLAQUE_INK);
        for (k, (label, n)) in [("<", -1), (">", 1)].into_iter().enumerate() {
            let x = W - MARGIN - 2 * 22 + k as i32 * 22;
            c.raised(x, 4, 20, 20);
            c.text(f, x + 6, 6, label, PLAQUE_INK);
            zones.push(((x, 4, 20, 20), Zone::Rotate(n)));
        }
        for s in 0..16 {
            let (col, row) = (s as i32 % 8, s as i32 / 8);
            let p = (MARGIN + col * (BOX + GAP), 28 + row * (BOX + GAP));
            self.slot_box(&mut c, world, m, s, p, held, &mut zones);
        }
        let y = 28 + 2 * (BOX + GAP) + 6;
        self.slot_box(&mut c, world, m, ARMOUR_SLOT, (MARGIN, y), held, &mut zones);
        c.text(f, MARGIN + 2, y + BOX + 2, "WORN", PLAQUE_INK);
        // the hand container's boxes (only a chest or a book opens: interaction.md)
        let container = world
            .slot_object(m, HAND)
            .and_then(|o| o.item_kind())
            .filter(|k| matches!(k, ItemKind::Chest | ItemKind::Book));
        if container.is_some() {
            let inside = world.slot(m, HAND).map(|i| world.contents(i).to_vec());
            let inside = inside.unwrap_or_default();
            let n = rules.items.container_slots;
            for k in 0..n {
                let x = MARGIN + (k as i32 + 2) * (BOX + GAP);
                c.sunken(x, y, BOX, BOX, BOX_FILL);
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
                MARGIN + 2 * (BOX + GAP) + 2,
                y + BOX + 2,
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
        let y = y + BOX + 22;
        for (k, l) in lines.iter().enumerate() {
            c.text(f, MARGIN + 1, y + k as i32 * ROW, l, PLAQUE_INK);
        }
        let y = y + 4 * ROW + 4;
        let mut x = MARGIN;
        for (label, z) in [
            ("EAT", Zone::Eat),
            ("LIGHT", Zone::Torch),
            (if mb.asleep { "WAKE" } else { "SLEEP" }, Zone::Sleep),
        ] {
            let bw = label.len() as i32 * GLYPH_W + 12;
            c.raised(x, y, bw, 20);
            c.text(f, x + 6, y + 2, label, PLAQUE_INK);
            zones.push(((x, y, bw, 20), z));
            x += bw + 6;
        }
        // what the item under the pointer is (else the one on the cursor, else the hand's)
        let shown = match hovered {
            Some(Zone::Slot(s)) => world.slot(m, s),
            Some(Zone::Content(k)) => world
                .slot(m, HAND)
                .and_then(|i| world.contents(i).get(k).copied()),
            _ => held.or(Some(HAND)).and_then(|s| world.slot(m, s)),
        };
        if let Some(text) = shown.map(|i| describe_item(world, i)) {
            c.text(f, MARGIN + 1, y + 30, &text, PLAQUE_INK);
        }
        c.fill(BX_RULE, y + 26, W - 2 * BX_RULE, 1, PLAQUE_DARK);
        self.font = font;
        (c, zones)
    }

    /// A box with the item in member `m`'s slot `s`, for the cursor.
    fn item_box(&mut self, world: &World, m: usize, s: usize) -> Option<Canvas> {
        let i = world.slot(m, s)?;
        let mut c = Canvas::new(BOX as u32, BOX as u32);
        c.sunken(0, 0, BOX, BOX, PLAQUE_LIGHT);
        self.draw_item(&mut c, world, i, (0, 0, BOX, BOX));
        Some(c)
    }
}

/// The rule above the item line: inset from the panel's edges.
const BX_RULE: i32 = 4;

/// One line about an item: its type and what its numbers mean for its kind.
pub fn describe_item(world: &World, i: usize) -> String {
    let Some(o) = world.level.objects.get(i) else {
        return String::new();
    };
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
