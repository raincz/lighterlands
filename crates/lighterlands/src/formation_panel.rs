//! The formation panel (design.md, Formations; D-C19): a tab at the bottom centre of the
//! window that slides out of the edge. Put back, its edge shows the five presets side by side
//! in miniature, the one in use lit; pulled out, the editor below them: the preset in use's
//! two grids at retail's size, in the game's art (Shadowlands' checkered grids and pawn
//! markers from the inventory background, `ui/inventory.json`; Shadoworlds' pawns on flat
//! grids drawn in its green, its retail diamonds laid flat, `ui/party_inventory.json`), the
//! formation's front marked above each.
//!
//! On the panels' translucent black (`player_panel::backdrop`), at the player panel scale.

use crate::player_panel;
use crate::sw_art;
use ll_render::Gpu;
use ll_render::assets::{Image, load_png};
use ll_render::ui::{Anchor, Canvas, Font, Overlay};
use ll_sim::World;
use std::path::{Path, PathBuf};

/// The frame's thickness and the margin inside it (retail pixels).
const FRAME: i32 = 3;
const MARGIN: i32 = 4;
/// The grids are drawn as isometric diamonds, as the floor (2:1), the front up (the user,
/// 2026-12-19): a column step goes down-right, a row step down-left, and the picture is the
/// party walking up the screen (`ll_sim::formation::Formation::spot`). A miniature's half-steps across and down (a cell's centre at
/// `(MX·(c − r), MY·(c + r))` from the top corner), its member dot, its box, the gap
/// between a preset's two miniatures; the F1–F5 label row above them (the user,
/// 2026-12-19: label above, the diamonds close, so the strip stays narrow); the gap between
/// presets.
const MX: i32 = 4;
const MY: i32 = 2;
const DOT: (i32, i32) = (3, 2);
const MINI_W: i32 = 6 * MX + DOT.0;
const MINI_H: i32 = 6 * MY + DOT.1;
const MINI_GAP: i32 = 3;
const LABEL_H: i32 = 7;
const LABEL_GAP: i32 = 2;
const PRESET_W: i32 = 2 * MINI_W + MINI_GAP;
const PRESET_GAP: i32 = 7;
/// The editor's grids: a cell's half-steps (16 × 8 cells), a grid's box, the gap between
/// the two grids, the room above for the pawns standing on the top cells.
const EX: i32 = 12;
const EY: i32 = 6;
const GRID_W: i32 = 8 * EX;
const GRID_H: i32 = 8 * EY;
const GRID_GAP: i32 = 28;
const HEADROOM: i32 = 9;

/// The panel's width and the strip's height (the part showing when put back), and the
/// whole panel's height.
pub const W: i32 = 2 * (FRAME + MARGIN) + 5 * PRESET_W + 4 * PRESET_GAP;
pub const STRIP_H: i32 = FRAME + 3 + LABEL_H + LABEL_GAP + MINI_H + 4;
pub const H: i32 = STRIP_H + 2 + HEADROOM + GRID_H + 1 + 5 + FRAME;

/// The panel's black: more opaque than the panels' `player_panel::OUTER_ALPHA` (blending is in linear
/// light, so 92 % black still shows a light ground at about a third of its brightness).
const PANEL_ALPHA: u8 = 250;

/// How long the panel takes to slide out or back (seconds).
const SLIDE_TIME: f32 = 0.15;

/// Shadoworlds' bevel (sw_sheet's frame).
const SW_BEVEL: [[u8; 3]; 3] = [[255, 255, 255], [182, 218, 255], [72, 109, 145]];
/// Shadoworlds' grid lines (its diamonds' green).
const SW_GRID: [u8; 3] = [72, 145, 36];

