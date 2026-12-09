//! The game's own panels over the view: the WIZARD panel (top right; with a member in the
//! top-right corner, at the right edge between the corner panels), the item on the cursor
//! and the message plaque. (The stand-in character panel is gone, 2026-12-09: the member's
//! inventory sheet, `sheets.rs`, shows all it did.) Our own panels in the plaque style
//! (`ll_render::ui`), not retail's screen art. Items show as retail's 16×16 inventory icons
//! (`ll_sim::icon`), or as their world sprite when their type has none (`draw_item`, also
//! the sheets').
//!
//! The panels only show the world and say where a click landed (`Zone`); main.rs turns
//! clicks into the member's commands.

use anyhow::Result;
use ll_render::Gpu;
use ll_render::ui::{self, Anchor, Canvas, Overlay, Signs, Sprites};
use ll_sim::World;
use std::path::Path;

/// Where a click on a panel landed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    /// A line of the WIZARD panel: row and text column.
    Menu(usize, Option<usize>),
}

/// What the panels show besides the world: the front end's state.
pub struct View<'a> {
    /// The item on the cursor: its owner and place.
    pub held: Option<(usize, ll_sim::items::Place)>,
    /// The WIZARD panel's lines and look.
    pub menu: Option<(&'a [String], ui::Style)>,
    /// A message (sign, inspection) in the middle of the view, and how it is shown (a sign:
    /// retail's box in the level's colours, `Hud::sign_style`).
    pub message: Option<(&'a [String], ui::Style)>,
    pub cursor: Option<(f32, f32)>,
    /// The WIZARD panel stands at the window's right edge in this band of rows (top,
    /// bottom: between what stands in the right-hand corners, when a member's panel holds
    /// the top-right one), shrunk a step at a time until it fits, but not below 2X (it may
    /// then reach a little over an open sheet); None: the top-right corner.
    pub menu_band: Option<(i32, i32)>,
    /// The plaque scale (the WIZARD panel's, unless its band is too low for it).
    pub scale: u32,
}

type Rect = (i32, i32, i32, i32);

/// An item box: 1 px bevels around 16×16 (a 16×16 icon at 1:1).
const BOX: i32 = 18;

pub struct Hud {
    /// The bake's sign message colours (None: our orange plaque).
    signs: Option<Signs>,
    sprites: Sprites,
    menu: Overlay,
    held: Overlay,
    message: Overlay,
}

impl Hud {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Hud> {
        let overlay = |anchor| -> Result<Overlay> {
            let mut o = Overlay::new(gpu, dir, format)?;
            o.anchor = anchor;
            Ok(o)
        };
        Ok(Hud {
            signs: Signs::load(dir),
            sprites: Sprites::new(dir),
            menu: overlay(Anchor::TopRight)?,
            held: overlay(Anchor::TopLeft)?,
            message: overlay(Anchor::Center)?,
        })
    }

    /// Draw every panel at `scale` screen pixels per panel pixel (the plaque scale,
    /// `settings::Scales`).
    pub fn set_scale(&mut self, scale: u32) {
        for o in [&mut self.menu, &mut self.held, &mut self.message] {
            o.scale = Some(scale as f32);
        }
    }

    /// Compose the panels for this frame (a panel is uploaded only when it changed).
    pub fn update(&mut self, gpu: &Gpu, world: &World, v: &View, size: (u32, u32), zoom: f32) {
        let (w, h) = size;
        self.menu.set_message(gpu, v.menu);
        self.menu.scale = Some(v.scale as f32);
        self.menu.anchor = Anchor::TopRight;
        if let (Some((top, bottom)), Some((_, _, mw, mh))) =
            (v.menu_band, self.menu.rect(w, h, zoom))
        {
            // right-aligned at the window's edge, centred in the band, a step smaller at a
            // time until it fits
            let (pw, ph) = (mw / v.scale as f32, mh / v.scale as f32);
            let fits = |s: u32| ph * s as f32 <= (bottom - top) as f32;
            let min = v.scale.clamp(1, 2);
            let s = (min..=v.scale.max(1))
                .rev()
                .find(|&s| fits(s))
                .unwrap_or(min) as f32;
            self.menu.scale = Some(s);
            let y = top as f32 + ((bottom - top) as f32 - ph * s) / 2.0;
            self.menu.anchor = Anchor::At((w as f32 - pw * s - 8.0) as i32, y.max(0.0) as i32);
        }
        // the item on the cursor, beside the pointer
        let held = v
            .held
            .zip(v.cursor)
            .and_then(|((m, p), c)| Some((self.item_box(world, m, p)?, c)));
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
        for o in [&self.menu, &self.held, &self.message] {
            o.draw(gpu, view, w, h, z);
        }
    }

    /// Is window pixel `p` on a panel (so a click there isn't a click on the world)?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32), zoom: f32) -> bool {
        self.menu.contains(p, w, h, zoom)
    }

    /// The panel zone under window pixel `p`.
    pub fn zone_at(&self, p: (f32, f32), (w, h): (u32, u32), zoom: f32) -> Option<Zone> {
        if !self.menu.contains(p, w, h, zoom) {
            return None;
        }
        Some(Zone::Menu(
            self.menu.line_at(p, w, h, zoom)?,
            self.menu.column_at(p, w, h, zoom),
        ))
    }

    /// A box with the item in member `m`'s slot `s`, for the cursor.
    fn item_box(&mut self, world: &World, m: usize, p: ll_sim::items::Place) -> Option<Canvas> {
        let i = world.item_at(m, p)?;
        // just the item, no box: it is being moved, not shown in a slot
        let mut c = Canvas::new(BOX as u32, BOX as u32);
        draw_item(
            &mut self.sprites,
            &mut c,
            world,
            i,
            (0, 0, BOX, BOX),
            Some(m),
        );
        Some(c)
    }
}

/// The item's inventory icon (16×16 at 1:1, as retail draws it), or its world sprite (the
/// frame the world draws, in the level's palette) if its type has no icon, in the box `r`
/// (its 1-pixel border left free). `shown`: the member whose inventory shows it (an open
/// chest or book shows open).
pub fn draw_item(
    sprites: &mut Sprites,
    c: &mut Canvas,
    world: &World,
    i: usize,
    r: Rect,
    shown: Option<usize>,
) {
    let Some(o) = world.level.objects.get(i) else {
        return;
    };
    if let Some(k) = world.item_icon(i, shown)
        && let Some(img) = sprites.icon(&o.type_name, k)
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
    if sprites.get(&o.type_name, f, frame, pal).is_none() {
        frame = 0;
    }
    if let Some(img) = sprites.get(&o.type_name, f, frame, pal) {
        c.image_in(img, r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2);
    }
}
