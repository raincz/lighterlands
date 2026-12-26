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
    /// A hint (design.md, Hints): its text and the window pixel it was asked for at (a right
    /// click), shown above and right of it.
    pub hint: Option<(&'a str, (f32, f32))>,
}

type Rect = (i32, i32, i32, i32);

/// A hint's distance from where it was asked for, in window pixels, right and up.
const HINT_GAP: f32 = 12.0;
/// A hint's text colour and its margin inside the wash's solid part (retail pixels).
const HINT_INK: [u8; 3] = [0xF0, 0xE0, 0xB0];
const HINT_PAD: i32 = 2;
/// A hint's wash: colour, how far it fades out beyond the text's box (retail pixels), opacity.
const HINT_WASH: ([u8; 3], f32, f32) = ([0x10, 0x0C, 0x08], 6.0, 0.88);

/// An item box: 1 px bevels around 16×16 (a 16×16 icon at 1:1).
const BOX: i32 = 18;

pub struct Hud {
    /// The bake's sign message colours (None: our orange plaque).
    signs: Option<Signs>,
    sprites: Sprites,
    menu: Overlay,
    held: Overlay,
    message: Overlay,
    hint: Overlay,
    /// The UI font, for the hint's text.
    font: Option<ui::Font>,
    /// The hint shown (its text and scale), so it is composed again only when it changes.
    hint_shown: Option<(String, u32)>,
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
            hint: overlay(Anchor::TopLeft)?,
            font: ui::Font::load(dir),
            hint_shown: None,
        })
    }

    /// Draw every panel at `scale` screen pixels per panel pixel (the plaque scale,
    /// `settings::Scales`).
    pub fn set_scale(&mut self, scale: u32) {
        for o in [
            &mut self.menu,
            &mut self.held,
            &mut self.message,
            &mut self.hint,
        ] {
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
        self.update_hint(gpu, v, size);
    }

    /// The hint: its text in the small font (a line per `\n`), no plaque, on a dark wash that
    /// dissolves into the view on every side (`HINT_WASH`), above and right of where it was
    /// asked for.
    fn update_hint(&mut self, gpu: &Gpu, v: &View, (w, h): (u32, u32)) {
        let Some((text, at)) = v.hint else {
            self.hint.set_canvas(gpu, None);
            self.hint_shown = None;
            return;
        };
        let scale = v.scale.max(1);
        let shown = Some((text.to_string(), scale));
        if self.hint_shown != shown {
            let f = self.font.as_ref();
            let lines: Vec<&str> = text.split('\n').collect();
            let n = lines.len() as i32;
            let (tw, th) = f.map_or((0, 0), |f| {
                let w = lines.iter().map(|l| f.width(l)).max().unwrap_or(0);
                (w, n * f.line() - (f.line() - f.height()))
            });
            let mut c = Canvas::new((tw + 2 * HINT_PAD) as u32, (th + 2 * HINT_PAD) as u32);
            // the wash under the text, as translucent as the backdrop that carries it on
            c.fill(0, 0, c.w, c.h, HINT_WASH.0);
            let a = (HINT_WASH.2 * 255.0).round() as u8;
            for y in 0..c.h {
                for x in 0..c.w {
                    c.set_alpha(x, y, a);
                }
            }
            let pitch = f.map_or(0, |f| f.line());
            for (k, l) in lines.iter().enumerate() {
                c.text(f, HINT_PAD, HINT_PAD + k as i32 * pitch, l, HINT_INK);
            }
            self.hint.set_canvas(gpu, Some(&c));
            self.hint_shown = shown;
        }
        let fade = HINT_WASH.1 * scale as f32;
        self.hint.backdrop = Some(ui::Backdrop {
            colour: HINT_WASH.0,
            alpha: HINT_WASH.2,
            solid: [0.0; 4],
            fade: [fade; 4],
        });
        if let Some((_, _, hw, hh)) = self.hint.rect(w, h, 1.0) {
            // clear of the window's edges by the wash
            let x = (at.0 + HINT_GAP).min(w as f32 - hw - fade).max(fade);
            let y = (at.1 - hh - HINT_GAP).max(fade).min(h as f32 - hh - fade);
            self.hint.anchor = Anchor::At(x as i32, y as i32);
        }
    }

    /// How a sign's message is shown on a level in `palette`: retail's box in that palette's
    /// colours, all dark when the sign's cell is (docs/ui.md, Messages).
    pub fn sign_style(&self, palette: u16, dark: bool) -> ui::Style {
        Signs::style(self.signs.as_ref(), palette, dark)
    }

    /// Draw the panels over the finished frame.
    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32, z: f32) {
        for o in [&self.menu, &self.held, &self.message, &self.hint] {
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
    // the palette its frames are baked in for this level (D-V24)
    let pal = st.palette(world.data.levels[world.level.index].palette as usize) as u16;
    let f = st.facing(o.facing as usize);
    let mut frame = o.frame as usize;
    if sprites.get(&o.type_name, f, frame, pal).is_none() {
        frame = 0;
    }
    if let Some(img) = sprites.get(&o.type_name, f, frame, pal) {
        c.image_in(img, r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2);
    }
}
