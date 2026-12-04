//! Lighterlands debug viewer.
//!
//! Window mode (default): free camera over the running simulation.
//!   WASD / arrows   move focus (Shift ×3 in debug)          R       reset view
//!   Q / E           rotate (skips ±10° around right angles)
//!   wheel / Z / X   zoom                Esc     quit
//! Debug mode (F1 toggles; on by default until there is a game mode):
//!   mouse           hover a lever/switch/door/sign/stairs/exit/teleporter/pit (highlighted,
//!                   named in the title with a plate's weight range or a transport's
//!                   destination); left click uses, reads or takes it. A sign's
//!                   plaque closes with a click, Enter or Esc. With H, also the
//!                   invisible ones (destroyable walls, exits, unshown teleporters,
//!                   invisible plates)
//!   U / T           use / take the hovered object        [ / ]   previous / next level
//!   L  lighting on/off    C  wall cutaway    V  tile colour variant
//!   H  show hidden objects, and tint secret ones (wall bricks, destroyable walls, exits)
//!   G  floor tile edges: retail / seamless / grout
//!   Space  pause          F  fast-forward (×8)   M  supersampling 1×–4×
//!
//! Headless: `--shot out.png` renders one frame after `--ticks N` (no window needed).
//!
//! usage: ll-client [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N] [--focus X,Y] [--yaw DEG] [--zoom Z]
//!                  [--lit] [--nocut] [--show-hidden] [--ssaa 1-4] [--variant 0-3] [--floor-edges 0-2] [--ticks N]
//!                  [--size WxH] [--shot out.png] [--hover X,Y] [--use X,Y] [--door-open T] [--no-debug]
//!                  [--sky-drift N]
//!   --game G: play game G (sl/sw for short; default shadowlands) from assets/baked/G/,
//!             baked or updated first from gamedata/G/ when needed (gamedata/README.md).
//!             --data opens a bake directly, as it is; its bake.json names the game.
//!   --hover X,Y (with --shot): highlight the object a cursor at that pixel would pick
//!   --use X,Y: operate the object a cursor at that pixel would pick, before --ticks
//!   --door-open T: show every door at open amount T (0–1), to inspect the door animation
//!   --sky-drift N: sky tiles the background drifts while the view crosses the level (default 3)

mod assets;
mod render;
mod ui;

use anyhow::{Context, Result, bail};
use ll_sim::{Archetype, CELL, Game, TICK_HZ, World};
use render::{Camera, Gpu, Renderer};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

