//! wgpu renderer: orthographic, rotatable dimetric camera; floors/walls as a static mesh,
//! objects as camera-facing (cylindrical) imposters.

use crate::assets::{self, LevelImages, Variant, WALL_H, WALL_W};
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use ll_sim::behaviour::Motion;
use ll_sim::data::GameData;
use ll_sim::{CELL, Mount, World};
use std::path::{Path, PathBuf};
use wgpu::util::DeviceExt;

/// Original pixels per world unit at zoom 1: a cell diamond is 32 px wide (= √2 · S).
pub const S: f32 = 22.627_417;
/// Yaw that reproduces the original view: map x runs up-right, map y down-right on screen
/// (original projection: screen = ((x + y)·16, (y − x)·8) per cell).
pub const DEFAULT_YAW: f32 = -std::f32::consts::FRAC_PI_4;
/// Camera elevation of the original 2:1 projection.
pub const PITCH: f32 = std::f32::consts::FRAC_PI_6; // 30°
/// Wall face height in world units (32 original pixels tall).
pub fn wall_height(rows: u32) -> f32 {
    rows as f32 / (S * PITCH.cos())
}

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The lit view's base light (rgb) and how much the light field adds (w), for daylight
/// `day` (`World::daylight`: 0 night or a dungeon, 1 day). By day every cell is fully lit,
/// as retail's day draws every outdoor cell bright, and the lights add nothing; at night
/// and in dungeons only the lights show, and where none reaches is black. Between them
/// (dawn, dusk) the light warms a little (D-L6).
fn ambient(day: f32) -> [f32; 4] {
    let a = day;
    let warm = 4.0 * day * (1.0 - day) * DAWN_TINT;
    [
        a,
        a * (1.0 - 0.18 * warm),
        a * (1.0 - 0.4 * warm),
        1.0 - day,
    ]
}

/// How strongly dawn and dusk warm the light, at their midpoint.
const DAWN_TINT: f32 = 1.0;

/// Retail's residual light (party.md, Drawing: a dark cell is near black but for a faint
/// outline of the art): the least light a floor or wall gets in the lit view, in linear
/// light. Floors and walls take `max(light, RESIDUAL_LIGHT)`, so it shows only where the
/// light field is below it (dungeons, night outdoors) and never brightens a lit area;
/// objects don't get it and stay black shapes in the dark (`Camera::residual`). Chosen by
/// its on-screen result, through the sRGB curve (steep near black: linear 0.004 on a white
/// texel is sRGB 13 of 255, 5 %): a dark dungeon (level 3) averages sRGB 7 (2.7 %), its
/// brightest art 13; level 1's night ground averages under 2, at most 9. The layout and
/// the walls barely show, no detail (0.003 is fainter still, the night ground at most 7;
/// 0.008 starts to show the floor's pattern, the dungeon's art up to 22).
pub const RESIDUAL_LIGHT: f32 = 0.004;

/// Shadoworlds' residual light: its retail dark tile copies keep real colours (party.md,
/// Drawing: tables `$4416`.. map to colours 3, 2, 12, 15, 5, 13, not near black), at about
/// 0.09–0.13 of full light in mean linear luminance against Shadowlands' 0.01–0.04. 0.08
/// matched that measure (the station floor sRGB ≈ 70 red, as retail's dark copy (72, 0, 0);
/// at `RESIDUAL_LIGHT` it was ≈ 6, near black), but looked brighter than retail in play
/// (the user, 2026-12-16), so a little less.
pub const RESIDUAL_LIGHT_SW: f32 = 0.05;

/// The residual light of game `game` (`RESIDUAL_LIGHT`, `RESIDUAL_LIGHT_SW`).
pub fn residual_light(game: ll_sim::Game) -> f32 {
    match game {
        ll_sim::Game::Shadowlands => RESIDUAL_LIGHT,
        ll_sim::Game::Shadoworlds => RESIDUAL_LIGHT_SW,
    }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub focus: glam::Vec2,
    /// Yaw in radians; `DEFAULT_YAW` reproduces the original view.
    pub yaw: f32,
    /// Screen pixels per original pixel.
    pub zoom: f32,
    pub cutaway: bool,
    /// Draw the play light (the sim's light field; black where no light reaches) rather
    /// than everything fully lit.
    pub lighting: bool,
    /// The least light floors and walls get in the lit view (linear): `RESIDUAL_LIGHT`, as
    /// retail's faint dark cells, or 0 for pitch-black darkness (the game's `darkness`
    /// setting). Objects never get it: in the dark they are black shapes.
    pub residual: f32,
    pub show_hidden: bool,
    /// Tile colour variant (0 source, 1–3 original remap tables).
    pub variant: u32,
    /// Floor tile edges: index into `assets::FLOOR_EDGE_MODES`.
    pub floor_edges: u32,
    /// Object to highlight (the debug viewer's hover target).
    pub highlight: Option<usize>,
    /// Party member to highlight the same way (a cast's target member under the pointer).
    pub highlight_member: Option<usize>,
    /// Danger signs on monsters (the DANGER SIGNS Enhancement; `ll_sim::danger`).
    pub danger: bool,
    /// Snap the projection so the world origin lands on a multiple of this many render-target
    /// pixels (the supersampling factor): texel edges then fall on output pixel edges at
    /// integer zoom, which keeps the downsampled image crisp.
    pub snap: f32,
    /// How far the sky background drifts while the view crosses the whole level, in sky
    /// tiles (parallax: the stars are far away, so they move only a little).
    pub sky_drift: f32,
    /// How far the frame lies between the last two simulation ticks (0–1): party members
    /// are drawn that far from their previous position to their current one, so their
    /// steps look smooth. 1 draws the simulation as it is (headless shots).
    pub tick_alpha: f32,
    /// The cell the cutaway cuts around (the leader's; `cut::CutMask`); None: the focus
    /// cell.
    pub cut_from: Option<(i32, i32)>,
    /// The way ahead of the walking leader, which the cutaway uncovers too (`cut::way_ahead`,
    /// set by the game; empty while it stands: retail's cut).
    pub cut_ahead: crate::cut::Ahead,
}

impl Default for Camera {
    fn default() -> Self {
        Self::new()
    }
}

impl Camera {
    pub fn new() -> Self {
        Camera {
            focus: glam::Vec2::new(32.0, 32.0),
            yaw: DEFAULT_YAW,
            zoom: 2.0,
            cutaway: true,
            lighting: false,
            residual: RESIDUAL_LIGHT,
            show_hidden: false,
            variant: 3,
            floor_edges: 0,
            highlight: None,
            highlight_member: None,
            danger: false,
            snap: 1.0,
            sky_drift: 3.0,
            tick_alpha: 1.0,
            cut_from: None,
            cut_ahead: crate::cut::Ahead::default(),
        }
    }
    pub fn back(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }
    pub fn right(&self) -> Vec3 {
        // screen-right: for the default yaw this is (+x, +z)/√2
        Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin())
    }
    pub fn view_proj(&self, w: u32, h: u32) -> Mat4 {
        let target = Vec3::new(self.focus.x, 0.0, self.focus.y);
        let dir = Vec3::new(
            PITCH.cos() * self.yaw.sin(),
            PITCH.sin(),
            PITCH.cos() * self.yaw.cos(),
        );
        let eye = target + dir * 200.0;
        let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let hw = w as f32 / (2.0 * self.zoom * S);
        let hh = h as f32 / (2.0 * self.zoom * S);
        let vp = glam::camera::rh::proj::directx::orthographic(-hw, hw, -hh, hh, 1.0, 400.0) * view;
        // pixel snap: move the image by the sub-pixel part of the origin's screen position
        let o = vp.project_point3(Vec3::ZERO);
        let (px, py) = (
            (o.x + 1.0) * 0.5 * w as f32 / self.snap,
            (1.0 - o.y) * 0.5 * h as f32 / self.snap,
        );
        let (dx, dy) = ((px.round() - px) * self.snap, (py.round() - py) * self.snap);
        Mat4::from_translation(Vec3::new(dx * 2.0 / w as f32, -dy * 2.0 / h as f32, 0.0)) * vp
    }
    /// The view's turn from the original's, in whole quarter turns (rounded): how far a
    /// creature's facing, and a party pose's direction set, turn on screen.
    pub fn quarters(&self) -> i32 {
        ((self.yaw - DEFAULT_YAW) / std::f32::consts::FRAC_PI_2).round() as i32
    }

    /// Which of a monster's 4 imposter facings to draw: relative angle of heading and camera.
    /// Which image set to draw. Monsters are imposters: their heading is taken relative to
    /// the camera (rotating the camera by +90° turns them by one more quarter, i.e. +2
    /// directions). Everything else uses its direction as stored.
    pub fn facing_index(
        &self,
        facing8: u8,
        st: &ll_sim::data::SpriteType,
        relative: bool,
    ) -> usize {
        let dir = if relative {
            (facing8 as i32 + 2 * self.quarters()).rem_euclid(8) as usize
        } else {
            facing8 as usize & 7
        };
        st.facing(dir)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    cam_back: [f32; 4],
    cam_right: [f32; 4],
    focus: [f32; 4],
    params: [f32; 4],
    ambient: [f32; 4],
    /// x unused, y level width (cells), z 1 = ground around the level, w lightmap texels
    /// per cell (`light::SUB`)
    light_count: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WorldVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    info: [f32; 3],
    /// Per kind (see shader.wgsl): floor (stairs flag, –, cell centre x, z); wall: the
    /// doorway window (along0, along1, h0, h1) with along = x + z; stairs pieces: (–, –,
    /// cell centre x, z).
    aux: [f32; 4],
    /// Walls: the face's normal (x, z), either side; the shader lights the face from the
    /// cell on the side it is seen from. Floors and the rest: 0.
    nrm: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpriteInstance {
    anchor: [f32; 3],
    rect: [f32; 4],
    uvr: [f32; 4],
    extra: [f32; 4],
    /// Door animation (see shader.wgsl): kind (0 none, 1 slide, 2 lift, 3 swing), open
    /// amount 0–1, slide direction ±1, unused.
    motion: [f32; 4],
    /// Its light (`sprite_light`): read from the light field at (x, z) (cells); z = 1: drawn
    /// unlit (a shining emitter); w: on a wall along X (1) or Z (2), read from the cell on
    /// the side it is seen from, else 0.
    light: [f32; 4],
    /// Danger signs (`Camera::danger`, `ll_sim::danger`): fire, melee and toughness
    /// fractions, unused.
    fx: [f32; 4],
    /// The whole sprite's atlas rect (both parts of an upright one split at the ground
    /// line), for the danger rings' edge test; zeros: `uvr`.
    bounds: [f32; 4],
}

pub struct Gpu {
    /// Kept alive for the surface's lifetime.
    #[allow(dead_code)]
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .context("no suitable GPU adapter")?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("ll"),
                required_features: wgpu::Features::empty(),
                required_limits:
                    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            }))?;
        Ok(Gpu {
            instance,
            adapter,
            device,
            queue,
        })
    }
}

