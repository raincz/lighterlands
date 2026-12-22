//! The Lighterlands renderer, shared by the game (`lighterlands`) and the editor
//! (`ll-editor`): the world renderer and its camera, asset loading, the message overlay,
//! headless capture (screenshots and tests) and window surface setup.

pub mod assets;
pub mod cut;
pub mod light;
pub mod lines;
mod render;
pub mod surface;
pub mod ui;

pub use render::*;
pub use {glam, wgpu, winit};

use anyhow::Result;
use std::path::Path;

/// Render one frame offscreen and read it back as tightly packed RGBA8 rows.
/// `draw` records into the given target view (format [`COLOR_FORMAT`]).
pub fn capture(
    gpu: &Gpu,
    (w, h): (u32, u32),
    draw: impl FnOnce(&wgpu::TextureView) -> Result<()>,
) -> Result<Vec<u8>> {
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        // the UI's gamma-space view (`ui::gamma_view`)
        view_formats: &[COLOR_FORMAT.remove_srgb_suffix()],
    });
    draw(&tex.create_view(&Default::default()))?;
    let row = (w * 4).div_ceil(256) * 256;
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    })?;
    let mapped = buf
        .slice(..)
        .get_mapped_range()
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        px.extend_from_slice(&mapped[(y * row) as usize..(y * row + w * 4) as usize]);
    }
    Ok(px)
}

/// A GPU without a window, for headless rendering.
pub fn headless_gpu() -> Result<Gpu> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    Gpu::new(instance, None)
}

/// Save RGBA8 pixels (as [`capture`] returns them) as a PNG.
pub fn save_png(out: &Path, px: &[u8], (w, h): (u32, u32)) -> Result<()> {
    image::save_buffer(out, px, w, h, image::ExtendedColorType::Rgba8)?;
    Ok(())
}