struct Args {
    data: PathBuf,
    level: usize,
    focus: Option<(f32, f32)>,
    yaw: Option<f32>,
    zoom: Option<f32>,
    sky_drift: Option<f32>,
    lit: bool,
    nocut: bool,
    show_hidden: bool,
    ssaa: u32,
    variant: u32,
    floor_edges: u32,
    debug: bool,
    hover: Option<(f32, f32)>,
    use_at: Option<(f32, f32)>,
    door_open: Option<f32>,
    ticks: u64,
    size: (u32, u32),
    shot: Option<PathBuf>,
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        data: PathBuf::new(),
        level: 0,
        focus: None,
        yaw: None,
        zoom: None,
        sky_drift: None,
        lit: false,
        nocut: false,
        show_hidden: false,
        ssaa: 3,
        variant: 3,
        floor_edges: 0,
        debug: true,
        hover: None,
        use_at: None,
        door_open: None,
        ticks: 0,
        size: (1280, 800),
        shot: None,
    };
    let (mut game, mut data) = (Game::Shadowlands, None);
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--data" => data = Some(PathBuf::from(v()?)),
            "--game" => {
                let g = v()?;
                game = Game::parse(&g).with_context(|| {
                    format!("unknown game {g:?} (shadowlands/sl, shadoworlds/sw)")
                })?;
            }
            "--level" => a.level = v()?.parse::<usize>()?.saturating_sub(1),
            "--focus" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--focus X,Y")?;
                a.focus = Some((x.parse()?, y.parse()?));
            }
            "--yaw" => a.yaw = Some(v()?.parse::<f32>()?.to_radians()),
            "--zoom" => a.zoom = Some(v()?.parse()?),
            "--sky-drift" => a.sky_drift = Some(v()?.parse()?),
            "--lit" => a.lit = true,
            "--nocut" => a.nocut = true,
            "--show-hidden" => a.show_hidden = true,
            "--ssaa" => a.ssaa = v()?.parse()?,
            "--variant" => a.variant = v()?.parse()?,
            "--floor-edges" => a.floor_edges = v()?.parse()?,
            "--no-debug" => a.debug = false,
            "--door-open" => a.door_open = Some(v()?.parse()?),
            "--use" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--use X,Y")?;
                a.use_at = Some((x.parse()?, y.parse()?));
            }
            "--hover" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--hover X,Y")?;
                a.hover = Some((x.parse()?, y.parse()?));
            }
            "--debug" => a.debug = true,
            "--ticks" => a.ticks = v()?.parse()?,
            "--size" => {
                let s = v()?;
                let (w, h) = s.split_once('x').context("--size WxH")?;
                a.size = (w.parse()?, h.parse()?);
            }
            "--shot" => a.shot = Some(PathBuf::from(v()?)),
            "-h" | "--help" => {
                println!(
                    "{}",
                    include_str!("main.rs")
                        .lines()
                        .take_while(|l| l.starts_with("//!"))
                        .map(|l| l.trim_start_matches("//!"))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                std::process::exit(0);
            }
            _ => bail!("unknown argument {k}"),
        }
    }
    a.data = match data {
        Some(d) => d,
        None => {
            // bake or update from gamedata/ first, if needed
            use ll_import::pipeline::{Outcome, ensure_baked};
            let tracker = ll_import::audio::Tracker::Builtin;
            let (gamedata, baked) = (
                std::path::Path::new("gamedata"),
                std::path::Path::new("assets/baked"),
            );
            match ensure_baked(gamedata, baked, game.id(), tracker, false)? {
                Outcome::NoData => bail!(
                    "{}: no retail data in {}; see gamedata/README.md",
                    game.title(),
                    gamedata.join(game.id()).display()
                ),
                Outcome::UpToDate(dir) | Outcome::Baked(dir) => {
                    eprintln!("{}: {}", game.title(), dir.display());
                    dir
                }
            }
        }
    };
    Ok(a)
}

/// Keep the view's centre over the level proper: columns 1 to w−2, rows 0 to h−2 (the cells
/// around them are the edge ring, which the original draws but never lets anyone enter).
fn clamp_focus(cam: &mut Camera, world: &World) {
    let (w, h) = (world.level.width as f32, world.level.height as f32);
    cam.focus.x = cam.focus.x.clamp(1.0, (w - 1.0).max(1.0));
    cam.focus.y = cam.focus.y.clamp(0.0, (h - 1.0).max(0.0));
}

fn initial_camera(a: &Args, world: &World) -> Camera {
    let mut cam = Camera::new();
    cam.focus = a
        .focus
        .map(|(x, y)| glam::Vec2::new(x, y))
        .unwrap_or(glam::Vec2::new(
            world.level.width as f32 / 2.0,
            world.level.height as f32 / 2.0,
        ));
    if let Some(y) = a.yaw {
        cam.yaw = y;
    }
    if let Some(d) = a.sky_drift {
        cam.sky_drift = d;
    }
    if let Some(z) = a.zoom {
        cam.zoom = z;
    }
    cam.lighting = a.lit;
    cam.cutaway = !a.nocut;
    cam.variant = a.variant.min(3);
    cam.floor_edges = a.floor_edges.min(2);
    cam.show_hidden = a.show_hidden;
    clamp_focus(&mut cam, world);
    cam
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let data = render::load_data(&args.data)?;
    let mut world = World::new(data, args.level);
    if let Some(c) = args.use_at {
        // headless debug: operate the object a cursor at this pixel would pick
        let cam = initial_camera(&args, &world);
        if let Some(i) = pick(&world, &cam, args.size, c) {
            eprintln!("use: {}", world.level.objects[i].type_name);
            world.debug_use(i);
        }
    }
    for _ in 0..args.ticks {
        world.step();
    }
    if let Some(out) = &args.shot {
        return headless(&args, &world, out);
    }
    run_window(args, world)
}

