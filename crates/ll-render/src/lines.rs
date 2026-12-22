//! Thin antialiased lines drawn over the finished frame, in window pixels: the game's route
//! preview (design.md, Pathfinding) and aiming line (design.md, Aiming). Any width, down to
//! below a pixel (a narrower line is drawn a pixel wide and fainter in proportion); solid or
//! dashed; and filled triangles (the aiming line's arrowhead).

use crate::render::Gpu;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    /// Clip space.
    pos: [f32; 2],
    /// sRGB (as the art; drawn into the target's gamma-space view, `ui::gamma_view`), alpha.
    col: [f32; 4],
    /// Signed distance from the line's centre across it (window pixels), the line's width; a
    /// negative width marks a triangle's vertex.
    edge: [f32; 2],
    /// Distance along the polyline (window pixels), a dash's length, the dash period (0:
    /// solid). For a triangle: the vertex's distances to the three edges (window pixels,
    /// inside positive), linear across it.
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
    if (w < 0.0) {
        // a triangle: covered by the distance to its nearest edge, soft over a pixel
        let d = min(i.dash.x, min(i.dash.y, i.dash.z));
        return vec4<f32>(i.col.rgb, i.col.a * clamp(d + 0.5, 0.0, 1.0));
    }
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
                    format: format.remove_srgb_suffix(),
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
        let col = [srgb(rgb[0]), srgb(rgb[1]), srgb(rgb[2]), alpha];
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
        self.submit(gpu, target, &verts);
    }

    /// Fill the triangle `tri` (window pixels) in sRGB colour `rgb` at opacity `alpha`, its
    /// edges antialiased.
    #[allow(clippy::too_many_arguments)]
    pub fn triangle(
        &self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        w: u32,
        h: u32,
        tri: [(f32, f32); 3],
        rgb: [u8; 3],
        alpha: f32,
    ) {
        let col = [srgb(rgb[0]), srgb(rgb[1]), srgb(rgb[2]), alpha];
        let (fw, fh) = (w as f32, h as f32);
        let clip = |x: f32, y: f32| [x / fw * 2.0 - 1.0, 1.0 - y / fh * 2.0];
        // signed distance of p from the edge a→b, positive on the side of `inside`
        let dist = |a: (f32, f32), b: (f32, f32), inside: (f32, f32), p: (f32, f32)| {
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let len = ex.hypot(ey).max(1e-6);
            let side = |q: (f32, f32)| (ex * (q.1 - a.1) - ey * (q.0 - a.0)) / len;
            side(p) * side(inside).signum()
        };
        let [a, b, c] = tri;
        let centre = ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0);
        // grown a pixel and a half outward for the soft edge
        let grow = |p: (f32, f32)| {
            let (dx, dy) = (p.0 - centre.0, p.1 - centre.1);
            let l = dx.hypot(dy).max(1e-6);
            let k = (l + 3.0) / l;
            (centre.0 + dx * k, centre.1 + dy * k)
        };
        let verts: Vec<Vertex> = [a, b, c]
            .into_iter()
            .map(|p| {
                let q = grow(p);
                Vertex {
                    pos: clip(q.0, q.1),
                    col,
                    edge: [0.0, -1.0],
                    dash: [dist(b, c, a, q), dist(c, a, b, q), dist(a, b, c, q)],
                }
            })
            .collect();
        self.submit(gpu, target, &verts);
    }

    /// Draw `verts` (triangles) over `target`.
    fn submit(&self, gpu: &Gpu, target: &wgpu::TextureView, verts: &[Vertex]) {
        if verts.is_empty() {
            return;
        }
        let buf = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lines"),
                contents: bytemuck::cast_slice(verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let gamma = crate::ui::gamma_view(target);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lines"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: gamma.as_ref().unwrap_or(target),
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

/// An sRGB channel as a fraction (the lines draw in gamma space, as the UI: `ui::gamma_view`).
fn srgb(c: u8) -> f32 {
    c as f32 / 255.0
}
