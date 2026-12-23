//! A window's GPU surface: the setup and per-frame plumbing both front ends share.

use crate::Gpu;
use anyhow::Result;
use std::sync::Arc;
use winit::event_loop::{ActiveEventLoop, OwnedDisplayHandle};
use winit::window::Window;

pub struct WindowSurface {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub gpu: Gpu,
}

impl WindowSurface {
    /// Open a window of `size` logical pixels and set up its surface (sRGB if offered, vsync).
    pub fn new(
        el: &ActiveEventLoop,
        display: &OwnedDisplayHandle,
        title: &str,
        size: (u32, u32),
    ) -> Result<Self> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title(title)
                    .with_inner_size(winit::dpi::LogicalSize::new(size.0, size.1)),
            )?,
        );
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display.clone())),
        );
        let surface = instance.create_surface(window.clone())?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            // strict vsync: AutoVsync picks FifoRelaxed where offered, which presents a late
            // frame at once and tears; in a window the compositor hides that, fullscreen shows
            // it as a moving seam across the view (the user, 2026-12-23)
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            // the UI's gamma-space view (`ui::gamma_view`)
            view_formats: vec![format.remove_srgb_suffix()],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        // one line about the display path, for reports of tearing or seams
        let info = gpu.adapter.get_info();
        eprintln!(
            "gpu: {} ({:?}, {}), present {:?} of {:?}",
            info.name, info.backend, info.driver_info, config.present_mode, caps.present_modes
        );
        Ok(WindowSurface {
            window,
            surface,
            config,
            gpu,
        })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w.max(1);
        self.config.height = h.max(1);
        self.surface.configure(&self.gpu.device, &self.config);
    }

    /// The next frame to draw into, or None to skip this one (the surface was reconfigured).
    pub fn frame(&mut self) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                None
            }
            _ => None,
        }
    }

    pub fn present(&self, frame: wgpu::SurfaceTexture) {
        self.gpu.queue.present(frame);
    }
}