struct LevelGpu {
    index: usize,
    /// `Level::walls_version` the world mesh was built from.
    walls_version: u32,
    /// Floors come first in the mesh; they are drawn without depth writes.
    floor_count: u32,
    variant: u32,
    world_vb: wgpu::Buffer,
    world_count: u32,
    tex_group: wgpu::BindGroup,
    images: LevelImages,
    /// The level's sky background, if it has one.
    sky: Option<wgpu::BindGroup>,
    /// The light field (`light::lightmap`, RGBA16F) and the cells' closed edges
    /// (`light::wall_bits`, R8Uint), with what was last uploaded to each.
    lightmap: wgpu::Texture,
    wallmap: wgpu::Texture,
    light_last: Vec<u16>,
    walls_last: Vec<u8>,
}

pub struct Renderer {
    pub data_dir: PathBuf,
    world_pipeline: wgpu::RenderPipeline,
    floor_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
    /// The danger rings (`fs_glow`), composited after the sprites.
    glow_pipeline: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    sprite_buf: wgpu::Buffer,
    sprite_cap: usize,
    depth: Option<(u32, u32, wgpu::TextureView)>,
    level: Option<LevelGpu>,
    color_format: wgpu::TextureFormat,
    /// Supersampling factor (1 = off): the scene renders at factor× resolution and is
    /// box-filtered down, which removes the shimmer of nearest-sampled pixel art in motion.
    pub ssaa: u32,
    offscreen: Option<(u32, u32, wgpu::TextureView)>,
    blit_pipeline: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout,
    blit_factor: wgpu::Buffer,
    sky_pipeline: wgpu::RenderPipeline,
    sky_layout: wgpu::BindGroupLayout,
    sky_sampler: wgpu::Sampler,
    sky_buf: wgpu::Buffer,
    /// Doors' shown open amount (object index → 0–1), easing towards the simulation's state.
    door_open: std::collections::HashMap<usize, f32>,
    door_clock: Option<(std::time::Instant, usize)>,
    /// Debug: show every door at this open amount.
    pub door_override: Option<f32>,
    /// The lights' shown intensities, easing towards the sim's.
    light_ease: crate::light::LightEase,
}