enum Art {
    Shadowlands {
        background: Image,
        markers: Vec<Image>,
        rope: [[i32; 4]; 2],
        /// The checkered grids' two colours (sampled from the inventory background's).
        checker: [[u8; 3]; 2],
        members: [[u8; 3]; 4],
        lit: [u8; 3],
        dim: [u8; 3],
        font: Option<Font>,
    },
    Shadoworlds {
        art: sw_art::Sheet,
        members: [[u8; 3]; 4],
        lit: [u8; 3],
        dim: [u8; 3],
    },
}

pub struct FormationPanel {
    art: Art,
    dir: PathBuf,
    format: ll_render::wgpu::TextureFormat,
    overlay: Option<Overlay>,
    /// Pulled out (or being), and how far: 0 put back, 1 out.
    pub open: bool,
    slide: f32,
    /// How far it has slid away under an open sheet (0 not, 1 gone).
    away: f32,
    /// The pawn lifted (its grid and cell), and the pointer on the panel (panel pixels).
    lifted: Option<(usize, usize)>,
    pointer: Option<(i32, i32)>,
}

/// What a point of the panel is on (`FormationPanel::hit`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// Preset n's miniature (0–4: F1–F5).
    Preset(usize),
    /// Grid g's cell i (`4 · row + column`) in the editor.
    Cell(usize, usize),
    /// Anything else on the panel.
    Panel,
}

/// What panel pixel (x, y) is on; the editor's cells only while it is pulled out (`editor`).
fn hit_at(x: i32, y: i32, editor: bool) -> Hit {
    let top = FRAME + 3;
    let bottom = top + LABEL_H + LABEL_GAP + MINI_H + 2;
    if (top - 2..bottom).contains(&y) {
        for n in 0..5 {
            let px = FRAME + MARGIN + n as i32 * (PRESET_W + PRESET_GAP);
            if (px - 3..px + PRESET_W + 3).contains(&x) {
                return Hit::Preset(n);
            }
        }
    }
    if editor {
        let gy = STRIP_H + 2 + HEADROOM;
        for g in 0..2 {
            let (ox, oy) = grid_origin(g, gy);
            if let Some(i) = cell_at(ox, oy, x, y) {
                return Hit::Cell(g, i);
            }
        }
    }
    Hit::Panel
}

impl FormationPanel {
    /// The panel from the bake's inventory art; None for a bake without it.
    pub fn new(dir: &Path, format: ll_render::wgpu::TextureFormat) -> Option<FormationPanel> {
        let art = shadowlands_art(dir).or_else(|| shadoworlds_art(dir))?;
        Some(FormationPanel {
            art,
            dir: dir.to_path_buf(),
            format,
            overlay: None,
            open: false,
            slide: 0.0,
            away: 0.0,
            lifted: None,
            pointer: None,
        })
    }

