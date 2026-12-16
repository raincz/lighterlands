//! Lighterlands editor (for now a debug viewer over the running simulation).
//!
//! Window mode (default): free camera over the running simulation.
//!   WASD / arrows   move focus (Shift ×3 in debug)          R       reset view
//!   Q / E           rotate (skips ±10° around right angles)
//!   wheel / Z / X   zoom                Esc     quit
//! Debug mode (F1 toggles; on by default; the game is the `lighterlands` binary):
//!   mouse           hover a lever/switch/door/sign/stairs/exit/teleporter/pit (highlighted,
//!                   named in the title with a plate's weight range or a transport's
//!                   destination); left click uses, reads or takes it. A sign's
//!                   plaque closes with a click, Enter or Esc. With H, also the
//!                   invisible ones (destroyable walls, exits, unshown teleporters,
//!                   invisible plates)
//!   U / T           use / take the hovered object        [ / ]   previous / next level
//!   L  play light on/off (off: fully lit, for browsing; on: the sim's light field, black
//!      where no light reaches, as the game shows it)
//!   C  wall cutaway    V  tile colour variant
//!   H  show hidden objects, and tint secret ones (wall bricks, destroyable walls, exits)
//!   G  floor tile edges: retail / seamless / grout
//!   Space  pause          F  fast-forward (×8)   M  supersampling 1×–4×
//!
//! Headless: `--shot out.png` renders one frame after `--ticks N` (no window needed).
//!
//! usage: ll-editor [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N] [--focus X,Y] [--yaw DEG] [--zoom Z]
//!                  [--lit] [--nocut] [--show-hidden] [--ssaa 1-4] [--variant 0-3] [--floor-edges 0-2] [--ticks N]
//!                  [--size WxH] [--shot out.png] [--hover X,Y] [--use X,Y] [--door-open T] [--no-debug]
//!                  [--sky-drift N] [--read ID]
//!   --game G: play game G (sl/sw for short; default shadowlands) from assets/baked/G/,
//!             baked or updated first from gamedata/G/ when needed (gamedata/README.md).
//!             --data opens a bake directly, as it is; its bake.json names the game.
//!   --hover X,Y (with --shot): highlight the object a cursor at that pixel would pick
//!   --use X,Y: operate the object a cursor at that pixel would pick, before --ticks
//!   --read ID (with --shot): show the message of the object with global id ID on the level
//!             (a sign a click can't reach, e.g. level 1's 10014 under 12068)
//!   --door-open T: show every door at open amount T (0–1), to inspect the door animation
//!   --sky-drift N: sky tiles the background drifts while the view crosses the level (default 3)
//!   --lit: start with the play light on (L)

use anyhow::{Context, Result, bail};
use ll_input::{CameraControl, Command, click_command, command_for, pick};
use ll_render::glam::Vec2;
use ll_render::surface::WindowSurface;
use ll_render::winit;
use ll_render::{Camera, Renderer, assets, ui};
use ll_sim::{CELL, Game, World};
use std::path::PathBuf;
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
    read: Option<u16>,
    door_open: Option<f32>,
    ticks: u64,
    size: (u32, u32),
    shot: Option<PathBuf>,
}

fn pair(s: &str, sep: char, what: &str) -> Result<(f32, f32)> {
    let (x, y) = s.split_once(sep).with_context(|| what.to_string())?;
    Ok((x.parse()?, y.parse()?))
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
        read: None,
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
            "--focus" => a.focus = Some(pair(&v()?, ',', "--focus X,Y")?),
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
            "--use" => a.use_at = Some(pair(&v()?, ',', "--use X,Y")?),
            "--read" => a.read = Some(v()?.parse()?),
            "--hover" => a.hover = Some(pair(&v()?, ',', "--hover X,Y")?),
            "--debug" => a.debug = true,
            "--ticks" => a.ticks = v()?.parse()?,
            "--size" => {
                let (w, h) = pair(&v()?, 'x', "--size WxH")?;
                a.size = (w as u32, h as u32);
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
        None => ll_import::pipeline::bake_for_launch(game.id())?,
    };
    Ok(a)
}