impl Renderer {
    pub fn new(gpu: &Gpu, data_dir: &Path, color: wgpu::TextureFormat) -> Result<Self> {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let globals_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let tex_entry = |binding, dim| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dim,
                multisampled: false,
            },
            count: None,
        };
        let tex_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("textures"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2Array),
                tex_entry(1, wgpu::TextureViewDimension::D2Array),
                tex_entry(2, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layout"),
            bind_group_layouts: &[Some(&globals_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let depth = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let targets = [Some(wgpu::ColorTargetState {
            format: color,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let world_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4, 4 => Float32x2];
        let world_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("world"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_world"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<WorldVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &world_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth.clone(),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_world"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        // floors: drawn first, never hide anything (as in the original's draw order)
        let floor_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("floors"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_world"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<WorldVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &world_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_world"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let sprite_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
        let sprite_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sprite"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SpriteInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &sprite_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sprite"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        // the danger glow: the sprites again, alpha-blended over the frame in gamma space
        // (as the panels: a translucent glow covers as much on a light floor as on a dark
        // one), depth-tested but not written
        let glow_targets = [Some(wgpu::ColorTargetState {
            // drawn into the target's gamma-space view (its own pass: `render_scene`)
            format: color.remove_srgb_suffix(),
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let glow_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("danger rings"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sprite"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SpriteInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &sprite_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_glow"),
                compilation_options: Default::default(),
                targets: &glow_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let globals_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let globals_group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let sprite_cap = 1024;
        let sprite_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprites"),
            size: (sprite_cap * std::mem::size_of::<SpriteInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blit_shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });
        let blit_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let blit_pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let blit_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"),
            layout: Some(&blit_pl),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let blit_factor = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blit factor"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sky.wgsl").into()),
        });
        let sky_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let sky_pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(&sky_layout)],
            immediate_size: 0,
        });
        let sky_pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_pl),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            // behind everything, without touching the depth buffer
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let sky_sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let sky_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Renderer {
            sky_pipeline,
            sky_layout,
            sky_sampler,
            sky_buf,
            color_format: color,
            ssaa: 3,
            offscreen: None,
            blit_pipeline,
            blit_layout,
            blit_factor,
            door_open: Default::default(),
            door_clock: None,
            door_override: None,
            light_ease: Default::default(),
            data_dir: data_dir.to_path_buf(),
            world_pipeline,
            floor_pipeline,
            sprite_pipeline,
            glow_pipeline,
            globals_buf,
            globals_group,
            tex_layout,
            sprite_buf,
            sprite_cap,
            depth: None,
            level: None,
        })
    }

    fn texture_array(
        gpu: &Gpu,
        w: u32,
        h: u32,
        layers: u32,
        rgba: &[u8],
        label: &str,
    ) -> wgpu::TextureView {
        let t = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            rgba,
        );
        t.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(if layers > 1 {
                wgpu::TextureViewDimension::D2Array
            } else {
                wgpu::TextureViewDimension::D2
            }),
            ..Default::default()
        })
    }

    /// Forget everything kept from the world drawn so far (a new or loaded game): the
    /// level's GPU data, the doors' and lights' eases. Another world on the same level index
    /// may have other walls removed, other doors open.
    pub fn reset_world(&mut self) {
        self.level = None;
        self.door_open.clear();
        self.door_clock = None;
        self.light_ease = Default::default();
    }

    /// (Re)build GPU data when the world's level changed.
    pub fn sync_level(&mut self, gpu: &Gpu, world: &World, variant: u32) -> Result<()> {
        if let Some(l) = &mut self.level
            && l.index == world.level.index
            && l.variant == variant
        {
            if l.walls_version != world.level.walls_version {
                // a wall was removed: rebuild the world mesh only
                let (verts, floor_count) = build_world_mesh(world, &l.images.wall_rows);
                l.world_vb = gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("world"),
                        contents: bytemuck::cast_slice(&verts),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                l.world_count = verts.len() as u32;
                l.floor_count = floor_count;
                l.walls_version = world.level.walls_version;
            }
            return Ok(());
        }
        let images = assets::load_level(&self.data_dir, &world.data, world.level.index, variant)?;
        let floor_layers =
            (images.floors.rgba.len() / (images.floors.w * images.floors.h * 4) as usize) as u32;
        let floor_view = Self::texture_array(
            gpu,
            images.floors.w,
            images.floors.h,
            floor_layers,
            &images.floors.rgba,
            "floors",
        );
        let walls_view = Self::texture_array(gpu, WALL_W, WALL_H, 16, &images.walls, "walls");
        let atlas_view = Self::texture_array(
            gpu,
            images.atlas.w,
            images.atlas.h,
            1,
            &images.atlas.rgba,
            "atlas",
        );
        let (lw, lh) = (
            world.level.width.max(1) as u32,
            world.level.height.max(1) as u32,
        );
        let plain = |label, w, h, format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let sub = crate::light::SUB as u32;
        let lightmap = plain(
            "lightmap",
            lw * sub,
            lh * sub,
            wgpu::TextureFormat::Rgba16Float,
        );
        let wallmap = plain("wallmap", lw, lh, wgpu::TextureFormat::R8Uint);
        let light_view = lightmap.create_view(&Default::default());
        let wall_view = wallmap.create_view(&Default::default());
        let tex_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("level textures"),
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&light_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&wall_view),
                },
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&floor_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&walls_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
            ],
        });
        let sky = match world
            .data
            .levels
            .get(world.level.index)
            .and_then(|lf| lf.sky.as_ref())
        {
            Some(rel) => {
                let img = assets::load_png(&self.data_dir.join(rel))?;
                let view = Self::texture_array(gpu, img.w, img.h, 1, &img.rgba, "sky");
                Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sky"),
                    layout: &self.sky_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sky_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.sky_buf.as_entire_binding(),
                        },
                    ],
                }))
            }
            None => None,
        };
        let (verts, floor_count) = build_world_mesh(world, &images.wall_rows);
        let world_vb = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("world"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        self.level = Some(LevelGpu {
            index: world.level.index,
            walls_version: world.level.walls_version,
            variant,
            world_vb,
            world_count: verts.len() as u32,
            floor_count,
            tex_group,
            images,
            sky,
            lightmap,
            wallmap,
            light_last: Vec::new(),
            walls_last: Vec::new(),
        });
        Ok(())
    }

    /// Render a frame into `target` (w×h), supersampled by `self.ssaa`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        gpu: &Gpu,
        world: &World,
        cam: &Camera,
        target: &wgpu::TextureView,
        w: u32,
        h: u32,
        time: f32,
    ) -> Result<()> {
        let max = gpu.device.limits().max_texture_dimension_2d;
        let s = self.ssaa.clamp(1, 4).min(max / w.max(h).max(1)).max(1);
        if s == 1 {
            return self.render_scene(gpu, world, cam, target, w, h, time);
        }
        let (iw, ih) = (w * s, h * s);
        if self
            .offscreen
            .as_ref()
            .is_none_or(|o| o.0 != iw || o.1 != ih)
        {
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("supersampled"),
                size: wgpu::Extent3d {
                    width: iw,
                    height: ih,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.color_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                // the danger glow's gamma-space view (`ui::gamma_view`)
                view_formats: &[self.color_format.remove_srgb_suffix()],
            });
            self.offscreen = Some((iw, ih, t.create_view(&Default::default())));
        }
        let mut big = *cam;
        big.zoom *= s as f32;
        big.snap = s as f32;
        let off = self.offscreen.take().unwrap();
        let r = self.render_scene(gpu, world, &big, &off.2, iw, ih, time);
        self.offscreen = Some(off);
        r?;
        gpu.queue
            .write_buffer(&self.blit_factor, 0, bytemuck::cast_slice(&[s, 0u32, 0, 0]));
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit"),
            layout: &self.blit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &self.offscreen.as_ref().unwrap().2,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.blit_factor.as_entire_binding(),
                },
            ],
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("downsample"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
        Ok(())
    }

    /// Ease every door's shown open amount towards its target (a full swing takes 0.5 s).
    /// The first frame on a level starts at the targets.
    fn ease_doors(&mut self, world: &World) {
        let now = std::time::Instant::now();
        let dt = match self.door_clock {
            Some((t, level)) if level == world.level.index => (now - t).as_secs_f32(),
            _ => {
                self.door_open.clear();
                f32::INFINITY
            }
        };
        self.door_clock = Some((now, world.level.index));
        for (i, o) in world.level.objects.iter().enumerate() {
            if o.door_edge.is_none() {
                continue;
            }
            let target = self.door_override.unwrap_or_else(|| door_target(o));
            let v = self.door_open.entry(i).or_insert(target);
            let step = (dt * 2.0).min(1.0);
            *v += (target - *v).clamp(-step, step);
        }
    }

    /// Bring the level's lightmap and closed edges up to date (uploads only what changed):
    /// the sim's light sources as drawn (`light::drawn_sources`), their intensities eased.
    fn update_light(&mut self, gpu: &Gpu, world: &World, cam: &Camera, time: f32) {
        let mut sources = crate::light::drawn_sources(world, cam.tick_alpha);
        self.light_ease.ease(&mut sources, world.level.index);
        // flames flicker, other lights pulse (picture only)
        crate::light::liven(&mut sources, time);
        let mut map = crate::light::lightmap(&world.level, &sources, &crate::light::falloff());
        // a space level's outside is in sunlight (D-V20)
        if world
            .data
            .levels
            .get(world.level.index)
            .is_some_and(|l| l.sky.is_some())
        {
            crate::light::light_space(&world.level, &mut map);
        }
        let texels = crate::light::to_f16(&map);
        let lvl = self.level.as_mut().unwrap();
        let (w, h) = (
            world.level.width.max(1) as u32,
            world.level.height.max(1) as u32,
        );
        let sub = crate::light::SUB as u32;
        let write = |tex: &wgpu::Texture, data: &[u8], bpr: u32, w: u32, h: u32| {
            gpu.queue.write_texture(
                tex.as_image_copy(),
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        };
        if texels != lvl.light_last && texels.len() == (w * h * sub * sub * 4) as usize {
            write(
                &lvl.lightmap,
                bytemuck::cast_slice(&texels),
                w * sub * 8,
                w * sub,
                h * sub,
            );
            lvl.light_last = texels;
        }
    }

    /// Bring the cells' closed edges and cut edges up to date (`wall_map`: bits 0–1 closed,
    /// 2–4 the cut, `cut::CutMask`); uploads only on a change.
    fn update_walls(&mut self, gpu: &Gpu, world: &World, cut: &crate::cut::CutMask) {
        let mut bits = crate::light::wall_bits(&world.level);
        for (b, c) in bits.iter_mut().zip(cut.bits()) {
            *b |= c << 2;
        }
        let lvl = self.level.as_mut().unwrap();
        let (w, h) = (
            world.level.width.max(1) as u32,
            world.level.height.max(1) as u32,
        );
        if bits != lvl.walls_last && bits.len() == (w * h) as usize {
            gpu.queue.write_texture(
                lvl.wallmap.as_image_copy(),
                &bits,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            lvl.walls_last = bits;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_scene(
        &mut self,
        gpu: &Gpu,
        world: &World,
        cam: &Camera,
        target: &wgpu::TextureView,
        w: u32,
        h: u32,
        time: f32,
    ) -> Result<()> {
        self.sync_level(gpu, world, cam.variant)?;
        self.ease_doors(world);
        if self.depth.as_ref().is_none_or(|d| d.0 != w || d.1 != h) {
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((w, h, t.create_view(&Default::default())));
        }
        if cam.lighting {
            self.update_light(gpu, world, cam, time);
        }
        let cut = crate::cut::CutMask::of(world, cam);
        self.update_walls(gpu, world, &cut);
        let lvl = self.level.as_ref().unwrap();

        // globals
        let mut g = Globals::zeroed();
        g.view_proj = cam.view_proj(w, h).to_cols_array_2d();
        let back = cam.back();
        let right = cam.right();
        g.cam_back = [back.x, 0.0, back.z, cam.floor_edges as f32];
        g.cam_right = [right.x, 0.0, right.z, 0.0];
        g.focus = [
            cam.focus.x,
            cam.focus.y,
            cam.cutaway as u32 as f32,
            cam.lighting as u32 as f32,
        ];
        g.params = [1.0 / S, 1.0 / (S * PITCH.cos()), cam.residual, time];
        g.ambient = ambient(world.daylight(cam.tick_alpha));
        let ground = world
            .data
            .levels
            .get(world.level.index)
            .is_some_and(|l| l.ground.is_some());
        g.light_count = [
            world.level.height as u32,
            world.level.width as u32,
            ground as u32,
            crate::light::SUB as u32,
        ];
        gpu.queue
            .write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));
        if lvl.sky.is_some() {
            // Parallax: the sky moves by a small fraction of how far the world origin moves
            // on screen, so crossing the whole level shifts it by `sky_drift` tiles. Measured
            // in the unturned view; the shader turns the sky with the view about the screen
            // centre, smoothly (by the yaw, in the direction the world turns on screen).
            let mut flat = *cam;
            flat.yaw = DEFAULT_YAW;
            let o = flat.view_proj(w, h).project_point3(Vec3::ZERO);
            let origin = [(o.x + 1.0) * 0.5 * w as f32, (1.0 - o.y) * 0.5 * h as f32];
            let cells = world.level.width.max(world.level.height).max(1) as f32;
            let f = cam.sky_drift / cells;
            let turn = |c: &Camera| {
                let vp = c.view_proj(w, h);
                let (a, b) = (vp.project_point3(Vec3::ZERO), vp.project_point3(Vec3::X));
                (-(b.y - a.y) * h as f32).atan2((b.x - a.x) * w as f32)
            };
            let mut probe = flat;
            probe.yaw += 0.01;
            let sign = (turn(&probe) - turn(&flat)).signum();
            let angle = sign * (cam.yaw - DEFAULT_YAW);
            let u = [
                origin[0] * f,
                origin[1] * f,
                cam.zoom,
                angle,
                w as f32 / 2.0,
                h as f32 / 2.0,
                0.0,
                0.0,
            ];
            gpu.queue
                .write_buffer(&self.sky_buf, 0, bytemuck::cast_slice(&u));
        }

        // sprites
        let sprites = build_sprites(world, cam, &cut, &lvl.images, &self.door_open);
        if sprites.len() > self.sprite_cap {
            self.sprite_cap = sprites.len().next_power_of_two();
            self.sprite_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprites"),
                size: (self.sprite_cap * std::mem::size_of::<SpriteInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        gpu.queue
            .write_buffer(&self.sprite_buf, 0, bytemuck::cast_slice(&sprites));

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.015,
                            b: 0.03,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.as_ref().unwrap().2,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if let Some(sky) = &lvl.sky {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, sky, &[]);
                pass.draw(0..3, 0..1);
            }
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_bind_group(1, &lvl.tex_group, &[]);
            // (an empty mesh has an empty buffer, which can't be bound)
            if lvl.world_count > 0 {
                pass.set_vertex_buffer(0, lvl.world_vb.slice(..));
                pass.set_pipeline(&self.floor_pipeline);
                pass.draw(0..lvl.floor_count, 0..1);
                pass.set_pipeline(&self.world_pipeline);
                pass.draw(lvl.floor_count..lvl.world_count, 0..1);
            }
            if !sprites.is_empty() {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_vertex_buffer(0, self.sprite_buf.slice(..));
                pass.draw(0..6, 0..sprites.len() as u32);
            }
        }
        // the danger glow over it, in its own pass: into the target's gamma-space view, so it
        // blends as it is seen (`ui::gamma_view`; the shader encodes its colour), the scene's
        // depth kept for the walls in front (only instances with signs draw anything)
        if sprites.iter().any(|s| s.fx != [0.0; 4]) {
            let gamma = crate::ui::gamma_view(target);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("danger glow"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: gamma.as_ref().unwrap_or(target),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.as_ref().unwrap().2,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_bind_group(1, &lvl.tex_group, &[]);
            pass.set_vertex_buffer(0, self.sprite_buf.slice(..));
            pass.set_pipeline(&self.glow_pipeline);
            pass.draw(0..6, 0..sprites.len() as u32);
        }
        gpu.queue.submit([enc.finish()]);
        Ok(())
    }
}

/// A vertical face's horizontal normal (x, z) through points a, b, c (either side); 0 for
/// a face that isn't vertical.
fn face_normal(a: Vec3, b: Vec3, c: Vec3) -> [f32; 2] {
    let n = (b - a).cross(c - a);
    let h = glam::Vec2::new(n.x, n.z);
    if n.y.abs() > 0.1 * n.length() || h.length() < 1e-6 {
        return [0.0; 2];
    }
    let h = h.normalize();
    [h.x, h.y]
}

/// Floors first (returned count), then walls.
fn build_world_mesh(world: &World, wall_rows: &[u32; 16]) -> (Vec<WorldVertex>, u32) {
    let lvl = &world.level;
    let quad = |out: &mut Vec<WorldVertex>,
                p: [Vec3; 4],
                uv: [[f32; 2]; 4],
                info: [f32; 3],
                aux: [f32; 4]| {
        let nrm = face_normal(p[0], p[1], p[2]);
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(WorldVertex {
                pos: p[i].to_array(),
                uv: uv[i],
                info,
                aux,
                nrm,
            });
        }
    };
    // (walls carry nothing in aux; it was the old stairs' doorway window)
    const NO_HOLE: [f32; 4] = [0.0; 4];
    // Tall stairs (models: `model_stairs`): their doorway is a face of their own just in front
    // of the wall, and their far side is modelled, so the walls need nothing; in the cutaway
    // they become an orange wireframe of their steps over a black floor.
    let mut walls = Vec::new();
    let mut stairs_cells = std::collections::HashSet::new();
    for o in &lvl.objects {
        let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
            continue;
        };
        let Some(Some(info)) = st
            .facings
            .get(st.facing(o.facing as usize))
            .and_then(|fr| fr.get(o.frame as usize))
        else {
            continue;
        };
        if let (Some(faces), Some(mirror)) = (&info.faces, model_stairs(o, info)) {
            // the wireframe: the outline of each tread and riser where the faces are drawn,
            // and of the cell on the floor; not the sides (their stepped outline is the
            // treads' and risers' edges) nor the doorway (it goes with its cut wall)
            let (x, y) = (o.x / CELL, o.y / CELL);
            stairs_cells.insert((x, y));
            let (ox, oz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
            let (dx, dz) = faces_in_cell(world, ox, oz, faces);
            let at = Vec3::new(ox + dx, 0.0, oz + dz);
            // (thin lines: a step is a fraction of a cell high)
            let centre = [0.03, 0.0, x as f32 + 0.5, y as f32 + 0.5];
            let top = faces.iter().map(|fc| fc.origin[1]).fold(f32::MIN, f32::max);
            let (fx, fz) = (x as f32, y as f32);
            let base = [
                [fx, fz],
                [fx, fz + 1.0],
                [fx + 1.0, fz + 1.0],
                [fx + 1.0, fz],
            ]
            .map(|[a, b]| Vec3::new(a, 0.003, b));
            quad(
                &mut walls,
                base,
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                [0.0, 3.0, 1.0],
                centre,
            );
            for fc in faces.iter().filter(|fc| fc.origin[1] < top) {
                let [o0, r, d] = [fc.origin, fc.right, fc.down].map(Vec3::from);
                let side = r.cross(d).normalize_or_zero();
                if (if mirror { side.z } else { side.x }).abs() > 0.5 {
                    continue;
                }
                let ext = d.length();
                let p = [o0, o0 + r, o0 + r + d, o0 + d].map(|q| at + q);
                quad(
                    &mut walls,
                    p,
                    [[0.0, 0.0], [1.0, 0.0], [1.0, ext], [0.0, ext]],
                    [0.0, 3.0, ext],
                    centre,
                );
            }
            continue;
        }
    }
    let mut floors = Vec::with_capacity((lvl.width * lvl.height * 6 + 6) as usize);
    // the ground around the level (Shadowlands' beyond tile): one large floor quad under
    // everything, drawn first; the shader shows the ground where the level has no floor
    if world
        .data
        .levels
        .get(lvl.index)
        .is_some_and(|l| l.ground.is_some())
    {
        let r = 96.0;
        let (x0, z0, x1, z1) = (-r, -r, lvl.width as f32 + r, lvl.height as f32 + r);
        quad(
            &mut floors,
            [
                Vec3::new(x0, 0.0, z0),
                Vec3::new(x1, 0.0, z0),
                Vec3::new(x1, 0.0, z1),
                Vec3::new(x0, 0.0, z1),
            ],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -1000.0, -1000.0],
        );
    }
    for y in 0..lvl.height {
        for x in 0..lvl.width {
            let t = lvl.tile(x, y).unwrap();
            let (fx, fz) = (x as f32, y as f32);
            // No floor outside the level or where the sky shows (decided by the bake); the
            // walls of such cells stay: the outer walls on the east and south edges are
            // stored there.
            if let Some(floor) = t.floor {
                let flag = stairs_cells.contains(&(x, y)) as u32 as f32;
                quad(
                    &mut floors,
                    [
                        Vec3::new(fx, 0.0, fz),
                        Vec3::new(fx + 1.0, 0.0, fz),
                        Vec3::new(fx + 1.0, 0.0, fz + 1.0),
                        Vec3::new(fx, 0.0, fz + 1.0),
                    ],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    [floor as f32, 0.0, 0.0],
                    [flag, 0.0, fx + 0.5, fz + 0.5],
                );
            }
            // walls: the stored face is the '\\' one (an edge along Z, column 0 at (x, y)).
            // Edges along X are drawn '/' in the original, with the mirrored face.
            if let Some(s) = t.north {
                let rows = wall_rows[s as usize];
                let hgt = wall_height(rows);
                quad(
                    &mut walls,
                    [
                        Vec3::new(fx, hgt, fz),
                        Vec3::new(fx + 1.0, hgt, fz),
                        Vec3::new(fx + 1.0, 0.0, fz),
                        Vec3::new(fx, 0.0, fz),
                    ],
                    [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
                    [s as f32, 1.0, rows as f32 / WALL_H as f32],
                    NO_HOLE,
                );
            }
            if let Some(s) = t.west {
                let rows = wall_rows[s as usize];
                let hgt = wall_height(rows);
                quad(
                    &mut walls,
                    [
                        Vec3::new(fx, hgt, fz),
                        Vec3::new(fx, hgt, fz + 1.0),
                        Vec3::new(fx, 0.0, fz + 1.0),
                        Vec3::new(fx, 0.0, fz),
                    ],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    [s as f32, 1.0, rows as f32 / WALL_H as f32],
                    NO_HOLE,
                );
            }
        }
    }
    let n = floors.len() as u32;
    floors.extend(walls);
    (floors, n)
}

/// Where a door is heading, as an open amount 0–1, from the simulation's frame and animation.
fn door_target(o: &ll_sim::Object) -> f32 {
    let f = o.frame & 3;
    match o.beh.motion {
        // swinging: relative to its closed frame, 1 opening, 2 open, 3 closing
        Some(Motion::Swing) => {
            [0.0, 1.0, 1.0, 0.0][(o.frame.wrapping_sub(o.door_closed) & 3) as usize]
        }
        // sliding: 0 closed, 1 opening, 2 open, 3 closing
        Some(Motion::Slide { .. }) => [0.0, 1.0, 1.0, 0.0][f as usize],
        _ => match o.door_step {
            0 => f as f32 / 3.0,
            s if s > 0 => 1.0,
            _ => 0.0,
        },
    }
}

/// One railing piece laid out for drawing (see `rail_layout`).
struct RailPiece {
    /// Its runs in world (x, z), ordered start → end along the travel direction of their
    /// chain, with the instance's knee bits (0: no knee).
    runs: Vec<([f32; 2], [f32; 2], u32)>,
    /// Its post's place and the post instance's knee bits.
    post: Option<([f32; 2], u32)>,
}

/// A railing piece's runs and post in world (x, z): (object, runs as (x0, z0, x1, z1), post).
type RailRaw = (usize, Vec<[f32; 4]>, Option<[f32; 2]>);
/// A run on a line: (from, to along the line, piece, run).
type LineRun = (f32, f32, usize, usize);

/// Knee member indices (bits): 0 the post (outward: down), 1 +x, 2 −x, 3 +z, 4 −z.
fn knee_member(axis_x: bool, positive: bool) -> u32 {
    match (axis_x, positive) {
        (true, true) => 1,
        (true, false) => 2,
        (false, true) => 3,
        (false, false) => 4,
    }
}

/// Railings as connected pipes. Collinear runs of neighbouring pieces form chains; each chain
/// is oriented (its colours' sides) from the knee at one end, so they match there exactly; at
/// the knee at the other end they meet the post mirrored, and the mitre seam blends them.
///
/// At a post, the pipes meeting there (the post itself, and every run ending at or passing
/// through it) are mitred: the shader gives each fragment to the pipe whose direction is
/// nearest on screen. Knee bits per instance: 0–4 members present, 5–9 member's colours
/// oriented along its outward direction (else against it), 10–14 members this instance draws.
fn rail_layout(world: &World, cam: &Camera) -> std::collections::HashMap<usize, RailPiece> {
    use std::collections::HashMap;
    const EPS: f32 = 0.02;
    // pieces: (object, runs in world, post in world)
    let mut pieces: Vec<RailRaw> = Vec::new();
    for (oi, o) in world.level.objects.iter().enumerate() {
        if o.mount != Mount::Rail || o.gone || (o.hidden && !cam.show_hidden) {
            continue;
        }
        let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
            continue;
        };
        let f = cam.facing_index(o.facing, st, false);
        let Some(frames) = st.facings.get(f) else {
            continue;
        };
        let fi = (o.frame as usize).min(frames.len().saturating_sub(1));
        let Some(Some(rp)) = frames
            .get(fi)
            .map(|fr| fr.as_ref().and_then(|fr| fr.rail.as_ref()))
        else {
            continue;
        };
        let (ox, oz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
        let runs = rp
            .runs
            .iter()
            .map(|r| [ox + r[0], oz + r[1], ox + r[2], oz + r[3]])
            .collect();
        let post = rp.posts.first().map(|p| [ox + p.at[0], oz + p.at[1]]);
        pieces.push((oi, runs, post));
    }
    // chains: collinear runs whose intervals touch
    let mut lines: HashMap<(bool, i32), Vec<LineRun>> = HashMap::new();
    for (pi, (_, runs, _)) in pieces.iter().enumerate() {
        for (ri, r) in runs.iter().enumerate() {
            let axis_x = (r[1] - r[3]).abs() < EPS;
            let (line, a, b) = if axis_x {
                (r[1], r[0], r[2])
            } else {
                (r[0], r[1], r[3])
            };
            lines
                .entry((axis_x, (line * 50.0).round() as i32))
                .or_default()
                .push((a.min(b), a.max(b), pi, ri));
        }
    }
    let is_knee = |axis_x: bool, line: f32, at: f32| {
        pieces.iter().any(|(_, _, post)| {
            post.is_some_and(|p| {
                let (pl, pa) = if axis_x { (p[1], p[0]) } else { (p[0], p[1]) };
                (pl - line).abs() < EPS && (pa - at).abs() < EPS
            })
        })
    };
    // travel direction (+1 / −1 along the axis) per (piece, run)
    let mut travel: HashMap<(usize, usize), f32> = HashMap::new();
    for ((axis_x, key), mut runs) in lines {
        let line = key as f32 / 50.0;
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chain: Vec<LineRun> = Vec::new();
        let mut flush = |chain: &mut Vec<LineRun>| {
            if chain.is_empty() {
                return;
            }
            let lo = chain.iter().map(|c| c.0).fold(f32::MAX, f32::min);
            let hi = chain.iter().map(|c| c.1).fold(f32::MIN, f32::max);
            let dir = if is_knee(axis_x, line, lo) || !is_knee(axis_x, line, hi) {
                1.0
            } else {
                -1.0
            };
            for c in chain.drain(..) {
                travel.insert((c.2, c.3), dir);
            }
        };
        for r in runs {
            let reach = chain.iter().map(|c| c.1).fold(f32::MIN, f32::max);
            if !chain.is_empty() && r.0 > reach + 0.25 {
                flush(&mut chain);
            }
            chain.push(r);
        }
        flush(&mut chain);
    }
    let mut out = HashMap::new();
    for (pi, (oi, runs, post)) in pieces.iter().enumerate() {
        // the knee: members, their colours' orientation, and which run draws which member
        let mut present = 0u32;
        let mut along = 0u32;
        let mut owner: Vec<u32> = vec![0; runs.len()];
        if let Some(p) = post {
            present |= 1; // the post; its colours run up, against its outward direction
            for (ri, r) in runs.iter().enumerate() {
                let axis_x = (r[1] - r[3]).abs() < EPS;
                let (pl, pa) = if axis_x { (p[1], p[0]) } else { (p[0], p[1]) };
                let (line, a, b) = if axis_x {
                    (r[1], r[0], r[2])
                } else {
                    (r[0], r[1], r[3])
                };
                if (pl - line).abs() > EPS {
                    continue;
                }
                let t = travel.get(&(pi, ri)).copied().unwrap_or(1.0);
                for positive in [true, false] {
                    // a direction from the post along the run that the run covers
                    let far = if positive { a.max(b) } else { a.min(b) };
                    let covers = if positive {
                        far > pa + EPS
                    } else {
                        far < pa - EPS
                    };
                    let at_knee = (a.min(b) - pa).abs() < EPS
                        || (a.max(b) - pa).abs() < EPS
                        || (a.min(b) < pa && pa < a.max(b));
                    if covers && at_knee {
                        let m = knee_member(axis_x, positive);
                        present |= 1 << m;
                        if (t > 0.0) == positive {
                            along |= 1 << (5 + m);
                        }
                        owner[ri] |= 1 << (10 + m);
                    }
                }
            }
        }
        let bits = |own: u32| if own == 0 { 0 } else { present | along | own };
        let piece = RailPiece {
            runs: runs
                .iter()
                .enumerate()
                .map(|(ri, r)| {
                    let axis_x = (r[1] - r[3]).abs() < EPS;
                    let t = travel.get(&(pi, ri)).copied().unwrap_or(1.0);
                    let forward = if axis_x { r[2] >= r[0] } else { r[3] >= r[1] };
                    let (s0, s1) = if forward == (t > 0.0) {
                        ([r[0], r[1]], [r[2], r[3]])
                    } else {
                        ([r[2], r[3]], [r[0], r[1]])
                    };
                    (s0, s1, bits(owner[ri]))
                })
                .collect(),
            post: post.map(|p| (p, bits(1 << 10))),
        };
        out.insert(*oi, piece);
    }
    out
}

fn build_sprites(
    world: &World,
    cam: &Camera,
    cut: &crate::cut::CutMask,
    img: &LevelImages,
    door_open: &std::collections::HashMap<usize, f32>,
) -> Vec<SpriteInstance> {
    let mut out: Vec<SpriteInstance> = Vec::new();
    let rails = rail_layout(world, cam);
    // the level's objects, then the party members on it (index usize::MAX: never a door,
    // a rail or the hover target)
    // members drawn between their last two tick positions (`Camera::tick_alpha`); a jump of
    // more than a cell (teleport, fall, level change) isn't smoothed
    // each member in its own colours (its look: `World::member_look`)
    let drawn: Vec<(ll_sim::Object, usize, usize)> = (world.party.iter().enumerate())
        .filter(|(_, m)| m.level == world.level.index)
        .map(|(k, m)| {
            let mut b = m.body.clone();
            (b.x, b.y) = drawn_at(m, cam.tick_alpha);
            (b, world.member_look(k), k)
        })
        .collect();
    // each member's visor over it (`visors`), after the members
    let visors = visors(world, &drawn);
    let visor_type = world.rules.rules().party.visor.clone();
    let members = (drawn.iter().chain(visors.iter()))
        .map(|(b, look, k)| (usize::MAX, b, Some(*look), Some(*k)));
    // objects that moved in the last tick (monsters, missiles, thrown items) drawn between
    // their two positions as the members are
    let shown: Vec<std::borrow::Cow<ll_sim::Object>> = (world.level.objects.iter())
        .map(|o| match object_drawn_at(o, cam.tick_alpha) {
            Some((x, y)) => {
                let mut c = o.clone();
                (c.x, c.y) = (x, y);
                std::borrow::Cow::Owned(c)
            }
            None => std::borrow::Cow::Borrowed(o),
        })
        .collect();
    let objects = (shown.iter().enumerate()).map(|(oi, o)| (oi, o.as_ref(), None, None));
    // each object's instances get its light once they are all pushed (the loop has many
    // ways out)
    let (mut lit_from, mut lit) = (0, [0.0; 4]);
    // and its danger signs (`danger_fx`): the fire and melee rims, a melee monster drawn a
    // little bigger
    let mut fx = [0.0f32; 4];
    for (oi, o, look, member) in objects.chain(members) {
        for s in &mut out[lit_from..] {
            s.light = lit;
            apply_fx(s, fx);
        }
        lit_from = out.len();
        lit = sprite_light(o);
        let visor = member.is_some() && visor_type.as_deref() == Some(o.type_name.as_str());
        if visor {
            // drawn unshaded where retail's visor sync leaves it so (`visors`: `o.lit`)
            lit[2] = o.lit as u32 as f32;
        }
        fx = danger_fx(world, cam, oi);
        // tint: 0 normal, 1 hidden (debug), 2 hovered (debug)
        let tint = if cam.highlight == Some(oi)
            || member.is_some_and(|k| cam.highlight_member == Some(k))
        {
            2.0
        } else {
            o.hidden as u32 as f32
        };
        // Objects the original doesn't draw (state bit 3, see `Object::invisible`): destroyable
        // walls and exits (editor markers), teleporters until shown, invisible pressure plates.
        // With "show hidden" they show tinted. Carried items (state bit 0) never: they travel
        // with their carrier and aren't scenery to discover.
        let invisible = o.invisible;
        if o.gone || o.carried || ((o.hidden || invisible) && !cam.show_hidden) {
            continue;
        }
        // with "show hidden", also tint wall bricks: secret switches drawn to blend into the wall
        let secret = invisible || (o.beh.secret && cam.show_hidden);
        let tint = if secret && tint < 1.5 { 1.0 } else { tint };
        let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
            continue;
        };
        // A pose past the direction banks (`fixed`) has the right pixels only at its stored
        // facing, so it isn't turned with the view.
        let stored = st.facing(o.facing as usize);
        let fixed = st
            .facings
            .get(stored)
            .and_then(|fr| fr.get(o.frame as usize))
            .is_some_and(|fi| fi.as_ref().is_some_and(|fi| fi.fixed));
        let f = if fixed {
            stored
        } else {
            cam.facing_index(o.facing, st, o.beh.creature)
        };
        let Some(frames) = st.facings.get(f) else {
            continue;
        };
        // a fixed pose of a turn set (the party's swing and bow) is the set for its quarter as
        // the turned view sees it: the original drew each quarter's pose for its own view
        // (not the sleep script's poses, `$13`: Shadowlands' sleep frames 101–104 lie past the
        // punch set's used frames but inside its span, so they would turn into punch frames)
        let mut frame = if fixed && o.beh.creature && o.anim.script != 0x13 {
            st.turned_frame(o.frame as usize, cam.quarters())
        } else {
            o.frame as usize
        };
        if o.door_edge
            .is_some_and(|(cx, cy, west)| cut.edge(cx, cy, west))
            && let Some(m) = o.beh.door()
        {
            frame |= m.outline_bit() as usize; // the door's own outline version
        }
        let fi = frame.min(frames.len().saturating_sub(1));
        let (aw, ah) = (img.atlas.w as f32, img.atlas.h as f32);
        // Doors: the straightened closed frame, moved in 3D by the shader (slide along the
        // edge, lift into the lintel, swing on a hinge) instead of the original's frames.
        if let (Some((cx, cy, west)), Some(&t)) = (o.door_edge, door_open.get(&oi)) {
            let closed = if o.beh.motion == Some(Motion::Swing) {
                (fi & !3) | o.door_closed as usize
            } else {
                fi & !3
            };
            if let Some(Some(info)) = frames.get(closed)
                && let Some(flat) = &info.flat
                && flat.edge == if west { "z" } else { "x" }
                && let Some(r) = img
                    .frames
                    .get(&(o.type_name.clone(), f, closed, Variant::Flat))
            {
                let (cx, cy) = (cx as f32, cy as f32);
                // anchored at the middle of the edge; the closed door's original position is
                // there too, except tsdoor1's (1/16 north of it)
                let (anchor, mode) = if west {
                    ([cx, 0.0, cy + 0.5], 5.0)
                } else {
                    ([cx + 0.5, 0.0, cy], 4.0)
                };
                let dz = if matches!(o.beh.motion, Some(Motion::Slide { pair: true, .. })) {
                    1.0 / 16.0
                } else {
                    0.0
                };
                let (sx, sy) = (16.0 * dz, -8.0 * dz);
                let top = if west {
                    flat.top_px - sy - sx / 2.0
                } else {
                    flat.top_px - sy + sx / 2.0
                };
                let x0 = info.x_off as f32 - sx;
                let motion_kind = match o.beh.motion {
                    Some(Motion::Slide { fade: true, .. }) => 4.0,
                    Some(Motion::Swing) => 3.0,
                    Some(Motion::Lift) => 2.0,
                    _ => 1.0,
                };
                // sliding direction: record direction 0 slides towards the edge's start
                let dir = if o.facing & 1 == 1 { 1.0 } else { -1.0 };
                let (u0, v0, u1, v1) = (
                    r[0] as f32 / aw,
                    r[1] as f32 / ah,
                    (r[0] + r[2]) as f32 / aw,
                    (r[1] + r[3]) as f32 / ah,
                );
                out.push(SpriteInstance {
                    fx: [0.0; 4],
                    bounds: [0.0; 4],
                    light: [0.0; 4],
                    anchor,
                    rect: [x0, top - flat.h as f32, x0 + info.w as f32, top],
                    uvr: [u0, v0, u1, v1],
                    extra: [tint, 0.0, mode, keep_flag(o)],
                    motion: [motion_kind, t, dir, 0.0],
                });
            }
            continue;
        }
        let Some(Some(info)) = frames.get(fi) else {
            continue;
        };
        // The low (descending) stairs show one of their two pictures, down-left or down-right
        // on screen, turned with the view (`low_stairs_shown`, mode 11).
        let (fi, info) = match (o.arch == ll_sim::Archetype::Stairs && info.lies_flat)
            .then(|| low_stairs_shown((o.frame & 3) as usize, cam))
            .and_then(|s| Some((s, frames.get(s)?.as_ref()?)))
        {
            Some(si) => si,
            None => (fi, info),
        };
        let uv = |r: &[u32; 4]| {
            [
                r[0] as f32 / aw,
                r[1] as f32 / ah,
                (r[0] + r[2]) as f32 / aw,
                (r[1] + r[3]) as f32 / ah,
            ]
        };
        let x0 = info.x_off as f32;
        // Objects rebuilt by a model (ll-import `models.rs`): each face a textured
        // parallelogram in the object's space (mode 16), real depth, kept in the cutaway as
        // the furniture's old boxes were; moved into the cell where a wall would cut it (so the
        // stairs' doorway stands just in front of its wall). Tall stairs whose doorway wall
        // is cut are left to the world mesh's wireframe, as the old wedge was: their doorway would
        // stand there as a piece of the wall that was cut away.
        if let Some(faces) = &info.faces {
            if model_stairs(o, info).is_some() && cut.stairs(o.x / CELL, o.y / CELL) {
                continue;
            }
            // a model on a wall (altar, fountain) goes with its wall when the cutaway takes
            // it, as wall decals do (the shader's `decal_cut`: odd modes stand along Z)
            if o.mount == Mount::Wall
                && let (mode @ 2..=7, a, _) = placement(o, false)
                && if mode & 1 == 1 {
                    cut.edge(a[0].round() as i32, a[2].floor() as i32, true)
                } else {
                    cut.edge(a[0].floor() as i32, a[2].round() as i32, false)
                }
            {
                continue;
            }
            let (ox, oz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
            let (dx, dz) = faces_in_cell(world, ox, oz, faces);
            // Tall stairs: the doorway's painting shows the flight going on up the wall, to the
            // left on screen (frame 0, climbing north) or to the right (frame 1, climbing east).
            // When the view turns the climb the other way on screen, the doorway shows the other
            // frame's painting, so the painted flight always continues the steps.
            let door_swap = model_stairs(o, info).and_then(|mirror| {
                let r = cam.right();
                let climb = if mirror { r.x } else { -r.z };
                if (climb > 0.0) == mirror {
                    return None;
                }
                let other = frames.get(fi ^ 1)?.as_ref()?;
                let (own, theirs) = (door_face(info)?, door_face(other)?);
                let rect = img.frames.get(&(
                    o.type_name.clone(),
                    f,
                    fi ^ 1,
                    Variant::Face(theirs as u8),
                ))?;
                Some((own, *rect))
            });
            for (k, fc) in faces.iter().enumerate() {
                let Some(mut r) = img
                    .frames
                    .get(&(o.type_name.clone(), f, fi, Variant::Face(k as u8)))
                    .copied()
                else {
                    continue;
                };
                let mut flip = false;
                if let Some((own, other)) = door_swap
                    && own == k
                {
                    r = other;
                    flip = DOOR_SWAP_FLIP;
                }
                let [ax, ay, az] = fc.origin;
                out.push(SpriteInstance {
                    fx: [0.0; 4],
                    bounds: [0.0; 4],
                    light: [0.0; 4],
                    motion: [0.0, fc.down[0], fc.down[1], fc.down[2]],
                    anchor: [ox + dx + ax, ay, oz + dz + az],
                    rect: [fc.right[0], fc.right[1], fc.right[2], 0.0],
                    uvr: {
                        let [u0, v0, u1, v1] = uv(&r);
                        if flip {
                            [u1, v0, u0, v1]
                        } else {
                            [u0, v0, u1, v1]
                        }
                    },
                    extra: [tint, 0.0, 16.0, 1.0],
                });
            }
            continue;
        }
        let (ox, oz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
        // Railings: the rail as pipes along its runs (mode 12, a camera-facing ribbon with the
        // pipe's cross-section, so it looks round from any side), their shadows as black strips
        // on the floor (mode 13), and each post as an upright card standing on its own foot,
        // so the pieces stay joined at any angle.
        if let Some(rp) = &info.rail
            && o.mount == Mount::Rail
        {
            let key = |v, f, fi| img.frames.get(&(o.type_name.clone(), f, fi, v));
            if let (Some(rpst), Some(rprof)) =
                (key(Variant::Post, f, fi), key(Variant::Profile, 0, 0))
            {
                // the profile column, sampled at its centre across
                let [pu0, pv0, pu1, pv1] = uv(rprof);
                let pu = (pu0 + pu1) * 0.5;
                // the shadow's place on the floor: the drawn shadow is the rail moved by
                // (sx, sy) on screen, i.e. its floor point moved by (sx, sy − height)
                let [sx, sy] = rp.shadow;
                let dn = sy - rp.height_px;
                let (lx, lz) = ((sx / 16.0 - dn / 8.0) * 0.5, (sx / 16.0 + dn / 8.0) * 0.5);
                let Some(piece) = rails.get(&oi) else {
                    continue;
                };
                let rail_h = rp.height_px;
                let knee = piece.post.map_or([0.0; 2], |(p, _)| p);
                for &(a, b, bits) in &piece.runs {
                    let (d0, d1) = (b[0] - a[0], b[1] - a[1]);
                    out.push(SpriteInstance {
                        fx: [0.0; 4],
                        bounds: [0.0; 4],
                        light: [0.0; 4],
                        motion: [0.0, 0.0, knee[0], knee[1]],
                        anchor: [a[0], 0.0, a[1]],
                        rect: [d0, d1, rail_h, rp.tube_px],
                        uvr: [pu, pv0, pu, pv1],
                        extra: [tint, bits as f32, 12.0, 0.0],
                    });
                    // the drawn shadow is about two rows deep: 1/8 cell across a run
                    out.push(SpriteInstance {
                        fx: [0.0; 4],
                        bounds: [0.0; 4],
                        light: [0.0; 4],
                        motion: [0.0; 4],
                        anchor: [a[0] + lx, 0.0, a[1] + lz],
                        rect: [d0, d1, 0.0, 0.125],
                        uvr: [pu, pv0, pu, pv1],
                        extra: [tint, 0.0, 13.0, 0.0],
                    });
                }
                let [u0, v0, u1, v1] = uv(rpst);
                let (w, h) = (info.w as f32, info.h as f32);
                // frame pixel (column, row) edges → px relative to the object, y up
                let px_x = |c: f32| x0 + c;
                let post_bits = piece.post.map_or(0, |(_, b)| b);
                for p in &rp.posts {
                    // the post: a pipe like the rail, from just above its base plate up to the
                    // rail, mitred with it at the knee; the base plate stays the original image
                    let anchor = [ox + p.at[0], 0.0, oz + p.at[1]];
                    out.push(SpriteInstance {
                        fx: [0.0; 4],
                        bounds: [0.0; 4],
                        light: [0.0; 4],
                        motion: [rail_h - 1.0, 0.0, anchor[0], anchor[2]],
                        anchor,
                        rect: [0.0, 0.0, 1.0, rp.tube_px],
                        uvr: [pu, pv0, pu, pv1],
                        extra: [tint, post_bits as f32, 12.0, 0.0],
                    });
                    let fx = px_x(p.foot[0]);
                    let ground = p.foot[1] + 0.5;
                    let (l, r) = (px_x(p.x0 as f32) - fx, px_x(p.x1 as f32) - fx);
                    let bot = ground - p.y1 as f32;
                    let u = |c: u32| u0 + (u1 - u0) * c as f32 / w;
                    let v = |r: f32| v0 + (v1 - v0) * r / h;
                    // the plate: 3 px up, and the part below the foot lies on the floor
                    const PLATE: f32 = 3.0;
                    for (rb, rt, vb, vt) in [
                        (bot, 0.0f32.max(bot), v(p.y1 as f32), v(ground)),
                        (
                            0.0f32.max(bot),
                            PLATE,
                            v(ground.min(p.y1 as f32)),
                            v(ground - PLATE),
                        ),
                    ] {
                        if rt <= rb {
                            continue;
                        }
                        out.push(SpriteInstance {
                            fx: [0.0; 4],
                            bounds: [0.0; 4],
                            light: [0.0; 4],
                            motion: [0.0; 4],
                            anchor,
                            rect: [l, rb, r, rt],
                            uvr: [u(p.x0), vt, u(p.x1), vb],
                            extra: [tint, 0.03, 0.0, 0.0],
                        });
                    }
                }
                continue;
            }
        }
        // The wall an object hangs on comes from its position (placement); if its frame has a
        // straightened copy whose slant agrees, draw that as a plain rectangle on the wall.
        let (mode, anchor, mut offset) = placement(o, info.lies_flat);
        let mode = if mode == 10 && o.arch == ll_sim::Archetype::Stairs {
            11
        } else {
            mode
        };
        // creatures (members, monsters) stand in front of the objects where they stand (a
        // chest they pick up, an item they walk over), their poses included: else the two
        // upright cards are coplanar and the depth test flickers between them
        if mode == 0 && (look.is_some() || o.beh.monster) {
            offset = if visor { VISOR_OFFSET } else { CREATURE_OFFSET };
        }
        // The frame's offsets are relative to the object's position; a wall decal is anchored
        // on its wall line instead (e.g. x.875 → the edge at x + 1). Re-express the image
        // relative to the anchor: (sx, sy) is the anchor's original screen offset from the
        // object, x right and y up (screen = ((x+y)·16, (y−x)·8), y down).
        let (sx, sy) = if (2..=3).contains(&mode) {
            let (dx, dz) = (
                anchor[0] - o.x as f32 / CELL as f32,
                anchor[2] - o.y as f32 / CELL as f32,
            );
            (16.0 * (dx + dz), 8.0 * (dx - dz))
        } else {
            (0.0, 0.0)
        };
        let x0 = x0 - sx;
        let want = match mode {
            2 => Some("x"),
            3 => Some("z"),
            _ => None,
        };
        if let (Some(flat), Some(want)) = (&info.flat, want)
            && flat.edge == want
            && let Some(r) = img.frames.get(&(o.type_name.clone(), f, fi, Variant::Flat))
        {
            // straightened: height on the wall is y↑ − x/2 on '/' walls (along X) and
            // y↑ + x/2 on '\\' walls (along Z)
            let top = if mode == 2 {
                flat.top_px - sy + sx / 2.0
            } else {
                flat.top_px - sy - sx / 2.0
            };
            out.push(SpriteInstance {
                fx: [0.0; 4],
                bounds: [0.0; 4],
                light: [0.0; 4],
                motion: [0.0; 4],
                anchor,
                rect: [x0, top - flat.h as f32, x0 + info.w as f32, top],
                uvr: uv(r),
                extra: [tint, offset, (mode + 2) as f32, keep_flag(o)],
            });
            continue;
        }
        // the party's sprite in the member's colours (objects.md, The party's sprite); any
        // other object of its type as baked
        let variant = match look {
            Some(m) if st.member_looks > 0 => Variant::Member((m % st.member_looks) as u8),
            _ => Variant::Normal,
        };
        let Some(r) = img
            .frames
            .get(&(o.type_name.clone(), f, fi, variant))
            .or_else(|| {
                img.frames
                    .get(&(o.type_name.clone(), f, fi, Variant::Normal))
            })
        else {
            continue;
        };
        // original: top-left at (sx + x_off, sy − h + y_off); here y is up from the ground point
        let y_bottom = -(info.y_off as f32) - sy;
        let top = y_bottom + info.h as f32;
        let [mut u0, mut v0, mut u1, mut v1] = uv(r);
        let (mut shown_w, mut shown_h) = (info.w as f32, info.h as f32);
        // A member on the stairs (script `$0B`, ll-sim `start_climb`) stands at its spot in
        // front of them while the climb's pictures carry the figure along the flight: each
        // frame's offset drifts from the standing pose's by where the figure is on screen, as
        // the original view shows it. That drift is read back as a place in the world, so far
        // along the climb's way and so high (the original projection: screen X = 16(x + z),
        // Y down = 8(z − x) − 19.596·height), and the picture drawn there with the standing
        // offsets: the figure follows the steps from every view, up the screen, across it or
        // down it toward the viewer. Its way: that of the stairs frame whose climb it plays.
        let mut x0 = x0;
        let mut y_bottom = y_bottom;
        let mut top = top;
        let mut anchor = anchor;
        if let Some(mb) = member.and_then(|k| world.party.get(k))
            && mb.climb.is_some()
            && let Some(Some(rest)) = frames.first()
        {
            // the stairs frame the climb is for: the climb script's entry playing this frame
            // (the script sets the member's facing itself, so that can't tell; it is only the
            // fallback)
            let own = world
                .scripts(&o.type_name)
                .and_then(|sc| {
                    (0..4u16).find(|&e| {
                        ll_sim::anim::entry_frames(sc, ll_sim::party::CLIMB_SCRIPT, e * 2)
                            .contains(&(fi as u8))
                    })
                })
                .map_or(((mb.body.facing / 2) % 4) as usize, |e| e as usize);
            let (r, b) = (cam.right(), cam.back());
            // the climb script's frames from the entry of stairs frame `entry`, at the point of
            // its course the member's own entry is at
            let pose = |entry: usize| -> Option<usize> {
                if entry == own {
                    return Some(fi);
                }
                use ll_sim::anim::entry_frames;
                use ll_sim::party::CLIMB_SCRIPT;
                let sc = world.scripts(&o.type_name)?;
                let mine = entry_frames(sc, CLIMB_SCRIPT, own as u16 * 2);
                let theirs = entry_frames(sc, CLIMB_SCRIPT, entry as u16 * 2);
                let k = mine.iter().position(|&q| q as usize == fi)?;
                let last = theirs.len().checked_sub(1)?;
                Some(theirs[(k * theirs.len() / mine.len()).min(last)] as usize)
            };
            // where frame `pf` (of stairs frame `entry`'s climb) puts the figure, as the
            // original view shows it: so far along its way and so high
            let drift = |pf: &ll_sim::data::FrameInfo, (dx, dz): (f32, f32)| -> (f32, f32) {
                let along = (pf.x_off - rest.x_off) as f32 / (16.0 * (dx + dz));
                let down = (pf.y_off - rest.y_off) as f32;
                (along, (8.0 * (dz - dx) * along - down) / iso_px_per_unit())
            };
            let shown = if own >= 2 {
                // The low stairs (`low_stairs_shown`): the walk down is played as the original
                // view shows it for the picture drawn, turned with the picture about the
                // stairs' point, so the figure always walks down the drawn steps.
                let s = low_stairs_shown(own, cam);
                let pf = pose(s).filter(|&q| frames.get(q).is_some_and(|i| i.is_some()));
                pf.inspect(|&pf| {
                    let pi = frames[pf].as_ref().unwrap();
                    let d = STAIRS_WAY[s];
                    let (along, height) = drift(pi, d);
                    let spot = |k: usize| {
                        let (sx_, sy_) = ll_sim::party::STAIRS_SPOT[k];
                        (sx_ as f32 / CELL as f32, sy_ as f32 / CELL as f32)
                    };
                    let (sx0, sz0) = spot(own);
                    let (cx, cz) = (anchor[0] - sx0, anchor[2] - sz0);
                    let (wx, wz) = (spot(s).0 + d.0 * along, spot(s).1 + d.1 * along);
                    let (vx, vz) = view_quarter(cam, wx, wz);
                    anchor = [cx + vx, anchor[1] + height, cz + vz];
                })
            } else {
                // The tall stairs: the figure goes their real way, the drift of its own entry's
                // frame read back into the world; the pose is the frame of the entry that walks
                // the way the figure now goes on screen. The climb script's entries together
                // walk all four ways: away up-left (frame 0) and up-right (frame 1) seen from
                // behind, down toward the viewer down-right (frame 2) and down-left (frame 3)
                // seen from the front; only their height goes the other way (the user's idea,
                // 2026-12-26).
                let d = STAIRS_WAY[own];
                let (along, height) = drift(info, d);
                anchor = [
                    anchor[0] + d.0 * along,
                    anchor[1] + height,
                    anchor[2] + d.1 * along,
                ];
                let right = d.0 * r.x + d.1 * r.z > 0.0;
                let away = d.0 * b.x + d.1 * b.z < 0.0;
                let want = match (away, right) {
                    (true, false) => 0,
                    (true, true) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                };
                pose(want)
            };
            x0 = rest.x_off as f32 - sx;
            y_bottom = -(rest.y_off as f32) - sy;
            if let Some(pf) = shown.filter(|&pf| pf != fi)
                && let Some(Some(pi)) = frames.get(pf)
                && let Some(pr) = img
                    .frames
                    .get(&(o.type_name.clone(), f, pf, variant))
                    .or_else(|| {
                        img.frames
                            .get(&(o.type_name.clone(), f, pf, Variant::Normal))
                    })
            {
                [u0, v0, u1, v1] = uv(pr);
                (shown_w, shown_h) = (pi.w as f32, pi.h as f32);
            }
            top = y_bottom + shown_h;
        }
        let extra = [tint, offset, mode as f32, keep_flag(o)];
        if mode == 0 {
            // upright: clip at the walls (and closed doors) of the anchor's cell; split at the
            // ground line so the part below it can lie on the floor (see place() in the shader)
            let (cx, cy) = (anchor[0].floor() as i32, anchor[2].floor() as i32);
            let lvl = &world.level;
            let n = lvl.tile(cx, cy).is_some_and(|t| t.block_north);
            let s_ = lvl.tile(cx, cy + 1).is_some_and(|t| t.block_north);
            let w_ = lvl.tile(cx, cy).is_some_and(|t| t.block_west);
            let e = lvl.tile(cx + 1, cy).is_some_and(|t| t.block_west);
            let walls = (n as u32 | (s_ as u32) << 1 | (w_ as u32) << 2 | (e as u32) << 3) as f32;
            let motion = [0.0, 0.0, 0.0, walls];
            if y_bottom < 0.0 && top > 0.0 {
                // texture rows: v0 at the top, v1 at the bottom
                let v_ground = v1 - (-y_bottom / shown_h) * (v1 - v0);
                out.push(SpriteInstance {
                    fx: [0.0; 4],
                    light: [0.0; 4],
                    motion,
                    anchor,
                    rect: [x0, y_bottom, x0 + shown_w, 0.0],
                    uvr: [u0, v_ground, u1, v1],
                    extra,
                    bounds: [u0, v0, u1, v1],
                });
                out.push(SpriteInstance {
                    fx: [0.0; 4],
                    light: [0.0; 4],
                    motion,
                    anchor,
                    rect: [x0, 0.0, x0 + shown_w, top],
                    uvr: [u0, v0, u1, v_ground],
                    extra,
                    bounds: [u0, v0, u1, v1],
                });
            } else {
                out.push(SpriteInstance {
                    fx: [0.0; 4],
                    bounds: [0.0; 4],
                    light: [0.0; 4],
                    motion,
                    anchor,
                    rect: [x0, y_bottom, x0 + shown_w, top],
                    uvr: [u0, v0, u1, v1],
                    extra,
                });
            }
            continue;
        }
        out.push(SpriteInstance {
            fx: [0.0; 4],
            bounds: [0.0; 4],
            light: [0.0; 4],
            motion: [0.0; 4],
            anchor,
            rect: [x0, y_bottom, x0 + info.w as f32, top],
            uvr: [u0, v0, u1, v1],
            extra,
        });
    }
    for s in &mut out[lit_from..] {
        s.light = lit;
        apply_fx(s, fx);
    }
    out
}

/// The danger signs of object `oi` (`Camera::danger`; `ll_sim::danger`, each scale a
/// fraction of the game's most dangerous): fire, melee and toughness as their fractions (the
/// glow's blue, red and green); a scale below its cut-off (`DANGER_MIN`) shows nothing, so
/// ordinary monsters stay bare. Zeros for anything else or with the signs off.
fn danger_fx(world: &ll_sim::World, cam: &Camera, oi: usize) -> [f32; 4] {
    if !cam.danger || oi == usize::MAX {
        return [0.0; 4];
    }
    let [fire_min, melee_min, tough_min] = DANGER_MIN;
    world.danger(oi).map_or([0.0; 4], |d| {
        let cut = |v: f32, min: f32| if v >= min { v } else { 0.0 };
        [
            cut(d.fire, fire_min),
            cut(d.melee, melee_min),
            cut(d.toughness, tough_min),
            0.0,
        ]
    })
}

/// The danger signs' cut-offs, as fractions of the game's top value: fire (any real
/// thrower), melee (Shadowlands' damage class 8, 50 of 300, and up), toughness (a fifth of
/// the toughest: Shadowlands' 999s and its 245 HP fire man).
const DANGER_MIN: [f32; 3] = [0.02, 0.15, 0.2];

/// How much bigger a melee monster is drawn at the top melee level (`danger_fx`): its
/// sprite scaled about its ground point, a third of this per level.
const DANGER_GROWTH: f32 = 0.09;

/// A sprite instance gets its object's danger signs: the rings (the shader's, drawn in
/// the transparent texels around the art, so the quad grows by `DANGER_RING` texels on the
/// sides where the sprite ends, not where an upright one is split at the ground line), and
/// for melee a little more size, about the ground point its rect is relative to.
fn apply_fx(s: &mut SpriteInstance, fx: [f32; 4]) {
    if s.bounds == [0.0; 4] {
        s.bounds = s.uvr;
    }
    s.fx = fx;
    if fx == [0.0; 4] {
        return;
    }
    let g = DANGER_RING;
    let [x0, y0, x1, y1] = s.rect;
    let [u0, v0, u1, v1] = s.uvr;
    // atlas units per pixel along each axis (signed: a mirrored sprite runs backwards); y is
    // up in the rect, v down in the atlas (dv: v per pixel downward)
    let du = if x1 != x0 { (u1 - u0) / (x1 - x0) } else { 0.0 };
    let dv = if y1 != y0 { (v1 - v0) / (y1 - y0) } else { 0.0 };
    s.rect[0] -= g;
    s.uvr[0] -= g * du;
    s.rect[2] += g;
    s.uvr[2] += g * du;
    if s.uvr[1] == s.bounds[1] {
        // the top is the sprite's own
        s.rect[3] += g;
        s.uvr[1] -= g * dv;
    }
    if v1 == s.bounds[3] {
        // so is the bottom
        s.rect[1] -= g;
        s.uvr[3] += g * dv;
    }
    let _ = (x0, y0, v0);
    if fx[1] > 0.0 {
        let k = 1.0 + DANGER_GROWTH * fx[1];
        s.rect = s.rect.map(|v| v * k);
    }
}

/// How far the danger glow may reach out from the art, in texels (the shader's
/// `DANGER_REACH` and its wider reach for the all but unkillable stay inside it).
const DANGER_RING: f32 = 9.0;

/// Where a sprite's light is read (`SpriteInstance::light`). As retail, an object is lit
/// by its own cell (party.md, Drawing), here by the brighter of the light field at its
/// point and at its cell's centre (so in a dark cell it is black, and against lit ground
/// behind it a silhouette, as an unlit thing in front of a light is; D-L7); shining
/// emitters (lit torches, spell objects in flight, glowing marks) are drawn unlit, so they
/// show in the dark as their light does. Objects on a wall, doors included, read the cell
/// on the side the wall is seen from, as the wall does.
/// How far to move something at (ox, oz) whose footprint spans `lo`..`hi` (cells, from the
/// object) so that it stays inside the object's cell where that cell has a wall: a shape
/// fitted to the drawn pixels can reach a little past it (a cabinet against a wall).
fn keep_in_cell(world: &World, ox: f32, oz: f32, lo: [f32; 2], hi: [f32; 2]) -> (f32, f32) {
    const INSET: f32 = 0.02;
    let (cellx, cellz) = (ox.floor(), oz.floor());
    let (ci, cj) = (cellx as i32, cellz as i32);
    let wall = |x: i32, z: i32, west: bool| {
        world.level.tile(x, z).is_some_and(|t| {
            if west {
                t.west.is_some()
            } else {
                t.north.is_some()
            }
        })
    };
    let push = |lo: f32, hi: f32, cell: f32, wall_lo: bool, wall_hi: bool| {
        if wall_hi && hi > cell + 1.0 - INSET {
            cell + 1.0 - INSET - hi
        } else if wall_lo && lo < cell + INSET {
            cell + INSET - lo
        } else {
            0.0
        }
    };
    (
        push(
            ox + lo[0],
            ox + hi[0],
            cellx,
            wall(ci, cj, true),
            wall(ci + 1, cj, true),
        ),
        push(
            oz + lo[1],
            oz + hi[1],
            cellz,
            wall(ci, cj, false),
            wall(ci, cj + 1, false),
        ),
    )
}

/// `keep_in_cell` for a model's faces (`FacePart`, from the object at (ox, oz)): their
/// footprint is that of all their corners.
fn faces_in_cell(world: &World, ox: f32, oz: f32, faces: &[ll_sim::data::FacePart]) -> (f32, f32) {
    let corners = faces.iter().flat_map(|fc| {
        let [o0, r, d] = [fc.origin, fc.right, fc.down];
        [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
            .map(|[a, b]| [o0[0] + a * r[0] + b * d[0], o0[2] + a * r[2] + b * d[2]])
    });
    let (lo, hi) = corners.fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), [x, z]| {
        ([lo[0].min(x), lo[1].min(z)], [hi[0].max(x), hi[1].max(z)])
    });
    keep_in_cell(world, ox, oz, lo, hi)
}

/// Tall stairs rebuilt by a model (ll-import `models.rs`): which wall their doorway is in:
/// false the north wall of their cell (climbing −Z),
/// true the east wall (climbing +X, the mirrored frame). Read off the model's shape, so a
/// model needs no data of its own: the doorway is the face reaching highest, and it stands
/// on that cell edge (the object's point is its cell's middle). None for anything else, such
/// Whether the other frame's doorway painting is laid on mirrored (`door_swap`): no. Turning
/// the view back to the original's is a rotation, and it carries one frame's doorway face,
/// texture direction included, onto the other frame's (the frames are mirror images of each
/// other, and so are their doorway textures as drawn).
const DOOR_SWAP_FLIP: bool = false;

/// The way each stairs frame's climb goes, (x, z) (the climb's facing, frame × 2): up north,
/// up east, down south, down west.
const STAIRS_WAY: [(f32, f32); 4] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];