    /// Pull the panel out or put it back.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.lifted = None;
    }

    /// What window pixel `p` is on: a preset's miniature, a cell of the editor (its grid and
    /// cell, `4 · row + column`, only while pulled out), or elsewhere on the panel.
    pub fn hit(&self, p: (f32, f32), (w, h): (u32, u32)) -> Option<Hit> {
        let o = self.overlay.as_ref().filter(|o| o.contains(p, w, h, 1.0))?;
        let (x, y) = o.point_at(p, w, h, 1.0)?;
        Some(hit_at(x, y, self.slide >= 1.0))
    }

    /// A click on `hit`: a preset chosen (F1–F5's), or a pawn lifted, put down on an empty
    /// cell or swapped with the pawn there (`ll_sim::formation::Formation::move_pawn`), or
    /// put back where it was. Whether the click did anything.
    pub fn click(&mut self, world: &mut World, hit: Hit) -> bool {
        match hit {
            Hit::Preset(n) => {
                world.select_formation(n);
                self.lifted = None;
                true
            }
            Hit::Cell(g, i) => match self.lifted.take() {
                Some(from) => {
                    if from != (g, i) {
                        world.formation.move_pawn(from, (g, i));
                    }
                    true
                }
                None => {
                    let full = world.formation.grids()[g][i] != 0;
                    if full {
                        self.lifted = Some((g, i));
                    }
                    full
                }
            },
            Hit::Panel => false,
        }
    }

    /// The pawn lifted, if any (its grid and cell).
    pub fn lifted(&self) -> Option<(usize, usize)> {
        self.lifted
    }

    /// Put a lifted pawn back (Esc, a right click). Whether one was.
    pub fn drop_lifted(&mut self) -> bool {
        self.lifted.take().is_some()
    }

    /// Lay the panel out for this frame, `dt` seconds on, in a window of `size`: at
    /// `scale`, or the largest scale below it at which it fits between the window rects
    /// `corners` (the bottom corner panels); slid away entirely while it would overlap one of
    /// `sheets` (the open sheets' rects). Shown only while the party has more than one
    /// member to arrange.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        size: (u32, u32),
        scale: u32,
        corners: &[(f32, f32, f32, f32)],
        sheets: &[(f32, f32, f32, f32)],
        cursor: Option<(f32, f32)>,
        dt: f32,
    ) {
        self.pointer = cursor.and_then(|c| {
            let o = self.overlay.as_ref()?;
            o.point_at(c, size.0, size.1, 1.0)
        });
        // a pawn stays lifted only while the panel is out and the pawn still there
        let gone = |(g, i): (usize, usize)| world.formation.grids()[g][i] == 0;
        if !self.open || self.lifted.is_some_and(gone) {
            self.lifted = None;
        }
        let step = if SLIDE_TIME > 0.0 {
            dt / SLIDE_TIME
        } else {
            1.0
        };
        self.slide = if self.open {
            (self.slide + step).min(1.0)
        } else {
            (self.slide - step).max(0.0)
        };
        if self.overlay.is_none() {
            match Overlay::new(gpu, &self.dir, self.format) {
                Ok(o) => self.overlay = Some(o),
                Err(e) => {
                    eprintln!("formation panel: {e:#}");
                    return;
                }
            }
        }
        // the scale: the panel between the bottom corners, a little clear of each
        let k = (1..=scale.max(1) as i32)
            .rev()
            .find(|&k| {
                let x0 = (size.0 as i32 - W * k) / 2;
                let x1 = x0 + W * k;
                (corners.iter())
                    .all(|&(cx, _, cw, _)| (cx + cw) as i32 <= x0 - 4 || cx as i32 >= x1 + 4)
            })
            .unwrap_or(1);
        // away while it would overlap an open sheet (its rect at full height)
        let (sx0, sx1) = ((size.0 as i32 - W * k) / 2, (size.0 as i32 + W * k) / 2);
        let sy0 = size.1 as i32 - H * k;
        let blocked = (sheets.iter())
            .any(|&(x, y, w, h)| (x as i32) < sx1 && (x + w) as i32 > sx0 && (y + h) as i32 > sy0);
        self.away = if blocked {
            (self.away + step).min(1.0)
        } else {
            (self.away - step).max(0.0)
        };
        let shown = world.party.len() > 1;
        let ease = self.slide * self.slide * (3.0 - 2.0 * self.slide);
        let gone = self.away * self.away * (3.0 - 2.0 * self.away);
        let rows = ((STRIP_H as f32 + (H - STRIP_H) as f32 * ease) * (1.0 - gone)).round() as i32;
        let o = self.overlay.as_mut().unwrap();
        if rows <= 0 || !shown {
            o.set_canvas(gpu, None);
            return;
        }
        let full = self.compose(world);
        let mut c = Canvas::new(W as u32, rows as u32);
        for y in 0..rows {
            for x in 0..W {
                let p = full.pixel(x, y);
                if p[3] > 0 {
                    c.put(x, y, [p[0], p[1], p[2]]);
                    c.set_alpha(x, y, p[3]);
                }
            }
        }
        let o = self.overlay.as_mut().unwrap();
        let x = (size.0 as i32 - W * k) / 2;
        let y = size.1 as i32 - rows * k;
        o.anchor = Anchor::At(x, y);
        o.scale = Some(k as f32);
        o.set_canvas(gpu, Some(&c));
        o.backdrop = o
            .rect(size.0, size.1, 1.0)
            .map(|r| player_panel::backdrop(r, k as u32, size, [0, 0, 0]));
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        if let Some(o) = &self.overlay {
            o.draw(gpu, view, w, h, 1.0);
        }
    }

    /// Is window pixel `p` on the panel?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.overlay
            .as_ref()
            .is_some_and(|o| o.contains(p, w, h, 1.0))
    }

    /// The whole panel, `W` × `H`: the frame, the presets' strip, the editor.
    fn compose(&mut self, world: &World) -> Canvas {
        let mut c = Canvas::new(W as u32, H as u32);
        // a black less translucent than the panels', so the small pawns read over a light
        // ground (the user, 2026-12-19)
        c.fill(0, 0, W, H, [0, 0, 0]);
        for y in 0..H {
            for x in 0..W {
                c.set_alpha(x, y, PANEL_ALPHA);
            }
        }
        let f = &world.formation;
        let (members, lit, dim) = match &self.art {
            Art::Shadowlands {
                members, lit, dim, ..
            }
            | Art::Shadoworlds {
                members, lit, dim, ..
            } => (*members, *lit, *dim),
        };
        self.frame(&mut c);
        // the strip: F1–F5 over each preset's two miniatures, the one in use lit and framed
        let top = FRAME + 3;
        let mtop = top + LABEL_H + LABEL_GAP;
        for (n, grids) in f.presets.iter().enumerate() {
            let x = FRAME + MARGIN + n as i32 * (PRESET_W + PRESET_GAP);
            let on = n == f.current;
            if on {
                let h = mtop + MINI_H + 2 - (top - 2);
                outline(&mut c, x - 3, top - 2, PRESET_W + 6, h, lit);
            }
            let label = format!("F{}", n + 1);
            let tw = self.text_width(&label);
            let ink = if on { lit } else { dim };
            self.text(&mut c, &label, x + (PRESET_W - tw) / 2, top, ink);
            let top = mtop;
            for (g, grid) in grids.iter().enumerate() {
                // the top corner of the miniature's diamond
                let ox = x + g as i32 * (MINI_W + MINI_GAP) + 3 * MX;
                for (i, &v) in grid.iter().enumerate() {
                    let (col, row) = ((i % 4) as i32, (i / 4) as i32);
                    let (cx, cy) = (ox + MX * (col - row), top + MY * (col + row));
                    // a member a dot in its colour, an empty cell a faint point
                    match v {
                        1..=4 => c.fill(cx, cy, DOT.0, DOT.1, members[v as usize - 1]),
                        _ => c.fill(cx + DOT.0 / 2, cy + DOT.1 / 2, 1, 1, self.empty_mini(i)),
                    }
                }
            }
        }
        // the editor: the preset in use's grids, the front marked off each's front edge
        let gy = STRIP_H + 2 + HEADROOM;
        for (g, grid) in f.grids().iter().enumerate() {
            let (ox, oy) = grid_origin(g, gy);
            self.grid(&mut c, ox, oy);
            front_arrow(&mut c, ox + EX + 2, oy - 1, lit);
            // back to front, so a nearer pawn stands over a farther one
            let mut order: Vec<usize> = (0..16).collect();
            order.sort_by_key(|&i| (i % 4) + (i / 4));
            // the cell under the pointer lit while a pawn is lifted, the lifted pawn's own
            // cell marked
            let hover = self.pointer.and_then(|(x, y)| cell_at(ox, oy, x, y));
            for i in order {
                let here = Some((g, i));
                if self.lifted.is_some() && hover == Some(i) {
                    cell_outline(&mut c, ox, oy, i, lit);
                }
                if self.lifted == here {
                    cell_outline(&mut c, ox, oy, i, dim);
                    continue;
                }
                let v = grid[i];
                if (1..=4).contains(&v) {
                    let (cx, cy) = cell_centre(ox, oy, i);
                    self.pawn(&mut c, v as usize - 1, cx, cy);
                }
            }
        }
        // the lifted pawn on the pointer
        if let (Some((g, i)), Some((x, y))) = (self.lifted, self.pointer) {
            let v = f.grids()[g][i];
            if (1..=4).contains(&v) {
                self.pawn(&mut c, v as usize - 1, x, y);
            }
        }
        c
    }

    fn frame(&self, c: &mut Canvas) {
        match &self.art {
            Art::Shadowlands {
                background, rope, ..
            } => {
                for (x, y, len, across) in [
                    (0, 0, W, true),
                    (0, H - 2, W, true),
                    (0, STRIP_H, W, true),
                    (0, 0, H, false),
                    (W - 2, 0, H, false),
                ] {
                    rope_line(c, background, rope, x, y, len, across);
                }
            }
            Art::Shadoworlds { .. } => {
                for (k, ink) in SW_BEVEL.iter().enumerate() {
                    let k = k as i32;
                    outline(c, k, k, W - 2 * k, H - 2 * k, *ink);
                }
                c.fill(FRAME, STRIP_H, W - 2 * FRAME, 1, SW_BEVEL[2]);
            }
        }
    }

    /// An empty cell of a miniature: the grids' own colour.
    fn empty_mini(&self, i: usize) -> [u8; 3] {
        match &self.art {
            Art::Shadowlands { checker, .. } => checker[((i % 4) + (i / 4)) % 2],
            Art::Shadoworlds { .. } => SW_GRID,
        }
    }

    /// A grid at retail size, its top corner at (ox, oy): Shadowlands' checkered cells in its
    /// tiles' two colours, Shadoworlds' cells outlined in its diamonds' green.
    fn grid(&self, c: &mut Canvas, ox: i32, oy: i32) {
        for y in 0..=GRID_H {
            for x in -GRID_W / 2..=GRID_W / 2 {
                // the iso point's column and row
                let (fx, fy) = (x as f32 / EX as f32, y as f32 / EY as f32);
                let (col, row) = ((fx + fy) / 2.0, (fy - fx) / 2.0);
                if !(0.0..=4.0).contains(&col) || !(0.0..=4.0).contains(&row) {
                    continue;
                }
                let edge = |v: f32| {
                    let f = v - v.floor();
                    !(0.07..=0.93).contains(&f)
                };
                let line = edge(col) || edge(row);
                let ink = match &self.art {
                    Art::Shadowlands { checker, .. } => {
                        let k = ((col.min(3.99) as usize) + (row.min(3.99) as usize)) % 2;
                        if line {
                            checker[k].map(|v| v / 3)
                        } else {
                            checker[k]
                        }
                    }
                    Art::Shadoworlds { .. } => {
                        if !line {
                            continue;
                        }
                        SW_GRID
                    }
                };
                c.put(ox + x, oy + y, ink);
            }
        }
    }

    /// Member `m`'s pawn centred on (cx, cy).
    fn pawn(&mut self, c: &mut Canvas, m: usize, cx: i32, cy: i32) {
        let img = match &mut self.art {
            Art::Shadowlands { markers, .. } => markers.get(m),
            Art::Shadoworlds { art, .. } => art.image(&format!("pawn_{}", m + 1), 0),
        };
        let Some(img) = img else { return };
        let (x0, y0, x1, y1) = opaque_box(img);
        c.image(img, cx - (x0 + x1 + 1) / 2, cy - (y0 + y1 + 1) / 2);
    }

    fn text_width(&self, s: &str) -> i32 {
        match &self.art {
            Art::Shadowlands { font, .. } => font
                .as_ref()
                .map_or(0, |f| f.advance() * s.len() as i32 - 1),
            Art::Shadoworlds { art, .. } => art.text_width(s),
        }
    }

    fn text(&mut self, c: &mut Canvas, s: &str, x: i32, y: i32, ink: [u8; 3]) {
        match &mut self.art {
            Art::Shadowlands { font, .. } => c.text(font.as_ref(), x, y + 1, s, ink),
            Art::Shadoworlds { art, .. } => {
                art.text(c, s, x, y, ink);
            }
        }
    }
}

