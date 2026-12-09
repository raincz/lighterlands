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
const MAX_LIGHTS: usize = 128;

#[derive(Clone, Copy)]
pub struct Camera {
    pub focus: glam::Vec2,
    /// Yaw in radians; `DEFAULT_YAW` reproduces the original view.
    pub yaw: f32,
    /// Screen pixels per original pixel.
    pub zoom: f32,
    pub cutaway: bool,
    pub lighting: bool,
    pub show_hidden: bool,
    /// Tile colour variant (0 source, 1–3 original remap tables).
    pub variant: u32,
    /// Floor tile edges: index into `assets::FLOOR_EDGE_MODES`.
    pub floor_edges: u32,
    /// Object to highlight (the debug viewer's hover target).
    pub highlight: Option<usize>,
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
            show_hidden: false,
            variant: 3,
            floor_edges: 0,
            highlight: None,
            snap: 1.0,
            sky_drift: 3.0,
            tick_alpha: 1.0,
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
            let cam_quarter =
                ((self.yaw - DEFAULT_YAW) / std::f32::consts::FRAC_PI_2).round() as i32;
            (facing8 as i32 + 2 * cam_quarter).rem_euclid(8) as usize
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
    light_count: [u32; 4],
    lights: [[f32; 4]; MAX_LIGHTS],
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
}

pub struct Renderer {
    pub data_dir: PathBuf,
    world_pipeline: wgpu::RenderPipeline,
    floor_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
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
        let world_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4];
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
        let sprite_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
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
            data_dir: data_dir.to_path_buf(),
            world_pipeline,
            floor_pipeline,
            sprite_pipeline,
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
        let wall_view = Self::texture_array(gpu, WALL_W, WALL_H, 16, &images.walls, "walls");
        let atlas_view = Self::texture_array(
            gpu,
            images.atlas.w,
            images.atlas.h,
            1,
            &images.atlas.rgba,
            "atlas",
        );
        let tex_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("level textures"),
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&floor_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&wall_view),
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
                view_formats: &[],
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
        g.params = [1.0 / S, 1.0 / (S * PITCH.cos()), 0.05, time];
        let mut n = 0;
        // the party's own light (the wizard's): the light play uses, at the member
        for m in world.members_here() {
            if let Some(gl) = m.body.glow.filter(|_| m.body.lit && !m.body.hidden) {
                let (dx, dy) = drawn_at(m, cam.tick_alpha);
                let (x, z) = (dx as f32 / CELL as f32, dy as f32 / CELL as f32);
                g.lights[n] = [x, 1.2, z, (gl.intensity as f32 / 8.0).clamp(1.5, 6.0)];
                n += 1;
            }
            // its LIGHT spell, rising, holding and fading as the sim's cell light has it
            if let Some(l) = m.light.filter(|l| l.intensity > 0 && !m.body.hidden) {
                let (dx, dy) = drawn_at(m, cam.tick_alpha);
                let (x, z) = (dx as f32 / CELL as f32, dy as f32 / CELL as f32);
                g.lights[n] = [x, 1.2, z, (l.intensity as f32 / 8.0).clamp(1.5, 6.0)];
                n += 1;
            }
        }
        // without a party, a debug light follows the focus, so the lit view is explorable
        if world.party.is_empty() {
            g.lights[n] = [cam.focus.x, 1.2, cam.focus.y, 3.5];
            n += 1;
        }
        for o in &world.level.objects {
            if n >= MAX_LIGHTS {
                break;
            }
            if let Some(em) = o.beh.light
                && o.lit
                && !o.hidden
            {
                let light = o
                    .params
                    .get("light")
                    .and_then(|v| v.as_f64())
                    .map_or(em.intensity, |v| v as f32);
                // on the torch's side of its wall (south of an X-wall, west of a Z-wall),
                // so wall occlusion will know which room it lights
                let (mut lx, mut lz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
                match placement(o, false) {
                    (6, a, _) => lz = a[2] + 0.15,
                    (7, a, _) => lx = a[0] - 0.15,
                    _ => {}
                }
                g.lights[n] = [lx, 1.0, lz, (light / 8.0).clamp(1.5, 6.0)];
                n += 1;
            } else if let Some(gl) = o.glow.filter(|_| o.beh.spell_effect.is_some())
                && o.lit
                && !o.hidden
                && !o.carried
            {
                // a spell effect's glow (a fireball's bright cell in flight, its burst, the
                // monsters' fireballs too; lightning, the UNDEAD bolt), as the sim's cell
                // light has it; a one-cell mark lights about its cell, dim or bright
                let r = match gl.mark {
                    0 => (gl.intensity as f32 / 8.0).clamp(1.5, 6.0),
                    1 => 0.6,
                    _ => 0.9,
                };
                g.lights[n] = [o.x as f32 / CELL as f32, 0.6, o.y as f32 / CELL as f32, r];
                n += 1;
            }
        }
        let ground = world
            .data
            .levels
            .get(world.level.index)
            .is_some_and(|l| l.ground.is_some());
        g.light_count = [n as u32, world.level.width as u32, ground as u32, 0];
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
        let sprites = build_sprites(world, cam, &lvl.images, &self.door_open);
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
        gpu.queue.submit([enc.finish()]);
        Ok(())
    }
}

