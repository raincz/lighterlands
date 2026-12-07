//! Screen-space UI overlay: message panels in the original 8×8 font (`ui/font.png`, glyphs
//! '!'..'z'). Wall signs show as a plaque, like the original: an orange rectangle with faux
//! bevels, fitted tightly around the monospace text. A parchment scroll style is kept for
//! readable scroll items.
//!
//! Besides text panels, an overlay can show a `Canvas`: a panel the caller composes itself
//! on the plaque (boxes, bars, text, item sprites from the bake via `Sprites`), as the game's
//! character and inventory panels do. `Overlay::point_at` maps a window pixel back to the
//! panel's pixels, for the caller's own click zones.

use crate::assets::{Image, load_png};
use crate::render::Gpu;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wgpu::util::DeviceExt;

pub struct Overlay {
    /// Where the panel goes on screen.
    pub anchor: Anchor,
    /// Screen pixels per panel pixel; None: `ui_scale` of the window's height. A panel that
    /// doesn't fit the window at its scale is drawn at the largest whole scale that fits
    /// (at least 1, or the given scale if below 1).
    pub scale: Option<f32>,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    rect: wgpu::Buffer,
    font: Option<Image>,
    /// The current panel: its lines (to notice changes), size in original pixels, bind group.
    panel: Option<Panel>,
}

/// The panel being shown: its message or canvas pixels (to notice changes), size in panel
/// pixels, texture.
struct Panel {
    lines: Vec<String>,
    style: Option<Style>,
    pixels: Vec<u8>,
    size: (u32, u32),
    group: wgpu::BindGroup,
}

/// How a message is presented.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// A wall sign: orange plaque with bevels, fitted to the text.
    Plaque,
    /// A readable scroll: parchment between two rolls. Kept for scroll items (with the party).
    #[allow(dead_code)]
    Scroll,
    /// A menu on a plaque: lines left-aligned, the selected one inverted (dark band, light
    /// text), a thin rule under each line whose bit is set in `rules` (to set a header apart
    /// from the entries), the lines whose bit is set in `dim` greyed (drawn in the bevel's
    /// dark colour: inert entries, notes; a greyed line selected is drawn in the face colour on
    /// the dark band). Lines past 63 take no rule or dimming. With `title`, the first line is
    /// a heading: drawn on a slightly darker band (`PLAQUE_TITLE`) so it doesn't read as an
    /// entry.
    Menu {
        selected: Option<usize>,
        rules: u64,
        dim: u64,
        title: bool,
    },
}

/// Where a panel is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Anchor {
    #[default]
    Center,
    /// In the window's top-right corner.
    TopRight,
    /// In the window's top-left corner.
    TopLeft,
    /// Its top-left corner at this window pixel (kept inside the window).
    At(i32, i32),
}

/// Panel margins in panel pixels: bevel and text margin, x and y (plaques and menus).
const BX: i32 = 2;
const BY: i32 = 2;
const MX: i32 = 6;
const MY: i32 = 4;
/// Text line pitch in panel pixels.
const LINE: i32 = 20;

// plaque colours (picked from memory of the original; to be matched against a capture)
pub const PLAQUE: [u8; 3] = [214, 112, 34];
pub const PLAQUE_LIGHT: [u8; 3] = [250, 176, 96];
pub const PLAQUE_DARK: [u8; 3] = [130, 58, 14];
/// A menu heading's band: a shade darker than the face.
pub const PLAQUE_TITLE: [u8; 3] = [192, 98, 28];
pub const PLAQUE_INK: [u8; 3] = [32, 16, 8];

const PARCHMENT: [u8; 3] = [226, 206, 158];
const SHADE: [u8; 3] = [196, 170, 116];
const ROLL: [u8; 3] = [176, 132, 80];
const ROLL_LIGHT: [u8; 3] = [214, 176, 120];
const EDGE: [u8; 3] = [64, 40, 20];
const INK: [u8; 3] = [48, 28, 14];