fn shadowlands_art(dir: &Path) -> Option<Art> {
    let spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("ui/inventory.json")).ok()?).ok()?;
    let background = load_png(&dir.join("ui/inventory/background.png")).ok()?;
    let markers = (1..=4)
        .map(|n| load_png(&dir.join(format!("ui/inventory/formation_marker_{n}.png"))).ok())
        .collect::<Option<Vec<_>>>()?;
    let rect =
        |k: &str| -> Option<[i32; 4]> { serde_json::from_value(spec["regions"][k].clone()).ok() };
    let grids: [[i32; 2]; 2] = serde_json::from_value(spec["formation"]["grids"].clone()).ok()?;
    let colour = |k: &str, i: usize| -> Option<[u8; 3]> {
        serde_json::from_value(spec["colours"][k][i].clone()).ok()
    };
    // the checker's two tiles: the first grid's first two cells, at their centres
    let [gx, gy] = grids[0];
    let checker =
        [0, 1].map(|k| pixel(&background, gx + k * 11 + 5, gy + 5).unwrap_or([90, 90, 90]));
    Some(Art::Shadowlands {
        background,
        markers,
        rope: [rect("rope_h")?, rect("rope_v")?],
        checker,
        members: [0, 1, 2, 3].map(|i| colour("member", i).unwrap_or([200, 200, 200])),
        lit: colour("label", 0).unwrap_or([218, 255, 255]),
        dim: colour("item_name", 0).unwrap_or([182, 145, 72]),
        font: Font::load(dir),
    })
}