fn initial_camera(a: &Args, world: &World) -> Camera {
    let mut cam = Camera::new();
    // the game's own dark cells (`ll_render::residual_light`)
    cam.residual = ll_render::residual_light(world.data.game);
    cam.focus = a.focus.map(|(x, y)| Vec2::new(x, y)).unwrap_or(Vec2::new(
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
    ll_input::clamp_focus(&mut cam, world);
    cam
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let data = ll_render::load_data(&args.data)?;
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
    let gpu = ll_render::headless_gpu()?;
    let mut r = Renderer::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
    r.door_override = args.door_open;
    r.ssaa = args.ssaa;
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
    let (w, h) = args.size;
    let px = ll_render::capture(&gpu, args.size, |view| {
        r.render(&gpu, world, &cam, view, w, h, 0.0)?;
        // --use on a sign: show its message, as a click would; --read: a sign by id
        let read = args
            .read
            .and_then(|id| world.level.objects.iter().position(|o| o.id == id));
        if let Some(lines) = read
            .or_else(|| args.use_at.and_then(|c| pick(world, &cam, args.size, c)))
            .and_then(|i| world.message(i))
        {
            let mut ov = ui::Overlay::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
            let signs = ui::Signs::load(&args.data);
            let pal = world.data.levels[world.level.index].palette;
            let style = ui::Signs::style(signs.as_ref(), pal, false);
            ov.set_message(&gpu, Some((lines, style)));
            ov.draw(&gpu, view, w, h, cam.zoom);
        }
        Ok(())
    })?;
    ll_render::save_png(out, &px, args.size)?;
    eprintln!(
        "wrote {} ({}, level {})",
        out.display(),
        gpu.adapter.get_info().name,
        world.level.index + 1
    );
    Ok(())
}

// ------------------------------------------------------------------------------------ window

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowId;

struct App {
    args: Args,
    world: World,
    cam: Camera,
    state: Option<WindowState>,
    controls: CameraControl,
    last: Instant,
    start: Instant,
    acc: f32,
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
    win: WindowSurface,
    renderer: Renderer,
    overlay: ui::Overlay,
    /// The bake's sign message colours (`ui/message.json`).
    signs: Option<ui::Signs>,
}

fn run_window(args: Args, world: World) -> Result<()> {
    let event_loop = EventLoop::new()?;
    let cam = initial_camera(&args, &world);
    let display = event_loop.owned_display_handle();
    let mut app = App {
        debug: args.debug,
        args,
        world,
        cam,
        state: None,
        controls: CameraControl::new(),
        last: Instant::now(),
        start: Instant::now(),
        acc: 0.0,
        paused: false,
        fast: false,
        cursor: None,
        reading: None,
        display,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let win = WindowSurface::new(el, &self.display, "Lighterlands editor", self.args.size)?;
        let mut renderer = Renderer::new(&win.gpu, &self.args.data, win.format())?;
        renderer.ssaa = self.args.ssaa;
        let overlay = ui::Overlay::new(&win.gpu, &self.args.data, win.format())?;
        self.state = Some(WindowState {
            win,
            renderer,
            overlay,
            signs: ui::Signs::load(&self.args.data),
        });
        Ok(())
    }

    fn update(&mut self) {
        let now = Instant::now();
        // capped so a stall doesn't jump the simulation, but loosely: at low frame rates a tight
        // cap made movement crawl
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        let width = self.state.as_ref().map_or(1280, |s| s.win.config.width) as f32;
        let shift = self.controls.held.contains(&KeyCode::ShiftLeft)
            || self.controls.held.contains(&KeyCode::ShiftRight);
        self.controls
            .update(&mut self.cam, &self.world, dt, width, self.debug && shift);
        // simulation at a fixed tick
        if !self.paused {
            self.acc += dt * if self.fast { 8.0 } else { 1.0 };
            // the game's retail tick rate (the rules' `ticks_per_second`)
            let step = 1.0 / self.world.rules.rules().ticks_per_second;
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
            }
            // the editor plays no sound
            self.world.take_sounds();
        }
    }

    /// The usable object under the mouse cursor (see `ll_input::pick`).
    fn hovered(&self) -> Option<usize> {
        let st = self.state.as_ref()?;
        pick(&self.world, &self.cam, st.win.size(), self.cursor?)
    }

    fn run(&mut self, cmd: Option<Command>) {
        match cmd {
            Some(Command::Read(i)) => self.reading = Some(i),
            Some(Command::Travel { level, at }) => {
                if level != self.world.level.index {
                    self.world.enter_level(level);
                    self.reading = None;
                }
                self.cam.focus = at;
            }
            Some(Command::Operate(i)) => {
                self.world.debug_use(i);
            }
            None => {}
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
                ll_input::reset_view(&mut self.cam);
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
                self.cam.focus = Vec2::new(
                    self.world.level.width as f32 / 2.0,
                    self.world.level.height as f32 / 2.0,
                );
            }
            KeyCode::KeyU | KeyCode::KeyT => {
                if let Some(i) = self.hovered() {
                    let cmd = command_for(&self.world, i, code == KeyCode::KeyT);
                    self.run(cmd);
                }
            }
            _ => {}
        }
    }

    fn title(&self) -> String {
        format!(
            "Lighterlands editor: {} — level {}  focus ({:.1}, {:.1})  yaw {:.0}°  tick {}{}{}{}{}{}",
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
                    s.win.resize(sz.width, sz.height);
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
                            self.controls.press(code);
                        }
                        ElementState::Released => self.controls.release(code),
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
                    let cmd = click_command(&self.world, i);
                    self.run(cmd);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                ll_input::wheel_zoom(&mut self.cam, d);
            }
            WindowEvent::RedrawRequested => {
                self.update();
                self.cam.highlight = if self.debug { self.hovered() } else { None };
                let title = self.title();
                let time = self.start.elapsed().as_secs_f32();
                let Some(s) = &mut self.state else { return };
                s.win.window.set_title(&title);
                let Some(frame) = s.win.frame() else { return };
                let view = frame.texture.create_view(&Default::default());
                let (w, h) = s.win.size();
                if let Err(e) =
                    s.renderer
                        .render(&s.win.gpu, &self.world, &self.cam, &view, w, h, time)
                {
                    eprintln!("render: {e:#}");
                }
                // signs show in retail's box, always readable here (the debug view ignores
                // the dark cell's black box); scroll items will use ui::Style::Scroll
                let pal = self.world.data.levels[self.world.level.index].palette;
                let style = ui::Signs::style(s.signs.as_ref(), pal, false);
                let msg = self
                    .reading
                    .and_then(|i| self.world.message(i))
                    .map(|m| (m, style));
                s.overlay.set_message(&s.win.gpu, msg);
                s.overlay.draw(&s.win.gpu, &view, w, h, self.cam.zoom);
                s.win.present(frame);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(s) = &self.state {
            s.win.window.request_redraw();
        }
    }
}