/// Which picture low (descending) stairs of frame `own` (2 or 3) show (the user's rescue,
/// 2026-12-26): only their walk down toward the viewer is drawn, down-right (frame 2) and
/// down-left (frame 3) on screen. So they show the one on the side of the screen their way
/// points to, turned with the view (mode 11) to look as drawn; where the way points away from
/// the viewer, the steps seem to lead down toward it: there is no picture of that, and nobody
/// says one must arrive below from the side one went down.
fn low_stairs_shown(own: usize, cam: &Camera) -> usize {
    let (dx, dz) = STAIRS_WAY[own & 3];
    let r = cam.right();
    if dx * r.x + dz * r.z > 0.0 { 2 } else { 3 }
}

/// A place (x, z) in the original view's terms, turned with the view by whole quarters about
/// the origin, as mode 11 lays a picture (the shader's `place`): the original view's screen
/// right +x+z and up +x−z become the view's.
fn view_quarter(cam: &Camera, x: f32, z: f32) -> (f32, f32) {
    let (r, b) = (cam.right(), cam.back());
    let (rx, rz) = (r.x.signum(), r.z.signum());
    let (ux, uz) = (
        if b.x <= 0.0 { 1.0 } else { -1.0 },
        if b.z <= 0.0 { 1.0 } else { -1.0 },
    );
    let (a, c) = ((x + z) / 2.0, (x - z) / 2.0);
    (rx * a + ux * c, rz * a + uz * c)
}