fn shadoworlds_art(dir: &Path) -> Option<Art> {
    let (art, _) = sw_art::Sheet::load::<serde_json::Value>(dir, "party_inventory")?;
    let members = [0, 1, 2, 3].map(|i| art.colour("member", i));
    let (lit, dim) = (art.colour("label_lit", 0), art.colour("label", 0));
    Some(Art::Shadoworlds {
        art,
        members,
        lit,
        dim,
    })
}

/// A one-pixel rectangle outline.
fn outline(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3]) {
    c.fill(x, y, w, 1, ink);
    c.fill(x, y + h - 1, w, 1, ink);
    c.fill(x, y, 1, h, ink);
    c.fill(x + w - 1, y, 1, h, ink);
}

/// The front marker beside a grid's top corner: a short arrow pointing up, the way the
/// formation faces (up the screen when the party walks up it), its foot at (x, y).
fn front_arrow(c: &mut Canvas, x: i32, y: i32, ink: [u8; 3]) {
    c.fill(x, y - 6, 1, 7, ink);
    for r in 0..3 {
        c.fill(x - r, y - 6 + r, 2 * r + 1, 1, ink);
    }
}

/// Grid `g`'s top corner, its top at `top`: the two grids side by side, centred.
fn grid_origin(g: usize, top: i32) -> (i32, i32) {
    let left = (W - (2 * GRID_W + GRID_GAP)) / 2;
    (left + GRID_W / 2 + g as i32 * (GRID_W + GRID_GAP), top)
}

