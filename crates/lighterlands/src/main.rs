//! Lighterlands, the game. Runs the world as it is meant to be played: a fixed tick, lit,
//! the player's controls. There is no party yet: without `--wizard` it is a camera over the
//! running world. Development controls live in the editor, `ll-editor`.
//!
//!   Q / E   rotate        wheel / Z / X   zoom        R   reset the view
//!   click   read a sign   Esc             close / quit
//!   without --wizard:  WASD / arrows move the view
//!   with --wizard (design.md, Wizard mode): one fixed character with special powers, the
//!   view follows it
//!     WASD / arrows   walk (relative to the screen)
//!     click           walk there (straight, stops at the first obstacle), or read a sign
//!     the WIZARD panel (top right): the wizard's step size in percent of a cell per tick
//!     (retail 12.5; click < or >, or press , and .), the damage it has taken in all, then
//!     the cursor tools;
//!     click a tool or press its number to select it, again to go back to the normal cursor
//!     (Esc also does):
//!       1 TELEPORT   the wizard jumps to the clicked spot
//!       2 OPERATE    use the clicked lever, switch, plate, lock, slot, door or secret wall,
//!                    with no checks
//!       3 INSPECT    show what the clicked object is: state, parameters, gate wiring,
//!                    pending events
//!       4 DAMAGE     hit the clicked monster for 25 hit points (Shift+click: kill it); it
//!                    dies as from a blow, playing its death and dropping what it carries
//!
//! usage: lighterlands [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N]
//!                     [--wizard [--at X,Y] [--tool N]] [--size WxH] [--shot out.png [--ticks N]]
//!   --game G: play game G (sl/sw for short; default shadowlands), baked or updated first
//!             from gamedata/G/ when needed (gamedata/README.md); --data opens a bake as it is
//!   --level N: start on level N (a developer switch until there is a party and saving)
//!   --wizard: play the wizard; --at X,Y puts it there (in cells; default: the free spot
//!             nearest the level's centre); --tool N starts with tool N selected
//!   --shot: render one frame headless after N ticks and exit

use anyhow::{Context, Result, bail};
use ll_input::{CameraControl, Command, click_command, pick, pick_any, pick_where};
use ll_render::glam::Vec2;
use ll_render::surface::WindowSurface;
use ll_render::winit;
use ll_render::{Camera, Renderer, ui};
use ll_sim::{CELL, Game, TICK_HZ, World};
use std::path::PathBuf;
use std::time::Instant;

struct Args {
    data: PathBuf,
    level: Option<usize>,
    wizard: bool,
    at: Option<(f32, f32)>,
    /// The wizard tool selected at start (index into `TOOLS`).
    tool: Option<usize>,
    size: (u32, u32),
    shot: Option<PathBuf>,
    ticks: u64,
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        data: PathBuf::new(),
        level: None,
        wizard: false,
        at: None,
        tool: None,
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
            "--wizard" => a.wizard = true,
            "--tool" => {
                let n: usize = v()?.parse()?;
                anyhow::ensure!((1..=TOOLS.len()).contains(&n), "--tool 1-{}", TOOLS.len());
                a.tool = Some(n - 1);
            }
            "--at" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--at X,Y")?;
                a.at = Some((x.parse()?, y.parse()?));
            }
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

/// The game's view: the original's angle and lit, on the wizard if there is one, else the
/// level's centre.
fn initial_camera(world: &World) -> Camera {
    let mut cam = Camera::new();
    cam.focus = wizard_at(world).unwrap_or(Vec2::new(
        world.level.width as f32 / 2.0,
        world.level.height as f32 / 2.0,
    ));
    cam.lighting = true;
    ll_input::clamp_focus(&mut cam, world);
    cam
}

