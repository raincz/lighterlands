//! Lighterlands, the game. Runs the world as it is meant to be played: a fixed tick, lit,
//! the player's controls. There is no party yet: without `--wizard` it is a camera over the
//! running world. Development controls live in the editor, `ll-editor`.
//!
//!   Q / E   rotate        wheel / Z / X   zoom        R   reset the view
//!   click   read a sign   Esc             close (message, cursor item, inventory, panel
//!                                         cursor, tool), one per press; with
//!                                         nothing left, asks whether to quit
//!   P       pause: the game menu (P again resumes)
//!   Alt+Enter  fullscreen / window, anywhere (the menu's window mode, saved)
//!   the game menu (`menu.rs`; the world is paused while it is open): Resume, Save game,
//!   Load game, Exit to main menu (those three not yet), Options (display, sound,
//!   interface, enhancements; kept in the settings file, `settings.rs`), Quit
//!   (asks first); hover or up / down select, click or Enter activate, left / right (or a
//!   click on < / >) step a setting, Esc goes back a page, P resumes
//!   without --wizard:  WASD / arrows move the view
//!   with --wizard (design.md, Wizard mode): one fixed character with special powers, the
//!   view follows it
//!     WASD / arrows   walk (relative to the screen)
//!     click, with the normal cursor (what it would act on is highlighted):
//!       a sign: read it; a monster: attack it (walk up and swing, or shoot with a bow);
//!       an item: walk there and take it into the hand; a lever or brick: pull it;
//!       a lock, slot, fountain or altar the hand item fits: use the hand item on it;
//!       a fountain otherwise: drink; anywhere else: walk there (straight, stops at the first
//!       obstacle); with a scroll or book in the hand (nothing on the cursor): a party
//!       member (the wizard itself) gets a member spell (LIGHT, ARMOUR, STRENGTH, HEAL,
//!       DARKNESS), a monster any other spell, and a book page that can't be cast turns
//!     Shift+click     throw the item on the cursor, else the hand item, toward that point
//!     Ctrl+click      shoot the bow in the hand at that point
//!     the player panel (bottom left; Tab switches to the corners layout, as the menu's
//!     portrait layout does): retail's figure
//!     (ui.md); its body parts are buttons, for the wizard as for the leader:
//!       arrows      rotate the ring of slots (held: again every 0.6 s)
//!       right leg   walk cursor: a click walks there
//!       left leg    walk-in-formation cursor (one member: as walk)
//!       left arm    attack/use cursor: a creature is attacked, an altar, lock, slot or
//!                   fountain gets the hand item, the floor is walked to (a bow shoots);
//!                   held 0.6 s with a torch in hand: light it or put it out; with a
//!                   scroll or book: the cast cursor, retail's cast click at any visible
//!                   point (a click on a wall face: the floor in front of it), what is
//!                   under the pointer the target, an altar gets the item; the gauntlet
//!                   only where the click would act
//!       right arm   take cursor: an item is taken, a lever or brick pulled; in the
//!                   attack/use cursor with a hand item: put/throw cursor (near, the
//!                   larger distance + the smaller / 4 under a cell: put down; farther:
//!                   thrown; then no cursor)
//!       head        examine cursor: read, drink at a fountain, eat or drink food on the
//!                   floor (then no cursor); in the attack/use cursor with food or a flask
//!                   in hand: eat or drink it now
//!       with no part lit the normal cursor (above) acts; right click: the inventory
//!     the character panel (top, right of the player panel): name, HP (the wizard's may go
//!     below 0), FORCE, food and water, the hand and the worn shield; click it (or press I)
//!     to open or close the inventory: the ring of slots 0-15 (0 is the hand), the worn
//!     shield, the boxes of a chest or book in the hand, the sheet, and EAT / LIGHT / SLEEP
//!     buttons
//!     an item on the cursor: click a slot (panel or inventory) to pick its item up, another
//!       slot to swap them, the same slot to put it back; then
//!       click the character    eat or drink it
//!       click a container box  put it into the chest or book in the hand (a box with no
//!                              item on the cursor takes its item out to a free slot)
//!       click a lock, slot, fountain or altar   put it in the hand and use it there
//!       click the floor        put it in the hand, walk there and put it down
//!     I inventory   F eat or drink the hand item   T light or put out the hand torch
//!     [ / ] rotate the ring of slots
//!     the WIZARD panel (top right): the wizard's step size in percent of a cell per tick
//!     (retail 12.5; click < or >, or press , and ., in steps of 6.25 = 16 units, the
//!     monsters' lattice, up to 50), its magic level (< or >; a game with magic), the
//!     damage it has taken in all, then
//!     the cursor tools; tools override the normal cursor;
//!     click a tool or press its number to select it, again to go back to the normal cursor
//!     (Esc also does):
//!       1 TELEPORT   the wizard jumps to the clicked spot
//!       2 OPERATE    use the clicked lever, switch, plate, lock, slot, door or secret wall,
//!                    with no checks
//!       3 INSPECT    show what the clicked object is: state, parameters, gate wiring,
//!                    pending events
//!       4 DAMAGE     hit the clicked monster for 25 hit points (Shift+click: kill it); it
//!                    dies as from a blow, playing its death and dropping what it carries
//!     and, in a game with magic, 5 RECHARGE (click or press 5): every scroll the wizard
//!     carries, loose or in a book, back to full power
//!
//! usage: lighterlands [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N]
//!                     [--wizard [--at X,Y] [--tool N] [--inventory] [--press B]
//!                     [--layout L] [--magic N] [--cast SPELL:X,Y] [--shoot X,Y]]
//!                     [--size WxH]
//!                     [--set KEY=VALUE]... [--menu PAGE]
//!                     [--shot out.png [--ticks N]]
//!   --game G: play game G (sl/sw for short; default shadowlands), baked or updated first
//!             from gamedata/G/ when needed (gamedata/README.md); --data opens a bake as it is
//!   --level N: start on level N (a developer switch until there is a party and saving)
//!   --wizard: play the wizard; --at X,Y puts it there (in cells; default: the free spot
//!             nearest the level's centre); --tool N starts with tool N selected;
//!             --inventory starts with the inventory open; --press B presses player panel
//!             button B (0-6, retail's order) at start (repeatable, in order); --layout L
//!             starts in panel layout L (0 bottom row, 1 corners); --magic N sets the
//!             wizard's magic level (default the rules', 4: every spell); --cast SPELL:X,Y
//!             takes the scroll or book page of SPELL into the hand and casts it at X,Y
//!             (cells) at start, as a click of the cast cursor (e.g. --cast FIREBALL:22.5,54.5);
//!             --shoot X,Y puts a new bow in the hand (the hand item into the pack) and
//!             shoots it once at the floor point X,Y (cells), as a Ctrl+click
//!   --size WxH: a window of this size for this run (over the settings' mode and size)
//!   --set KEY=VALUE: a setting for this run only, as the settings file writes it
//!             (e.g. --set player_panel_scale=3, --set plaque_scale=auto)
//!   --menu PAGE: start with the game menu open at PAGE (main, quit, options, display,
//!             sound, interface, enhancements)
//!   --shot: render one frame headless after N ticks and exit; it neither reads nor writes
//!             the settings file (defaults and the flags above only)

mod cursor;
mod hud;
mod menu;
mod player_panel;
mod settings;