fn headless(args: &Args, world: &World, out: &std::path::Path) -> Result<()> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let gpu = Gpu::new(instance, None)?;
    let (w, h) = args.size;
    let mut r = Renderer::new(&gpu, &args.data, render::COLOR_FORMAT)?;
    r.door_override = args.door_open;
    r.ssaa = args.ssaa;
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
        format: render::COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut cam = initial_camera(args, world);
    if let Some(c) = args.hover {
        cam.highlight = pick(world, &cam, args.size, c);
        if let Some(o) = cam.highlight.and_then(|i| world.level.objects.get(i)) {
            eprintln!(
                "hover: {} at ({:.2}, {:.2})",
                o.type_name,
                o.x as f32 / CELL as f32,
                o.y as f32 / CELL as f32
            );
        }
    }
    let view = tex.create_view(&Default::default());
    r.render(&gpu, world, &cam, &view, w, h, 0.0)?;
    // --use on a sign: show its message scroll, as a click would
    if let Some(c) = args.use_at
        && let Some(lines) = pick(world, &cam, args.size, c).and_then(|i| world.message(i))
    {
        let mut ov = ui::Overlay::new(&gpu, &args.data, render::COLOR_FORMAT)?;
        ov.set_message(&gpu, Some((lines, ui::Style::Plaque)));
        ov.draw(&gpu, &view, w, h, cam.zoom);
    }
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
    image::save_buffer(out, &px, w, h, image::ExtendedColorType::Rgba8)?;
    eprintln!(
        "wrote {} ({}, level {})",
        out.display(),
        gpu.adapter.get_info().name,
        world.level.index + 1
    );
    Ok(())
}

/// The usable object at window pixel `cursor`: levers, switches, locks, slots, bricks, doors
/// and transports. Each is projected at the middle of its sprite; the nearest within about a
/// cell's width on screen wins.
fn pick(world: &World, cam: &Camera, size: (u32, u32), cursor: (f32, f32)) -> Option<usize> {
    let (w, h) = size;
    let vp = cam.view_proj(w, h);
    let px_per_unit = render::S * render::PITCH.cos();
    let mut best: Option<(usize, f32)> = None;
    for (i, o) in world.level.objects.iter().enumerate() {
        // objects the original doesn't draw are pickable only while hidden things are shown
        let shown = !(o.hidden || o.invisible) || cam.show_hidden;
        if !shown
            || !(o.arch.is_input()
                || o.arch.is_door()
                || o.arch.is_transport()
                || o.arch == Archetype::Destroyable
                || world.message(i).is_some())
        {
            continue;
        }
        // middle of the sprite, in height above the floor
        let mid = world
            .data
            .sprites
            .get(&o.type_name)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.facings.get(s.facing(o.facing as usize)))
            .and_then(|f| f.get(o.frame as usize))
            .and_then(|f| f.as_ref())
            .map_or(0.0, |f| {
                (f.h as f32 / 2.0 - f.y_off as f32).max(0.0) / px_per_unit
            });
        let p = vp.project_point3(glam::Vec3::new(
            o.x as f32 / CELL as f32,
            mid,
            o.y as f32 / CELL as f32,
        ));
        let (sx, sy) = ((p.x + 1.0) * 0.5 * w as f32, (1.0 - p.y) * 0.5 * h as f32);
        let d = (sx - cursor.0).hypot(sy - cursor.1);
        if d < 18.0 * cam.zoom && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

// ------------------------------------------------------------------------------------ window

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct App {
    args: Args,
    world: World,
    cam: Camera,
    state: Option<WindowState>,
    held: std::collections::HashSet<KeyCode>,
    last: Instant,
    start: Instant,
    acc: f32,
    /// Direction of the last rotation (−1 / +1); a release inside a forbidden zone keeps going.
    yaw_dir: f32,
    paused: bool,
    fast: bool,
    /// Debug mode: every control beyond the plain camera (see the module docs).
    debug: bool,
    /// Cursor position in window pixels.
    cursor: Option<(f32, f32)>,
    /// The sign being read (its scroll is shown until a click, Enter or Esc).
    reading: Option<usize>,
    display: winit::event_loop::OwnedDisplayHandle,
}

struct WindowState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    renderer: Renderer,
    overlay: ui::Overlay,
}