/// Cell `i`'s diamond outlined in `ink` (a grid whose top corner is (ox, oy)).
fn cell_outline(c: &mut Canvas, ox: i32, oy: i32, i: usize, ink: [u8; 3]) {
    let (cx, cy) = cell_centre(ox, oy, i);
    for k in 0..EX {
        let dy = k * EY / EX;
        for (x, y) in [
            (cx - EX + k, cy - dy),
            (cx + EX - k, cy - dy),
            (cx - EX + k, cy + dy),
            (cx + EX - k, cy + dy),
        ] {
            c.put(x, y, ink);
        }
    }
}

/// The cell (4 · row + column) under point (x, y) of a grid whose top corner is (ox, oy).
fn cell_at(ox: i32, oy: i32, x: i32, y: i32) -> Option<usize> {
    let (fx, fy) = ((x - ox) as f32 / EX as f32, (y - oy) as f32 / EY as f32);
    let (col, row) = ((fx + fy) / 2.0, (fy - fx) / 2.0);
    ((0.0..4.0).contains(&col) && (0.0..4.0).contains(&row))
        .then(|| row as usize * 4 + col as usize)
}

/// The centre of cell `i` (4 · row + column) of a grid whose top corner is (ox, oy).
fn cell_centre(ox: i32, oy: i32, i: usize) -> (i32, i32) {
    let (col, row) = ((i % 4) as i32, (i / 4) as i32);
    (ox + EX * (col - row), oy + EY * (col + row + 1))
}

