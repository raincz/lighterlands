//! Screen-space UI overlay: message panels in the original 8×8 font (`ui/font.png`, glyphs
//! '!'..'z'). Wall signs show as a plaque, like the original: an orange rectangle with faux
//! bevels, fitted tightly around the monospace text. A parchment scroll style is kept for
//! readable scroll items.

use crate::assets::{Image, load_png};
use crate::render::Gpu;
use anyhow::Result;
use std::path::Path;
use wgpu::util::DeviceExt;

pub struct Overlay {
    /// Where the panel goes on screen.
    pub anchor: Anchor,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    rect: wgpu::Buffer,
    font: Option<Image>,
    /// The current panel: its lines (to notice changes), size in original pixels, bind group.
    panel: Option<Panel>,
}

/// The panel being shown: its message (to notice changes), size in panel pixels, texture.
struct Panel {
    lines: Vec<String>,
    style: Style,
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
    /// text), a thin rule under line `rule_after` (to set a header apart from the entries).
    Menu {
        selected: Option<usize>,
        rule_after: Option<usize>,
    },
}

/// Where a panel is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Anchor {
    #[default]
    Center,
    /// In the window's top-right corner.
    TopRight,
}

/// Panel margins in panel pixels: bevel and text margin, x and y (plaques and menus).
const BX: i32 = 2;
const BY: i32 = 2;
const MX: i32 = 6;
const MY: i32 = 4;
/// Text line pitch in panel pixels.
const LINE: i32 = 20;

// plaque colours (picked from memory of the original; to be matched against a capture)
const PLAQUE: [u8; 3] = [214, 112, 34];
const PLAQUE_LIGHT: [u8; 3] = [250, 176, 96];
const PLAQUE_DARK: [u8; 3] = [130, 58, 14];
const PLAQUE_INK: [u8; 3] = [32, 16, 8];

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
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    for y in 0..h {
        for x in 0..w {
            // which bevel: distance to the top/left vs bottom/right edges, the corners split
            // diagonally like a raised panel
            let (l, t, r, b) = (x / bx, y / by, (w - 1 - x) / bx, (h - 1 - y) / by);
            let c = if l.min(t) == 0 && !(r == 0 && t != 0) && !(b == 0 && l != 0) {
                PLAQUE_LIGHT
            } else if r.min(b) == 0 {
                PLAQUE_DARK
            } else {
                PLAQUE
            };
            put(x, y, c);
        }
    }
    if let Some(f) = font {
        draw_text(f, lines, (bx + mx, by + my), tw, &mut |x, y| {
            put(x, y, PLAQUE_INK)
        });
    }
    (w as u32, h as u32, px)
}

/// A menu: a plaque with its lines left-aligned and the `selected` one inverted.
fn compose_menu(
    font: Option<&Image>,
    lines: &[String],
    selected: Option<usize>,
    rule_after: Option<usize>,
) -> (u32, u32, Vec<u8>) {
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
        if sel {
            for y in y0 - 3..y0 + LINE - 3 {
                for x in BX..w - BX {
                    put(x, y, PLAQUE_DARK);
                }
            }
        }
        if rule_after == Some(r) {
            for x in BX + 2..w - BX - 2 {
                put(x, y0 + 17, PLAQUE_DARK);
            }
        }
        if let Some(f) = font {
            let ink = if sel { PLAQUE_LIGHT } else { PLAQUE_INK };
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
            .is_some_and(|p| p.lines == lines && p.style == style)
        {
            return;
        }
        let (w, h, px) = match style {
            Style::Plaque => compose_plaque(self.font.as_ref(), lines),
            Style::Scroll => compose_scroll(self.font.as_ref(), lines),
            Style::Menu {
                selected,
                rule_after,
            } => compose_menu(self.font.as_ref(), lines, selected, rule_after),
        };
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
            &px,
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
            lines: lines.to_vec(),
            style,
            size: (w, h),
            group,
        });
    }

    /// Draw over the finished frame: the panel centred, 1:1 with the game's pixels at the
    /// current zoom (`zoom` screen pixels per original pixel). The panel is composed in half
    /// pixels (see `compose`), so one panel pixel is zoom / 2 screen pixels, rounded to a whole
    /// number so the font stays crisp, and shrunk only if the window can't fit it.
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
    fn layout(&self, w: u32, h: u32, zoom: f32) -> Option<(f32, f32, f32)> {
        let (pw, ph) = self.panel.as_ref()?.size;
        let fit = (w as f32 / pw as f32).min(h as f32 / ph as f32).floor();
        let s = (zoom / 2.0).round().min(fit).max(1.0);
        let (dw, dh) = (pw as f32 * s, ph as f32 * s);
        let (x, y) = match self.anchor {
            Anchor::Center => (
                ((w as f32 - dw) / 2.0).floor(),
                ((h as f32 - dh) / 2.0).floor(),
            ),
            Anchor::TopRight => ((w as f32 - dw - 8.0).max(0.0), 8.0),
        };
        Some((x, y, s))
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