/// The simulation tests' helpers (a wizard on a synthetic level, items to give), for the
/// front end's own tests.
#[cfg(test)]
#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use anyhow::{Context, Result, bail};
use hud::{Hud, View, Zone};
use ll_input::{CameraControl, Intent, pick, pick_any, pick_intent, pick_mode_intent, pick_where};
use ll_render::glam::Vec2;
use ll_render::surface::WindowSurface;
use ll_render::winit;
use ll_render::{Camera, Renderer, ui};
use ll_sim::behaviour::ItemKind;
use ll_sim::items::{HAND, SLOTS};
use ll_sim::magic::{CastClick, CastTarget};
use ll_sim::panel::{Button, Mode};
use ll_sim::{CELL, Game, TICK_HZ, World};
use menu::{Menu, MenuLayer, Outcome, Page};
use player_panel::{Control, Panels, PartyLayout, Seat};
use settings::{Id, Scales, Settings};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Default)]
struct Args {
    data: PathBuf,
    level: Option<usize>,
    wizard: bool,
    at: Option<(f32, f32)>,
    /// The wizard tool selected at start (index into `TOOLS`).
    tool: Option<usize>,
    /// Start with the inventory open.
    inventory: bool,
    /// Player panel buttons pressed at start, in order (retail's numbers, 0–6).
    press: Vec<usize>,
    /// The player panels' layout at start (else the settings').
    layout: Option<usize>,
    /// The wizard's magic level (else the rules' `wizard.magic_level`).
    magic: Option<i32>,
    /// A cast ordered at start: the spell (by name) and the point in cells.
    cast: Option<(String, f32, f32)>,
    shoot: Option<(f32, f32)>,
    /// The window's size (else the settings').
    size: Option<(u32, u32)>,
    /// Settings for this run only (`--set`), as (key, value).
    set: Vec<(String, String)>,
    /// The game menu open at start, at this page.
    menu: Option<Page>,
    shot: Option<PathBuf>,
    ticks: u64,
}

fn parse_args() -> Result<Args> {
    let mut a = Args::default();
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
                a.size = Some((w.parse()?, h.parse()?));
            }
            "--set" => {
                let s = v()?;
                let (k, val) = s.split_once('=').context("--set KEY=VALUE")?;
                Settings::default()
                    .set_by_key(k.trim(), val.trim())
                    .map_err(anyhow::Error::msg)?;
                a.set.push((k.trim().to_string(), val.trim().to_string()));
            }
            "--menu" => {
                let p = v()?;
                a.menu = Some(Page::parse(&p).with_context(|| format!("unknown menu page {p:?}"))?);
            }
            "--shot" => a.shot = Some(PathBuf::from(v()?)),
            "--wizard" => a.wizard = true,
            "--inventory" => a.inventory = true,
            "--press" => {
                let n: usize = v()?.parse()?;
                anyhow::ensure!(n < Button::ALL.len(), "--press 0-{}", Button::ALL.len() - 1);
                a.press.push(n);
            }
            "--layout" => a.layout = Some(v()?.parse()?),
            "--magic" => a.magic = Some(v()?.parse()?),
            "--cast" => {
                let s = v()?;
                let (spell, at) = s.rsplit_once(':').context("--cast SPELL:X,Y")?;
                let (x, y) = at.split_once(',').context("--cast SPELL:X,Y")?;
                a.cast = Some((spell.to_string(), x.parse()?, y.parse()?));
            }
            "--shoot" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--shoot X,Y")?;
                a.shoot = Some((x.parse()?, y.parse()?));
            }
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
    anyhow::ensure!(
        a.wizard || (a.magic.is_none() && a.cast.is_none() && a.shoot.is_none()),
        "--magic, --cast and --shoot need --wizard"
    );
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

/// The settings for this run: `file`'s, with the flags' over them (`--set`, `--layout`,
/// `--size`: windowed).
fn session_settings(args: &Args, file: &Settings) -> Settings {
    let mut s = *file;
    for (k, v) in &args.set {
        // checked when parsed
        let _ = s.set_by_key(k, v);
    }
    if let Some(l) = args.layout {
        s.set(Id::Layout, l);
    }
    // a size asks for a window: it wins over a fullscreen in the file, for this run
    if args.size.is_some() {
        s.set(Id::WindowMode, 0);
    }
    s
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
        if let Some(l) = args.magic {
            world.party[ME].sheet.magic_level = l;
        }
        if let Some((spell, x, y)) = &args.cast {
            cast_at_start(&mut world, spell, (*x, *y))?;
        }
        if let Some(at) = args.shoot {
            shoot_at_start(&mut world, at)?;
        }
    }
    // the settings: the file's, then the flags for this run; a shot reads no file, so its
    // picture doesn't depend on the user's settings
    let path = if args.shot.is_some() {
        None
    } else {
        settings::config_path()
    };
    let saved = path.as_deref().map(Settings::load).unwrap_or_default();
    let session = session_settings(&args, &saved);
    if let Some(out) = &args.shot {
        // the presses before the ticks, as a player's would come
        let mut controls = vec![Control::default(); world.party.len()];
        if !world.party.is_empty() {
            for &b in &args.press {
                controls[ME].press(&mut world, ME, Button::ALL[b], 0.0);
                controls[ME].release();
            }
        }
        for _ in 0..args.ticks {
            world.step();
        }
        let gpu = ll_render::headless_gpu()?;
        let mut r = Renderer::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
        let mut cam = initial_camera(&world);
        if !session.smooth_motion() {
            cam.tick_alpha = 1.0;
        }
        let size = args.size.unwrap_or(session.window_size());
        let (w, h) = size;
        let fmt = ll_render::COLOR_FORMAT;
        let mut menu = Menu::default();
        if let Some(p) = args.menu {
            menu.open_at(p);
        }
        let px = ll_render::capture(&gpu, size, |view| {
            r.render(&gpu, &world, &cam, view, w, h, 0.0)?;
            let mut panels = None;
            if !world.party.is_empty() {
                panels = Panels::new(&gpu, &args.data, fmt, &SEATS, PartyLayout(0))?;
            }
            let span = panels.as_ref().map_or((0, 0), |p| p.art.span());
            let sc = Scales::of(&session, size, span);
            if !world.party.is_empty() {
                let mut hud = Hud::new(&gpu, &args.data, fmt)?;
                hud.set_scale(sc.plaque);
                let lines = menu_lines(&world.party[0], has_magic(&world));
                if let Some(p) = &mut panels {
                    p.layout = PartyLayout(session.layout().min(p.art.layouts().saturating_sub(1)));
                    p.scale = sc.panel;
                }
                let v = View {
                    member: Some(0),
                    inventory: args.inventory,
                    held: None,
                    menu: Some((&lines, menu_style(args.tool, has_magic(&world)))),
                    message: None,
                    cursor: None,
                    left: panels.as_ref().map_or(8, |p| p.left_edge()),
                };
                if let Some(p) = &mut panels {
                    p.update(&gpu, &world, &controls, ME, size);
                    p.draw(&gpu, view, w, h);
                }
                hud.update(&gpu, &world, &v, size, cam.zoom);
                hud.draw(&gpu, view, w, h, cam.zoom);
            }
            if menu.is_open() {
                let mut layer = MenuLayer::new(&gpu, &args.data, fmt)?;
                layer.update(&gpu, &menu, &session, &sc);
                layer.draw(&gpu, view, w, h);
            }
            Ok(())
        })?;
        ll_render::save_png(out, &px, size)?;
        eprintln!("wrote {}", out.display());
        return Ok(());
    }
    let event_loop = EventLoop::new()?;
    let app_wizard = !world.party.is_empty();
    let args_tool = args.tool.filter(|_| app_wizard).map(|k| TOOLS[k].0);
    let inventory = args.inventory && app_wizard;
    let mut menu = Menu::default();
    if let Some(p) = args.menu {
        menu.open_at(p);
    }
    let mut app = App {
        cam: initial_camera(&world),
        follow: ll_input::CameraFollow::new(initial_camera(&world).focus),
        follow_level: world.level.index,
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
        clock: 0.0,
        acc: 0.0,
        cursor: None,
        key_walking: false,
        shown: None,
        shown_sign: None,
        tool: args_tool,
        inventory,
        held: None,
        held_item: None,
        panel_input: vec![Control::default(); if app_wizard { 1 } else { 0 }],
        leader: ME,
        pointers: HashMap::new(),
        pointer: None,
        shift: false,
        ctrl: false,
        alt: false,
        display: event_loop.owned_display_handle(),
        menu,
        settings: session,
        saved,
        settings_path: path,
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
    /// The view's smooth follow of the wizard.
    follow: ll_input::CameraFollow,
    /// The level the follow is on (a level change puts the view there at once).
    follow_level: usize,
    state: Option<WindowState>,
    controls: CameraControl,
    last: Instant,
    /// Wall time since start (the renderer's ambient animation).
    start: Instant,
    /// Play time in seconds: stands still while the world is paused (a message, the game
    /// menu), so a held panel button's hold doesn't run on through a pause.
    clock: f32,
    acc: f32,
    cursor: Option<(f32, f32)>,
    /// The wizard is walking because WASD / arrows are held.
    key_walking: bool,
    /// The message shown (a sign's text, an inspection); the world waits while it is up.
    shown: Option<Vec<String>>,
    /// For a sign's message: the level's palette and whether the sign's cell is dark (it
    /// shows in retail's box, `Hud::sign_style`); None: an inspection, on our plaque.
    shown_sign: Option<(u16, bool)>,
    /// The wizard's cursor tool; None is the normal cursor.
    tool: Option<Tool>,
    /// The inventory panel is open.
    inventory: bool,
    /// The slot whose item is on the cursor. The item stays in its slot until it is placed
    /// (deviations.md D-C11).
    held: Option<usize>,
    /// The object on the cursor, so `held` follows it when the inventory shifts (a put or
    /// throw rotates the ring, a take replaces the hand).
    held_item: Option<usize>,
    /// Each member's player panel input: its cursor mode and the button held. Only the
    /// leader's mode is ever set: retail has one cursor mode, reset when the leader changes
    /// (`$A67E`).
    panel_input: Vec<Control>,
    /// The member the cursor modes and the world clicks act for (retail's `party_leader`,
    /// set by a click on a member's panel, `$A68A`). With the wizard alone, always it.
    leader: usize,
    /// The retail pointers made into window cursors: by gauntlet (else sword), palette and
    /// size.
    pointers: HashMap<(bool, u16, u32), winit::window::CustomCursor>,
    /// The pointer shown.
    pointer: Option<Pointer>,
    /// Shift is held (throw; the DAMAGE tool kills).
    shift: bool,
    /// Ctrl is held (shoot).
    ctrl: bool,
    /// Alt is held (Alt+Enter: fullscreen).
    alt: bool,
    display: winit::event_loop::OwnedDisplayHandle,
    /// The game menu (`menu.rs`): a modal layer over everything; the world waits while it
    /// is open.
    menu: Menu,
    /// The settings in use: the file's with this run's flags over them.
    settings: Settings,
    /// The settings as in the file: a change in the menu goes into both, and is written.
    saved: Settings,
    /// The settings file (None in a shot, or with no home directory: nothing is written).
    settings_path: Option<PathBuf>,
}