/// Screen pixels per world unit vertically (`ll_formats::iso::PX_PER_UNIT`: S·cos 30°).
fn iso_px_per_unit() -> f32 {
    S * PITCH.cos()
}

/// A stairs model's doorway: its face reaching highest.
fn door_face(info: &ll_sim::data::FrameInfo) -> Option<usize> {
    let faces = info.faces.as_ref()?;
    (0..faces.len()).max_by(|&a, &b| faces[a].origin[1].total_cmp(&faces[b].origin[1]))
}
/// as the low stairs lying on the floor.
pub(crate) fn model_stairs(o: &ll_sim::Object, info: &ll_sim::data::FrameInfo) -> Option<bool> {
    if o.arch != ll_sim::Archetype::Stairs {
        return None;
    }
    let door = &info.faces.as_ref()?[door_face(info)?];
    let mid = |k: usize| door.origin[k] + 0.5 * (door.right[k] + door.down[k]);
    if (mid(2) + 0.5).abs() < 0.05 && door.right[2].abs() < 1e-3 {
        Some(false)
    } else if (mid(0) - 0.5).abs() < 0.05 && door.right[0].abs() < 1e-3 {
        Some(true)
    } else {
        None
    }
}

fn sprite_light(o: &ll_sim::Object) -> [f32; 4] {
    let shining = (o.lit && o.glow.is_some() && !o.beh.creature) || o.beh.spell_effect.is_some();
    // on a wall: the shader reads the side it is seen from, across the nearest wall line
    let axis = match placement(o, false).0 {
        2 | 4 | 6 => 1.0,
        3 | 5 | 7 => 2.0,
        _ => 0.0,
    };
    let (x, z) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
    [x, z, shining as u32 as f32, axis]
}