/// Compose a scroll with the message, centred line by line. The panel is composed in
/// "hires" pixels, half as wide as tall: the font's strokes are two columns wide, made for the
/// Amiga's 640-pixel modes, so each font row is drawn two image rows tall and glyphs advance
/// a fixed 8 columns (the font carries its own spacing). Square pixels make it look stretched.
fn compose_scroll(font: Option<&Image>, lines: &[String]) -> (u32, u32, Vec<u8>) {
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0)
        .max(8) as i32;
    let rows = lines.len().max(1) as i32;
    // one text line: 8 font rows × 2, plus 4 rows of leading
    let (tw, th) = (cols * 8, rows * 20 - 4);
    // parchment sheet inside two rolled ends
    let (mx, my, roll) = (16, 14, 10);
    let w = tw + 2 * mx;
    let h = th + 2 * my + 2 * roll;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    // sheet, inset 3 px from the rolls' ends, darkening towards its sides
    for y in roll..h - roll {
        for x in 3..w - 3 {
            let edge = x == 3 || x == w - 4;
            let shade = x < 6 || x >= w - 6;
            put(
                x,
                y,
                if edge {
                    EDGE
                } else if shade {
                    SHADE
                } else {
                    PARCHMENT
                },
            );
        }
    }
    // rolls: rounded bars across the full width, with a highlight
    for (y0, flip) in [(0, false), (h - roll, true)] {
        for dy in 0..roll {
            let y = y0 + dy;
            let ry = if flip { roll - 1 - dy } else { dy };
            for x in 0..w {
                let round = (x == 0 || x == w - 1) && (dy == 0 || dy == roll - 1);
                if round {
                    continue;
                }
                let c = if dy == 0 || dy == roll - 1 || x == 0 || x == w - 1 {
                    EDGE
                } else if ry == 2 || ry == 3 {
                    ROLL_LIGHT
                } else {
                    ROLL
                };
                put(x, y, c);
            }
        }
    }
    // text
    if let Some(f) = font {
        draw_text(f, lines, (mx, roll + my), tw, &mut |x, y| put(x, y, INK));
    }
    (w as u32, h as u32, px)
}

/// Draw `lines` in the font into `put`, each line centred in `tw`, starting at (x, y), in
/// half-width pixels (font rows doubled), lines 20 rows apart.
fn draw_text(
    font: &Image,
    lines: &[String],
    (x, y): (i32, i32),
    tw: i32,
    put: &mut dyn FnMut(i32, i32),
) {
    let glyphs = (font.w / 8) as i32;
    for (r, line) in lines.iter().enumerate() {
        let len = line.chars().count() as i32;
        let x0 = x + (tw - len * 8) / 2;
        let y0 = y + r as i32 * 20;
        for (k, ch) in line.chars().enumerate() {
            let g = ch as i32 - 0x21;
            if !(0..glyphs).contains(&g) {
                continue;
            }
            for gy in 0..8 {
                for gx in 0..8 {
                    let i = ((gy * font.w as i32 + g * 8 + gx) * 4 + 3) as usize;
                    if font.rgba[i] > 127 {
                        put(x0 + k as i32 * 8 + gx, y0 + 2 * gy);
                        put(x0 + k as i32 * 8 + gx, y0 + 2 * gy + 1);
                    }
                }
            }
        }
    }
}

/// A wall plaque: an orange rectangle, light bevel along the top and left, dark along the
/// bottom and right, fitted around the monospace text with a small margin. Half-width pixels
/// like the text (bevels 2 columns × 2 rows, i.e. one original pixel).
fn compose_plaque(font: Option<&Image>, lines: &[String]) -> (u32, u32, Vec<u8>) {
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as i32;
    let rows = lines.len().max(1) as i32;
    let (tw, th) = (cols * 8, rows * 20 - 4);
    let (bx, by, mx, my) = (BX, BY, MX, MY);
    let (w, h) = (tw + 2 * (bx + mx), th + 2 * (by + my));
    let mut px = vec![0u8; (w * h * 4) as usize];
    fill_plaque(&mut px, w, h);
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    if let Some(f) = font {
        draw_text(f, lines, (bx + mx, by + my), tw, &mut |x, y| {
            put(x, y, PLAQUE_INK)
        });
    }
    (w as u32, h as u32, px)
}