fn main() -> Result<()> {
    let args = parse_args()?;
    let data = ll_render::load_data(&args.data)?;
    let level = args.level.unwrap_or(data.start_level);
    let mut world = World::new(data, level);
    if args.wizard {
        let (x, y) = args.at.unwrap_or((
            world.level.width as f32 / 2.0,
            world.level.height as f32 / 2.0,
        ));
        let (x, y) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
        let (x, y) = if args.at.is_some() {
            (x, y)
        } else {
            world
                .free_spot_near(x, y)
                .context("no free spot for the wizard")?
        };
        world.spawn_wizard(level, x, y);
    }
    if let Some(out) = &args.shot {
        for _ in 0..args.ticks {
            world.step();
        }
        let gpu = ll_render::headless_gpu()?;
        let mut r = Renderer::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
        let cam = initial_camera(&world);
        let (w, h) = args.size;
        let px = ll_render::capture(&gpu, args.size, |view| {
            r.render(&gpu, &world, &cam, view, w, h, 0.0)?;
            if !world.party.is_empty() {
                let mut menu = ui::Overlay::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
                menu.anchor = ui::Anchor::TopRight;
                let lines = menu_lines(&world.party[0]);
                let style = menu_style(args.tool);
                menu.set_message(&gpu, Some((&lines, style)));
                menu.draw(&gpu, view, w, h, cam.zoom);
            }
            Ok(())
        })?;
        ll_render::save_png(out, &px, args.size)?;
        eprintln!("wrote {}", out.display());
        return Ok(());
    }
    let event_loop = EventLoop::new()?;
    let app_wizard = !world.party.is_empty();
    let args_tool = args.tool.filter(|_| app_wizard).map(|k| TOOLS[k].0);
    let mut app = App {
        cam: initial_camera(&world),
        args,
        world,
        state: None,
        controls: {
            let mut c = CameraControl::new();
            c.pan_keys = !app_wizard;
            c
        },
        last: Instant::now(),
        start: Instant::now(),
        acc: 0.0,
        cursor: None,
        key_walking: false,
        shown: None,
        tool: args_tool,
        shift: false,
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
    /// The wizard is walking because WASD / arrows are held.
    key_walking: bool,
    /// The message shown (a sign's text, an inspection); the world waits while it is up.
    shown: Option<Vec<String>>,
    /// The wizard's cursor tool; None is the normal cursor.
    tool: Option<Tool>,
    /// Shift is held (the DAMAGE tool kills).
    shift: bool,
    display: winit::event_loop::OwnedDisplayHandle,
}

struct WindowState {
    win: WindowSurface,
    renderer: Renderer,
    overlay: ui::Overlay,
    /// The wizard's tool panel (top right).
    menu: ui::Overlay,
}

/// The wizard's cursor tools, in panel order (key = position + 1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Teleport,
    Operate,
    Inspect,
    Damage,
}

const TOOLS: [(Tool, &str); 4] = [
    (Tool::Teleport, "TELEPORT"),
    (Tool::Operate, "OPERATE"),
    (Tool::Inspect, "INSPECT"),
    (Tool::Damage, "DAMAGE"),
];