/// Data shared by both front-ends.
pub fn load_data(dir: &Path) -> Result<std::sync::Arc<GameData>> {
    Ok(std::sync::Arc::new(GameData::load(dir)?))
}

/// How an object is attached to the world: 0 upright imposter, 1 flat on the floor,
/// 2 on a wall along X, 3 on a wall along Z. Returns (mode, anchor, offset); for walls the
/// offset moves the decal off the wall plane towards the side the object is on.
fn placement(o: &ll_sim::Object, lies_flat: bool) -> (u32, [f32; 3], f32) {
    let (x, y) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
    let (fx, fy) = (x.fract(), y.fract());
    let near = |a: f32, b: f32| (a - b).abs() < 0.07;
    // Torches are upright objects: an imposter at the wall line, with its depth taken from a
    // plane just off the wall on the room side (modes 6/7), so it never cuts into the wall.
    // The face is read from the position as the sim reads it (`ll_sim::items::WallFace`):
    // retail's south and west faces, and the north and east faces the turning view adds.
    if o.mount == Mount::WallUpright {
        use ll_sim::items::WallFace;
        match WallFace::of(o.x, o.y) {
            Some(WallFace::South) => return (6, [x, 0.0, y.round()], 0.03),
            Some(WallFace::West) => return (7, [x.ceil(), 0.0, y], -0.03),
            Some(WallFace::North) => return (6, [x, 0.0, y.ceil()], -0.03),
            Some(WallFace::East) => return (7, [x.floor(), 0.0, y], 0.03),
            None => {}
        }
    }
    let edge = o.mount == Mount::Edge;
    if edge {
        // Doors stand in their edge; sliding doors move along it as they open (their
        // position's sub-cell part follows the animation), so only the edge matters.
        if near(fy, 0.9375) {
            // a double sliding door's wing: the x-edge at y + 1, kept 1/16 inside the cell
            return (2, [x, 0.0, y.ceil()], 0.0);
        }
        if near(fx, 0.0) || near(fx, 1.0) {
            return (3, [x.round(), 0.0, y], 0.0);
        }
        if near(fy, 0.0) || near(fy, 1.0) {
            return (2, [x, 0.0, y.round()], 0.0);
        }
    }
    if matches!(o.mount, Mount::Wall | Mount::WallUpright | Mount::Edge) {
        if near(fy, 0.0) && near(fx, 0.5) {
            // mid-way along the edge along X at this y (frames 0–3)
            let off = if edge { 0.0 } else { 0.02 };
            return (2, [x, 0.0, y.round()], off);
        }
        if near(fx, 0.875) && near(fy, 0.5) {
            // against the edge along Z at x + 1 (frames 4–7), on its −X side
            return (3, [x.ceil(), 0.0, y], -0.02);
        }
        if near(fx, 0.0) && near(fy, 0.5) {
            // doors standing in the edge along Z at this x
            return (3, [x.round(), 0.0, y], 0.0);
        }
    }
    // frames that lie flat (low, descending stairs; tall ones are models, drawn elsewhere)
    let flat = o.mount == Mount::Floor || lies_flat;
    if flat {
        // cell-centred floor decals, clipped to their cell (mode 10): the image's edge pixels
        // straddle the cell boundary and would otherwise peek out in front of a wall there.
        // Floor fixtures (pressure plates, pits, exits) lie at the very bottom: anything on
        // them, an object's foot included, draws over them; other flat frames (low stairs) a
        // layer up. Neither hides a figure standing in its cell (the shader pushes their depth
        // back): a member climbing down the stairs stands in theirs.
        // Floor fixtures are symmetric (a pit, a plate): their picture turns with the view by
        // whole quarters about the cell's middle (mode 11), so it shows as drawn from every
        // view, fitting its cell as in the original; the low stairs have a direction (mode 10).
        if o.mount == Mount::Floor {
            return (11, [x, 0.0, y], 0.0);
        }
        return (10, [x, 0.0, y], 0.002);
    }
    (0, [x, 0.0, y], 0.02)
}