/// Floors first (returned count), then walls.
fn build_world_mesh(world: &World, wall_rows: &[u32; 16]) -> (Vec<WorldVertex>, u32) {
    let lvl = &world.level;
    let quad = |out: &mut Vec<WorldVertex>,
                p: [Vec3; 4],
                uv: [[f32; 2]; 4],
                info: [f32; 3],
                aux: [f32; 4]| {
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(WorldVertex {
                pos: p[i].to_array(),
                uv: uv[i],
                info,
                aux,
            });
        }
    };
    const NO_HOLE: [f32; 4] = [0.0, 0.0, 1.0, 0.0];
    // Tall stairs (see build_sprites):
    // - the doorway is cut through its real wall, a window seen from outside;
    // - the far side of the ramp gets a stone-wall triangle where no real wall stands
    //   (one-sided: only seen from outside);
    // - in the cutaway the stairs become an orange wireframe of the ramp's three rectangles
    //   (slope, back, base) over a black floor.
    let mut walls = Vec::new();
    let mut holes = std::collections::HashMap::new(); // (x, y, is_west) → window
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
        let Some(wd) = &info.wedge else { continue };
        let (x, y) = (o.x / CELL, o.y / CELL);
        stairs_cells.insert((x, y));
        let tile = |x, y| lvl.tile(x, y);
        let px = S * PITCH.cos();
        let hgt = wd.rise_px / px;
        let (fx, fz) = (x as f32, y as f32);
        let centre = [0.0, 0.0, fx + 0.5, fz + 0.5];
        let (d0, d1) = (wd.door_cols[0] as f32 / 16.0, wd.door_cols[1] as f32 / 16.0);
        let window = [fx + fz + d0, fx + fz + d1, hgt, wd.door_top_px / px];
        let tri = |out: &mut Vec<WorldVertex>, p: [Vec3; 3], slot: u8| {
            let rows = wall_rows[slot as usize];
            let top = wall_height(rows);
            for (i, q) in p.iter().enumerate() {
                // uv.x along the edge (any consistent direction), uv.y from the wall top
                let u = [0.0, 1.0, 1.0][i];
                out.push(WorldVertex {
                    pos: q.to_array(),
                    uv: [u, 1.0 - q.y / top],
                    info: [slot as f32, 2.0, rows as f32 / WALL_H as f32],
                    aux: centre,
                });
            }
        };
        // wireframe faces: uv in world units (u across 0..1, v along 0..ext), info.z = ext
        let slope = (1.0 + hgt * hgt).sqrt();
        let base_y = 0.003;
        let wire = |out: &mut Vec<WorldVertex>, p: [Vec3; 4], ext: f32| {
            quad(
                out,
                p,
                [[0.0, 0.0], [1.0, 0.0], [1.0, ext], [0.0, ext]],
                [0.0, 3.0, ext],
                centre,
            );
        };
        if wd.mirror {
            // doorway on the east wall (west edge of x+1), window along z from y;
            // far side on the north edge; climbs towards +X
            holes.insert(
                (x + 1, y, true),
                [window[0] + 1.0, window[1] + 1.0, window[2], window[3]],
            );
            let slot = tile(x + 1, y).and_then(|t| t.west).unwrap_or(0);
            if tile(x, y).is_some_and(|t| t.north.is_none()) {
                // counter-clockwise seen from the north (−Z)
                tri(
                    &mut walls,
                    [
                        Vec3::new(fx + 1.0, 0.0, fz),
                        Vec3::new(fx, 0.0, fz),
                        Vec3::new(fx + 1.0, hgt, fz),
                    ],
                    slot,
                );
            }
            let (x0, x1, z0, z1) = (fx, fx + 1.0, fz, fz + 1.0);
            wire(
                &mut walls,
                [
                    Vec3::new(x0, base_y, z0),
                    Vec3::new(x0, base_y, z1),
                    Vec3::new(x1, base_y, z1),
                    Vec3::new(x1, base_y, z0),
                ],
                1.0,
            );
            wire(
                &mut walls,
                [
                    Vec3::new(x1, 0.0, z0),
                    Vec3::new(x1, 0.0, z1),
                    Vec3::new(x1, hgt, z1),
                    Vec3::new(x1, hgt, z0),
                ],
                hgt,
            );
            wire(
                &mut walls,
                [
                    Vec3::new(x0, 0.0, z0),
                    Vec3::new(x0, 0.0, z1),
                    Vec3::new(x1, hgt, z1),
                    Vec3::new(x1, hgt, z0),
                ],
                slope,
            );
        } else {
            // doorway on the north wall, window along x from x; far side on the east edge
            // (west of x+1); climbs towards −Z
            holes.insert((x, y, false), window);
            let slot = tile(x, y).and_then(|t| t.north).unwrap_or(0);
            if tile(x + 1, y).is_some_and(|t| t.west.is_none()) {
                // counter-clockwise seen from the east (+X)
                tri(
                    &mut walls,
                    [
                        Vec3::new(fx + 1.0, 0.0, fz + 1.0),
                        Vec3::new(fx + 1.0, 0.0, fz),
                        Vec3::new(fx + 1.0, hgt, fz),
                    ],
                    slot,
                );
            }
            let (x0, x1, z0, z1) = (fx, fx + 1.0, fz, fz + 1.0);
            wire(
                &mut walls,
                [
                    Vec3::new(x0, base_y, z1),
                    Vec3::new(x1, base_y, z1),
                    Vec3::new(x1, base_y, z0),
                    Vec3::new(x0, base_y, z0),
                ],
                1.0,
            );
            wire(
                &mut walls,
                [
                    Vec3::new(x0, 0.0, z0),
                    Vec3::new(x1, 0.0, z0),
                    Vec3::new(x1, hgt, z0),
                    Vec3::new(x0, hgt, z0),
                ],
                hgt,
            );
            wire(
                &mut walls,
                [
                    Vec3::new(x0, 0.0, z1),
                    Vec3::new(x1, 0.0, z1),
                    Vec3::new(x1, hgt, z0),
                    Vec3::new(x0, hgt, z0),
                ],
                slope,
            );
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
                    *holes.get(&(x, y, false)).unwrap_or(&NO_HOLE),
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
                    *holes.get(&(x, y, true)).unwrap_or(&NO_HOLE),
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
    img: &LevelImages,
    door_open: &std::collections::HashMap<usize, f32>,
) -> Vec<SpriteInstance> {
    let mut out = Vec::new();
    let rails = rail_layout(world, cam);
    // the level's objects, then the party members on it (index usize::MAX: never a door,
    // a rail or the hover target)
    // members drawn between their last two tick positions (`Camera::tick_alpha`); a jump of
    // more than a cell (teleport, fall, level change) isn't smoothed
    // each member in its own colours (its look: `World::member_look`)
    let drawn: Vec<(ll_sim::Object, usize)> = (world.party.iter().enumerate())
        .filter(|(_, m)| m.level == world.level.index)
        .map(|(k, m)| {
            let mut b = m.body.clone();
            (b.x, b.y) = drawn_at(m, cam.tick_alpha);
            (b, world.member_look(k))
        })
        .collect();
    let members = drawn.iter().map(|(b, look)| (usize::MAX, b, Some(*look)));
    let objects = (world.level.objects.iter().enumerate()).map(|(oi, o)| (oi, o, None));
    for (oi, o, look) in objects.chain(members) {
        // tint: 0 normal, 1 hidden (debug), 2 hovered (debug)
        let tint = if cam.highlight == Some(oi) {
            2.0
        } else {
            o.hidden as u32 as f32
        };
        // Objects the original doesn't draw (state bit 3, see `Object::invisible`): destroyable
        // walls and exits (editor markers), teleporters until shown, invisible pressure plates;
        // nor carried items (state bit 0). With "show hidden" they show tinted.
        let invisible = o.invisible || o.carried;
        if o.gone || ((o.hidden || invisible) && !cam.show_hidden) {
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
        let mut frame = o.frame as usize;
        if o.beh.door().is_some()
            && cam.cutaway
            && in_cutaway(cam, o.x as f32 / CELL as f32, o.y as f32 / CELL as f32)
        {
            frame |= 4; // the door's own outline version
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
        let uv = |r: &[u32; 4]| {
            [
                r[0] as f32 / aw,
                r[1] as f32 / ah,
                (r[0] + r[2]) as f32 / aw,
                (r[1] + r[3]) as f32 / ah,
            ]
        };
        let x0 = info.x_off as f32;
        // Tall stairs: a wedge of three pieces with real depth (see `ll_formats::iso::stairs_wedge`):
        // the ramp through the inverse projection onto its plane (mode 8/9, rise in extra.y),
        // the doorway and the side straightened on their walls. Seen from behind, the ramp is
        // solid black (keep 3); the doorway (keep 4) and side (keep 5) are see-through. The
        // side's depth is pushed back so the ramp always wins where they meet.
        if let Some(wd) = &info.wedge {
            let (cx, cy) = ((o.x / CELL) as f32, (o.y / CELL) as f32);
            // in the cutaway the world mesh draws the stairs as a wireframe instead
            if cam.cutaway && in_cutaway(cam, cx + 0.5, cy + 0.5) {
                continue;
            }
            let key = |v| img.frames.get(&(o.type_name.clone(), f, fi, v));
            if let (Some(rr), Some(re), Some(rs)) =
                (key(Variant::Ramp), key(Variant::Entry), key(Variant::Side))
            {
                let (ox, oy) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
                let y_bottom = -(info.y_off as f32);
                out.push(SpriteInstance {
                    motion: [0.0; 4],
                    anchor: [ox, 0.0, oy],
                    rect: [x0, y_bottom, x0 + info.w as f32, y_bottom + info.h as f32],
                    uvr: uv(rr),
                    extra: [tint, wd.rise_px, if wd.mirror { 9.0 } else { 8.0 }, 3.0],
                });
                // (mode, anchor, offset off the wall into the cell) for doorway and side
                let (entry, side) = if wd.mirror {
                    (
                        (5.0, [cx + 1.0, 0.0, cy], -0.012),
                        (4.0, [cx, 0.0, cy + 1.0], -0.004),
                    )
                } else {
                    ((4.0, [cx, 0.0, cy], 0.012), (5.0, [cx, 0.0, cy], 0.004))
                };
                for ((mode, anchor, off), face, r, keep) in
                    [(entry, &wd.entry, re, 4.0), (side, &wd.side, rs, 5.0)]
                {
                    out.push(SpriteInstance {
                        motion: [0.0; 4],
                        anchor,
                        rect: [0.0, face.top_px - face.h as f32, face.w as f32, face.top_px],
                        uvr: uv(r),
                        extra: [tint, off, mode, keep],
                    });
                }
                continue;
            }
        }
        // Parts on the floor in front of a wall object (fountain basin, altar shadow): laid on
        // the floor from the object's own position, like floor decals.
        let (ox, oz) = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
        let full_rect = [
            x0,
            -(info.y_off as f32),
            x0 + info.w as f32,
            -(info.y_off as f32) + info.h as f32,
        ];
        // Furniture boxes (see `ll_sim::data::BoxPart`): the top face as a rectangle over the
        // footprint (mode 15), the two sides the original shows straightened onto their planes (modes 4
        // and 5), the two it never shows as copies on the opposite planes (seen from outside
        // they are mirrored, as a symmetric piece of furniture looks), and what stands on the
        // top as a flat picture at its base, facing the original view (mode 14): it never
        // turns with the camera, so it can't come apart. The drawn shadow is gone.
        if let Some(bx) = &info.boxed
            && o.mount == Mount::Box
        {
            let key = |v| img.frames.get(&(o.type_name.clone(), f, fi, v));
            if let (Some(rt), Some(rz), Some(rx)) = (
                key(Variant::BoxTop),
                key(Variant::BoxSideZ),
                key(Variant::BoxSideX),
            ) {
                let (cx, cz) = (bx.centre[0], bx.centre[1]);
                let (ex, ez) = (bx.half[0], bx.half[1]);
                let ht = bx.height_px;
                // keep the box inside the object's cell where it has a wall: a box fitted to the
                // drawn pixels can reach a little past it (a cabinet against a wall), so the whole
                // box moves in by the overshoot
                let (cellx, cellz) = (ox.floor(), oz.floor());
                let lvl = &world.level;
                let wall = |x: i32, z: i32, west: bool| {
                    lvl.tile(x, z).is_some_and(|t| {
                        if west {
                            t.west.is_some()
                        } else {
                            t.north.is_some()
                        }
                    })
                };
                let (ci, cj) = (cellx as i32, cellz as i32);
                const INSET: f32 = 0.02;
                let push = |lo: f32, hi: f32, cell: f32, wall_lo: bool, wall_hi: bool| {
                    if wall_hi && hi > cell + 1.0 - INSET {
                        cell + 1.0 - INSET - hi
                    } else if wall_lo && lo < cell + INSET {
                        cell + INSET - lo
                    } else {
                        0.0
                    }
                };
                let dx = push(
                    ox + cx - ex,
                    ox + cx + ex,
                    cellx,
                    wall(ci, cj, true),
                    wall(ci + 1, cj, true),
                );
                let dz = push(
                    oz + cz - ez,
                    oz + cz + ez,
                    cellz,
                    wall(ci, cj, false),
                    wall(ci, cj + 1, false),
                );
                let (ox, oz) = (ox + dx, oz + dz);
                // the top: a rectangle over the footprint at the top's height (mode 15)
                out.push(SpriteInstance {
                    motion: [0.0; 4],
                    anchor: [ox + cx - ex, 0.0, oz + cz - ez],
                    rect: [0.0, 0.0, 2.0 * ex, 2.0 * ez],
                    uvr: uv(rt),
                    extra: [tint, ht, 15.0, 0.0],
                });
                let wcols = info.w as f32;
                let side_rect = [0.0, ht - bx.rows as f32, wcols, ht];
                let xs = x0 / 16.0;
                // each side twice: its slab on the top's edge, its legs `inset` in under the
                // top's overhang; the shown side, and its copy on the opposite plane (whose legs
                // leave out the corner the other shown side has: one leg per corner)
                let (slab_z, slab_x) = (key(Variant::BoxSlabZ), key(Variant::BoxSlabX));
                let (copy_z, copy_x) = (
                    key(Variant::BoxSideZCopy).or(Some(rz)),
                    key(Variant::BoxSideXCopy).or(Some(rx)),
                );
                for ([ix, iz], (z_shown, z_copy), (x_shown, x_copy)) in [
                    ([0.0, 0.0], (slab_z, slab_z), (slab_x, slab_x)),
                    (bx.inset, (Some(rz), copy_z), (Some(rx), copy_x)),
                ] {
                    let (sx_, sz_) = (ex - ix, ez - iz);
                    // along map z: the shown face on the plane x = cx − sx_ (screen column X
                    // is z = X/16 − that plane's x), its copy at cx + sx_ over the same z
                    let z0 = xs - (cx - sx_);
                    for (px, img_) in [(cx - sx_, z_shown), (cx + sx_, z_copy)] {
                        if let Some(r) = img_ {
                            out.push(SpriteInstance {
                                motion: [0.0; 4],
                                anchor: [ox + px, 0.0, oz + z0],
                                rect: side_rect,
                                uvr: uv(r),
                                extra: [tint, 0.0, 5.0, 1.0],
                            });
                        }
                    }
                    // along map x: the shown face on z = cz + sz_ (x = X/16 − that plane's
                    // z), its copy at cz − sz_ over the same x
                    let x0 = xs - (cz + sz_);
                    for (pz, img_) in [(cz + sz_, x_shown), (cz - sz_, x_copy)] {
                        if let Some(r) = img_ {
                            out.push(SpriteInstance {
                                motion: [0.0; 4],
                                anchor: [ox + x0, 0.0, oz + pz],
                                rect: side_rect,
                                uvr: uv(r),
                                extra: [tint, 0.0, 4.0, 1.0],
                            });
                        }
                    }
                }
                if let (Some([bx_, bz_]), Some(ra)) = (bx.above, key(Variant::BoxAbove)) {
                    // re-anchored at its base: the base's screen offset from the object is
                    // (16(x + z), 8(x − z)) up
                    let (sx, sy) = (16.0 * (bx_ + bz_), 8.0 * (bx_ - bz_));
                    let r0 = Camera::new().right();
                    out.push(SpriteInstance {
                        motion: [0.0, 0.0, r0.x, r0.z],
                        anchor: [ox + bx_, 0.0, oz + bz_],
                        rect: [
                            full_rect[0] - sx,
                            full_rect[1] - sy,
                            full_rect[2] - sx,
                            full_rect[3] - sy,
                        ],
                        uvr: uv(ra),
                        extra: [tint, 0.0, 14.0, 0.0],
                    });
                }
                continue;
            }
        }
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
                        motion: [0.0, 0.0, knee[0], knee[1]],
                        anchor: [a[0], 0.0, a[1]],
                        rect: [d0, d1, rail_h, rp.tube_px],
                        uvr: [pu, pv0, pu, pv1],
                        extra: [tint, bits as f32, 12.0, 0.0],
                    });
                    // the drawn shadow is about two rows deep: 1/8 cell across a run
                    out.push(SpriteInstance {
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
        if info.floor_part
            && let Some(r) = img
                .frames
                .get(&(o.type_name.clone(), f, fi, Variant::Floor))
        {
            out.push(SpriteInstance {
                motion: [0.0; 4],
                anchor: [ox, 0.0, oz],
                rect: full_rect,
                uvr: uv(r),
                // a layer above floor fixtures, as before (0.004)
                extra: [tint, 0.002, 1.0, 0.0],
            });
        }
        // A floating object (the altar's fire bowl): upright above the floor point under its
        // shadow, re-anchored there (its original screen offset (16(dx+dz), 8(dx−dz)), y up).
        if let Some(fp) = &info.float_part {
            if let Some(r) = img
                .frames
                .get(&(o.type_name.clone(), f, fi, Variant::Float))
            {
                let (sx, sy) = (16.0 * (fp.dx + fp.dz), 8.0 * (fp.dx - fp.dz));
                out.push(SpriteInstance {
                    motion: [0.0; 4],
                    anchor: [ox + fp.dx, 0.0, oz + fp.dz],
                    rect: [
                        full_rect[0] - sx,
                        full_rect[1] - sy,
                        full_rect[2] - sx,
                        full_rect[3] - sy,
                    ],
                    uvr: uv(r),
                    extra: [tint, 0.02, 0.0, 0.0],
                });
            }
            continue;
        }
        // The wall an object hangs on comes from its position (placement); if its frame has a
        // straightened copy whose slant agrees, draw that as a plain rectangle on the wall.
        let (mode, anchor, offset) = placement(o, info.lies_flat);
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
        let extra = [tint, offset, mode as f32, keep_flag(o)];
        let [u0, v0, u1, v1] = uv(r);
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
                let v_ground = v1 - (-y_bottom / info.h as f32) * (v1 - v0);
                out.push(SpriteInstance {
                    motion,
                    anchor,
                    rect: [x0, y_bottom, x0 + info.w as f32, 0.0],
                    uvr: [u0, v_ground, u1, v1],
                    extra,
                });
                out.push(SpriteInstance {
                    motion,
                    anchor,
                    rect: [x0, 0.0, x0 + info.w as f32, top],
                    uvr: [u0, v0, u1, v_ground],
                    extra,
                });
            } else {
                out.push(SpriteInstance {
                    motion,
                    anchor,
                    rect: [x0, y_bottom, x0 + info.w as f32, top],
                    uvr: [u0, v0, u1, v1],
                    extra,
                });
            }
            continue;
        }
        out.push(SpriteInstance {
            motion: [0.0; 4],
            anchor,
            rect: [x0, y_bottom, x0 + info.w as f32, top],
            uvr: [u0, v0, u1, v1],
            extra,
        });
    }
    out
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
    if o.mount == Mount::WallUpright {
        if near(fy, 0.0) {
            return (6, [x, 0.0, y.round()], 0.03);
        }
        if near(fx, 0.875) {
            return (7, [x.ceil(), 0.0, y], -0.03);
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
    // frames that lie flat (low, descending stairs; tall ones are a wedge, drawn elsewhere)
    let flat = o.mount == Mount::Floor || lies_flat;
    if flat {
        // cell-centred floor decals, clipped to their cell (mode 10): the image's edge pixels
        // straddle the cell boundary and would otherwise peek out in front of a wall there.
        // Floor fixtures (pressure plates, pits, exits) lie at the very bottom: anything on
        // them, an object's foot included, draws over them; other flat frames a layer up.
        let lift = if o.mount == Mount::Floor { 0.0 } else { 0.002 };
        return (10, [x, 0.0, y], lift);
    }
    (0, [x, 0.0, y], 0.02)
}

/// Is floor point (x, y) (cells) in the cutaway, where walls and tall objects are cut away?
/// Same test as `cut_away()` in the shader (keep in sync).
pub fn in_cutaway(cam: &Camera, x: f32, y: f32) -> bool {
    let (dx, dy) = (x - cam.focus.x, y - cam.focus.y);
    let (b, r) = (cam.back(), cam.right());
    let along = dx * b.x + dy * b.z;
    let side = (dx * r.x + dy * r.z).abs();
    along > 0.35 && along < 9.0 && side < 5.5 - along * 0.25
}

/// Sprite flag (`extra.w`): 1 = doors stay in the cutaway (they show their outline frame).
fn keep_flag(o: &ll_sim::Object) -> f32 {
    if o.beh.door().is_some() { 1.0 } else { 0.0 }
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
