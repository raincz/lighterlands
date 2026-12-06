//! Lighterlands, the game. Runs the world as it is meant to be played: a fixed tick, lit,
//! the player's controls. (There is no party yet: for now it is a camera over the running
//! world. Development controls live in the editor, `ll-editor`.)
//!
//!   WASD / arrows   move the view       Q / E   rotate       wheel / Z / X   zoom
//!   R               reset the view      click   read a sign  Esc             close / quit
//!
//! usage: lighterlands [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N]
//!                     [--size WxH] [--shot out.png [--ticks N]]
//!   --game G: play game G (sl/sw for short; default shadowlands), baked or updated first
//!             from gamedata/G/ when needed (gamedata/README.md); --data opens a bake as it is
//!   --level N: start on level N (a developer switch until there is a party and saving)
//!   --shot: render one frame headless after N ticks and exit

use anyhow::{Context, Result, bail};
use ll_input::{CameraControl, Command, click_command, pick};
use ll_render::glam::Vec2;
use ll_render::surface::WindowSurface;
use ll_render::winit;
use ll_render::{Camera, Renderer, ui};
use ll_sim::{Game, TICK_HZ, World};
use std::path::PathBuf;
use std::time::Instant;

struct Args {
    data: PathBuf,
    level: Option<usize>,
    size: (u32, u32),
    shot: Option<PathBuf>,
    ticks: u64,
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        data: PathBuf::new(),
        level: None,
        size: (1280, 800),
        shot: None,
        ticks: 0,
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
            "--level" => a.level = Some(v()?.parse::<usize>()?.saturating_sub(1)),
            "--size" => {
                let s = v()?;
                let (w, h) = s.split_once('x').context("--size WxH")?;
                a.size = (w.parse()?, h.parse()?);
            }
            "--shot" => a.shot = Some(PathBuf::from(v()?)),
            "--ticks" => a.ticks = v()?.parse()?,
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

/// The game's view: the original's angle and lit. Centred on the level until the party
/// exists to follow.
fn initial_camera(world: &World) -> Camera {
    let mut cam = Camera::new();
    cam.focus = Vec2::new(
        world.level.width as f32 / 2.0,
        world.level.height as f32 / 2.0,
    );
    cam.lighting = true;
    ll_input::clamp_focus(&mut cam, world);
    cam
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let data = ll_render::load_data(&args.data)?;
    let level = args.level.unwrap_or(data.start_level);
    let mut world = World::new(data, level);
    if let Some(out) = &args.shot {
        for _ in 0..args.ticks {
            world.step();
        }
        let gpu = ll_render::headless_gpu()?;
        let mut r = Renderer::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
        let cam = initial_camera(&world);
        let (w, h) = args.size;
        let px = ll_render::capture(&gpu, args.size, |view| {
            r.render(&gpu, &world, &cam, view, w, h, 0.0)
        })?;
        ll_render::save_png(out, &px, args.size)?;
        eprintln!("wrote {}", out.display());
        return Ok(());
    }
    let event_loop = EventLoop::new()?;
    let mut app = App {
        cam: initial_camera(&world),
        args,
        world,
        state: None,
        controls: CameraControl::new(),
        last: Instant::now(),
        start: Instant::now(),
        acc: 0.0,
        cursor: None,
        reading: None,
        display: event_loop.owned_display_handle(),
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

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
    cursor: Option<(f32, f32)>,
    /// The sign being read.
    reading: Option<usize>,
    display: winit::event_loop::OwnedDisplayHandle,
}

struct WindowState {
    win: WindowSurface,
    renderer: Renderer,
    overlay: ui::Overlay,
}

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let title = format!("Lighterlands: {}", self.world.data.game.title());
        let win = WindowSurface::new(el, &self.display, &title, self.args.size)?;
        let renderer = Renderer::new(&win.gpu, &self.args.data, win.format())?;
        let overlay = ui::Overlay::new(&win.gpu, &self.args.data, win.format())?;
        self.state = Some(WindowState {
            win,
            renderer,
            overlay,
        });
        Ok(())
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        let width = self.state.as_ref().map_or(1280, |s| s.win.config.width) as f32;
        self.controls
            .update(&mut self.cam, &self.world, dt, width, false);
        // the world runs at a fixed tick, and stops while a sign is read
        if self.reading.is_none() {
            self.acc += dt;
            let step = 1.0 / TICK_HZ;
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
            }
        }
    }

    fn click(&mut self) {
        if self.reading.take().is_some() {
            return;
        }
        let Some(st) = &self.state else { return };
        let Some(i) = self
            .cursor
            .and_then(|c| pick(&self.world, &self.cam, st.win.size(), c))
        else {
            return;
        };
        // only reading for now: operating things and travelling wait for the party
        if let Some(Command::Read(i)) = click_command(&self.world, i) {
            self.reading = Some(i);
        }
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
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                match event.state {
                    ElementState::Pressed => {
                        match code {
                            KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter
                                if self.reading.is_some() =>
                            {
                                self.reading = None
                            }
                            KeyCode::Escape => el.exit(),
                            KeyCode::KeyR => ll_input::reset_view(&mut self.cam),
                            _ => {}
                        }
                        self.controls.press(code);
                    }
                    ElementState::Released => self.controls.release(code),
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
            } => self.click(),
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                ll_input::wheel_zoom(&mut self.cam, d);
            }
            WindowEvent::RedrawRequested => {
                self.update();
                let time = self.start.elapsed().as_secs_f32();
                let Some(s) = &mut self.state else { return };
                let Some(frame) = s.win.frame() else { return };
                let view = frame.texture.create_view(&Default::default());
                let (w, h) = s.win.size();
                if let Err(e) = s
                    .renderer
                    .render(&s.win.gpu, &self.world, &self.cam, &view, w, h, time)
                {
                    eprintln!("render: {e:#}");
                }
                let msg = self
                    .reading
                    .and_then(|i| self.world.message(i))
                    .map(|m| (m, ui::Style::Plaque));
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