fn run_window(args: Args, world: World) -> Result<()> {
    let event_loop = EventLoop::new()?;
    let cam = initial_camera(&args, &world);
    let display = event_loop.owned_display_handle();
    let mut app = App {
        args,
        world,
        cam,
        state: None,
        held: Default::default(),
        last: Instant::now(),
        start: Instant::now(),
        acc: 0.0,
        yaw_dir: 1.0,
        paused: false,
        fast: false,
        debug: true,
        cursor: None,
        reading: None,
        display,
    };
    app.debug = app.args.debug;
    event_loop.run_app(&mut app)?;
    Ok(())
}

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Lighterlands")
                    .with_inner_size(winit::dpi::LogicalSize::new(
                        self.args.size.0,
                        self.args.size.1,
                    )),
            )?,
        );
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(self.display.clone()),
            ));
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
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let mut renderer = Renderer::new(&gpu, &self.args.data, format)?;
        renderer.ssaa = self.args.ssaa;
        let overlay = ui::Overlay::new(&gpu, &self.args.data, format)?;
        self.state = Some(WindowState {
            window,
            surface,
            config,
            gpu,
            renderer,
            overlay,
        });
        Ok(())
    }

    fn update(&mut self) {
        let now = Instant::now();
        // capped so a stall doesn't jump the simulation, but loosely: at low frame rates a tight
        // cap made movement crawl
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        let k = |c| self.held.contains(&c);
        // camera movement relative to the view, at a constant screen speed: about 1.5 window
        // widths per second (a window is width / (zoom · S) cells across); Shift ×3 in debug
        let width = self.state.as_ref().map_or(1280, |s| s.config.width) as f32;
        let cells_across = width / (self.cam.zoom * render::S);
        let boost = if self.debug && (k(KeyCode::ShiftLeft) || k(KeyCode::ShiftRight)) {
            3.0
        } else {
            1.0
        };
        let speed = 1.5 * cells_across * boost * dt;
        let (r, b) = (self.cam.right(), self.cam.back());
        let mut mv = glam::Vec2::ZERO;
        if k(KeyCode::KeyW) || k(KeyCode::ArrowUp) {
            mv -= glam::Vec2::new(b.x, b.z);
        }
        if k(KeyCode::KeyS) || k(KeyCode::ArrowDown) {
            mv += glam::Vec2::new(b.x, b.z);
        }
        if k(KeyCode::KeyA) || k(KeyCode::ArrowLeft) {
            mv -= glam::Vec2::new(r.x, r.z);
        }
        if k(KeyCode::KeyD) || k(KeyCode::ArrowRight) {
            mv += glam::Vec2::new(r.x, r.z);
        }
        self.cam.focus += mv.normalize_or_zero() * speed;
        // Q/E: free rotation, except near the four right angles (wall lines parallel to the
        // view), where the 4-facing imposters look wrong. Those zones are crossed quickly, and
        // a rotation released inside one coasts on until it is out.
        let held = (k(KeyCode::KeyE) as i32 - k(KeyCode::KeyQ) as i32) as f32;
        if held != 0.0 {
            self.yaw_dir = held;
        }
        let in_zone = forbidden_zone(self.cam.yaw);
        if held != 0.0 || in_zone {
            let speed = if in_zone { 12.0 } else { 1.6 };
            self.cam.yaw += self.yaw_dir * speed * dt;
        }
        if k(KeyCode::KeyZ) {
            self.cam.zoom = (self.cam.zoom * (1.0 + 1.5 * dt)).min(8.0);
        }
        if k(KeyCode::KeyX) {
            self.cam.zoom = (self.cam.zoom / (1.0 + 1.5 * dt)).max(0.5);
        }
        clamp_focus(&mut self.cam, &self.world);
        // simulation at a fixed tick
        if !self.paused {
            self.acc += dt * if self.fast { 8.0 } else { 1.0 };
            let step = 1.0 / TICK_HZ;
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
            }
        }
    }

    /// The usable object under the mouse cursor (see `pick`).
    fn hovered(&self) -> Option<usize> {
        let st = self.state.as_ref()?;
        pick(
            &self.world,
            &self.cam,
            (st.config.width, st.config.height),
            self.cursor?,
        )
    }

    /// Use the object (lever, switch, door, …), read it (signs) or take the transport
    /// (stairs, exit, …).
    fn activate(&mut self, i: usize, take: bool) {
        let Some(o) = self.world.level.objects.get(i) else {
            return;
        };
        if !take && self.world.message(i).is_some() {
            self.reading = Some(i);
            return;
        }
        if o.arch.is_transport() {
            if !take {
                return;
            }
            if let Some((l, dx, dy)) = o.destination() {
                if l != self.world.level.index {
                    self.world.enter_level(l);
                    self.reading = None;
                }
                self.cam.focus = glam::Vec2::new(dx as f32 / CELL as f32, dy as f32 / CELL as f32);
            }
        } else if !take {
            self.world.debug_use(i);
        }
    }

    fn key(&mut self, code: KeyCode) {
        // plain camera controls work in every mode
        match code {
            KeyCode::F1 => {
                self.debug = !self.debug;
                return;
            }
            KeyCode::KeyR => {
                self.cam.yaw = render::DEFAULT_YAW;
                self.cam.zoom = 2.0;
                return;
            }
            _ => {}
        }
        if !self.debug {
            return;
        }
        match code {
            KeyCode::KeyL => self.cam.lighting = !self.cam.lighting,
            KeyCode::KeyC => self.cam.cutaway = !self.cam.cutaway,
            KeyCode::KeyH => self.cam.show_hidden = !self.cam.show_hidden,
            KeyCode::KeyV => self.cam.variant = (self.cam.variant + 1) % 4,
            KeyCode::KeyG => self.cam.floor_edges = (self.cam.floor_edges + 1) % 3,
            KeyCode::KeyM => {
                if let Some(st) = &mut self.state {
                    st.renderer.ssaa = st.renderer.ssaa % 4 + 1;
                }
            }
            KeyCode::Space => self.paused = !self.paused,
            KeyCode::KeyF => self.fast = !self.fast,
            KeyCode::BracketLeft | KeyCode::BracketRight => {
                let n = self.world.data.levels.len();
                let cur = self.world.level.index;
                let next = if code == KeyCode::BracketRight {
                    (cur + 1) % n
                } else {
                    (cur + n - 1) % n
                };
                self.world.enter_level(next);
                self.reading = None;
                self.cam.focus = glam::Vec2::new(
                    self.world.level.width as f32 / 2.0,
                    self.world.level.height as f32 / 2.0,
                );
            }
            KeyCode::KeyU | KeyCode::KeyT => {
                if let Some(i) = self.hovered() {
                    self.activate(i, code == KeyCode::KeyT);
                }
            }
            _ => {}
        }
    }

    fn title(&self) -> String {
        format!(
            "Lighterlands: {} — level {}  focus ({:.1}, {:.1})  yaw {:.0}°  tick {}{}{}{}{}{}",
            self.world.data.game.title(),
            self.world.level.index + 1,
            self.cam.focus.x,
            self.cam.focus.y,
            self.cam.yaw.to_degrees().rem_euclid(360.0),
            self.world.tick,
            if self.paused { "  [paused]" } else { "" },
            if self.fast { "  [×8]" } else { "" },
            if self.cam.lighting { "  [lit]" } else { "" },
            match self.cam.floor_edges {
                0 => String::new(),
                m => format!("  [floor edges: {}]", assets::FLOOR_EDGE_MODES[m as usize]),
            },
            if !self.debug {
                String::new()
            } else if let Some(o) = self.hovered().and_then(|i| self.world.level.objects.get(i)) {
                // what it really needs or does, since debug clicks skip the checks
                let p = &o.params;
                let detail = match (
                    p.get("weight_min").and_then(|v| v.as_u64()),
                    p.get("weight_max").and_then(|v| v.as_u64()),
                    o.destination(),
                ) {
                    (Some(a), Some(b), _) => format!("  needs weight {a}–{b}"),
                    (_, _, Some((l, x, y))) => format!(
                        "  → level {} ({:.2}, {:.2})",
                        l + 1,
                        x as f32 / CELL as f32,
                        y as f32 / CELL as f32
                    ),
                    _ => String::new(),
                };
                format!(
                    "  [debug]  → {} ({:.2}, {:.2}){}{}",
                    o.type_name,
                    o.x as f32 / CELL as f32,
                    o.y as f32 / CELL as f32,
                    if o.on { " on" } else { "" },
                    detail
                )
            } else {
                "  [debug]".into()
            },
        )
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_none()
            && let Err(e) = self.init(el)
        {
            eprintln!("init failed: {e:#}");
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(sz) => {
                if let Some(s) = &mut self.state {
                    s.config.width = sz.width.max(1);
                    s.config.height = sz.height.max(1);
                    s.surface.configure(&s.gpu.device, &s.config);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            if self.reading.is_some()
                                && matches!(
                                    code,
                                    KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter
                                )
                            {
                                // close the message scroll first
                                self.reading = None;
                            } else {
                                if !event.repeat {
                                    self.key(code);
                                }
                                if code == KeyCode::Escape {
                                    el.exit();
                                }
                            }
                            self.held.insert(code);
                        }
                        ElementState::Released => {
                            self.held.remove(&code);
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.debug => {
                if self.reading.take().is_some() {
                    // a click closes the message scroll
                } else if let Some(i) = self.hovered() {
                    let take = self
                        .world
                        .level
                        .objects
                        .get(i)
                        .is_some_and(|o| o.arch.is_transport());
                    self.activate(i, take);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                self.cam.zoom = (self.cam.zoom * 1.15f32.powf(d)).clamp(0.5, 8.0);
            }
            WindowEvent::RedrawRequested => {
                self.update();
                self.cam.highlight = if self.debug { self.hovered() } else { None };
                let title = self.title();
                let time = self.start.elapsed().as_secs_f32();
                let Some(s) = &mut self.state else { return };
                s.window.set_title(&title);
                let frame = match s.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        s.surface.configure(&s.gpu.device, &s.config);
                        return;
                    }
                    _ => return,
                };
                let view = frame.texture.create_view(&Default::default());
                if let Err(e) = s.renderer.render(
                    &s.gpu,
                    &self.world,
                    &self.cam,
                    &view,
                    s.config.width,
                    s.config.height,
                    time,
                ) {
                    eprintln!("render: {e:#}");
                }
                // signs show as plaques (scroll items will use ui::Style::Scroll)
                let msg = self
                    .reading
                    .and_then(|i| self.world.message(i))
                    .map(|m| (m, ui::Style::Plaque));
                s.overlay.set_message(&s.gpu, msg);
                s.overlay.draw(
                    &s.gpu,
                    &view,
                    s.config.width,
                    s.config.height,
                    self.cam.zoom,
                );
                s.gpu.queue.present(frame);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(s) = &self.state {
            s.window.request_redraw();
        }
    }
}

/// Half-width of the no-stop zone around each right angle (wall lines parallel to the view).
const FORBIDDEN_HALF_WIDTH: f32 = 10.0 * std::f32::consts::PI / 180.0;

/// Is the yaw within the forbidden zone around 0°/90°/180°/270°?
fn forbidden_zone(yaw: f32) -> bool {
    let q = std::f32::consts::FRAC_PI_2;
    let d = yaw - (yaw / q).round() * q;
    d.abs() < FORBIDDEN_HALF_WIDTH
}