/// Fill a `w`×`h` RGBA image with a plaque: light bevel along the top and left, dark along
/// the bottom and right, the corners split diagonally like a raised panel.
fn fill_plaque(px: &mut [u8], w: i32, h: i32) {
    for y in 0..h {
        for x in 0..w {
            let (l, t, r, b) = (x / BX, y / BY, (w - 1 - x) / BX, (h - 1 - y) / BY);
            let c = if l.min(t) == 0 && !(r == 0 && t != 0) && !(b == 0 && l != 0) {
                PLAQUE_LIGHT
            } else if r.min(b) == 0 {
                PLAQUE_DARK
            } else {
                PLAQUE
            };
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

/// The original 8×8 font (`ui/font.png`), for composing a `Canvas`.
pub struct Font(Image);

impl Font {
    /// The bake's font, if it has one.
    pub fn load(data_dir: &Path) -> Option<Font> {
        load_png(&data_dir.join("ui/font.png")).ok().map(Font)
    }
}

/// A panel composed by the caller, in panel pixels: half-width "hires" pixels like the text
/// panels (see `compose_scroll`), so a glyph is 8 wide and 16 tall, and an original (lores)
/// pixel, such as a sprite's, is 2×2. Transparent where nothing is drawn.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    px: Vec<u8>,
}

/// Text line pitch for `Canvas::text`, in panel pixels (a glyph is 16 tall).
pub const TEXT_H: i32 = 16;
/// A glyph's advance in panel pixels.
pub const GLYPH_W: i32 = 8;

impl Canvas {
    /// A transparent canvas.
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas {
            w: w as i32,
            h: h as i32,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    /// A canvas filled with a plaque (the wall sign's look).
    pub fn plaque(w: u32, h: u32) -> Canvas {
        let mut c = Canvas::new(w, h);
        fill_plaque(&mut c.px, c.w, c.h);
        c
    }

    /// The RGBA pixel at (x, y) (transparent outside).
    pub fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0; 4];
        }
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    pub fn put(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = ((y * self.w + x) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    /// A filled rectangle.
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }

    /// A box sunk into the plaque: dark edge top and left, light bottom and right, `inside`
    /// filled with `fill`.
    pub fn sunken(&mut self, x: i32, y: i32, w: i32, h: i32, fill: [u8; 3]) {
        self.fill(x, y, w, h, PLAQUE_LIGHT);
        self.fill(x, y, w - BX, h - BY, PLAQUE_DARK);
        self.fill(x + BX, y + BY, w - 2 * BX, h - 2 * BY, fill);
    }

    /// A raised button: the plaque's bevel on a small rectangle.
    pub fn raised(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.fill(x, y, w, h, PLAQUE_DARK);
        self.fill(x, y, w - BX, h - BY, PLAQUE_LIGHT);
        self.fill(x + BX, y + BY, w - 2 * BX, h - 2 * BY, PLAQUE);
    }

    /// A horizontal bar: `frac` (0–1) of its width filled with `c` over a dark trough.
    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f32, c: [u8; 3]) {
        self.sunken(x, y, w, h, PLAQUE_INK);
        let inner = w - 2 * BX;
        let n = (frac.clamp(0.0, 1.0) * inner as f32).round() as i32;
        self.fill(x + BX, y + BY, n, h - 2 * BY, c);
    }

    /// `text` in the font with its top-left at (x, y), left-aligned, one line.
    pub fn text(&mut self, font: Option<&Font>, x: i32, y: i32, text: &str, ink: [u8; 3]) {
        if let Some(f) = font {
            let line = [text.to_string()];
            let tw = text.chars().count() as i32 * GLYPH_W;
            draw_text(&f.0, &line, (x, y), tw, &mut |px, py| self.put(px, py, ink));
        }
    }

    /// An image (an original-resolution sprite) with its top-left at (x, y), each of its
    /// pixels 2·`scale` panel pixels square when `scale` > 0 (an original pixel is 2×2 panel
    /// pixels), or shrunk by keeping every `−scale`-th pixel when < 0. Alpha below half is
    /// left out.
    fn blit(&mut self, img: &Image, x: i32, y: i32, scale: i32) {
        let (s, step) = if scale > 0 {
            (2 * scale, 1)
        } else {
            (2, -scale)
        };
        let (iw, ih) = (img.w as i32, img.h as i32);
        for py in 0..ih / step {
            for px in 0..iw / step {
                let i = (((py * step) * iw + px * step) * 4) as usize;
                if img.rgba[i + 3] < 128 {
                    continue;
                }
                let c = [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]];
                self.fill(x + px * s, y + py * s, s, s, c);
            }
        }
    }

    /// An original-resolution image with its top-left at (x, y), each of its pixels 2×2
    /// panel pixels (an original pixel); alpha below half is left out.
    pub fn image(&mut self, img: &Image, x: i32, y: i32) {
        self.blit(img, x, y, 1);
    }

    /// An original-resolution image centred in the box (x, y, w, h): as large as the world
    /// draws it at zoom 2 if it fits, else shrunk to fit.
    pub fn image_in(&mut self, img: &Image, x: i32, y: i32, w: i32, h: i32) {
        let (iw, ih) = (img.w as i32 * 2, img.h as i32 * 2);
        let scale = if iw <= w && ih <= h {
            1
        } else {
            -((iw + w - 1) / w.max(1))
                .max((ih + h - 1) / h.max(1))
                .max(2)
        };
        let (dw, dh) = if scale > 0 {
            (iw, ih)
        } else {
            (iw / -scale, ih / -scale)
        };
        self.blit(img, x + (w - dw) / 2, y + (h - dh) / 2, scale);
    }
}