/// Hit points the DAMAGE tool takes per click: a few clicks kill most monsters.
const TOOL_DAMAGE: u32 = 25;

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let title = format!("Lighterlands: {}", self.world.data.game.title());
        let win = WindowSurface::new(el, &self.display, &title, self.args.size)?;
        let renderer = Renderer::new(&win.gpu, &self.args.data, win.format())?;
        let overlay = ui::Overlay::new(&win.gpu, &self.args.data, win.format())?;
        let mut menu = ui::Overlay::new(&win.gpu, &self.args.data, win.format())?;
        menu.anchor = ui::Anchor::TopRight;
        self.state = Some(WindowState {
            win,
            renderer,
            overlay,
            menu,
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
        // the wizard walks in the held keys' direction (renewed each frame: the view may turn)
        if !self.world.party.is_empty() {
            let held = ll_input::walk_direction(&self.cam, &self.controls.held);
            if let Some(dir) = held {
                self.world.order_heading(0, Some(dir));
                self.key_walking = true;
            } else if self.key_walking {
                self.key_walking = false;
                self.world.order_stop(0);
            }
        }
        // the world runs at a fixed tick, and stops while a message is up
        if self.shown.is_none() {
            self.acc += dt;
            let step = 1.0 / TICK_HZ;
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
            }
        }
        // the view follows the wizard
        if let Some(p) = wizard_at(&self.world) {
            self.cam.focus = p;
            ll_input::clamp_focus(&mut self.cam, &self.world);
        }
    }

    fn wizard(&self) -> bool {
        !self.world.party.is_empty()
    }

    /// Change the wizard's step size by `n` increments of `STEP_INC` % of a cell.
    fn change_step(&mut self, n: i32) {
        let Some(m) = self.world.party.get_mut(0) else {
            return;
        };
        let pct = (m.step as f32 * 100.0 / CELL as f32 / STEP_INC).round() + n as f32;
        let pct = (pct * STEP_INC).clamp(STEP_INC, STEP_MAX);
        m.step = (pct / 100.0 * CELL as f32).round() as i32;
    }

    /// Select a tool, or go back to the normal cursor when it is already selected.
    fn toggle_tool(&mut self, t: Tool) {
        self.tool = if self.tool == Some(t) { None } else { Some(t) };
        if let Some(s) = &self.state {
            s.win.window.set_cursor(if self.tool.is_some() {
                winit::window::CursorIcon::Crosshair
            } else {
                winit::window::CursorIcon::Default
            });
        }
    }

    /// The object the cursor is on, as the current tool sees it.
    fn hovered(&self) -> Option<usize> {
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        let size = st.win.size();
        if self.wizard() && st.menu.contains(c, size.0, size.1, self.cam.zoom) {
            return None;
        }
        match self.tool {
            Some(Tool::Operate) => {
                pick_where(&self.world, &self.cam, size, c, |_, o| o.beh.operable())
            }
            Some(Tool::Inspect) => pick_any(&self.world, &self.cam, size, c),
            Some(Tool::Damage) => pick_where(&self.world, &self.cam, size, c, |_, o| {
                o.monster.as_ref().is_some_and(|a| a.hp != 0)
            }),
            _ => pick(&self.world, &self.cam, size, c).filter(|&i| self.world.message(i).is_some()),
        }
    }

    fn click(&mut self) {
        if self.shown.take().is_some() {
            return;
        }
        let (Some(st), Some(c)) = (&self.state, self.cursor) else {
            return;
        };
        let size = st.win.size();
        if self.wizard() && st.menu.contains(c, size.0, size.1, self.cam.zoom) {
            let (row, col) = (
                st.menu.line_at(c, size.0, size.1, self.cam.zoom),
                st.menu.column_at(c, size.0, size.1, self.cam.zoom),
            );
            match (row, col) {
                // the speed line's arrows
                (Some(0), Some(col)) => {
                    let line = &menu_lines(&self.world.party[0])[0];
                    let at = |ch| line.find(ch).map(|i| line[..i].chars().count());
                    if Some(col) == at('<') {
                        self.change_step(-1);
                    } else if Some(col) == at('>') {
                        self.change_step(1);
                    }
                }
                // the entries after the header
                (Some(n), _) => {
                    if let Some(&(t, _)) = n.checked_sub(HEADER).and_then(|k| TOOLS.get(k)) {
                        self.toggle_tool(t);
                    }
                }
                _ => {}
            }
            return;
        }
        let ground = ll_input::ground_point(&self.cam, size, c);
        let (x, y) = (
            (ground.x * CELL as f32) as i32,
            (ground.y * CELL as f32) as i32,
        );
        match self.tool {
            Some(Tool::Teleport) => {
                let level = self.world.level.index;
                self.world.move_member_to(0, level, x, y);
            }
            Some(Tool::Operate) => {
                if let Some(i) = self.hovered() {
                    self.world.debug_use(i);
                }
            }
            Some(Tool::Inspect) => {
                if let Some(i) = self.hovered() {
                    self.shown = Some(self.world.describe(i));
                }
            }
            Some(Tool::Damage) => {
                if let Some(i) = self.hovered() {
                    if self.shift {
                        self.world.kill_monster(i);
                    } else {
                        self.world.damage_monster(i, TOOL_DAMAGE);
                    }
                }
            }
            None => match self.hovered().and_then(|i| click_command(&self.world, i)) {
                Some(Command::Read(i)) => {
                    self.shown = self.world.message(i).map(<[String]>::to_vec);
                }
                // the normal cursor walks the wizard
                _ if self.wizard() => self.world.order_walk(0, x, y),
                _ => {}
            },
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
                        let tool_key = [
                            KeyCode::Digit1,
                            KeyCode::Digit2,
                            KeyCode::Digit3,
                            KeyCode::Digit4,
                        ]
                        .iter()
                        .position(|&k| k == code);
                        match code {
                            KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter
                                if self.shown.is_some() =>
                            {
                                self.shown = None
                            }
                            KeyCode::Escape if self.tool.is_some() => {
                                let t = self.tool.unwrap();
                                self.toggle_tool(t);
                            }
                            KeyCode::Escape => el.exit(),
                            KeyCode::KeyR => ll_input::reset_view(&mut self.cam),
                            KeyCode::Comma if self.wizard() => self.change_step(-1),
                            KeyCode::Period if self.wizard() => self.change_step(1),
                            _ if !event.repeat && self.wizard() && tool_key.is_some() => {
                                self.toggle_tool(TOOLS[tool_key.unwrap()].0);
                            }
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
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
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
                self.cam.highlight = if self.tool.is_some() {
                    self.hovered()
                } else {
                    None
                };
                let time = self.start.elapsed().as_secs_f32();
                let wizard = self.wizard();
                let Some(s) = &mut self.state else { return };
                let Some(frame) = s.win.frame() else { return };
                let view = frame.texture.create_view(&Default::default());
                let (w, h) = s.win.size();
                if let Err(e) =
                    s.renderer
                        .render(&s.win.gpu, &self.world, &self.cam, &view, w, h, time)
                {
                    eprintln!("render: {e:#}");
                }
                if wizard {
                    let lines = menu_lines(&self.world.party[0]);
                    let style = menu_style(
                        self.tool
                            .and_then(|t| TOOLS.iter().position(|&(x, _)| x == t)),
                    );
                    s.menu.set_message(&s.win.gpu, Some((&lines, style)));
                    s.menu.draw(&s.win.gpu, &view, w, h, self.cam.zoom);
                }
                let msg = self.shown.as_deref().map(|m| (m, ui::Style::Plaque));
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

/// Where the wizard stands (cells), if there is one on the current level.
fn wizard_at(world: &World) -> Option<Vec2> {
    world
        .members_here()
        .next()
        .map(|m| Vec2::new(m.body.x as f32 / CELL as f32, m.body.y as f32 / CELL as f32))
}

/// Lines of the wizard panel before its tools: the step size and the damage taken.
const HEADER: usize = 2;

/// The wizard panel's lines: its step size (percent of a cell per tick, with arrows to change
/// it), the damage it has taken in all, then the tools with their keys.
fn menu_lines(m: &ll_sim::party::Member) -> Vec<String> {
    let pct = m.step as f32 * 100.0 / CELL as f32;
    let mut lines = vec![
        format!("STEP: < {pct:.1} >"),
        format!("DMG: {}", m.damage_taken),
    ];
    lines.extend(
        TOOLS
            .iter()
            .enumerate()
            .map(|(k, (_, n))| format!("{} {n}", k + 1)),
    );
    lines
}

/// The wizard panel's look: tool `tool` (index into `TOOLS`) selected, a rule under the header.
fn menu_style(tool: Option<usize>) -> ui::Style {
    ui::Style::Menu {
        selected: tool.map(|k| k + HEADER),
        rule_after: Some(HEADER - 1),
    }
}

/// The wizard's step size: changed in 2.5 % of a cell, from 2.5 % to half a cell (a longer
/// step could carry its box past a wall edge between two ticks).
const STEP_INC: f32 = 2.5;
const STEP_MAX: f32 = 50.0;