/// How far toward the camera (cells) a creature's upright card stands: in front of an
/// upright object's (`placement`: 0.02) at the same spot. The shader also lifts the part of
/// its picture that lies on the floor above every floor layer (`place`, mode 0).
const CREATURE_OFFSET: f32 = 0.04;

/// A member's visor stands just in front of the member's own card (`CREATURE_OFFSET`).
const VISOR_OFFSET: f32 = 0.045;

/// Each drawn member's visor (the rules' `party.visor`: Shadoworlds' helmet overlay,
/// `sw_visor_sync` `$1014`, shadoworlds-mechanics.md Visor overlay): the visor type at the
/// member's drawn position, facing and frame (where the type has no picture for the frame,
/// as in the take, death and fall poses, none shows and the body's own head does), with
/// `lit` meaning drawn unshaded: the member's cell dim or bright, or its head lamp on. The
/// idle leader aiming its lamp looks at the beam (`Member::visor_facing`). None for a member
/// at HP 0, hidden or in transit. Retail also draws it unshaded while the member itself
/// flashes (`+0x15` bit 7); our members don't flash.
fn visors(
    world: &World,
    drawn: &[(ll_sim::Object, usize, usize)],
) -> Vec<(ll_sim::Object, usize, usize)> {
    let Some(ty) = world.rules.rules().party.visor.as_deref() else {
        return Vec::new();
    };
    if !matches!(world.data.sprites.get(ty), Some(Some(_))) {
        return Vec::new();
    }
    drawn
        .iter()
        .filter(|(b, _, k)| {
            let m = &world.party[*k];
            m.sheet.hp > 0 && !b.hidden && b.transit == 0
        })
        .map(|(b, look, k)| {
            let mut v = b.clone();
            v.type_name = ty.to_string();
            let (cx, cy) = (b.x.div_euclid(CELL), b.y.div_euclid(CELL));
            let m = &world.party[*k];
            v.lit = world.level.light(cx, cy) != 0 || m.lamp;
            if let Some(f) = m.visor_facing {
                v.facing = f;
            }
            (v, *look, *k)
        })
        .collect()
}