/// Item and creature sprites for panels, read from the bake on first use (`sprites/<type>/
/// <facing>_<frame>.p<palette>.png`, the frames the world draws, and the inventory icons
/// `icon_NN.png`) and kept.
pub struct Sprites {
    dir: PathBuf,
    cache: HashMap<(String, usize, usize, u16), Option<Image>>,
}

impl Sprites {
    pub fn new(data_dir: &Path) -> Sprites {
        Sprites {
            dir: data_dir.to_path_buf(),
            cache: HashMap::new(),
        }
    }

    /// Frame `frame` of facing `facing` (an index into the type's facings) of type `name`, in
    /// palette `palette`; None if the bake has no such image.
    pub fn get(&mut self, name: &str, facing: usize, frame: usize, palette: u16) -> Option<&Image> {
        let key = (name.to_string(), facing, frame, palette);
        let dir = &self.dir;
        self.cache
            .entry(key)
            .or_insert_with(|| {
                load_png(&dir.join(format!("sprites/{name}/{facing}_{frame:02}.p{palette}.png")))
                    .ok()
            })
            .as_ref()
    }

    /// Inventory icon `k` of type `name` (`sprites/<type>/icon_NN.png`, 16×16 in the
    /// inventory screen's palette); None if the bake has no such icon.
    pub fn icon(&mut self, name: &str, k: usize) -> Option<&Image> {
        // facing usize::MAX keys the icons apart from the frames
        let key = (name.to_string(), usize::MAX, k, 0);
        let dir = &self.dir;
        self.cache
            .entry(key)
            .or_insert_with(|| load_png(&dir.join(format!("sprites/{name}/icon_{k:02}.png"))).ok())
            .as_ref()
    }
}

