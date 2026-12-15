//! Thin antialiased lines drawn over the finished frame, in window pixels: the game's route
//! preview (design.md, Pathfinding). Any width, down to below a pixel (a narrower line is
//! drawn a pixel wide and fainter in proportion); solid or dashed.

use crate::render::Gpu;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    /// Clip space.
    pos: [f32; 2],
    /// Linear RGB, alpha.
    col: [f32; 4],
    /// Signed distance from the line's centre across it (window pixels), the line's width.
    edge: [f32; 2],
    /// Distance along the polyline (window pixels), a dash's length, the dash period (0:
    /// solid).
    dash: [f32; 3],
}

const SHADER: &str = "
struct V {
    @location(0) pos: vec2<f32>,
    @location(1) col: vec4<f32>,
    @location(2) edge: vec2<f32>,
    @location(3) dash: vec3<f32>,
};
struct O {
    @builtin(position) p: vec4<f32>,
    @location(0) col: vec4<f32>,
    @location(1) edge: vec2<f32>,
    @location(2) dash: vec3<f32>,
};
@vertex fn vs(v: V) -> O {
    var o: O;
    o.p = vec4<f32>(v.pos, 0.0, 1.0);
    o.col = v.col;
    o.edge = v.edge;
    o.dash = v.dash;
    return o;
}
@fragment fn fs(i: O) -> @location(0) vec4<f32> {
    let w = i.edge.y;
    let half = max(w, 1.0) * 0.5;
    var cover = clamp(half + 0.5 - abs(i.edge.x), 0.0, 1.0) * min(w, 1.0);
    if (i.dash.z > 0.0) {
        // where in its period this point lies; the dash's ends soft over a pixel
        let m = i.dash.x - floor(i.dash.x / i.dash.z) * i.dash.z;
        cover = cover * clamp(min(m + 0.5, i.dash.y - m + 0.5), 0.0, 1.0);
    }
    return vec4<f32>(i.col.rgb, i.col.a * cover);
}
";

pub struct Lines {
    pipeline: wgpu::RenderPipeline,
}

impl Lines {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lines"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lines"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lines"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x4, 2 => Float32x2, 3 => Float32x3
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Lines { pipeline }
    }

    /// Draw the polyline through `points` (window pixels), `width` window pixels wide, in
    /// sRGB colour `rgb` at opacity `alpha`; with `dash` (dash length, gap; window pixels)
    /// dashed, the pattern running on across the corners.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        w: u32,
        h: u32,
        points: &[(f32, f32)],
        width: f32,
        rgb: [u8; 3],
        alpha: f32,
        dash: Option<(f32, f32)>,
    ) {
        let (on, period) = dash.map_or((0.0, 0.0), |(on, off)| (on, on + off));
        if points.len() < 2 {
            return;
        }
        // the target is sRGB: blend in linear light
        let lin = |c: u8| {
            let c = c as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let col = [lin(rgb[0]), lin(rgb[1]), lin(rgb[2]), alpha];
        let (fw, fh) = (w as f32, h as f32);
        let clip = |x: f32, y: f32| [x / fw * 2.0 - 1.0, 1.0 - y / fh * 2.0];
        // each segment a quad a pixel wider on each side than the line, for the soft edge
        let r = width.max(1.0) * 0.5 + 1.0;
        let mut verts = Vec::with_capacity(points.len() * 6);
        let mut along = 0.0;
        for s in points.windows(2) {
            let ((ax, ay), (bx, by)) = (s[0], s[1]);
            let len = (bx - ax).hypot(by - ay);
            if len < 1e-3 {
                continue;
            }
            let (dx, dy) = ((bx - ax) / len, (by - ay) / len);
            let (nx, ny) = (-dy * r, dx * r);
            let corner = |x: f32, y: f32, side: f32, d: f32| Vertex {
                pos: clip(x + nx * side, y + ny * side),
                col,
                edge: [r * side, width],
                dash: [d, on, period],
            };
            let (a0, a1) = (corner(ax, ay, -1.0, along), corner(ax, ay, 1.0, along));
            along += len;
            let (b0, b1) = (corner(bx, by, -1.0, along), corner(bx, by, 1.0, along));
            verts.extend([a0, b0, a1, a1, b0, b1]);
        }
        if verts.is_empty() {
            return;
        }
        let buf = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lines"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lines"),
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
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..verts.len() as u32, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }
}