/// A rope `len` long from (x, y), across or down, 2 pixels thick, tiled from the
/// background's rope tiles (as the sheets' frames).
fn rope_line(
    c: &mut Canvas,
    bg: &Image,
    rope: &[[i32; 4]; 2],
    x: i32,
    y: i32,
    len: i32,
    across: bool,
) {
    let [tx, ty, tw, th] = rope[if across { 0 } else { 1 }];
    for k in 0..len {
        for j in 0..if across { th } else { tw } {
            let (sx, sy) = if across {
                (tx + k % tw, ty + j)
            } else {
                (tx + j, ty + k % th)
            };
            let Some(p) = pixel(bg, sx, sy).filter(|p| *p != [0, 0, 0]) else {
                continue;
            };
            let (dx, dy) = if across {
                (x + k, y + j)
            } else {
                (x + j, y + k)
            };
            c.put(dx, dy, p);
        }
    }
}

/// An image's opaque pixel at (x, y).
fn pixel(img: &Image, x: i32, y: i32) -> Option<[u8; 3]> {
    if x < 0 || y < 0 || x >= img.w as i32 || y >= img.h as i32 {
        return None;
    }
    let i = ((y * img.w as i32 + x) * 4) as usize;
    (img.rgba[i + 3] >= 128).then(|| [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]])
}

/// The box of an image's opaque pixels (x0, y0, x1, y1, inclusive).
fn opaque_box(img: &Image) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0, mut x1, mut y1) = (img.w as i32, img.h as i32, 0, 0);
    for y in 0..img.h as i32 {
        for x in 0..img.w as i32 {
            if pixel(img, x, y).is_some() {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if x0 > x1 {
        (0, 0, img.w as i32 - 1, img.h as i32 - 1)
    } else {
        (x0, y0, x1, y1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cell's centre hits that cell, in both grids, while the editor is out; the
    /// miniatures hit their presets; with the panel put back the cells don't answer.
    #[test]
    fn hits_find_presets_and_cells() {
        let gy = STRIP_H + 2 + HEADROOM;
        for g in 0..2 {
            let (ox, oy) = grid_origin(g, gy);
            for i in 0..16 {
                let (x, y) = cell_centre(ox, oy, i);
                assert_eq!(hit_at(x, y, true), Hit::Cell(g, i), "grid {g} cell {i}");
                assert_eq!(hit_at(x, y, false), Hit::Panel);
            }
        }
        let y = FRAME + 3 + LABEL_H + LABEL_GAP + MINI_H / 2;
        for n in 0..5 {
            let x = FRAME + MARGIN + n as i32 * (PRESET_W + PRESET_GAP) + PRESET_W / 2;
            assert_eq!(hit_at(x, y, false), Hit::Preset(n));
        }
        assert_eq!(hit_at(1, H - 2, true), Hit::Panel, "the frame");
    }
}