/// A menu: a plaque with its lines left-aligned and the `selected` one inverted.
fn compose_menu(
    font: Option<&Image>,
    lines: &[String],
    selected: Option<usize>,
    rules: u64,
    dim: u64,
    title: bool,
) -> (u32, u32, Vec<u8>) {
    let bit = |mask: u64, r: usize| r < 64 && mask & (1 << r) != 0;
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1)
        .max(1);
    // pad to equal length: draw_text centres each line, so equal lines align left
    let padded: Vec<String> = lines.iter().map(|l| format!("{l:<cols$}")).collect();
    let (w, h, mut px) = compose_plaque(None, &padded);
    let w = w as i32;
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h as i32 {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    let tw = cols as i32 * 8;
    for (r, line) in padded.iter().enumerate() {
        let y0 = BY + MY + r as i32 * LINE;
        let sel = selected == Some(r);
        if title && r == 0 {
            // from the top bevel down to the rule under the heading
            for y in BY..y0 + 17 {
                for x in BX..w - BX {
                    put(x, y, PLAQUE_TITLE);
                }
            }
        }
        if sel {
            for y in y0 - 3..y0 + LINE - 3 {
                for x in BX..w - BX {
                    put(x, y, PLAQUE_DARK);
                }
            }
        }
        if bit(rules, r) {
            for x in BX + 2..w - BX - 2 {
                put(x, y0 + 17, PLAQUE_DARK);
            }
        }
        if let Some(f) = font {
            // a greyed line selected (an inert setting) keeps looking greyed: the face
            // colour on the dark band, not the light
            let ink = if sel && bit(dim, r) {
                PLAQUE
            } else if sel {
                PLAQUE_LIGHT
            } else if bit(dim, r) {
                PLAQUE_DARK
            } else {
                PLAQUE_INK
            };
            draw_text(
                f,
                std::slice::from_ref(line),
                (BX + MX, y0),
                tw,
                &mut |x, y| put(x, y, ink),
            );
        }
    }
    (w as u32, h, px)
}

impl Overlay {
    pub fn new(gpu: &Gpu, data_dir: &Path, format: wgpu::TextureFormat) -> Result<Self> {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let rect = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui rect"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let font = load_png(&data_dir.join("ui/font.png")).ok();
        if font.is_none() {
            eprintln!("no ui/font.png in the bake: messages show without text");
        }
        Ok(Overlay {
            anchor: Anchor::Center,
            scale: None,
            pipeline,
            layout,
            rect,
            font,
            panel: None,
        })
    }

    /// Show a message panel (None hides it).
    pub fn set_message(&mut self, gpu: &Gpu, msg: Option<(&[String], Style)>) {
        let Some((lines, style)) = msg else {
            self.panel = None;
            return;
        };
        if self
            .panel
            .as_ref()
            .is_some_and(|p| p.lines == lines && p.style == Some(style))
        {
            return;
        }
        let (w, h, px) = match style {
            Style::Plaque => compose_plaque(self.font.as_ref(), lines),
            Style::Scroll => compose_scroll(self.font.as_ref(), lines),
            Style::Menu {
                selected,
                rules,
                dim,
                title,
            } => compose_menu(self.font.as_ref(), lines, selected, rules, dim, title),
        };
        self.upload(gpu, w, h, &px, lines.to_vec(), Some(style));
    }

    /// Show a composed panel (None hides it).
    pub fn set_canvas(&mut self, gpu: &Gpu, canvas: Option<&Canvas>) {
        let Some(c) = canvas else {
            self.panel = None;
            return;
        };
        let size = (c.w as u32, c.h as u32);
        if self
            .panel
            .as_ref()
            .is_some_and(|p| p.style.is_none() && p.size == size && p.pixels == c.px)
        {
            return;
        }
        self.upload(gpu, size.0, size.1, &c.px, Vec::new(), None);
        if let Some(p) = &mut self.panel {
            p.pixels = c.px.clone();
        }
    }