struct WindowState {
    win: WindowSurface,
    renderer: Renderer,
    /// The panels: character, inventory, WIZARD, cursor item, message.
    hud: Hud,
    /// The player panels (None when the bake has no panel art: Shadoworlds).
    panels: Option<Panels>,
    /// The game menu's overlay.
    menu: MenuLayer,
}

/// The window's pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pointer {
    /// The system's arrow (no player panel art, or no wizard).
    Arrow,
    /// The tools' crosshair.
    Crosshair,
    /// Retail's pointer: the sword, or the gauntlet (`true`) while a click would act
    /// (ui.md, The pointer), in the level's palette, at the player panel scale.
    Retail(bool, u16, u32),
}

/// What a left click on the world does (`App::planned_click`): points in position units.
#[derive(Clone, Copy, Debug)]
enum WorldClick {
    /// A cast click (`App::cast_click`).
    Cast(ll_input::CastAim),
    /// The order for an object.
    Intent(Intent),
    Walk((i32, i32)),
    /// Put the item on the cursor down there (the context cursor: walk there and put).
    Put((i32, i32)),
    /// The put/throw cursor: put near, else throw (`World::order_put_or_throw`).
    PutOrThrow((i32, i32)),
    Throw((i32, i32)),
    Shoot((i32, i32)),
    /// The attack/use cursor at a floor point: a bow shoots there, else a walk.
    ShootOrWalk((i32, i32)),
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

/// The member the player controls (the wizard; the party comes later).
const ME: usize = 0;

/// The panels shown: the wizard's, drawn as retail's member 1 (the quick-start WARRIOR the
/// wizard's sheet is: green, the warrior's face), in the place of retail's member 0 (the
/// left of the bottom row, the top left of the corners).
const SEATS: [Seat; 1] = [Seat {
    member: ME,
    art: 1,
    slot: 0,
}];

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let title = format!("Lighterlands: {}", self.world.data.game.title());
        let size = self.args.size.unwrap_or(self.settings.window_size());
        let win = WindowSurface::new(el, &self.display, &title, size)?;
        let renderer = Renderer::new(&win.gpu, &self.args.data, win.format())?;
        let hud = Hud::new(&win.gpu, &self.args.data, win.format())?;
        let menu = MenuLayer::new(&win.gpu, &self.args.data, win.format())?;
        let panels = if self.wizard() {
            let layout = PartyLayout(self.settings.layout());
            Panels::new(&win.gpu, &self.args.data, win.format(), &SEATS, layout)?
        } else {
            None
        };
        if let Some(c) = self.panel_input.get_mut(ME) {
            for &b in &self.args.press {
                c.press(&mut self.world, ME, Button::ALL[b], 0.0);
                c.release();
            }
        }
        self.state = Some(WindowState {
            win,
            renderer,
            hud,
            panels,
            menu,
        });
        if self.settings.fullscreen() {
            self.apply_window();
        }
        Ok(())
    }

    /// Is the world paused (a message up, the game menu open)?
    fn paused(&self) -> bool {
        self.shown.is_some() || self.menu.is_open()
    }

    /// The scales in effect for the window now (`settings::Scales`).
    fn scales(&self) -> Scales {
        let size = self.state.as_ref().map_or((1280, 800), |s| s.win.size());
        let span = self
            .state
            .as_ref()
            .and_then(|s| s.panels.as_ref())
            .map_or((0, 0), |p| p.art.span());
        Scales::of(&self.settings, size, span)
    }

    /// Open the game menu: held keys and panel buttons let go (the world waits).
    fn open_menu(&mut self) {
        self.menu.open();
        self.controls.held.clear();
        for c in &mut self.panel_input {
            c.release();
        }
    }

    /// What a menu input did: quit, or a setting changed (kept in the file too, and
    /// applied).
    fn menu_outcome(&mut self, el: &ActiveEventLoop, o: Outcome) {
        match o {
            Outcome::Quit => el.exit(),
            Outcome::Changed(id) => self.setting_changed(id),
            Outcome::None | Outcome::Closed => {}
        }
    }

    /// Setting `id` changed in the menu (or by Tab): write it to the file and apply it.
    /// The scales and smooth movement are read every frame.
    fn setting_changed(&mut self, id: Id) {
        self.saved.set(id, self.settings.get(id));
        if let Some(p) = &self.settings_path {
            self.saved.save(p);
        }
        if matches!(id, Id::WindowMode | Id::WindowSize) {
            // a size chosen in the menu replaces the run's --size
            if id == Id::WindowSize {
                self.args.size = None;
            }
            self.apply_window();
        }
    }

    /// The window as the settings say: borderless fullscreen on its monitor, or a window of
    /// the chosen size (the run's --size until a size is chosen in the menu).
    fn apply_window(&mut self) {
        let Some(st) = &mut self.state else { return };
        let w = &st.win.window;
        if self.settings.fullscreen() {
            // name the monitor: winit's X11 `Borderless(None)` (and `current_monitor`) use a
            // cached monitor that a drag to another one doesn't update
            let m = monitor_under(w).or_else(|| w.current_monitor());
            w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(m)));
        } else {
            w.set_fullscreen(None);
            // A size the display can't hold makes the window manager maximize the window
            // (X11), and a maximized window ignores later sizes: un-maximize first, and ask
            // for no more than the display (logical pixels; decorations not counted).
            w.set_maximized(false);
            let (mut x, mut y) = self.args.size.unwrap_or(self.settings.window_size());
            if let Some(m) = monitor_under(w).or_else(|| w.current_monitor()) {
                let d = m.size().to_logical::<u32>(m.scale_factor());
                (x, y) = (x.min(d.width), y.min(d.height));
            }
            if let Some(sz) = w.request_inner_size(winit::dpi::LogicalSize::new(x, y)) {
                st.win.resize(sz.width, sz.height);
            }
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        let width = self.state.as_ref().map_or(1280, |s| s.win.config.width) as f32;
        // the world waits while a message is up or the game menu is open: no ticks, and
        // the play clock (the panel buttons' holds) stands still; the view may settle
        let paused = self.paused();
        if !paused {
            self.clock += dt;
        }
        self.controls
            .update(&mut self.cam, &self.world, dt, width, false);
        // the wizard walks in the held keys' direction (renewed each frame: the view may turn)
        if self.wizard() {
            let held = ll_input::walk_direction(&self.cam, &self.controls.held);
            if let Some(dir) = held {
                self.world.order_heading(ME, Some(dir));
                self.key_walking = true;
            } else if self.key_walking {
                self.key_walking = false;
                self.world.order_stop(ME);
            }
        }
        // the panel buttons held (the ring's repeat, the torch), not while the world waits;
        // a member that died loses its cursor mode (`$101C4`)
        let now = self.clock;
        for (m, c) in self.panel_input.iter_mut().enumerate() {
            if !paused {
                c.tick(&mut self.world, now);
            }
            if self.world.party.get(m).is_none_or(|mb| !mb.alive()) {
                c.mode = None;
            }
        }
        // the world runs at a fixed tick
        if !paused {
            self.acc += dt;
            let step = 1.0 / TICK_HZ;
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
            }
        }
        self.follow_held();
        // the wizard is drawn between its last two tick positions, and the view follows that
        // drawn position, smoothly every frame (`CameraFollow`); on another level it is
        // there at once
        // (the improvement can be turned off: retail draws them at their tick positions)
        self.cam.tick_alpha = if self.settings.smooth_motion() {
            (self.acc * TICK_HZ).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let drawn = self.world.members_here().next().map(|m| {
            let (x, y) = ll_render::drawn_at(m, self.cam.tick_alpha);
            Vec2::new(x as f32 / CELL as f32, y as f32 / CELL as f32)
        });
        if let Some(p) = drawn {
            if self.follow_level != self.world.level.index {
                self.follow_level = self.world.level.index;
                // level entry clears the cursor mode and its lit part (`$17FB8`)
                self.set_mode(None);
                self.follow.look_at(p);
                self.cam.focus = p;
            }
            self.follow.track(p);
            self.follow.update(&mut self.cam, dt);
            ll_input::clamp_focus(&mut self.cam, &self.world);
        }
    }

    /// Keep the cursor on the same item: newly picked up, remember which object it is; when
    /// the inventory has shifted, find its slot again; when no slot holds it any more (eaten,
    /// thrown, burnt out, put down, the wizard died…), clear the cursor. Run after every
    /// click and every tick.
    fn follow_held(&mut self) {
        let slot = |s: usize| self.world.slot(ME, s);
        match (self.held, self.held_item) {
            (None, _) => self.held_item = None,
            (Some(s), None) => {
                self.held_item = slot(s);
                if self.held_item.is_none() {
                    self.held = None;
                }
            }
            (Some(s), Some(obj)) if slot(s) == Some(obj) => {}
            (Some(_), Some(obj)) => {
                self.held = (0..ll_sim::items::SLOTS).find(|&k| slot(k) == Some(obj));
                if self.held.is_none() {
                    self.held_item = None;
                }
            }
        }
    }

    fn wizard(&self) -> bool {
        !self.world.party.is_empty()
    }

    /// Change the wizard's step size by `n` increments of `STEP_INC` units.
    fn change_step(&mut self, n: i32) {
        let Some(m) = self.world.party.get_mut(ME) else {
            return;
        };
        let k = (m.step + STEP_INC / 2) / STEP_INC + n;
        m.step = (k * STEP_INC).clamp(STEP_INC, STEP_MAX);
    }

    /// Change the wizard's magic level by `n` (0 up to the rules' level cap).
    fn change_magic(&mut self, n: i32) {
        let max = self.world.rules.rules().party.max_level;
        if let Some(m) = self.world.party.get_mut(ME) {
            m.sheet.magic_level = (m.sheet.magic_level + n).clamp(0, max);
        }
    }

    /// Select a tool, or go back to the normal cursor when it is already selected.
    fn toggle_tool(&mut self, t: Tool) {
        self.tool = if self.tool == Some(t) { None } else { Some(t) };
        if self.tool.is_some() {
            self.set_mode(None);
        }
    }

    /// The cursor mode the leader's panel buttons turned on.
    fn mode(&self) -> Option<Mode> {
        self.panel_input.get(self.leader).and_then(|c| c.mode)
    }

    fn set_mode(&mut self, mode: Option<Mode>) {
        if let Some(c) = self.panel_input.get_mut(self.leader) {
            c.mode = mode;
        }
    }

    /// Open or close the inventory; opening clears the cursor mode and its lit part (retail
    /// opens the inventory screen: `$A72A`, `$A730`).
    fn set_inventory(&mut self, open: bool) {
        self.inventory = open;
        if open {
            self.set_mode(None);
        }
    }

    /// Is window pixel `p` on any panel (the stand-ins or the player panels)?
    fn on_panel(&self, p: (f32, f32)) -> bool {
        let Some(st) = &self.state else {
            return false;
        };
        let size = st.win.size();
        st.hud.covers(p, size, self.cam.zoom)
            || st.panels.as_ref().is_some_and(|q| q.covers(p, size))
    }

    /// The window size and the cursor, when the cursor is on the world (not on a panel).
    fn world_cursor(&self) -> Option<((u32, u32), (f32, f32))> {
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        (!self.on_panel(c)).then_some((st.win.size(), c))
    }

    /// What a click with the normal cursor would do to the object under it.
    fn intent(&self) -> Option<Intent> {
        let (size, c) = self.world_cursor()?;
        if !self.wizard() || self.shift || self.ctrl {
            return None;
        }
        let holding = self.held.and_then(|s| self.world.slot(ME, s));
        match self.mode() {
            Some(m) => pick_mode_intent(&self.world, &self.cam, (size, c), ME, m, holding),
            None => pick_intent(&self.world, &self.cam, size, c, ME, holding),
        }
    }

    /// Show sign `i`'s message (if it has one), as retail does: in the level palette's box,
    /// all dark when the sign's cell is dark (`msg_dark` `$1C1E`, docs/ui.md, Messages).
    fn read(&mut self, i: usize) {
        let Some(lines) = self.world.message(i) else {
            return;
        };
        self.shown = Some(lines.to_vec());
        let (cx, cy) = self.world.level.objects[i].cell();
        let pal = self.world.data.levels[self.world.level.index].palette;
        self.shown_sign = Some((pal, self.world.level.light(cx, cy) == 0));
    }

    /// The object the cursor is on, as the current tool (or the normal cursor) sees it.
    fn hovered(&self) -> Option<usize> {
        let (size, c) = self.world_cursor()?;
        match self.tool {
            Some(Tool::Operate) => {
                pick_where(&self.world, &self.cam, size, c, |_, o| o.beh.operable())
            }
            Some(Tool::Inspect) => pick_any(&self.world, &self.cam, size, c),
            Some(Tool::Damage) => pick_where(&self.world, &self.cam, size, c, |_, o| {
                o.monster.as_ref().is_some_and(|a| a.hp != 0)
            }),
            Some(Tool::Teleport) => None,
            None if self.wizard() => {
                // a cast's target object (the attack/use cursor with a spell item, or the
                // context cursor's cast)
                let casting = self.mode() == Some(Mode::AttackUse) && self.spell_item().is_some();
                let aim = if casting {
                    self.cast_preview()
                        .filter(|(_, c)| *c != CastClick::Refused)
                        .map(|(a, _)| a)
                } else {
                    self.context_cast()
                };
                if casting || aim.is_some() {
                    return match aim?.target? {
                        CastTarget::Object(i) => Some(i),
                        CastTarget::Member(_) => None,
                    };
                }
                self.intent().map(Intent::object)
            }
            None => {
                pick(&self.world, &self.cam, size, c).filter(|&i| self.world.message(i).is_some())
            }
        }
    }

    /// A left click. When it changes which slot is on the cursor (a pick-up, a swap, a
    /// put-back), the cursor learns the new item.
    fn click(&mut self) {
        let before = self.held;
        self.click_inner();
        if self.held != before {
            self.held_item = None;
        }
        self.follow_held();
    }

    fn click_inner(&mut self) {
        if self.shown.take().is_some() {
            return;
        }
        let (Some(st), Some(c)) = (&self.state, self.cursor) else {
            return;
        };
        let size = st.win.size();
        if let Some(z) = st.hud.zone_at(c, size, self.cam.zoom) {
            self.panel_click(z);
            return;
        }
        let hit = st.panels.as_ref().and_then(|p| p.hit(c, size));
        if let Some((m, b)) = hit {
            self.player_panel_click(m, b);
            return;
        }
        if self.on_panel(c) {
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
                self.world.move_member_to(ME, level, x, y);
            }
            Some(Tool::Operate) => {
                if let Some(i) = self.hovered() {
                    self.world.debug_use(i);
                }
            }
            Some(Tool::Inspect) => {
                if let Some(i) = self.hovered() {
                    self.shown = Some(self.world.describe(i));
                    self.shown_sign = None;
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
            None if self.wizard() => self.world_click(),
            None => {
                if let Some(i) = self.hovered() {
                    self.read(i);
                }
            }
        }
    }

    /// A click on the world with the normal cursor (no tool): what `planned_click` says, and
    /// in a forced cursor mode the mode's `acted` once it gave an order.
    fn world_click(&mut self) {
        let Some(plan) = self.planned_click() else {
            return;
        };
        let forced = !self.shift && !self.ctrl && self.mode().is_some();
        if self.act(plan) && forced {
            self.panel_input[self.leader].acted();
        }
    }

    /// What a left click on the world would do now, for the wizard's normal cursor: the
    /// pointer is the gauntlet exactly when there is something (`pointer_target`). Retail
    /// takes a click only on a cell the leader sees (`ll_input::Sight`: objects by the point
    /// a click on them stands for, the floor by its cell; a click on a wall face means the
    /// floor in front of it, `ll_input::floor_click`); a refused click does nothing. Walking
    /// is the exception (D-C11): it goes to any floor point of the map, seen or not, a wall
    /// face meaning the floor in front of it (`ll_input::walk_click`).
    /// - Shift: throw the item on the cursor or in the hand at the floor point; Ctrl: shoot
    ///   there with a ready bow.
    /// - A forced cursor mode (party.md, Commands and the leader; interaction.md, From click
    ///   to action), only that mode's own action: walk and formation walk to any floor point; take takes an item or pulls a lever; attack/use with a scroll
    ///   or book casts (command 8, `cast_preview`), else attacks a creature, uses the hand item
    ///   on what takes it, or at a floor point shoots (a bow) or walks (`ui_cmd_attack`,
    ///   interaction.md O12, a wall face included); put/throw puts near (not on a wall face,
    ///   `$B50A`–`$B51A`) or throws; examine reads, drinks or eats.
    /// - The context cursor (D-C11): a cast at a figure it fits (`context_cast`), else the
    ///   object's intent (`ll_input::pick_intent`), else the floor: the item on the cursor put
    ///   down there (seen floor, not a wall face), or a walk (anywhere on the map).
    fn planned_click(&self) -> Option<WorldClick> {
        let (size, c) = self.world_cursor()?;
        if !self.wizard() || self.tool.is_some() {
            return None;
        }
        let me = self.leader;
        let sight = ll_input::Sight::of(&self.world, me);
        let floor = ll_input::floor_click(&self.world, &self.cam, size, c, &sight);
        // walking goes anywhere on the map, seen or not (unlike retail's visible cells)
        let walk = ll_input::walk_click(&self.world, &self.cam, size, c);
        let item = self.held.is_some() || self.world.slot(me, HAND).is_some();
        if self.shift {
            return floor.filter(|_| item).map(|f| WorldClick::Throw(f.point));
        }
        if self.ctrl {
            return floor
                .filter(|_| self.world.can_shoot(me))
                .map(|f| WorldClick::Shoot(f.point));
        }
        let Some(mode) = self.mode() else {
            if let Some(aim) = self.context_cast() {
                return Some(WorldClick::Cast(aim));
            }
            if let Some(i) = self.intent() {
                return Some(WorldClick::Intent(i));
            }
            if self.held.is_some() {
                let f = floor.filter(|f| f.walks())?;
                return Some(WorldClick::Put(f.point));
            }
            return walk.map(WorldClick::Walk);
        };
        // command 8: the attack/use cursor with a scroll or book casts (magic.md, The click)
        if mode == Mode::AttackUse && self.spell_item().is_some() {
            return self
                .cast_preview()
                .filter(|(_, click)| *click != CastClick::Refused)
                .map(|(aim, _)| WorldClick::Cast(aim));
        }
        let intent = self.intent();
        match (mode, intent) {
            // one member: a formation walk is a walk (the leader walks, nobody follows)
            (Mode::Walk | Mode::Formation, _) => walk.map(WorldClick::Walk),
            (Mode::Take, Some(i @ (Intent::Take(_) | Intent::Operate(_))))
            | (Mode::AttackUse, Some(i @ (Intent::Attack(_) | Intent::Use(_))))
            | (Mode::Examine, Some(i @ (Intent::Read(_) | Intent::Drink(_)))) => {
                Some(WorldClick::Intent(i))
            }
            (Mode::AttackUse, _) => floor.map(|f| WorldClick::ShootOrWalk(f.point)),
            (Mode::PutThrow, _) => floor
                .filter(|f| item && (f.puts() || !self.world.put_near(me, f.point.0, f.point.1)))
                .map(|f| WorldClick::PutOrThrow(f.point)),
            _ => None,
        }
    }

    /// Carry out a planned world click (`planned_click`). Whether it gave an order.
    fn act(&mut self, plan: WorldClick) -> bool {
        let me = self.leader;
        match plan {
            WorldClick::Cast(aim) => self.cast_click(aim),
            WorldClick::Intent(Intent::Read(i)) => {
                self.read(i);
                true
            }
            WorldClick::Intent(Intent::Attack(i)) => self.world.order_attack(me, i),
            WorldClick::Intent(Intent::Take(i)) => self.world.order_take(me, i),
            WorldClick::Intent(Intent::Operate(i)) => self.world.order_operate(me, i),
            WorldClick::Intent(Intent::Use(i)) => {
                (self.bring_to_hand() || self.world.slot(me, HAND).is_none())
                    && self.world.order_use(me, i)
            }
            WorldClick::Intent(Intent::Drink(i)) => self.world.order_examine(me, i),
            WorldClick::Walk((x, y)) => {
                self.world.order_walk(me, x, y);
                true
            }
            WorldClick::Put((x, y)) => self.bring_to_hand() && self.world.order_put(me, x, y),
            WorldClick::PutOrThrow((x, y)) => {
                self.bring_to_hand() && self.world.order_put_or_throw(me, x, y)
            }
            WorldClick::Throw((x, y)) => self.bring_to_hand() && self.world.order_throw(me, x, y),
            WorldClick::Shoot((x, y)) => self.world.order_shoot(me, x, y),
            // command 6 at a floor point: the bow shoots there, anything else walks there
            // (the attack with no target, `ui_cmd_attack`; interaction.md, O12)
            WorldClick::ShootOrWalk((x, y)) => {
                if !self.world.order_shoot(me, x, y) {
                    self.world.order_walk(me, x, y);
                }
                true
            }
        }
    }

    /// A left click on member `m`'s player panel, on button `b`: that member becomes the
    /// leader (with the wizard alone, it is) and presses the button (ui.md, Buttons:
    /// `$A68A`, `$A7DA`). A press leaves the tools.
    fn player_panel_click(&mut self, m: usize, b: Option<Button>) {
        if m >= self.panel_input.len() {
            return;
        }
        if m != self.leader {
            // retail has one cursor mode, reset to 0 on a leader change (`$A67E`): the old
            // leader's goes, the new one starts with none
            self.set_mode(None);
            self.leader = m;
            self.set_mode(None);
        }
        let (Some(b), Some(c)) = (b, self.panel_input.get_mut(m)) else {
            return;
        };
        c.press(&mut self.world, m, b, self.clock);
        self.tool = None;
    }

    /// Would a left click on the world act now (retail's gauntlet, ui.md, The pointer)? Exactly
    /// when `planned_click` has something to do (D-C11).
    fn pointer_target(&self) -> bool {
        self.planned_click().is_some()
    }

    /// Set the window's pointer for this frame: the tools' crosshair; with player panel art
    /// and the wizard, retail's sword or gauntlet in the level's palette, each of its
    /// pixels the player panel scale square (a retail pixel), its hotspot the bake's (made
    /// into window cursors once); else the system's arrow. Over the game menu the sword.
    fn update_pointer(&mut self, el: &ActiveEventLoop) {
        let target = !self.menu.is_open() && self.pointer_target();
        let pal = self.world.data.levels[self.world.level.index].palette;
        let (wizard, tool) = (self.wizard(), self.tool.is_some() && !self.menu.is_open());
        let scale = self.scales().panel;
        let Some(st) = &mut self.state else { return };
        let mut want = if tool {
            Pointer::Crosshair
        } else if wizard && st.panels.is_some() {
            Pointer::Retail(target, pal, scale)
        } else {
            Pointer::Arrow
        };
        if self.pointer == Some(want) {
            return;
        }
        if let Pointer::Retail(t, p, s) = want
            && !self.pointers.contains_key(&(t, p, s))
        {
            let made = st
                .panels
                .as_mut()
                .and_then(|q| q.art.pointer(t, p))
                .and_then(|(img, (hx, hy))| {
                    let f = s;
                    let (w, h) = (img.w * f, img.h * f);
                    let mut rgba = vec![0u8; (w * h * 4) as usize];
                    for y in 0..h {
                        for x in 0..w {
                            let i = (((y / f) * img.w + x / f) * 4) as usize;
                            let o = ((y * w + x) * 4) as usize;
                            rgba[o..o + 4].copy_from_slice(&img.rgba[i..i + 4]);
                        }
                    }
                    let hot = (hx as u32 * f, hy as u32 * f);
                    let src = winit::window::CustomCursor::from_rgba(
                        rgba,
                        w as u16,
                        h as u16,
                        hot.0 as u16,
                        hot.1 as u16,
                    );
                    src.ok().map(|src| el.create_custom_cursor(src))
                });
            match made {
                Some(c) => {
                    self.pointers.insert((t, p, s), c);
                }
                None => want = Pointer::Arrow,
            }
        }
        match want {
            Pointer::Arrow => st.win.window.set_cursor(winit::window::CursorIcon::Default),
            Pointer::Crosshair => st
                .win
                .window
                .set_cursor(winit::window::CursorIcon::Crosshair),
            Pointer::Retail(t, p, s) => {
                if let Some(c) = self.pointers.get(&(t, p, s)) {
                    st.win.window.set_cursor(c.clone());
                }
            }
        }
        self.pointer = Some(want);
    }

    /// Put the item on the cursor into the hand (`cursor::bring_to_hand`).
    fn bring_to_hand(&mut self) -> bool {
        cursor::bring_to_hand(&mut self.world, ME, &mut self.held)
    }

    /// The spell item a cast click would use (magic.md, The click): the item on the cursor
    /// (the click puts it into the hand first), else the hand item, if it is a scroll or a
    /// book and the game has magic.
    fn spell_item(&self) -> Option<usize> {
        if !self.world.rules.rules().magic.available {
            return None;
        }
        let item = match self.held {
            Some(s) => self.world.slot(self.leader, s)?,
            None => self.world.slot(self.leader, HAND)?,
        };
        let kind = self.world.level.objects[item].item_kind();
        matches!(kind, Some(ItemKind::Scroll | ItemKind::Book)).then_some(item)
    }

    /// Where a cast click at the cursor aims, and what it would do (`World::cast_click`).
    fn cast_preview(&self) -> Option<(ll_input::CastAim, CastClick)> {
        let item = self.spell_item()?;
        let (size, c) = self.world_cursor()?;
        let aim = ll_input::cast_aim(&self.world, &self.cam, size, c, self.leader);
        let (x, y) = aim.point;
        let click = self.world.cast_click(self.leader, item, x, y, aim.target);
        Some((aim, click))
    }

    /// The cast the context cursor makes (D-C11): with nothing on the cursor and a scroll or
    /// book in the hand, a click on a figure is retail's cast click when the spell fits it:
    /// a castable spell that acts on a member, on a party member; any other castable spell,
    /// on a creature; a book whose page can't be cast turns its page on either. Anything
    /// else (the floor, items, levers, a member with a ball spell…) keeps its plain meaning,
    /// so the wizard still walks; the attack/use cursor casts anywhere.
    fn context_cast(&self) -> Option<ll_input::CastAim> {
        if self.held.is_some() || self.shift || self.ctrl || self.mode().is_some() {
            return None;
        }
        let (aim, click) = self.cast_preview()?;
        if !aim.on_figure {
            return None;
        }
        cursor::context_cast_fits(&self.world, self.leader, &aim, click).then_some(aim)
    }

    /// A cast click (the attack/use cursor with a spell item, or `context_cast`): the item on
    /// the cursor goes into the hand, then `World::order_cast`. A click the sim would refuse
    /// (not visible, spent, above the caster's level) does nothing, as retail. Whether it did
    /// something.
    fn cast_click(&mut self, aim: ll_input::CastAim) -> bool {
        let Some(item) = self.spell_item() else {
            return false;
        };
        let (x, y) = aim.point;
        if self.world.cast_click(self.leader, item, x, y, aim.target) == CastClick::Refused {
            return false;
        }
        self.bring_to_hand()
            && self.world.order_cast(self.leader, x, y, aim.target) != CastClick::Refused
    }

    /// A click on a panel.
    fn panel_click(&mut self, z: Zone) {
        let w = &mut self.world;
        match z {
            Zone::Menu(n, col) => {
                let magic = has_magic(w);
                match menu(magic).get(n) {
                    Some(&l @ (Line::Step | Line::Magic)) => {
                        // the arrows
                        let line = &menu_lines(&w.party[ME], magic)[n];
                        let at = |ch| line.find(ch).map(|i| line[..i].chars().count());
                        let d = match col {
                            c if c.is_some() && c == at('<') => -1,
                            c if c.is_some() && c == at('>') => 1,
                            _ => return,
                        };
                        if l == Line::Step {
                            self.change_step(d);
                        } else {
                            self.change_magic(d);
                        }
                    }
                    Some(Line::Tool(t)) => self.toggle_tool(*t),
                    Some(Line::Recharge) => {
                        w.recharge_scrolls(ME);
                    }
                    Some(Line::Damage) | None => {}
                }
            }
            Zone::Slot(t) => cursor::slot_click(w, ME, &mut self.held, t),
            Zone::Content(k) => cursor::content_click(w, ME, &mut self.held, k),
            Zone::Body => match self.held.take() {
                Some(s) => {
                    w.consume(ME, s);
                }
                None => self.set_inventory(!self.inventory),
            },
            Zone::Rotate(n) => {
                w.rotate_ring(ME, n);
                self.held = None;
            }
            Zone::Eat => {
                w.consume(ME, HAND);
            }
            Zone::Torch => {
                w.toggle_torch(ME);
            }
            Zone::Sleep => {
                let asleep = w.party[ME].asleep;
                w.set_asleep(ME, !asleep);
            }
        }
    }

    /// Esc: close the message, else drop the item off the cursor, else close the
    /// inventory, else leave the tool; false when there was nothing to close.
    fn escape(&mut self) -> bool {
        if self.shown.take().is_some() || self.held.take().is_some() {
            return true;
        }
        if self.inventory {
            self.inventory = false;
            return true;
        }
        if self.mode().is_some() {
            self.set_mode(None);
            return true;
        }
        if let Some(t) = self.tool {
            self.toggle_tool(t);
            return true;
        }
        false
    }

    /// A key while the game menu is open: it takes them all. A held key repeats only the
    /// moves (up, down, left, right): a held Esc or Enter acts once.
    fn menu_key(&mut self, el: &ActiveEventLoop, code: KeyCode, repeat: bool) {
        use menu::Key;
        let k = match code {
            KeyCode::ArrowUp | KeyCode::KeyW => Key::Up,
            KeyCode::ArrowDown | KeyCode::KeyS => Key::Down,
            KeyCode::ArrowLeft | KeyCode::KeyA => Key::Left,
            KeyCode::ArrowRight | KeyCode::KeyD => Key::Right,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => Key::Enter,
            KeyCode::Escape | KeyCode::Backspace => Key::Back,
            KeyCode::KeyP if !repeat => {
                // P again resumes, from any page
                self.menu.close();
                return;
            }
            _ => return,
        };
        if repeat && matches!(k, Key::Enter | Key::Back) {
            return;
        }
        let o = self.menu.key(k, &mut self.settings);
        self.menu_outcome(el, o);
    }

    fn key(&mut self, code: KeyCode, repeat: bool) {
        let tool_key = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
        ]
        .iter()
        .position(|&k| k == code);
        let wizard = self.wizard();
        match code {
            KeyCode::Enter | KeyCode::NumpadEnter if self.shown.is_some() => self.shown = None,
            // Esc closes what is open, one thing per press; with nothing left it asks whether
            // to quit (D-C14)
            KeyCode::Escape if !repeat => {
                if !self.escape() {
                    self.open_menu();
                    self.menu.open_alone(Page::ConfirmQuit);
                }
            }
            KeyCode::KeyP if !repeat => self.open_menu(),
            KeyCode::KeyR => ll_input::reset_view(&mut self.cam),
            KeyCode::Tab if !repeat => {
                let has_panels = self.state.as_ref().is_some_and(|s| s.panels.is_some());
                if has_panels {
                    self.settings.cycle(Id::Layout, 1);
                    self.setting_changed(Id::Layout);
                }
            }
            KeyCode::Comma if wizard => self.change_step(-1),
            KeyCode::Period if wizard => self.change_step(1),
            KeyCode::KeyI if wizard && !repeat => self.set_inventory(!self.inventory),
            KeyCode::KeyF if wizard && !repeat => self.panel_click(Zone::Eat),
            KeyCode::KeyT if wizard && !repeat => self.panel_click(Zone::Torch),
            KeyCode::BracketLeft if wizard => self.panel_click(Zone::Rotate(-1)),
            KeyCode::BracketRight if wizard => self.panel_click(Zone::Rotate(1)),
            _ if !repeat && wizard && tool_key.is_some() => {
                self.toggle_tool(TOOLS[tool_key.unwrap()].0);
            }
            KeyCode::Digit5 if !repeat && wizard && has_magic(&self.world) => {
                self.world.recharge_scrolls(ME);
            }
            _ => {}
        }
    }
}