/// Sprite flag (`extra.w`): 1 = doors stay in the cutaway (they show their outline frame).
fn keep_flag(o: &ll_sim::Object) -> f32 {
    if o.beh.door().is_some() { 1.0 } else { 0.0 }
}

/// Where object `o` is drawn at `alpha` (0–1) into the current tick, when it travels (a
/// creature, a missile, a thrown item) and is still gliding into its last move (None: where
/// it is). The glide spreads a move over the ticks the object waited for it
/// (`ll_sim::world::Glide`): a creature stepping every few ticks moves on steadily, not in
/// hops. A jump of more than a cell (a teleport, a newly placed object) isn't smoothed, nor
/// anything carried; `alpha` 1 means smoothing off (Enhancement SMOOTH MOVEMENT).
pub fn object_drawn_at(o: &ll_sim::Object, alpha: f32) -> Option<(i32, i32)> {
    // what travels: creatures, missiles (`flight`), thrown items; not doors and the like,
    // whose position jumps with their frame
    let travels = o.beh.monster || o.flight.is_some() || o.thrown.is_some();
    if !travels || o.carried || alpha >= 1.0 {
        return None;
    }
    o.glide.at((o.x, o.y), alpha)
}

/// Where member `m` is drawn at `alpha` (0–1) between its last two tick positions; a jump of
/// more than a cell (teleport, fall, level change) isn't smoothed.
pub fn drawn_at(m: &ll_sim::party::Member, alpha: f32) -> (i32, i32) {
    let (b, (px, py)) = (&m.body, m.prev);
    if (b.x - px).abs() > CELL || (b.y - py).abs() > CELL {
        return (b.x, b.y);
    }
    let t = alpha.clamp(0.0, 1.0);
    (
        px + ((b.x - px) as f32 * t).round() as i32,
        py + ((b.y - py) as f32 * t).round() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Travelling objects are drawn between their two tick positions; a door (whose position
    /// jumps with its frame), a jump over a cell and a carried item are not.
    #[test]
    fn objects_drawn_between_ticks() {
        let mut o = ll_sim::Object::blank();
        o.beh.monster = true;
        (o.x, o.y) = (0x120, 0x100);
        o.glide = ll_sim::world::Glide {
            from: (0x100, 0x100),
            span: 2,
            age: 0,
            since: 0,
        };
        assert_eq!(
            object_drawn_at(&o, 0.5),
            Some((0x108, 0x100)),
            "a quarter way"
        );
        o.glide.age = 1;
        assert_eq!(
            object_drawn_at(&o, 0.5),
            Some((0x118, 0x100)),
            "three quarters"
        );
        assert_eq!(object_drawn_at(&o, 1.0), None, "smoothing off: where it is");
        o.glide.age = 2;
        assert_eq!(object_drawn_at(&o, 0.5), None, "arrived");
        o.glide.age = 0;
        o.carried = true;
        assert_eq!(object_drawn_at(&o, 0.5), None, "carried");
        o.carried = false;
        o.beh.monster = false;
        assert_eq!(object_drawn_at(&o, 0.5), None, "a door or other fitting");
    }
}