    fn upload(
        &mut self,
        gpu: &Gpu,
        w: u32,
        h: u32,
        px: &[u8],
        lines: Vec<String>,
        style: Option<Style>,
    ) {
        let tex = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("ui panel"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            px,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui panel"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &tex.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.rect.as_entire_binding(),
                },
            ],
        });
        self.panel = Some(Panel {
            lines,
            style,
            pixels: Vec::new(),
            size: (w, h),
            group,
        });
    }

    /// Draw over the finished frame, at its anchor. One panel pixel is `scale` (else
    /// `ui_scale`) screen pixels, whatever the camera zoom (`zoom` is ignored): a whole number
    /// for text panels so the font stays crisp (a canvas of 2×2 retail pixels may take a half
    /// step: each retail pixel stays a whole number of screen pixels), shrunk only if the
    /// window can't fit the panel.
    pub fn draw(&self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32, zoom: f32) {
        let (Some(Panel { group, .. }), Some((x, y, s))) = (&self.panel, self.layout(w, h, zoom))
        else {
            return;
        };
        let (pw, ph) = self.panel.as_ref().unwrap().size;
        let (dw, dh) = (pw as f32 * s, ph as f32 * s);
        let data: [f32; 8] = [x, y, dw, dh, w as f32, h as f32, 0.0, 0.0];
        gpu.queue
            .write_buffer(&self.rect, 0, bytemuck::cast_slice(&data));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

impl Overlay {
    /// The shown panel's top-left corner and scale (screen pixels per panel pixel).
    fn layout(&self, w: u32, h: u32, _zoom: f32) -> Option<(f32, f32, f32)> {
        let (pw, ph) = self.panel.as_ref()?.size;
        let fit = (w as f32 / pw as f32).min(h as f32 / ph as f32).floor();
        let base = self.scale.unwrap_or_else(|| ui_scale(h));
        let s = base.min(fit).max(base.min(1.0));
        let (dw, dh) = (pw as f32 * s, ph as f32 * s);
        let (x, y) = match self.anchor {
            Anchor::Center => (
                ((w as f32 - dw) / 2.0).floor(),
                ((h as f32 - dh) / 2.0).floor(),
            ),
            Anchor::TopRight => ((w as f32 - dw - 8.0).max(0.0), 8.0),
            Anchor::TopLeft => (8.0, 8.0),
            Anchor::At(x, y) => (
                (x as f32).min(w as f32 - dw).max(0.0),
                (y as f32).min(h as f32 - dh).max(0.0),
            ),
        };
        Some((x, y, s))
    }

    /// The shown panel's place on screen: left, top, width, height in window pixels.
    pub fn rect(&self, w: u32, h: u32, zoom: f32) -> Option<(f32, f32, f32, f32)> {
        let (x, y, s) = self.layout(w, h, zoom)?;
        let (pw, ph) = self.panel.as_ref()?.size;
        Some((x, y, pw as f32 * s, ph as f32 * s))
    }

    /// The panel pixel under window pixel `p`, if it is on the shown panel.
    pub fn point_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<(i32, i32)> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (x, y, s) = self.layout(w, h, zoom)?;
        Some((((p.0 - x) / s) as i32, ((p.1 - y) / s) as i32))
    }

    /// Is window pixel `p` on the shown panel?
    pub fn contains(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> bool {
        let Some((x, y, s)) = self.layout(w, h, zoom) else {
            return false;
        };
        let (pw, ph) = self.panel.as_ref().unwrap().size;
        p.0 >= x && p.1 >= y && p.0 < x + pw as f32 * s && p.1 < y + ph as f32 * s
    }

    /// The text column (character) under window pixel `p`, counted from the panel's left text
    /// margin (menus, whose lines are left-aligned).
    pub fn column_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<usize> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (x, _, s) = self.layout(w, h, zoom)?;
        let px = ((p.0 - x) / s) as i32 - (BX + MX);
        (px >= 0).then_some((px / 8) as usize)
    }

    /// The text line of the shown panel under window pixel `p` (menus: which entry).
    pub fn line_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<usize> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (_, y, s) = self.layout(w, h, zoom)?;
        let py = ((p.1 - y) / s) as i32 - (BY + MY - 3);
        let n = self.panel.as_ref()?.lines.len();
        (py >= 0).then_some((py / LINE) as usize).filter(|&r| r < n)
    }
}

/// Screen pixels per panel pixel: the same at every camera zoom (the user's decision,
/// 2026-12-06), growing only with the window: 1 up to 1439 pixels tall, 2 up to 2159, and so
/// on. The `zoom` the panel methods still take is ignored.
pub fn ui_scale(window_h: u32) -> f32 {
    (window_h as f32 / 720.0).floor().max(1.0)
}