/// The monitor under the window's centre, from the window's real position (winit's
/// `current_monitor` on X11 is a cached guess that goes stale when the window is dragged
/// to another monitor).
fn monitor_under(w: &winit::window::Window) -> Option<winit::monitor::MonitorHandle> {
    let p = w.outer_position().ok()?;
    let sz = w.outer_size();
    let c = (p.x + sz.width as i32 / 2, p.y + sz.height as i32 / 2);
    w.available_monitors().find(|m| {
        let (mp, ms) = (m.position(), m.size());
        (mp.x..mp.x + ms.width as i32).contains(&c.0)
            && (mp.y..mp.y + ms.height as i32).contains(&c.1)
    })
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
                    // Alt+Enter toggles fullscreen anywhere, menu open or not (saved like
                    // the menu's window mode)
                    ElementState::Pressed
                        if self.alt && matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) =>
                    {
                        if !event.repeat {
                            self.settings.cycle(Id::WindowMode, 1);
                            self.setting_changed(Id::WindowMode);
                        }
                    }
                    ElementState::Pressed if self.menu.is_open() => {
                        self.menu_key(el, code, event.repeat)
                    }
                    ElementState::Pressed => {
                        self.key(code, event.repeat);
                        // (P may just have opened the menu)
                        if !self.menu.is_open() {
                            self.controls.press(code);
                        }
                    }
                    ElementState::Released => self.controls.release(code),
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = (position.x as f32, position.y as f32);
                self.cursor = Some(p);
                if let Some(s) = &self.state
                    && self.menu.is_open()
                    && let Some((line, _)) = s.menu.at(p, s.win.size())
                {
                    self.menu.hover(line);
                }
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::ModifiersChanged(m) => {
                self.shift = m.state().shift_key();
                self.ctrl = m.state().control_key();
                self.alt = m.state().alt_key();
            }
            // the game menu takes every click; outside it, nothing happens
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } if self.menu.is_open() => {
                let hit = self
                    .state
                    .as_ref()
                    .zip(self.cursor)
                    .and_then(|(s, c)| s.menu.at(c, s.win.size()));
                if let Some((line, col)) = hit {
                    let sc = self.scales();
                    let o = self.menu.click(line, col, &mut self.settings, &sc);
                    self.menu_outcome(el, o);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => self.click(),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                for c in &mut self.panel_input {
                    c.release();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                // right click: on a player panel, open or close the inventory (retail opens
                // that member's inventory screen, clearing the lit part: `$A730`); anywhere,
                // put the cursor item back
                self.held = None;
                let on_player_panel = self.state.as_ref().zip(self.cursor).is_some_and(|(s, c)| {
                    s.panels.as_ref().is_some_and(|p| p.covers(c, s.win.size()))
                });
                if on_player_panel {
                    self.set_inventory(!self.inventory);
                }
            }
            WindowEvent::MouseWheel { .. } if self.menu.is_open() => {}
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                ll_input::wheel_zoom(&mut self.cam, d);
            }
            WindowEvent::RedrawRequested => {
                self.update();
                self.update_pointer(el);
                self.cam.highlight = if self.menu.is_open() {
                    None
                } else if self.wizard() || self.tool.is_some() {
                    self.hovered()
                } else {
                    None
                };
                let time = self.start.elapsed().as_secs_f32();
                let magic = has_magic(&self.world);
                let lines = self.world.party.first().map(|m| menu_lines(m, magic));
                let v = View {
                    member: self.wizard().then_some(ME),
                    inventory: self.inventory,
                    held: self.held,
                    menu: lines.as_deref().map(|l| {
                        let tool = self
                            .tool
                            .and_then(|t| TOOLS.iter().position(|&(x, _)| x == t));
                        (l, menu_style(tool, magic))
                    }),
                    message: None,
                    cursor: self.cursor,
                    left: 8,
                };
                let sc = self.scales();
                let Some(s) = &mut self.state else { return };
                let mut v = v;
                s.hud.set_scale(sc.plaque);
                v.message = self.shown.as_deref().map(|l| {
                    let style = match self.shown_sign {
                        Some((pal, dark)) => s.hud.sign_style(pal, dark),
                        None => ui::Style::Plaque,
                    };
                    (l, style)
                });
                if let Some(p) = &mut s.panels {
                    p.scale = sc.panel;
                    p.layout = PartyLayout(self.settings.layout().min(p.art.layouts().max(1) - 1));
                    v.left = p.left_edge();
                }
                s.menu.update(&s.win.gpu, &self.menu, &self.settings, &sc);
                let Some(frame) = s.win.frame() else { return };
                let view = frame.texture.create_view(&Default::default());
                let (w, h) = s.win.size();
                if let Err(e) =
                    s.renderer
                        .render(&s.win.gpu, &self.world, &self.cam, &view, w, h, time)
                {
                    eprintln!("render: {e:#}");
                }
                if let Some(p) = &mut s.panels {
                    p.update(
                        &s.win.gpu,
                        &self.world,
                        &self.panel_input,
                        self.leader,
                        (w, h),
                    );
                    p.draw(&s.win.gpu, &view, w, h);
                }
                s.hud
                    .update(&s.win.gpu, &self.world, &v, (w, h), self.cam.zoom);
                s.hud.draw(&s.win.gpu, &view, w, h, self.cam.zoom);
                s.menu.draw(&s.win.gpu, &view, w, h);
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

/// `--cast`: the wizard takes the spell item holding `spell` into its hand (a scroll, or a
/// book opened at that page) and makes a cast click at `at` (cells), on what is there
/// (`World::cast_target_at`), as the attack/use cursor would.
fn cast_at_start(world: &mut World, spell: &str, (x, y): (f32, f32)) -> Result<()> {
    let id = (world.rules.rules().magic)
        .spell_id(spell)
        .with_context(|| format!("no spell {spell:?}"))?;
    let has = |w: &World, i: usize| w.level.objects[i].spell() == Some(id);
    let (k, page) = (0..SLOTS)
        .find_map(|k| {
            let i = world.slot(ME, k)?;
            if has(world, i) {
                return Some((k, None));
            }
            let n = world.contents(i).iter().position(|&p| has(world, p))?;
            Some((k, Some(n)))
        })
        .with_context(|| format!("the wizard carries no {spell}"))?;
    if k != HAND && !world.move_slot(ME, k, HAND) {
        bail!("--cast: can't take the {spell} into the hand");
    }
    if let (Some(n), Some(book)) = (page, world.slot(ME, HAND)) {
        world.level.objects[book].page = n as u8;
    }
    let (px, py) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
    let target = world.cast_target_at(px, py);
    match world.order_cast(ME, px, py, target) {
        CastClick::Ordered | CastClick::Altar => Ok(()),
        c => bail!("--cast {spell}: {c:?}"),
    }
}

/// `--shoot`: the hand item goes into the pack, a new bow (50 charges) into the hand, and it
/// shoots once at the floor point `at` (cells), as a Ctrl+click.
fn shoot_at_start(world: &mut World, (x, y): (f32, f32)) -> Result<()> {
    if world.slot(ME, HAND).is_some() {
        let moved = (1..SLOTS).any(|k| world.slot(ME, k).is_none() && world.move_slot(ME, HAND, k));
        anyhow::ensure!(moved, "--shoot: no free pack slot for the hand item");
    }
    world
        .give_new_item(
            ME,
            "tbow",
            HAND,
            serde_json::json!({"charges": 50, "max": 50}),
        )
        .context("--shoot: no bow type")?;
    let (px, py) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
    anyhow::ensure!(
        world.order_shoot(ME, px, py),
        "--shoot: the bow doesn't fire"
    );
    Ok(())
}

/// Where the wizard stands (cells), if there is one on the current level.
fn wizard_at(world: &World) -> Option<Vec2> {
    world
        .members_here()
        .next()
        .map(|m| Vec2::new(m.body.x as f32 / CELL as f32, m.body.y as f32 / CELL as f32))
}

/// A line of the wizard panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    /// The step size, with arrows.
    Step,
    /// The magic level, with arrows (a game with magic).
    Magic,
    /// The damage taken in all.
    Damage,
    Tool(Tool),
    /// Recharge every carried scroll (a game with magic; key 5).
    Recharge,
}

/// The wizard panel's lines, in order: the step size, the magic level, the damage taken, the
/// tools, RECHARGE; the magic ones only in a game with magic.
fn menu(magic: bool) -> Vec<Line> {
    let mut v = vec![Line::Step];
    if magic {
        v.push(Line::Magic);
    }
    v.push(Line::Damage);
    v.extend(TOOLS.iter().map(|&(t, _)| Line::Tool(t)));
    if magic {
        v.push(Line::Recharge);
    }
    v
}

/// Does the world's game have magic (the wizard panel's magic lines)?
fn has_magic(w: &World) -> bool {
    w.rules.rules().magic.available
}

/// The wizard panel's text (`menu`): the step size in percent of a cell per tick and the
/// magic level, with arrows to change them, the damage taken in all, the tools with their
/// keys, RECHARGE with its key.
fn menu_lines(m: &ll_sim::party::Member, magic: bool) -> Vec<String> {
    let pct = m.step as f32 * 100.0 / CELL as f32;
    menu(magic)
        .into_iter()
        .map(|l| match l {
            Line::Step => format!("STEP: < {} >", trim_pct(pct)),
            Line::Magic => format!("MAGIK: < {} >", m.sheet.magic_level),
            Line::Damage => format!("DMG: {}", m.damage_taken),
            Line::Tool(t) => {
                let k = TOOLS.iter().position(|&(x, _)| x == t).unwrap_or(0);
                format!("{} {}", k + 1, TOOLS[k].1)
            }
            Line::Recharge => format!("{} RECHARGE", TOOLS.len() + 1),
        })
        .collect()
}

/// The wizard panel's look: tool `tool` (index into `TOOLS`) selected, a rule under the
/// damage line (the header).
fn menu_style(tool: Option<usize>, magic: bool) -> ui::Style {
    let lines = menu(magic);
    let at = |l: Line| lines.iter().position(|&x| x == l);
    // one rule, under the header; RECHARGE is just another entry (a rule above the last
    // line reads as a help line in our menus)
    let rules = at(Line::Damage).map_or(0, |k| 1 << k);
    ui::Style::Menu {
        selected: tool.and_then(|k| at(Line::Tool(TOOLS[k].0))),
        rules,
        dim: 0,
        title: false,
        look: ui::Look::Orange,
    }
}

/// The wizard's step size, in position units: whole multiples of 16, the lattice monsters
/// move on (6.25 % of a cell), so the wizard never stands between their positions (D-M10),
/// diagonals included (a step moves the full amount on each axis). From 16 to half a cell:
/// a longer step could carry its box past a wall edge between two ticks.
const STEP_INC: i32 = 0x10;
const STEP_MAX: i32 = 0x80;

/// A percentage with up to two decimals and no trailing zeros: 6.25, 12.5, 25.
fn trim_pct(p: f32) -> String {
    let s = format!("{p:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step sizes the panel offers: 16-unit multiples, shown in percent of a cell.
    #[test]
    fn step_sizes_shown() {
        let shown: Vec<String> = (1..=STEP_MAX / STEP_INC)
            .map(|k| trim_pct((k * STEP_INC) as f32 * 100.0 / CELL as f32))
            .collect();
        assert_eq!(
            shown,
            [
                "6.25", "12.5", "18.75", "25", "31.25", "37.5", "43.75", "50"
            ]
        );
    }

    /// The WIZARD panel: the magic level and RECHARGE only in a game with magic, one rule
    /// under the damage line.
    #[test]
    fn wizard_panel_lines() {
        let Some(w) = common::kitted_wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let l = menu_lines(&w.party[ME], true);
        assert_eq!(l[1], "MAGIK: < 4 >");
        assert_eq!(l.last().map(String::as_str), Some("5 RECHARGE"));
        let l = menu_lines(&w.party[ME], false);
        assert_eq!(l.len(), 2 + TOOLS.len());
        assert!(!l.iter().any(|t| t.starts_with("MAGIK")));
        let rules = |magic| match menu_style(Some(0), magic) {
            ui::Style::Menu {
                rules, selected, ..
            } => (rules, selected),
            _ => unreachable!(),
        };
        assert_eq!(rules(true), (1 << 2, Some(3)));
        assert_eq!(rules(false), (1 << 1, Some(2)));
    }

    /// `--cast`: the book holding the spell goes into the hand, open at its page, and the
    /// cast is ordered; a spell the wizard doesn't carry is an error.
    #[test]
    fn a_cast_at_start() {
        let room = "........\n........\n........\n........";
        let Some(mut w) = common::kitted_wizard_in(room, 3.5, 1.5) else {
            return;
        };
        let book = w.slot(ME, 13).unwrap();
        assert!(cast_at_start(&mut w, "HEAL", (3.5, 1.5)).is_ok());
        assert_eq!(w.slot(ME, HAND), Some(book));
        assert_eq!(w.level.objects[book].page, 5);
        assert!(w.casting(ME));
        assert!(cast_at_start(&mut w, "NOTHING", (3.5, 1.5)).is_err());
    }

    /// The run's flags over the file's settings; --size asks for a window, over a
    /// fullscreen in the file.
    #[test]
    fn flags_over_file() {
        let mut file = Settings::default();
        file.set(Id::WindowMode, 1);
        let a = Args {
            layout: Some(1),
            set: vec![("plaque_scale".into(), "2".into())],
            ..Args::default()
        };
        let s = session_settings(&a, &file);
        assert!(s.fullscreen());
        assert_eq!(s.layout(), 1);
        assert_eq!(s.get(Id::PlaqueScale), 2);
        let a = Args {
            size: Some((1024, 600)),
            ..Args::default()
        };
        assert!(!session_settings(&a, &file).fullscreen());
    }
}
