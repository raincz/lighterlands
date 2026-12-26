//! Lighterlands, the game. Runs the world as it is meant to be played: a fixed tick, lit,
//! the player's controls. It starts in the main menu (design.md, Front ends: the main menu)
//! unless a flag sets up a game: retail's title picture and tune, QUICK START | NEW
//! PARTY (retail's quick start; a new game with the quick-start party, design.md, Front ends:
//! the party game, Shadoworlds' Default Squad; character creation, greyed: not yet), LOAD GAME,
//! OPTIONS, QUIT; a game without a modelled party would have a plain NEW GAME there, a
//! camera over the running world. Development controls live in the editor, `ll-editor`.
//!
//!   Q / E   turn a quarter   wheel / Z / X   zoom (within limits)   R   reset the view
//!   click   read a sign   Esc             close (message, cursor item, the open sheets,
//!                                         tool), one per press; with nothing left,
//!                                         asks whether to exit to the main menu (quit
//!                                         from there; a selected body part
//!                                         stays: pressing it again deselects it)
//!   P       pause: the game menu (P again resumes)
//!   F1–F5   choose a formation preset   TAB   pull the formation panel out or put it back
//!   the formation panel (bottom centre, `formation_panel.rs`): right click slides it out or
//!   back (or puts a lifted pawn back); click a miniature to choose that preset; click a
//!   pawn to lift it and a cell to put it (swapping with a pawn there), or drag it there;
//!   Esc puts a lifted pawn back
//!   Alt+Enter  fullscreen / window, anywhere (the menu's window mode, saved)
//!   the game menu (`menu.rs`; the world is paused while it is open): Resume, Save game
//!   (type a name; picking a listed save, or its name, overwrites it after a question),
//!   Load game (asks first), Exit to main menu (asks first), Options (display, sound,
//!   interface, enhancements, debug; kept in the settings file, `settings.rs`); no Quit:
//!   the game is left through the main menu; hover or up / down select, click or Enter activate, left / right (or a
//!   click on < / >) step a setting, Esc goes back a page, P resumes; on a list of saves
//!   the wheel or PageUp / PageDown scroll, Delete deletes the selected save (asks first)
//!   saves (`saves.rs`): named, any number, in `saves/` in the game folder; the
//!   AUTOSAVE is written whenever the view enters another level (not in wizard mode)
//!   with no party (a game without a quick-start party):  WASD / arrows move the view
//!   the party game (no --wizard; design.md, Front ends): the quick-start party, HELVER,
//!   NANOCK, KORVASH and RATHOR, mortal, on the start cell; the view follows the leader to
//!   any level; as wizard mode below, except:
//!     WASD / arrows   the leader walks that way alone (the following off); with the left
//!                     leg (formation walk) chosen, the party following it
//!     the left leg's cursor: the leader walks there, the party following it, each
//!                     member to its corner around wherever the leader is (D-C19); the
//!                     right leg (its press and its cursor) and a plain click on the
//!                     floor: the leader alone, the others staying
//!     no WIZARD panel, tools or wizard keys (, . 1-5)
//!     all four dead: retail's "YOU HAVE FAILED IN YOUR QUEST" after 39 ticks; then a click
//!                     opens the game over's menu: load the latest save, a new game,
//!                     the main menu, quit (D-C10)
//!   with --wizard (design.md, Wizard mode): one fixed character with special powers, the
//!   view follows it
//!     WASD / arrows   walk (relative to the screen)
//!     click, with the normal cursor (ACTION CONTEXT AWARENESS, an Enhancement, on by
//!     default; off, a plain click does nothing, as retail; what it would act on is
//!     highlighted, and the leader's figure pulses the body part whose action it is):
//!       a sign: walk to it and read it; a monster: attack it (walk up and swing, or shoot with a bow);
//!       an item: walk there and take it into the hand; a lever or brick: pull it;
//!       a lock, slot, fountain or altar the hand item fits: use the hand item on it;
//!       a fountain otherwise: drink; anywhere else: walk there (straight, stops at the first
//!       obstacle; on the face of a wall the walker stands beyond, through it to the floor
//!       under the pointer, its cell outlined faintly before the click); with a scroll or
//!       book in the hand (nothing on the cursor): a party
//!       member (the wizard itself) gets a member spell (LIGHT, ARMOUR, STRENGTH, HEAL,
//!       DARKNESS), a monster any other spell, and a book page that can't be cast turns
//!     the player panels (one per member, in the window's corners; the wizard's top left):
//!     retail's pictures (ui.md): the figure, the skull when dead, the away emblem on
//!     another level, the face out of the leader's sight; a left click makes that member
//!     the leader (the one the cursor modes, world clicks and keys act for; dead or alive;
//!     on another level, the game goes there); so do its number key, 1–4 (the
//!     number under its name; the leader's own number opens or closes its sheet), a right
//!     click on its figure in the view, and an order given with its item from the cursor
//!     (the actor leads; D-C41); its body parts are buttons, for the leader:
//!       arrows      rotate the ring of slots (held: again every 0.6 s)
//!       right leg   walk cursor: a click walks there
//!       left leg    walk-in-formation cursor (the party game: the others gather around
//!                   the leader at once and follow it; wizard mode: as walk)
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
//!       head        examine cursor: read (after walking to the sign), drink at a
//!                   fountain, eat or drink food on the floor (then no cursor); in the attack/use cursor with food or a flask
//!                   in hand: eat or drink it now
//!       with no part lit the normal cursor (above) acts
//!     right click on a lit item or creature in the view: its name, until the next right
//!     click, a left click or Esc; the pointer resting on a body part of a player panel:
//!     what it does
//!     right click on a member's panel: its corner flips to that member's inventory sheet
//!     (in the panel's place, from the corner toward the window's centre; all four can be
//!     open; the panel and its buttons are gone until the corner flips back); right click
//!     on the sheet: back to the panel; I: the leader's corner
//!     a sheet (sheets.rs): the pack's 15 slots, the hand, the worn shield, the ring's
//!     arrows (held: again every 0.6 s), the FORCE scales (held: FORCE into the hand item,
//!     or the item into FORCE), the eye (sleep / wake), the mouth, the boxes of a chest or
//!     book in the hand, what the item under the pointer is, the weights and the stats;
//!     the name strip stands for the panel: a click makes the member the leader;
//!     a sheet out of giving reach of the member whose item is on the cursor (else of the
//!     leader) is dimmed and takes no item
//!     an item on the cursor: click (or press and drag from) a slot or a box of the chest
//!       or book in the hand to pick its item up, click another slot or box (or let go
//!       over it) to put it there, swapping (a book's box takes only a scroll, a chest's
//!       anything but a chest), the same one to put it back; another member's slot or box
//!       gives it (in reach); then
//!       the mouth, or a member's panel or sheet's name strip   eat or drink it (a
//!                                        panel or name strip: anything else goes into
//!                                        its hand)
//!       (with ITEMS AS CURSOR, an Enhancement, on by default; off, a world click with an
//!       item on the cursor does nothing, as retail, where only the hand item acts)
//!       click a lock, slot, fountain or altar   its owner uses it, from where it is (the
//!                              hand and the other slots stay)
//!       click the floor        its owner walks there and puts it down (WALK TO DROP, an
//!                              Enhancement, on by default; off, only within reach of
//!                              where it stands, as retail)
//!     F eat or drink the leader's hand item   T light or put out its hand torch
//!     [ / ] rotate its ring of slots
//!   Shadoworlds (both modes; design.md, Shadoworlds: the classic party screens, The corners
//!   replace the strip): in place of Shadowlands' panels and sheets, its members in the
//!   corners from the strip's art (the leader its figure, the others their faces: `strip.rs`)
//!   and its classic inventory screen (`party_screen.rs`), whatever CHEST STORAGE says:
//!     a face          a left click makes that member the leader, the cursor mode kept (the
//!                     formation walk becoming the walk); its two boxes (the hand, slot 1):
//!                     pick the item onto the cursor (a world click then puts or uses it, as
//!                     any item on the cursor), another box of the same member swaps, of
//!                     another member in reach passes it; a right click on any corner
//!                     opens the screen
//!     the figure      (the leader's corner, its boxes beside the hands as above) the
//!                     leader's buttons, as the corner panels' parts: head examine,
//!                     screen-left arm attack/use (held with a torch: light it or put it
//!                     out), screen-right arm take/operate (never put/throw), screen-right
//!                     leg walk, screen-left leg walk in formation; the pointer resting on
//!                     a part: what it does
//!     the screen      all four members: click a slot (or a crate's or medi kit's box) to
//!                     lift its item (its owner becomes the shown member), another to put it
//!                     there (a member out of the shown member's reach takes nothing), an
//!                     occupied one swaps, the item lifted from then on the cursor; a
//!                     member's injector with an item on the cursor: eat or drink it; the
//!                     eye: sleep or wake; a face: show that member (saving and loading:
//!                     the game menu); a right click anywhere, Esc or I: close (the item
//!                     on the cursor goes back; the shown member becomes the leader)
//!     I               open the screen on the leader
//!     the WIZARD panel (top right): the wizard's step size in percent of a cell per tick
//!     (retail 12.5; click < or >, or press , and ., in steps of 6.25 = 16 units, the
//!     monsters' lattice, up to 50), its magic level (< or >; a game with magic), the
//!     time of day (TIME: < or > jumps to the start of the previous or next phase, DAWN,
//!     DAY, DUSK, NIGHT; outdoor levels show it), the damage it has taken in all, then
//!     the cursor tools; tools override the normal cursor;
//!     click a tool or press its number to select it, again to go back to the normal cursor
//!     (Esc also does):
//!       1 TELEPORT   the wizard jumps to the clicked spot
//!       2 OPERATE    use the clicked lever, switch, plate, lock, slot, door or secret wall,
//!                    with no checks
//!       3 INSPECT    show what the clicked object is: state, parameters, gate wiring,
//!                    pending events; on a party member, what decides whether it walks
//!                    (position, step, weight, target, route, orders, states, the next
//!                    step free or what blocks it)
//!       4 DAMAGE     hit the clicked monster for 25 hit points (Shift+click: kill it); it
//!                    dies as from a blow, playing its death and dropping what it carries
//!     and, in a game with magic, 5 RECHARGE (click or press 5): every scroll the wizard
//!     carries, loose or in a book, back to full power
//!
//! usage: lighterlands [--game shadowlands|shadoworlds] [--data <BAKE_DIR>] [--level N]
//!                     [--wizard [--at X,Y] [--tool N] [--inventory] [--press B]
//!                     [--magic N] [--cast SPELL:X,Y] [--shoot X,Y [--gun B:R]] [--companions]
//!                     [--place M:X,Y]... [--spawn TYPE:X,Y]... [--chest]] [--open M]...
//!                     [--hold M:S] [--walk X,Y] [--route X,Y] [--hint X,Y] [--picker LIST]
//!                     [--kill M]... [--hurt M:D]... [--sleep M]... [--time PHASE] [--torch]
//!                     [--size WxH]
//!                     [--set KEY=VALUE]... [--menu PAGE] [--music ID]
//!                     [--title] [--saves DIR] [--save-name NAME] [--no-intro]
//!                     [--cinema ID[:SECONDS]]
//!                     [--shot out.png [--ticks N]]
//!   --game G: play game G (sl/sw for short; default shadowlands), baked or updated first
//!             from gamedata/G/ when needed (gamedata/README.md); --data opens a bake as it is
//!   --level N: start on level N (with --wizard, or a game without a party; a new game
//!             starts on the start level)
//!   --wizard: play the wizard; --at X,Y puts it there (in cells; default: the free spot
//!             nearest the level's centre); --tool N starts with tool N selected;
//!             --inventory starts with the leader's sheet open (Shadoworlds: its inventory
//!             screen, on the leader); --press B presses player
//!             panel button B (0-6, retail's order) at start (repeatable, in order);
//!             --companions: the other quick-start members (MAGICIAN, ORC, PRIEST) join as
//!             idle members beside the wizard (a dev aid for the sheets and giving);
//!             --open M opens member M's sheet (repeatable; Shadoworlds: the screen on the
//!             first one); --place M:X,Y puts member M
//!             at X,Y (cells); --spawn TYPE:X,Y spawns a monster of TYPE at X,Y (cells), as
//!             the SPAWN tool does (repeatable; before --cast and --shoot, which can hit it); --chest puts a new chest into the wizard's hand holding its
//!             spare torch and ration; --hold M:S puts member M's slot S on the cursor
//!             (shots: the sheets dim by its owner's reach); --magic N sets the
//!             wizard's magic level (default the rules', 4: every spell); --cast SPELL:X,Y
//!             takes the scroll or book page of SPELL into the hand and casts it at X,Y
//!             (cells) at start, as a click of the cast cursor (e.g. --cast FIREBALL:22.5,54.5);
//!             --shoot X,Y puts a new bow in the hand (the hand item into the pack) and
//!             shoots it once at the floor point X,Y (cells), as a Ctrl+click (Shadoworlds:
//!             a pistol; with --gun B:R a gun body of frame B with a barrel of frame R in
//!             slot 1, which plays one run of its fire script)
//!   --picker LIST[:PAGE]: the shot shows the WIZARD panel's SPAWN picker (with --wizard):
//!             LIST is monsters, items or an item type (its variants); PAGE from 1
//!   --hint X,Y: the shot puts the pointer at window pixel X,Y: its hint (a right click's
//!             in the view, a hover's on a player panel), what the sheets light under it,
//!             and the outline of the cell the leader's walk would go to (CELL UNDER
//!             CURSOR; off: only on a wall the walk goes through)
//!   --route X,Y: the shot shows the route preview of a walk by the leader to X,Y (cells)
//!   --aim X,Y: the shot shows the aiming line of an arrow the leader would shoot toward
//!             X,Y (cells; locked onto the eight ways as a click's), whatever it holds
//!   --walk X,Y: a formation walk to X,Y (cells) at start, as a left-leg click (the leader
//!             walks there, the party following; in wizard mode the leader alone)
//!   --kill M: member M dies at start, as from a blow (repeatable; a shot of the skull,
//!             --kill 0..3 of the game over)
//!   --hurt M:D: member M takes D damage at start, as from a blow (repeatable; a shot of the
//!             damage numbers: deviations.md D-V21)
//!   --sleep M: member M is put to sleep at start (repeatable; a shot of the sleep pose)
//!   --time PHASE: the day clock at the start of PHASE (dawn, day, dusk, night; default
//!             day, as a new game); outdoor levels show it
//!   --torch: a new full torch, lit, into the leader's hand
//!   --douse: a LIGHT spell on the leader, paused by DOUSE LIGHT (D-C40: the panel's flame
//!             with the pause sign)
//!   --read ID[:N]: sign ID's message opens at start, as a click on it would (Shadoworlds: its
//!             terminal with N characters typed; all when N is left out)
//!   --lamp X,Y: Shadoworlds: the leader's head lamp on (a charged battery given if it has
//!             none), its beam aimed at the cell X,Y as the examine cursor would aim it; the
//!             wizard's own light goes out, so the beam shows alone
//!   --pocket: coins (gold, silver, copper) and keys put away in the leader's purse and
//!             keyring (CHEST STORAGE's; with --sheet-tab purse or keyring to show them)
//!   --yaw DEG: the shot's view turned DEG degrees (as Q/E turn it)
//!   --outro SECONDS: the in-game outro (on the level its final room is, level 13 for
//!             Shadowlands) started at once, shown SECONDS in (a shot), or played (launched)
//!   --no-intro: start in the main menu without the intro
//!   --cinema ID[:SECONDS]: play the bake's sequence ID (intro, ending) at start, then the
//!             main menu; a shot shows it SECONDS in (default 0)
//!   --mount X,Y: as --torch, then the leader hangs it on the wall at X,Y (cells: a torch
//!             point, `ll_sim::items::mount_point`) during the setup and is put back at its
//!             start
//!   --size WxH: a window of this size for this run (over the settings' mode and size)
//!   --set KEY=VALUE: a setting for this run only: KEY its path in the settings file or
//!             its bare name, VALUE as the file writes it, on/off, auto, or the menu's text
//!             (e.g. --set player_panel_scale=3, --set plaque_scale=auto,
//!             --set enhancements.darkness=pitch)
//!   --menu PAGE: start with the game menu open at PAGE (main, quit, options, display,
//!             sound, interface, controls, enhancements, balancing, debug, save, load,
//!             exit, gameover); with
//!             --title, the main menu's page
//!   --music ID: play the bake's music ID (looping; `title`) from the start of a game (the
//!             main menu plays the title tune itself)
//!   --tactics: start with the tactical action open (a shot shows it with sample orders)
//!   --title: start in the main menu even in a shot (no flag that sets up a game with it)
//!   --saves DIR: the saves directory (else the platform's; a shot lists none without it)
//!   --save-name NAME: type NAME into the save page's name (shots of `--menu save`)
//!   --shot: render one frame headless after N ticks and exit; it neither reads nor writes
//!             the settings file (defaults and the flags above only), and shows a game
//!             unless --title

// a release build on Windows is a GUI program: no console window beside the game
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bindings;
mod cinema;
mod cursor;
mod damage;
mod formation_panel;
mod hud;
mod menu;
mod outro;
mod party_screen;
mod player_panel;
mod saves;
mod settings;
mod sheets;
mod strip;
mod sw_art;
mod sw_sheet;
mod tactics;

/// The simulation tests' helpers (a wizard on a synthetic level, items to give), for the
/// front end's own tests.
#[cfg(test)]
#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

use anyhow::{Context, Result, bail};
use bindings::Action;
use hud::{Hud, View, Zone};
use ll_input::{CameraControl, Intent, pick, pick_any, pick_intent, pick_mode_intent, pick_where};
use ll_render::glam::Vec2;
use ll_render::surface::WindowSurface;
use ll_render::winit;
use ll_render::{Camera, Renderer, ui};
use ll_sim::behaviour::ItemKind;
use ll_sim::items::{HAND, Place, SLOTS};
use ll_sim::light::Phase;
use ll_sim::magic::{CastClick, CastTarget};
use ll_sim::panel::{Button, Mode};
use ll_sim::spawn::Spawnable;
use ll_sim::{CELL, Game, World};
use menu::{Menu, MenuLayer, Outcome, Page};
use player_panel::{Control, Panels, Seat};
use settings::{Id, Scales, Settings};
use sheets::{Sheets, Target};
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
    /// Start with the leader's sheet open.
    inventory: bool,
    /// Player panel buttons pressed at start, in order (retail's numbers, 0–6).
    press: Vec<usize>,
    /// The other quick-start members join (`World::spawn_companions`).
    companions: bool,
    /// Members whose sheets are open at start.
    open: Vec<usize>,
    /// Members put somewhere at start: member, x, y (cells).
    place: Vec<(usize, f32, f32)>,
    /// A new chest into the wizard's hand, holding its spare torch and ration.
    chest: bool,
    /// Extra chests filled with assorted items into the wizard's pack (`--chests N`).
    chests: usize,
    /// The tab the sheets open on (`--sheet-tab`; the compact layout).
    sheet_tab: sheets::Tab,
    /// The formation panel pulled out (`--formation open`) or put back (`closed`, the
    /// default).
    formation_open: bool,
    /// A new lit torch into the leader's hand.
    torch: bool,
    douse: bool,
    /// The leader's head lamp on, aimed at this cell (`--lamp X,Y`).
    lamp: Option<(i32, i32)>,
    /// A sign's message open at start, with this many characters typed (`--read ID[:N]`).
    read: Option<(u16, Option<usize>)>,
    pocket: bool,
    /// The tactical action open at start (`--tactics`; in a shot with sample orders).
    tactics: bool,
    /// The shot's view turned this far (radians).
    yaw: Option<f32>,
    /// The leader hangs a new lit torch on the wall here (cells).
    mount: Option<(f32, f32)>,
    /// The item on the cursor at start: member, slot.
    hold: Option<(usize, usize)>,
    /// The wizard's magic level (else the rules' `wizard.magic_level`).
    magic: Option<i32>,
    /// A cast ordered at start: the spell (by name) and the point in cells.
    cast: Option<(String, f32, f32)>,
    shoot: Option<(f32, f32)>,
    /// With `shoot`, in a game with guns: a gun body of this frame with a barrel of this
    /// frame instead of the bow (pistol).
    gun: Option<(u16, u16)>,
    /// A formation walk ordered at start: the leader walks here (cells), the party
    /// following.
    walk: Option<(f32, f32)>,
    /// A shot shows the hint a right click at this window pixel would open (and the outline
    /// of the cell a walk click there goes to, `App::cursor_cell`).
    hint: Option<(f32, f32)>,
    /// A shot shows the WIZARD panel's SPAWN picker: `monsters`, `items` or an item type's
    /// variants (its type name), at a page (from 1).
    picker: Option<(String, usize)>,
    /// A shot shows the route preview the leader would walk to here (cells), whatever the
    /// ROUTE PREVIEW setting.
    route: Option<(f32, f32)>,
    /// A shot shows the aiming line of an arrow from the leader toward here (cells).
    aim: Option<(f32, f32)>,
    /// Members killed at start (they die as from a blow).
    kill: Vec<usize>,
    /// Members hurt at start, as from a blow: member, damage (`--hurt M:D`).
    hurt: Vec<(usize, u32)>,
    /// Monsters spawned at start, as by the SPAWN tool: type, x, y (cells; `--spawn`).
    spawn: Vec<(String, f32, f32)>,
    /// Members asleep at start (`--sleep M`).
    sleep: Vec<usize>,
    /// The window's size (else the settings').
    size: Option<(u32, u32)>,
    /// Settings for this run only (`--set`), as (key, value).
    set: Vec<(String, String)>,
    /// The game menu open at start, at this page (with `--title`, the main menu's page).
    menu: Option<Page>,
    /// Start in the main menu even where the other flags would start a game (shots of it).
    title: bool,
    /// The saves directory (else the platform's; a shot lists none without it).
    saves: Option<PathBuf>,
    /// Typed into the save page's name at start (shots of it).
    save_name: Option<String>,
    /// A music track playing (looped) from start (`audio.json` music id).
    music: Option<String>,
    /// No intro before the main menu.
    no_intro: bool,
    /// The in-game outro started at once; for a shot the moment shown (seconds).
    outro: Option<f32>,
    /// A cinema sequence played at start, and for a shot the moment shown (seconds).
    cinema: Option<(String, f32)>,
    shot: Option<PathBuf>,
    ticks: u64,
    /// The day clock set to the start of this phase at start.
    time: Option<Phase>,
}

impl Args {
    /// Does a flag set up a game to start in (so the main menu is skipped)? `--menu` counts:
    /// it opens the game menu over a game (with `--title`, the main menu's page instead).
    fn sets_up_game(&self) -> bool {
        self.wizard
            || self.level.is_some()
            || self.inventory
            || !self.press.is_empty()
            || !self.open.is_empty()
            || self.hold.is_some()
            || self.torch
            || self.mount.is_some()
            || self.outro.is_some()
            || self.walk.is_some()
            || self.hint.is_some()
            || self.picker.is_some()
            || self.route.is_some()
            || self.aim.is_some()
            || !self.kill.is_empty()
            || !self.hurt.is_empty()
            || self.time.is_some()
            || (self.menu.is_some() && !self.title)
    }

    /// Does the run start in the main menu? Unless a flag sets up a game; a shot shows a
    /// game unless `--title` asks for the main menu.
    fn starts_in_title(&self) -> bool {
        self.title || (self.shot.is_none() && !self.sets_up_game())
    }
}

/// The game's name over the main menu.
fn banner(g: Game) -> &'static str {
    match g {
        Game::Shadowlands => "SHADOWLANDS",
        Game::Shadoworlds => "SHADOWORLDS",
    }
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
                    .set_text(k.trim(), val.trim())
                    .map_err(anyhow::Error::msg)?;
                a.set.push((k.trim().to_string(), val.trim().to_string()));
            }
            "--music" => a.music = Some(v()?),
            "--no-intro" => a.no_intro = true,
            "--outro" => a.outro = Some(v()?.parse()?),
            "--cinema" => {
                let s = v()?;
                let (id, t) = match s.split_once(':') {
                    Some((id, t)) => (id.to_string(), t.parse()?),
                    None => (s, 0.0),
                };
                a.cinema = Some((id, t));
            }
            "--menu" => {
                let p = v()?;
                a.menu = Some(Page::parse(&p).with_context(|| format!("unknown menu page {p:?}"))?);
            }
            "--shot" => a.shot = Some(PathBuf::from(v()?)),
            "--title" => a.title = true,
            "--saves" => a.saves = Some(PathBuf::from(v()?)),
            "--save-name" => a.save_name = Some(v()?),
            "--wizard" => a.wizard = true,
            "--inventory" => a.inventory = true,
            "--press" => {
                let n: usize = v()?.parse()?;
                anyhow::ensure!(n < Button::ALL.len(), "--press 0-{}", Button::ALL.len() - 1);
                a.press.push(n);
            }
            "--companions" => a.companions = true,
            "--open" => a.open.push(v()?.parse()?),
            "--place" => {
                let s = v()?;
                let (m, at) = s.split_once(':').context("--place M:X,Y")?;
                let (x, y) = at.split_once(',').context("--place M:X,Y")?;
                a.place.push((m.parse()?, x.parse()?, y.parse()?));
            }
            "--chest" => a.chest = true,
            "--tactics" => a.tactics = true,
            "--chests" => a.chests = v()?.parse()?,
            "--formation" => {
                let t = v()?;
                anyhow::ensure!(t == "open" || t == "closed", "--formation open|closed");
                a.formation_open = t == "open";
            }
            "--sheet-tab" => {
                let t = v()?;
                a.sheet_tab = sheets::Tab::ALL
                    .into_iter()
                    .find(|k| k.name().eq_ignore_ascii_case(&t))
                    .context("--sheet-tab storage|spells|purse|keyring")?;
            }
            "--torch" => a.torch = true,
            "--douse" => a.douse = true,
            "--read" => {
                let s = v()?;
                let (id, n) = match s.split_once(':') {
                    Some((id, n)) => (id.parse()?, Some(n.parse()?)),
                    None => (s.parse()?, None),
                };
                a.read = Some((id, n));
            }
            "--lamp" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--lamp X,Y")?;
                a.lamp = Some((x.parse()?, y.parse()?));
            }
            "--pocket" => a.pocket = true,
            "--yaw" => a.yaw = Some(v()?.parse::<f32>()?.to_radians()),
            "--mount" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--mount X,Y")?;
                a.mount = Some((x.parse()?, y.parse()?));
            }
            "--hold" => {
                let s = v()?;
                let (m, k) = s.split_once(':').context("--hold M:S")?;
                let k: usize = k.parse()?;
                anyhow::ensure!(k < SLOTS, "--hold M:S, S 0-{}", SLOTS - 1);
                a.hold = Some((m.parse()?, k));
            }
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
            "--gun" => {
                let s = v()?;
                let (b, r) = s.split_once(':').context("--gun BODY:BARREL")?;
                a.gun = Some((b.parse()?, r.parse()?));
            }
            "--walk" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--walk X,Y")?;
                a.walk = Some((x.parse()?, y.parse()?));
            }
            "--picker" => {
                let s = v()?;
                let (list, page) = s.split_once(':').unwrap_or((&s, "1"));
                a.picker = Some((list.to_string(), page.parse::<usize>()?.max(1)));
            }
            "--hint" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--hint X,Y")?;
                a.hint = Some((x.parse()?, y.parse()?));
            }
            "--route" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--route X,Y")?;
                a.route = Some((x.parse()?, y.parse()?));
            }
            "--aim" => {
                let s = v()?;
                let (x, y) = s.split_once(',').context("--aim X,Y")?;
                a.aim = Some((x.parse()?, y.parse()?));
            }
            "--kill" => a.kill.push(v()?.parse()?),
            "--hurt" => {
                let s = v()?;
                let (m, d) = s.split_once(':').context("--hurt M:D")?;
                a.hurt.push((m.parse()?, d.parse()?));
            }
            "--spawn" => {
                let s = v()?;
                let (ty, at) = s.rsplit_once(':').context("--spawn TYPE:X,Y")?;
                let (x, y) = at.split_once(',').context("--spawn TYPE:X,Y")?;
                a.spawn.push((ty.to_string(), x.parse()?, y.parse()?));
            }
            "--sleep" => a.sleep.push(v()?.parse()?),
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
            "--time" => {
                let t = v()?;
                a.time = Some(
                    Phase::parse(&t)
                        .with_context(|| format!("--time {t:?}: dawn, day, dusk or night"))?,
                );
            }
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
        a.wizard
            || (a.magic.is_none()
                && a.cast.is_none()
                && a.shoot.is_none()
                && !a.companions
                && !a.chest
                && a.chests == 0
                && a.place.is_empty()),
        "--magic, --cast, --shoot, --companions, --chest and --place need --wizard"
    );
    anyhow::ensure!(
        a.gun.is_none() || a.shoot.is_some(),
        "--gun goes with --shoot"
    );
    anyhow::ensure!(
        !a.title || !a.sets_up_game(),
        "--title shows the main menu: it takes no flag that sets up a game"
    );
    a.data = match data {
        Some(d) => d,
        None => ll_import::pipeline::bake_for_launch(game.id())?,
    };
    Ok(a)
}

/// The game's view: the original's angle and lit, on the leader (else the first member on
/// the level) if there is one, else the level's centre.
fn initial_camera(world: &World) -> Camera {
    let mut cam = Camera::new();
    cam.focus = leader_at(world).unwrap_or(Vec2::new(
        world.level.width as f32 / 2.0,
        world.level.height as f32 / 2.0,
    ));
    cam.lighting = true;
    ll_input::clamp_focus(&mut cam, world);
    cam
}

/// The settings for this run: `file`'s, with the flags' over them (`--set`, `--size`:
/// windowed).
fn session_settings(args: &Args, file: &Settings) -> Settings {
    let mut s = file.clone();
    for (k, v) in &args.set {
        // checked when parsed
        let _ = s.set_text(k, v);
    }
    // a size asks for a window: it wins over a fullscreen in the file, for this run
    if args.size.is_some() {
        s.set(Id::WindowMode, 0);
    }
    s
}

fn main() -> Result<()> {
    let r = run();
    if let Err(e) = &r {
        fatal_message(&format!("{e:#}"));
    }
    r
}

/// A fatal error shown where a player sees it: on Windows, whose release build has no console
/// (`windows_subsystem`), in a message box; elsewhere stderr already shows it.
fn fatal_message(text: &str) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut c_void,
                text: *const u16,
                caption: *const u16,
                kind: u32,
            ) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (t, c) = (wide(text), wide("Lighterlands"));
        // MB_OK | MB_ICONERROR
        unsafe {
            MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
        }
    }
    #[cfg(not(windows))]
    let _ = text;
}

fn run() -> Result<()> {
    let args = parse_args()?;
    let data = ll_render::load_data(&args.data)?;
    let level = args.level.unwrap_or(data.start_level);
    let title = args.starts_in_title();
    // (in the main menu the world waits unseen: a game starts from the menu)
    let mut world = World::new(data.clone(), level);
    if !args.wizard && world.quick_start() && !title {
        // the party game: a new game with the quick-start party (design.md, Front ends)
        anyhow::ensure!(
            args.level.is_none(),
            "--level needs --wizard (a new game starts on the start level)"
        );
        world = World::new_game(data)?;
    }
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
        if args.companions {
            world.spawn_companions();
        }
        for &(m, x, y) in &args.place {
            anyhow::ensure!(m < world.party.len(), "--place: no member {m}");
            let (x, y) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
            world.move_member_to(m, level, x, y);
        }
        if args.chest {
            chest_at_start(&mut world)?;
        }
        chests_at_start(&mut world, args.chests)?;
        for (ty, x, y) in &args.spawn {
            let sp = world
                .spawnable_monsters()
                .into_iter()
                .find(|s| s.type_name == *ty)
                .with_context(|| format!("--spawn: no monster type {ty}"))?;
            world.spawn(&sp, at_cells(*x), at_cells(*y));
        }
        if let Some((spell, x, y)) = &args.cast {
            cast_at_start(&mut world, spell, (*x, *y))?;
        }
        if let Some(at) = args.shoot {
            shoot_at_start(&mut world, at, args.gun)?;
        }
    }
    anyhow::ensure!(
        !world.party.is_empty() || (args.walk.is_none() && args.kill.is_empty()),
        "--walk and --kill need a party ({} has none without --wizard)",
        world.data.game.title()
    );
    if let Some(p) = args.time {
        world.set_time(p);
    }
    if args.torch || args.mount.is_some() {
        torch_at_start(&mut world)?;
    }
    if args.pocket && !world.party.is_empty() {
        let l = world.leader;
        let things: [(&str, u16, i32); 7] = [
            ("tcoin", 0, -1),
            ("tcoin", 0, -1),
            ("tcoin", 0, -1),
            ("tcoin", 1, -1),
            ("tcoin", 2, -1),
            ("tkey", 0, 0),
            ("tkey", 3, 2),
        ];
        for (ty, frame, code) in things {
            let free = (1..16).find(|&s| world.slot(l, s).is_none());
            let Some(s) = free else { break };
            let params = if code >= 0 {
                serde_json::json!({ "key_code": code })
            } else {
                serde_json::json!({})
            };
            if let Some(i) = world.give_new_item(l, ty, s, params) {
                world.level.objects[i].frame = frame;
                world.move_item(
                    (l, ll_sim::items::Place::Slot(s)),
                    (l, ll_sim::items::Place::Pocket(usize::MAX)),
                );
            }
        }
    }
    if let Some(c) = args
        .lamp
        .filter(|_| !world.party.is_empty() && world.has_lamps())
    {
        let l = world.leader;
        world.party[l].body.lit = false;
        if !world.lamp_button(l) {
            let slot = (0..16).find(|&s| world.slot(l, s).is_none()).unwrap_or(15);
            world.give_new_item(
                l,
                "tbattery",
                slot,
                serde_json::json!({"charges": 50, "max": 50}),
            );
            world.lamp_button(l);
        }
        world.aim_lamp(true, Some((c.0 as f32 + 0.5, c.1 as f32 + 0.5)));
        for _ in 0..4 {
            world.step();
        }
    }
    if args.douse && !world.party.is_empty() {
        let l = world.leader;
        world.party[l].light = Some(ll_sim::magic::SpellLight {
            intensity: 0,
            full: 0x60,
            hold: 3200,
            fading: false,
            carry: 0,
            paused: true,
        });
    }
    if let Some((x, y)) = args.mount {
        let m = world.leader;
        let (lv, back) = (
            world.party[m].level,
            (world.party[m].body.x, world.party[m].body.y),
        );
        anyhow::ensure!(
            world.order_mount(m, at_cells(x), at_cells(y)),
            "--mount: no torch can hang at {x},{y}"
        );
        // hung during the setup, the leader then back where it stood, out of the way
        for _ in 0..600 {
            let mb = &world.party[m];
            if mb.order.is_none() && mb.acting.is_none() && mb.target.is_none() {
                break;
            }
            world.step();
        }
        world.move_member_to(m, lv, back.0, back.1);
    }
    for &m in &args.kill {
        anyhow::ensure!(m < world.party.len(), "--kill: no member {m}");
        world.damage_member(m, KILL_DAMAGE);
    }
    for &(m, d) in &args.hurt {
        anyhow::ensure!(m < world.party.len(), "--hurt: no member {m}");
        world.damage_member(m, d);
    }
    for &m in &args.sleep {
        anyhow::ensure!(m < world.party.len(), "--sleep: no member {m}");
        world.set_asleep(m, true);
    }
    if let Some((x, y)) = args.walk {
        let (x, y) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
        if args.wizard {
            world.order_walk(world.leader, x, y);
        } else {
            world.order_lead_walk(x, y);
        }
    }
    let held = args
        .hold
        .filter(|&(m, k)| world.slot(m, k).is_some())
        .map(|(m, k)| (m, Place::Slot(k)));
    // the sheets open at start: --inventory the leader's, --open M
    let mut open: Vec<usize> = args.open.clone();
    if args.inventory {
        open.push(world.leader);
    }
    open.retain(|&m| m < world.party.len());
    // the settings: the file's, then the flags for this run; a shot reads no file, so its
    // picture doesn't depend on the user's settings
    let path = if args.shot.is_some() {
        None
    } else {
        Some(settings::config_path())
    };
    let saved = path.as_deref().map(Settings::load).unwrap_or_default();
    let session = session_settings(&args, &saved);
    if let Some(out) = &args.shot {
        // the settings that change how the world plays, before anything acts in it
        world.pathfinding = session.pathfinding();
        world.balance = session.balance();
        world.fixed_ring = session.fixed_inventory();
        world.douse_light = session.douse_light();
        // the presses before the ticks, as a player's would come
        let mut controls = vec![Control::default(); world.party.len()];
        // the leader's ground, faded in (D-V18)
        if world.party.len() > 1
            && let Some(c) = controls.get_mut(world.leader)
        {
            c.glow = 1.0;
        }
        if !world.party.is_empty() {
            // (Shadoworlds' figure has no attack/use alternatives: `Control::press_plain`)
            let plain = args.data.join("ui/strip.json").exists();
            for &b in &args.press {
                if plain {
                    controls[ME].press_plain(&mut world, ME, Button::ALL[b], 0.0);
                } else {
                    controls[ME].press(&mut world, ME, Button::ALL[b], 0.0);
                }
                controls[ME].release();
            }
        }
        // the world stops at the game over, as the window's does
        let over = |w: &World| !args.wizard && w.game_over();
        for _ in 0..args.ticks {
            if over(&world) {
                break;
            }
            world.step();
        }
        let game_over = over(&world).then(|| game_over_lines(&world));
        // the hits of the run, as old as the ticks since them (`damage`)
        let mut flashes = damage::Flashes::default();
        let hz = world.rules.rules().ticks_per_second * session.tick_scale();
        flashes.add(&world.take_marks(), world.tick, hz);
        let gpu = ll_render::headless_gpu()?;
        let mut r = Renderer::new(&gpu, &args.data, ll_render::COLOR_FORMAT)?;
        let mut cam = initial_camera(&world);
        if let Some(y) = args.yaw {
            cam.yaw = y;
        }
        if !session.smooth_motion() {
            cam.tick_alpha = 1.0;
        }
        cam.residual = session.residual_light(world.data.game);
        cam.danger = session.danger_signs();
        cam.show_hidden = session.show_hidden();
        cam.cut_from = cut_cell(&world);
        let reach = session.give_reach();
        world.rules.rules_mut().items.give_reach = [reach, reach];
        let size = args.size.unwrap_or(session.window_size());
        let (w, h) = size;
        cam.zoom = ll_input::default_zoom(h as f32);
        let fmt = ll_render::COLOR_FORMAT;
        let menu = start_menu(&args, &world, title, false, &session);
        if let Some(t) = args.outro {
            // a moment of the outro: the game won first as in play (the ending key used on
            // its lock), then the outro run on a 60 Hz frame clock to it, the world alone
            win_at_start(&mut world)?;
            let mut o = outro::Outro::for_world(&world)
                .context("--outro: no outro here (its final room's level?)")?;
            let hz = world.rules.rules().ticks_per_second * session.tick_scale();
            let mut shown = o.advance(&mut world, 0.0, hz);
            let mut left = t;
            while left > 0.0 {
                let dt = left.min(1.0 / 60.0);
                shown = o.advance(&mut world, dt, hz);
                left -= dt;
            }
            cam.focus = Vec2::new(shown.focus.0, shown.focus.1);
            if let Some(y) = shown.yaw {
                cam.yaw = y;
            }
            if let Some(z) = shown.zoom {
                cam.zoom = z * h as f32 / outro::ZOOM_HEIGHT;
            }
            cam.tick_alpha = 1.0;
            cam.cut_from = cut_cell(&world);
            let px = ll_render::capture(&gpu, size, |view| {
                r.render(&gpu, &world, &cam, view, w, h, t)?;
                let mut layer = cinema::Layer::new(&gpu, &args.data, fmt)?;
                if shown.flash > 0.0 {
                    layer.draw_white(&gpu, view, w, h, shown.flash);
                }
                if shown.black > 0.0 {
                    layer.draw_black(&gpu, view, w, h, shown.black);
                }
                Ok(())
            })?;
            ll_render::save_png(out, &px, size)?;
            eprintln!("wrote {}", out.display());
            return Ok(());
        }
        if let Some((id, t)) = &args.cinema {
            // a moment of a cinema sequence, nothing else
            let seq = cinema::Sequence::load(&args.data, id)
                .with_context(|| format!("--cinema: no sequence {id} in this bake"))?;
            let px = ll_render::capture(&gpu, size, |view| {
                let mut layer = cinema::Layer::new(&gpu, &args.data, fmt)?;
                layer.update(&gpu, &seq, &seq.at(*t), size);
                layer.draw(&gpu, view, w, h);
                Ok(())
            })?;
            ll_render::save_png(out, &px, size)?;
            eprintln!("wrote {}", out.display());
            return Ok(());
        }
        let px = ll_render::capture(&gpu, size, |view| {
            let panels = if !world.party.is_empty() {
                let seats = Seat::for_party(&world, 4);
                Panels::new(&gpu, &args.data, fmt, &seats)?
            } else {
                None
            };
            let span = panels.as_ref().map_or((0, 0), |p| p.art.span());
            let mut sheets = Sheets::new(&args.data, fmt);
            let fit = sheets::fit(size, sheets.size(), panels.is_some());
            // Shadoworlds: the strip's span, no sheets to fit (as `App::scales`)
            let mut strip = strip::Strip::new(&gpu, &args.data, fmt)?;
            let sc = match &strip {
                Some(q) => {
                    // its sheets to fit when CHEST STORAGE is on (`App::scales`)
                    let (sw, sh) = q.size();
                    let fit = if session.compact_sheets() {
                        sheets::fit(size, sheets.size(), true)
                    } else {
                        u32::MAX
                    };
                    Scales::of(&session, size, (sw as u32, sh as u32), fit)
                }
                None => Scales::of(&session, size, span, fit),
            };
            if title {
                // the main menu: the title picture and the menu, no world
                let mut layer = MenuLayer::new(&gpu, &args.data, fmt)?;
                layer.update(&gpu, &menu, &session, &sc, size);
                layer.draw(&gpu, view, w, h);
                return Ok(());
            }
            // the normal game's farthest zoom, as in play (`App::zoom_floor`)
            let cam = {
                let mut c = cam;
                if !args.wizard {
                    let rect = match &strip {
                        Some(q) => Some(q.rect_of(&world, 0, size, sc.panel)),
                        None => panels.as_ref().and_then(|p| p.rect_of(0, size)),
                    };
                    c.zoom = c.zoom.max(zoom_floor(h as f32, rect));
                }
                c
            };
            r.render(&gpu, &world, &cam, view, w, h, 0.0)?;
            let mut layer = damage::Layer::new(&args.data, fmt);
            layer.update(&gpu, &world, &cam, &mut flashes, size, sc.panel);
            layer.draw(&gpu, view, w, h);
            let shown = flashes.members(world.party.len());
            if let Some((x, y)) = args.route {
                let goal = (at_cells(x), at_cells(y));
                let pts = world.preview_route(world.leader, goal.0, goal.1);
                let line = route_screen(&cam, size, pts.as_deref().unwrap_or(&[]));
                let l = ll_render::lines::Lines::new(&gpu, fmt);
                l.draw(
                    &gpu,
                    view,
                    w,
                    h,
                    &line,
                    ROUTE_WIDTH,
                    ROUTE_COLOUR,
                    ROUTE_ALPHA,
                    Some(ROUTE_DASH),
                );
            }
            if let Some((x, y)) = args.aim
                && let Some(mb) = world.party.get(world.leader)
            {
                let at = ll_sim::aim::snap_aim((mb.body.x, mb.body.y), (at_cells(x), at_cells(y)));
                let shot = AimShot {
                    who: world.leader,
                    launch: ll_sim::aim::Launch::Bow,
                    at,
                };
                if let Some(a) = aim_line(&world, &cam, size, shot) {
                    let l = ll_render::lines::Lines::new(&gpu, fmt);
                    draw_aim(&l, &gpu, view, size, &a);
                }
            }
            // the outline of the cell the leader's walk would go to (as `App::cursor_cell`):
            // with CELL UNDER CURSOR anywhere, else only through a wall
            let through = args
                .hint
                .filter(|_| !world.party.is_empty())
                .and_then(|c| ll_input::walk_target(&world, &cam, size, c, world.leader))
                .filter(|t| t.through || session.cursor_cell());
            if let Some(t) = through {
                let c = (t.point.0.div_euclid(CELL), t.point.1.div_euclid(CELL));
                let l = ll_render::lines::Lines::new(&gpu, fmt);
                let line = cell_outline(&cam, size, c);
                draw_through(&l, &gpu, view, (w, h), &line);
            }
            let mut panels = panels;
            if !world.party.is_empty() {
                let mut hud = Hud::new(&gpu, &args.data, fmt)?;
                hud.set_scale(sc.plaque);
                let lines = menu_lines(&world.party[0], has_magic(&world), world.day.phase);
                let picked = args.picker.as_ref().map(|(list, page)| {
                    let pick = match list.as_str() {
                        "monsters" => Pick::Monsters,
                        "items" => Pick::Items,
                        t => Pick::Variants(t.to_string()),
                    };
                    picker_lines(
                        &world,
                        &Picker {
                            pick,
                            page: page - 1,
                        },
                    )
                });
                let pal = world.data.levels[world.level.index].palette;
                if let Some(p) = &mut panels {
                    p.scale = sc.panel;
                }
                sheets.show_xp = args.wizard;
                sheets.compact = session.compact_sheets();
                // Shadoworlds: its corners, and with CHEST STORAGE its sheets, else its
                // inventory screen, in Shadowlands' sheets' place
                let mut screen = party_screen::Screen::new(&gpu, &args.data, fmt)?;
                let sw_sheets = screen.is_some() && session.compact_sheets();
                let party_open = screen
                    .as_ref()
                    .filter(|_| !sw_sheets)
                    .and(open.first())
                    .map(|&m| party_screen::Open::new(m));
                for &m in open.iter().filter(|_| screen.is_none() || sw_sheets) {
                    sheets.set_tab(m, args.sheet_tab);
                    sheets.set(m, true, true);
                }
                let input = sheets::Input {
                    held,
                    cursor: args.hint,
                    reach_of: held.map_or(world.leader, |h| h.0),
                    force: None,
                    ring: None,
                    glow: controls.iter().map(|c| c.glow).collect(),
                    damage: shown.clone(),
                };
                let panel_of = |m| match &strip {
                    Some(q) => Some(q.rect_of(&world, m, size, sc.panel)),
                    None => panels.as_ref().and_then(|p| p.rect_of(m, size)),
                };
                sheets.update(&gpu, &world, &input, size, &panel_of, sc.panel, 0.0);
                if args.hint.is_some() {
                    // again, now that the sheets are laid out, so the pointer lands on them
                    sheets.update(&gpu, &world, &input, size, &panel_of, sc.panel, 0.0);
                }
                sheets.draw(&gpu, view, w, h);
                if party_open.is_none()
                    && let Some(mut f) = formation_panel::FormationPanel::new(&args.data, fmt)
                {
                    f.open = args.formation_open;
                    let corners: Vec<_> = [2, 3]
                        .into_iter()
                        .filter_map(|m| match &strip {
                            Some(q) => Some(q.rect_of(&world, m, size, sc.panel)),
                            None => panels.as_ref().and_then(|p| p.rect_of(m, size)),
                        })
                        .map(|(x, y, w, h)| (x as f32, y as f32, w as f32, h as f32))
                        .collect();
                    let open = sheets.open_rects(size);
                    // at once: the shot shows the panel settled
                    let at = args.hint;
                    f.update(&gpu, &world, size, sc.panel, &corners, &open, at, 1.0);
                    f.draw(&gpu, view, w, h);
                }
                if let Some(p) = &mut panels {
                    let flipped = |m| sheets.is_open(m);
                    p.update(&gpu, &world, &controls, &shown, size, &flipped);
                    p.draw(&gpu, view, w, h);
                }
                if let Some(q) = &mut strip
                    && party_open.is_none()
                {
                    let lead = controls.get(world.leader);
                    let si = strip::Input {
                        mode: lead.and_then(|c| c.mode),
                        implied: None,
                        held,
                        damage: shown.clone(),
                    };
                    let flipped = |m| sheets.is_open(m);
                    q.update(&gpu, &world, &si, size, sc.panel, 0.0, &flipped);
                    q.draw(&gpu, view, w, h);
                }
                if let Some(q) = &mut screen {
                    let open = party_open.as_ref();
                    q.update(&gpu, &world, open, held, &shown, size, sc.panel);
                    q.draw(&gpu, view, w, h);
                }
                if args.tactics {
                    let mut plan = tactics::Plan::default();
                    for (m, action) in [(0, "ATTACK GIANT RAT"), (2, "WALK")] {
                        if let Some(mb) = world.party.get(m) {
                            let text = format!("{}: {action}", mb.sheet.name.to_uppercase());
                            plan.set(m, WorldClick::Walk((0, 0)), text);
                        }
                    }
                    let mut layer = tactics::PlanLayer::new(&gpu, &args.data, fmt)?;
                    // twice: the pointer's line is judged against the plaque laid out
                    for _ in 0..2 {
                        let at = args.hint;
                        let keys = (Some("SPACE"), Some("G"));
                        layer.update(&gpu, Some(&plan), keys, sc.plaque, size, at);
                    }
                    layer.draw(&gpu, view, w, h);
                }
                let hint = args.hint.and_then(|c| {
                    let at = HintAt {
                        world: &world,
                        cam: &cam,
                        sheets: &sheets,
                        panels: panels.as_ref(),
                        hud: &hud,
                        size,
                    };
                    let mode = |m: usize| controls.get(m).and_then(|c| c.mode);
                    (at.hint(c))
                        .or_else(|| at.light_hint(c))
                        .or_else(|| at.panel_hint(c, mode))
                });
                // `--read ID[:N]`: the sign's message, as the window shows it (Shadoworlds: its
                // terminal with N characters typed, D-W20)
                let read_shown = args.read.and_then(|(id, n)| {
                    let i = world.level.objects.iter().position(|o| o.id == id)?;
                    let lines = world.message(i)?.to_vec();
                    let st = if world.data.game == Game::Shadoworlds {
                        ui::Style::Terminal {
                            look: ui::SignLook::TERMINAL,
                            typed: n.unwrap_or(usize::MAX),
                        }
                    } else {
                        let (cx, cy) = world.level.objects[i].cell();
                        hud.sign_style(pal, world.level.light(cx, cy) == 0)
                    };
                    Some((lines, st))
                });
                let v = View {
                    held,
                    menu: (args.wizard && party_open.is_none()).then(|| match &picked {
                        Some((l, st)) => (&l[..], *st),
                        None => (&lines[..], menu_style(args.tool, has_magic(&world), None)),
                    }),
                    // (the game over's menu stands in its place); a sign read (`--read`)
                    message: game_over
                        .as_deref()
                        .filter(|_| !menu.is_open())
                        .map(|l| (l, hud.sign_style(pal, false)))
                        .or(read_shown.as_ref().map(|(l, st)| (&l[..], *st))),
                    cursor: None,
                    menu_band: panels.as_ref().and_then(|p| menu_band(p, &sheets, size)),
                    scale: sc.plaque,
                    hint: hint.as_deref().zip(args.hint),
                };
                hud.update(&gpu, &world, &v, size, cam.zoom);
                hud.draw(&gpu, view, w, h, cam.zoom);
            }
            if menu.is_open() {
                let mut layer = MenuLayer::new(&gpu, &args.data, fmt)?;
                layer.update(&gpu, &menu, &session, &sc, size);
                layer.draw(&gpu, view, w, h);
            }
            Ok(())
        })?;
        ll_render::save_png(out, &px, size)?;
        eprintln!("wrote {}", out.display());
        return Ok(());
    }
    let event_loop = EventLoop::new()?;
    // sound (`ll_audio`): without a device, or a bake without audio, the game is silent
    let mut audio = match ll_audio::Audio::open(&args.data.join("audio")) {
        Ok(a) => Some(a),
        Err(e) => {
            eprintln!("no sound: {e:#}");
            None
        }
    };
    if let (Some(a), Some(id)) = (audio.as_mut(), &args.music) {
        a.play_music(id)?;
    }
    if title && let Some(a) = audio.as_mut() {
        // the title tune, retail's only music, plays in the main menu (sound.md)
        a.play_music(TITLE_MUSIC)?;
    }
    let playing = !world.party.is_empty() && !title;
    let args_tool = args.tool.filter(|_| args.wizard).map(|k| TOOLS[k].0);
    let tactics_open = args.tactics && playing;
    let menu = start_menu(&args, &world, title, true, &session);
    let saves_dir = saves_dir(&args, &world);
    let members = world.party.len();
    let (args_cinema, no_intro) = (args.cinema.clone(), args.no_intro);
    let wizard = args.wizard;
    let mut app = App {
        wizard: args.wizard,
        title,
        saves_dir,
        autosaving: None,
        level_saved: world.level.index,
        cam: initial_camera(&world),
        follow: ll_input::CameraFollow::new(initial_camera(&world).focus),
        follow_level: world.level.index,
        last_leader: world.leader,
        args,
        world,
        state: None,
        controls: {
            let mut c = CameraControl::new();
            c.pan_keys = !playing;
            // the game's view (a press of Q / E a quarter turn, held on turning freely; the zoom
            // within limits); wizard mode, a tool, is unrestricted as the editor (the user,
            // 2026-12-26)
            c.game_view = !wizard;
            c
        },
        last: Instant::now(),
        start: Instant::now(),
        clock: 0.0,
        zoom_fresh: true,
        captured: false,
        focused: true,
        acc: 0.0,
        dt: 0.0,
        cursor: None,
        key_walking: false,
        tactics: tactics_open.then(tactics::Plan::default),
        shown: None,
        shown_sign: None,
        typed: None,
        tool: args_tool,
        open_at_start: open,
        held,
        held_item: None,
        drag: None,
        pawn_drag: None,
        sheet_hold: None,
        party_screen: None,
        panel_input: vec![Control::default(); members],
        pointers: HashMap::new(),
        pointer: None,
        shift: false,
        alt: false,
        display: event_loop.owned_display_handle(),
        menu,
        settings: session,
        saved,
        settings_path: path,
        audio,
        flashes: damage::Flashes::default(),
        volumes: None,
        route_preview: None,
        still: None,
        spent: Vec::new(),
        cinema: None,
        ended: false,
        handover: None,
        menu_wait: None,
        outro: None,
        outro_black: 0.0,
        outro_flash: 0.0,
        hint: None,
        picker: None,
        spawn: None,
    };
    app.follow_held();
    if let Some((id, n)) = app.args.read {
        let i = app.world.level.objects.iter().position(|o| o.id == id);
        let i = i.with_context(|| format!("--read: no object {id} on this level"))?;
        app.read(i);
        if app.typed.is_some() {
            app.typed = Some(n.unwrap_or(usize::MAX).min(app.message_chars()) as f32);
        }
    }
    // the intro before the main menu (none with --no-intro, nor for a game set up by flags);
    // --cinema plays its sequence instead
    match &args_cinema {
        Some((id, _)) => {
            if !app.play_cinema(id, AfterCinema::TitleWaiting) {
                bail!("--cinema: no sequence {id} in this bake");
            }
        }
        None if title && !no_intro => {
            app.play_cinema("intro", AfterCinema::TitleWaiting);
        }
        None => {}
    }
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// A menu notice for error `e` after `what`: upper case (the small font has no lower
/// case), cut to fit a plaque; the whole error goes to stderr.
fn failure(what: &str, e: &anyhow::Error) -> String {
    eprintln!("{}: {e:#}", what.to_lowercase());
    let msg: String = format!("{what}: {e}")
        .to_uppercase()
        .chars()
        .take(48)
        .collect();
    msg
}

/// The bake's music id of the title tune (`audio/audio.json`).
const TITLE_MUSIC: &str = "title";

/// The menu at start: the main menu (at `--menu`'s page) when the run starts there, else
/// the game menu at `--menu`'s page (the game over's alone), or closed; the saves listed
/// (`saves_dir`; `local`: dates in local time, else UTC as a shot shows them), `--save-name`
/// typed.
fn start_menu(args: &Args, world: &World, title: bool, local: bool, settings: &Settings) -> Menu {
    let mut menu = Menu::default();
    menu.advanced = settings.advanced();
    menu.hide_tactical = !settings.tactical_action();
    menu.banner = banner(world.data.game);
    menu.can_save = true;
    menu.quick_start = world.quick_start();
    if let Some(d) = saves_dir(args, world) {
        menu.set_saves(saves::list(&d, &world.data, local));
    }
    match (title, args.menu) {
        (true, p) => menu.open_on(Page::Title, p.unwrap_or(Page::Title)),
        (false, Some(Page::GameOver)) => menu.open_alone(Page::GameOver),
        (false, Some(p)) => menu.open_at(p),
        (false, None) => {}
    }
    if let Some(n) = &args.save_name {
        menu.type_text(n);
    }
    menu
}

/// Where the saves are: `--saves`, else the platform's directory for the game
/// (`saves::dir`); a shot reads none but `--saves`, so goldens don't depend on the user's.
fn saves_dir(args: &Args, world: &World) -> Option<PathBuf> {
    args.saves.clone().or_else(|| {
        args.shot
            .is_none()
            .then(|| saves::dir(world.data.game.id()))
            .flatten()
    })
}

/// Footsteps play at this share of an effect's volume: at retail's level they stand out
/// against the rest (user, 2026-12-13; D-A6).
const FOOTSTEP_GAIN: f32 = 0.35;

/// The cell the cutaway cuts around (`ll_render::cut`): the leader's, as retail's
/// (`$C6FC` from the leader's cell); a member here if the leader is elsewhere; else the
/// view's focus.
pub fn cut_cell(world: &World) -> Option<(i32, i32)> {
    let m = &world.party[cut_member(world)?];
    Some((m.body.x.div_euclid(CELL), m.body.y.div_euclid(CELL)))
}

/// The member the cutaway cuts around (`cut_cell`), if any.
fn cut_member(world: &World) -> Option<usize> {
    let here = |m: &ll_sim::party::Member| m.level == world.level.index && m.alive();
    let lead = world.party.get(world.leader).filter(|m| here(m));
    lead.map(|_| world.leader)
        .or_else(|| world.party.iter().position(here))
}

/// The softest an effect plays (far outside the view, or on another level).
const OFF_VIEW_GAIN: f32 = 0.2;

/// Where an effect plays, from its point in the view (normalised device coordinates: the
/// view's edges at ±1): panned by its screen x (never fully to one side), full at the
/// centre, gently softer toward the edges (0.7 there), then falling off outside the view to
/// `OFF_VIEW_GAIN`. Retail plays every effect centred at one volume (sound.md); this is our
/// polish (design.md, Sound), with no setting.
fn placement(x: f32, y: f32) -> ll_audio::Placement {
    let r = x.abs().max(y.abs());
    let gain = if r <= 1.0 {
        1.0 - 0.3 * r
    } else {
        (0.7 / (1.0 + (r - 1.0) * 1.5)).max(OFF_VIEW_GAIN)
    };
    ll_audio::Placement {
        pan: x.clamp(-1.0, 1.0) * 0.6,
        gain,
    }
}

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowId;

struct App {
    args: Args,
    world: World,
    /// Wizard mode (`--wizard`, or a wizard game loaded): the WIZARD panel, its tools and
    /// keys, and no game over.
    wizard: bool,
    /// In the main menu (`Page::Title`): the title picture and the menu, no game; the world
    /// is a stand-in until a game starts.
    title: bool,
    /// The saves directory (None: no home directory; nothing is saved).
    saves_dir: Option<PathBuf>,
    /// The AUTOSAVE being written in the background (the file write and its sync can take
    /// long enough to drop frames); waited for before the next one and before listing.
    autosaving: Option<std::thread::JoinHandle<()>>,
    /// The view's level when the game last autosaved or started: entering another writes
    /// the AUTOSAVE.
    level_saved: usize,
    cam: Camera,
    /// The view's smooth follow of the wizard.
    follow: ll_input::CameraFollow,
    /// The level the follow is on (a level change puts the view there at once).
    follow_level: usize,
    /// The leader the cursor mode was set for: a leader change (a click, or the sim handing
    /// the lead on, `World::leader_check`) clears the cursor mode (`$A67E`).
    last_leader: usize,
    state: Option<WindowState>,
    controls: CameraControl,
    last: Instant,
    /// Wall time since start (the renderer's ambient animation).
    start: Instant,
    /// Play time in seconds: stands still while the world is paused (a message, the game
    /// menu), so a held panel button's hold doesn't run on through a pause.
    clock: f32,
    /// The view is new (a game started): the next frame sets the default zoom for the
    /// window's height (`ll_input::default_zoom`).
    zoom_fresh: bool,
    /// The pointer is captured (confined to the window: `App::set_capture`), and the
    /// window has the focus.
    captured: bool,
    focused: bool,
    acc: f32,
    /// The last frame's length in seconds (the sheets' opening).
    dt: f32,
    cursor: Option<(f32, f32)>,
    /// The wizard is walking because WASD / arrows are held.
    key_walking: bool,
    /// The tactical action's plan, while it is open (`tactics`).
    tactics: Option<tactics::Plan>,
    /// The message shown (a sign's text, an inspection); the world waits while it is up.
    shown: Option<Vec<String>>,
    /// For a sign's message: the level's palette and whether the sign's cell is dark (it
    /// shows in retail's box, `Hud::sign_style`); None: an inspection, on our plaque.
    shown_sign: Option<(u16, bool)>,
    /// A Shadoworlds sign's message types itself out: the characters typed so far (D-W20);
    /// None: shown whole.
    typed: Option<f32>,
    /// The wizard's cursor tool; None is the normal cursor.
    tool: Option<Tool>,
    /// The sheets to open once the window is up (`--inventory`, `--open`).
    open_at_start: Vec<usize>,
    /// The item on the cursor: its owner and slot. The item stays in its slot until it is
    /// placed (deviations.md D-C11).
    held: cursor::Held,
    /// The object on the cursor, so `held` follows it when the inventory shifts (a put or
    /// throw rotates the ring, a take replaces the hand).
    held_item: Option<usize>,
    /// A press that picked an item up, where, when and at what pointer position: letting go
    /// over another slot (or a member's panel) puts it there (a drag), if the press was held
    /// and travelled far enough (`Drag::counts`).
    drag: Option<Drag>,
    /// A press that lifted a formation pawn, which may become a drag (`Drag::counts`).
    pawn_drag: Option<Drag>,
    /// A sheet's button held: the FORCE scales, a ring arrow.
    sheet_hold: Option<SheetHold>,
    /// Shadoworlds' inventory screen, while open (`party_screen.rs`).
    party_screen: Option<party_screen::Open>,
    /// Each member's player panel input: its cursor mode and the button held. Only the
    /// leader's mode is ever set: retail has one cursor mode, reset when the leader changes
    /// (`$A67E`). The leader (retail's `party_leader`, set by a click on a member's panel,
    /// `$A68A`) is `World::leader`: the member the cursor modes, world clicks and keys act
    /// for (a world click with an item on the cursor acts for the item's owner).
    panel_input: Vec<Control>,
    /// The retail pointers made into window cursors, by pointer (its look, palette and
    /// size).
    pointers: HashMap<Pointer, winit::window::CustomCursor>,
    /// The pointer shown.
    pointer: Option<Pointer>,
    /// Shift is held (the DAMAGE tool kills).
    shift: bool,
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
    /// The sound output (None: no device, or nothing baked).
    audio: Option<ll_audio::Audio>,
    /// The damage numbers on their way (`damage`).
    flashes: damage::Flashes,
    /// The volume settings last given to `audio`.
    volumes: Option<(usize, usize)>,
    /// The route preview last planned: for whom, from where, to where, on which tick and
    /// with PATHFINDING on or off; the walk's points (None: no way).
    route_preview: Option<RoutePreview>,
    /// Where the pointer came to rest and when (window pixels): the route preview waits for
    /// it to stay there (`App::track_still`).
    still: Option<((f32, f32), Instant)>,
    /// Per member, whether its hand item was used up last frame (`World::hand_spent`): an
    /// attack/use lets go when it becomes so (D-C33), not when chosen for a spent item.
    spent: Vec<bool>,
    /// The intro or the ending under way (`cinema`), and what follows it.
    cinema: Option<cinema::Playing<AfterCinema>>,
    /// The game's ending has played, or the game was already won when it started (a loaded
    /// save): `World::won` sets it off once.
    ended: bool,
    /// Seconds since a cinema sequence handed over to the main menu, while its last picture
    /// still fades out over it (`cinema::HANDOVER`).
    handover: Option<f32>,
    /// Seconds left before the main menu comes up over the title picture (after the intro:
    /// `MENU_WAIT`); a key or button brings it at once.
    menu_wait: Option<f32>,
    /// The in-game outro under way (`outro`), and the black over the view now.
    outro: Option<outro::Outro>,
    outro_black: f32,
    outro_flash: f32,
    /// The hint a right click opened (design.md, Hints): its text and the window pixel it was
    /// asked for at; closed by the next right click, a left click or Esc.
    hint: Option<(String, (f32, f32))>,
    /// The SPAWN picker on the WIZARD panel, while open.
    picker: Option<Picker>,
    /// What the SPAWN tool places (`Tool::Spawn`).
    spawn: Option<Spawnable>,
}

/// The SPAWN picker (the WIZARD panel's SPAWN lines): which list it shows, and its page.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Picker {
    pick: Pick,
    page: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pick {
    /// Every monster type.
    Monsters,
    /// Every item type.
    Items,
    /// The variants of this item type.
    Variants(String),
}

/// What a picker entry does when clicked.
enum PickerEntry {
    Arm(Spawnable),
    Open(Pick),
}

/// Picker entries per page.
const PICKER_PAGE: usize = 16;

/// The open picker's entries: their text (the type id, and the name it goes by; an item
/// type with variants the count of them) and what a click does.
fn picker_entries(w: &World, pick: &Pick) -> Vec<(String, PickerEntry)> {
    let arm = |s: Spawnable| {
        (
            format!("{}  {}", s.label(), w.spawnable_name(&s)),
            PickerEntry::Arm(s),
        )
    };
    match pick {
        Pick::Monsters => w.spawnable_monsters().into_iter().map(arm).collect(),
        Pick::Items => w
            .spawnable_item_types()
            .into_iter()
            .map(|t| {
                let mut v = w.item_variants(&t);
                if v.len() == 1 {
                    arm(v.remove(0))
                } else {
                    let text = format!("{} ({})", t.to_ascii_uppercase(), v.len());
                    (text, PickerEntry::Open(Pick::Variants(t)))
                }
            })
            .collect(),
        Pick::Variants(t) => w.item_variants(t).into_iter().map(arm).collect(),
    }
}

/// The WIZARD panel while the picker is open: a title, a page of entries, the page arrows
/// when there is more than one, BACK.
fn picker_lines(w: &World, p: &Picker) -> (Vec<String>, ui::Style) {
    let entries = picker_entries(w, &p.pick);
    let pages = entries.len().div_ceil(PICKER_PAGE).max(1);
    let mut lines = vec![match &p.pick {
        Pick::Monsters => "SPAWN MONSTER".to_string(),
        Pick::Items => "SPAWN ITEM".to_string(),
        Pick::Variants(t) => format!("SPAWN {}", t.to_ascii_uppercase()),
    }];
    lines.extend(
        entries
            .into_iter()
            .skip(p.page * PICKER_PAGE)
            .take(PICKER_PAGE)
            .map(|(t, _)| t),
    );
    if pages > 1 {
        lines.push(format!("< PAGE {}/{} >", p.page + 1, pages));
    }
    lines.push("BACK".to_string());
    let style = ui::Style::Menu {
        selected: None,
        rules: 1,
        dim: 0,
        title: true,
        look: ui::Look::Orange,
        split: None,
    };
    (lines, style)
}

/// What follows a cinema sequence (`App::cinema`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterCinema {
    /// The main menu (after the ending: retail hangs there).
    Title,
    /// The main menu after the title picture has shown alone a while (`MENU_WAIT`: after
    /// the intro).
    TitleWaiting,
}

/// What the normal game's view shows at most between its top and bottom corner panels,
/// in retail rows: retail's own view of the world (the 140 rows above its bottom row of
/// panels, at the zoom it always plays at) and 30 % more (`zoom_floor`; the user,
/// 2026-12-19). About 280 rows across a 720-row window.
const RETAIL_VIEW_ROWS: f32 = 140.0 * 1.3;

/// The farthest the normal game's view zooms out (the least zoom), for a window `height`
/// pixels tall whose top-left corner panel is `panel` (window rect): the band between the
/// top and bottom corner panels shows `RETAIL_VIEW_ROWS`. 0 without corner panels.
fn zoom_floor(height: f32, panel: Option<(i32, i32, i32, i32)>) -> f32 {
    let Some((_, y, _, h)) = panel else {
        return 0.0;
    };
    let free = (height - 2.0 * (y + h) as f32).max(height * 0.25);
    free / RETAIL_VIEW_ROWS
}

/// After the intro, how long the title picture shows alone before the main menu comes up
/// (seconds; the user, 2026-12-19: retail's title shows a while before its menu).
const MENU_WAIT: f32 = 5.0;

/// What a route preview was planned for (`App::route_preview`).
type RouteKey = (usize, (i32, i32), (i32, i32), u64, bool);
type RoutePreview = (RouteKey, Option<Vec<(i32, i32)>>);

struct WindowState {
    win: WindowSurface,
    renderer: Renderer,
    /// The panels: character, inventory, WIZARD, cursor item, message.
    hud: Hud,
    /// The player panels (None when the bake has no panel art: Shadoworlds).
    panels: Option<Panels>,
    /// The members' inventory sheets.
    sheets: Sheets,
    /// Shadoworlds' main-screen strip and classic inventory screen (None: Shadowlands, whose
    /// bake has neither).
    strip: Option<strip::Strip>,
    screen: Option<party_screen::Screen>,
    /// The game menu's overlay.
    menu: MenuLayer,
    /// The route preview's line.
    lines: ll_render::lines::Lines,
    /// The damage badges over the creatures and members in the view (`damage`).
    damage: damage::Layer,
    /// The intro and the ending (`cinema`).
    cinema: cinema::Layer,
    /// The formation panel at the bottom edge (None: a bake without the inventory art).
    formation: Option<formation_panel::FormationPanel>,
    /// The tactical action's plaque.
    tactics: tactics::PlanLayer,
}

/// The window's pointer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Pointer {
    /// The system's arrow (no player panel art, or no wizard).
    Arrow,
    /// The tools' crosshair.
    Crosshair,
    /// Retail's pointer: the sword, or the gauntlet (`true`) while a click would act
    /// (ui.md, The pointer), in the level's palette, at the player panel scale.
    Retail(bool, u16, u32),
    /// Shadoworlds' pointer on the main screen (`strip::Pointer`: the arrow, or a reticle in
    /// the examine and attack/use modes), in the level's palette, at the player panel scale.
    Sw(strip::Pointer, u16, u32),
    /// Shadoworlds' arrow on its inventory screen (the inventory palette), at that scale.
    SwScreen(u32),
}

/// A press that picked an item up and may become a drag.
#[derive(Clone, Copy, Debug)]
struct Drag {
    from: Spot,
    at: Instant,
    pos: (f32, f32),
}

/// A drag needs the button held this long (seconds) and the pointer moved this far (in UI
/// art pixels, times the panel scale): a quick click that lets go while the pointer already
/// moves on picks up only, the item staying on the cursor for the next click (the user,
/// 2026-12-19: too sensitive before).
const DRAG_MIN_SECS: f32 = 0.25;
const DRAG_MIN_PX: f32 = 6.0;

impl Drag {
    fn counts(&self, pos: Option<(f32, f32)>, scale: u32) -> bool {
        let Some((x, y)) = pos else { return false };
        let (dx, dy) = (x - self.pos.0, y - self.pos.1);
        self.at.elapsed().as_secs_f32() >= DRAG_MIN_SECS
            && dx.hypot(dy) >= DRAG_MIN_PX * scale.max(1) as f32
    }
}

/// Where the pointer is, for a drag: a sheet's target, a panel zone, a member's panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    Sheet(usize, Option<Target>),
    Hud(Zone),
    Portrait(usize),
    /// Shadoworlds' strip and its inventory screen.
    Strip(strip::Hit),
    Screen(party_screen::Target),
    Elsewhere,
}

/// A sheet's button held: since when (play clock), when it last acted, the FORCE steps
/// owed, how long the pointer has held it on the button, and whether the last step did
/// anything.
#[derive(Clone, Copy, Debug)]
struct SheetHold {
    member: usize,
    target: Target,
    last: f32,
    acc: f32,
    held: f32,
    acting: bool,
}

/// The held FORCE button's pace (the user, 2026-12-20): the press is one step; held, it
/// waits `FORCE_DELAY` seconds, then steps at `FORCE_START_HZ`, rising evenly to retail's
/// `FORCE_HZ` over `FORCE_RAMP` seconds. So a click is exactly one point and a full scroll
/// (49) about 2.5 s of holding. Retail steps once a frame from the press on (`$EBA6`, 50 Hz),
/// so a short click moves about 3 and a single point is hard to get.
const FORCE_HZ: f32 = 50.0;
const FORCE_DELAY: f32 = 0.35;
const FORCE_START_HZ: f32 = 4.0;
const FORCE_RAMP: f32 = 2.0;

/// The held FORCE button's steps per second, `held` seconds after the press.
fn force_rate(held: f32) -> f32 {
    if held < FORCE_DELAY {
        return 0.0;
    }
    let u = ((held - FORCE_DELAY) / FORCE_RAMP).min(1.0);
    FORCE_START_HZ + (FORCE_HZ - FORCE_START_HZ) * u
}

/// What a left click on the world does (`App::planned_click`): points in position units.
#[derive(Clone, Copy, Debug)]
enum WorldClick {
    /// A cast click (`App::cast_click`).
    Cast(ll_input::CastAim),
    /// The order for an object.
    Intent(Intent),
    Walk((i32, i32)),
    /// The leader walks there, the party following it in formation
    /// (`World::order_lead_walk`).
    Formation((i32, i32)),
    /// Put the item on the cursor down there (the context cursor: walk there and put).
    Put((i32, i32)),
    /// The put/throw cursor: put near, else throw (`World::order_put_or_throw`).
    PutOrThrow((i32, i32)),
    /// The attack/use cursor at a floor point: a bow shoots there, else a walk.
    ShootOrWalk((i32, i32)),
    /// Hang the torch (on the cursor or in the hand) on the wall there (`World::order_mount`).
    Mount((i32, i32)),
}

/// EXECUTE BY ALL's orders (`App::tactical_all`): `order` for every living member on the
/// current level. An attack is the same creature for all; a walk (or the attack cursor's
/// shot or walk) to a transport (a shown teleporter, pit, stairs or exit) the same point,
/// so each is taken in turn; to the floor, each member's own spot in that cell (the landing
/// spots, `party::SPOT`).
fn all_orders(world: &World, order: WorldClick) -> Vec<(usize, WorldClick)> {
    use ll_sim::behaviour::Touch;
    let transport = |p: (i32, i32)| {
        world.level.objects.iter().any(|o| {
            !o.hidden
                && !o.gone
                && (o.beh.transport || matches!(o.beh.touch, Some(Touch::Send | Touch::Drop)))
                && ll_sim::collision::overlap(
                    p,
                    (1, 1),
                    (o.x, o.y),
                    ll_sim::collision::half_extents(o),
                )
        })
    };
    let here = world.level.index;
    (0..world.party.len())
        .filter(|&m| world.party[m].alive() && world.party[m].level == here)
        .map(|m| {
            let spread = |p: (i32, i32)| {
                if transport(p) {
                    return p;
                }
                let (sx, sy) = ll_sim::party::SPOT[m % 4];
                (
                    (p.0 & !(ll_sim::CELL - 1)) | sx,
                    (p.1 & !(ll_sim::CELL - 1)) | sy,
                )
            };
            let own = match order {
                WorldClick::Walk(p) => WorldClick::Walk(spread(p)),
                WorldClick::ShootOrWalk(p) => WorldClick::ShootOrWalk(spread(p)),
                o => o,
            };
            (m, own)
        })
        .collect()
}

/// What a click would launch, for the aiming line (design.md, Aiming): `who` launches
/// `launch` toward `at` (position units).
#[derive(Clone, Copy, Debug)]
struct AimShot {
    who: usize,
    launch: ll_sim::aim::Launch,
    at: (i32, i32),
}

/// The wizard's cursor tools, in panel order (key = position + 1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Teleport,
    Operate,
    Inspect,
    Damage,
    /// Place `App::spawn` where the click lands (the SPAWN lines; not numbered).
    Spawn,
}

const TOOLS: [(Tool, &str); 4] = [
    (Tool::Teleport, "TELEPORT"),
    (Tool::Operate, "OPERATE"),
    (Tool::Inspect, "INSPECT"),
    (Tool::Damage, "DAMAGE"),
];

/// Hit points the DAMAGE tool takes per click: a few clicks kill most monsters.
const TOOL_DAMAGE: u32 = 25;

/// The route preview: a thin dashed line, this wide (window pixels, below 1 drawn fainter),
/// in dashes and gaps this long (window pixels), this colour and opacity, shown once the
/// pointer has rested on a walk target `ROUTE_DWELL` seconds (`STILL`), fading in over
/// `ROUTE_FADE` seconds.
const ROUTE_WIDTH: f32 = 1.3;
const ROUTE_DASH: (f32, f32) = (5.0, 4.0);
const ROUTE_COLOUR: [u8; 3] = [0x9A, 0x12, 0x12];
const ROUTE_ALPHA: f32 = 0.6;
const ROUTE_DWELL: f32 = 0.2;
const ROUTE_FADE: f32 = 0.1;

/// The outline of the cell a walk click goes to (`App::cursor_cell`; design.md, Walking
/// through walls): a faint dashed line this wide (window pixels), in dashes and gaps this
/// long, this colour and opacity, this far (cells) inside the cell's edges. Shown at once
/// while the pointer is on the world (CELL UNDER CURSOR; else only on a wall a walk goes
/// through).
const THROUGH_WIDTH: f32 = 1.0;
const THROUGH_DASH: (f32, f32) = (4.0, 3.0);
const THROUGH_COLOUR: [u8; 3] = [0xE8, 0xE0, 0xC8];
const THROUGH_ALPHA: f32 = 0.4;
const THROUGH_INSET: f32 = 0.1;
/// Under the light dashes the same dashes this wide, dark and faint: the outline shows on a
/// pale floor too (once it followed the pointer everywhere, CELL UNDER CURSOR, the light
/// dashes alone vanished on Shadowlands' pale dungeon floors).
const THROUGH_EDGE_WIDTH: f32 = 2.2;
const THROUGH_EDGE_COLOUR: [u8; 3] = [0x10, 0x0C, 0x08];
const THROUGH_EDGE_ALPHA: f32 = 0.3;

/// Draw the cell outline (`cell_outline`) of the cell a walk click goes to: a faint dark edge,
/// the light dashes over it.
fn draw_through(
    l: &ll_render::lines::Lines,
    gpu: &ll_render::Gpu,
    view: &ll_render::wgpu::TextureView,
    (w, h): (u32, u32),
    line: &[(f32, f32)],
) {
    l.draw(
        gpu,
        view,
        w,
        h,
        line,
        THROUGH_EDGE_WIDTH,
        THROUGH_EDGE_COLOUR,
        THROUGH_EDGE_ALPHA,
        Some(THROUGH_DASH),
    );
    l.draw(
        gpu,
        view,
        w,
        h,
        line,
        THROUGH_WIDTH,
        THROUGH_COLOUR,
        THROUGH_ALPHA,
        Some(THROUGH_DASH),
    );
}

/// The pointer is at rest while it stays within this many window pixels (`App::still`).
const STILL: f32 = 3.0;

/// What hints look at (`HintAt::hint`): the world, the view and the panels over it.
struct HintAt<'a> {
    world: &'a World,
    cam: &'a Camera,
    sheets: &'a Sheets,
    panels: Option<&'a Panels>,
    hud: &'a Hud,
    size: (u32, u32),
}

impl HintAt<'_> {
    /// The right-click hint for window pixel `c` (design.md, Hints): the name of the item or
    /// creature there in the view, if its cell is lit. None on the panels and sheets (a
    /// sheet shows what its items are; a panel's parts have hover hints, `panel_hint`).
    fn hint(&self, c: (f32, f32)) -> Option<String> {
        let (world, size) = (self.world, self.size);
        let covered = self.hud.covers(c, size, self.cam.zoom)
            || self.panels.is_some_and(|q| q.covers(c, size))
            || self.sheets.covers(c, size);
        if covered || world.party.is_empty() {
            return None;
        }
        // what the picture shows: an object in a lit cell (dim or bright); in a dark one it
        // is a black shape, and a name would give it away
        let i = pick_where(world, self.cam, size, c, |_, o| {
            (o.beh.monster || (o.item_kind().is_some() && !o.carried))
                && world
                    .level
                    .light(o.x.div_euclid(CELL), o.y.div_euclid(CELL))
                    > 0
        })?;
        world.name_of(i)
    }

    /// The hover hint for window pixel `c` on a player panel's flame: what gives its member
    /// light and how long it lasts (`World::light_status`), a line each.
    fn light_hint(&self, c: (f32, f32)) -> Option<String> {
        let m = (self.panels?.light_at(c, self.size)).filter(|&m| !self.sheets.is_open(m))?;
        let lines = self.world.light_status(m);
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The hover hint for window pixel `c` on a player panel: what the body part there does
    /// for its member, whose cursor mode is `mode(m)` (where the figure shows; not on a
    /// panel flipped to its sheet).
    fn panel_hint(&self, c: (f32, f32), mode: impl Fn(usize) -> Option<Mode>) -> Option<String> {
        let (m, b) = self
            .panels?
            .hit(c, self.size)
            .filter(|&(m, _)| !self.sheets.is_open(m))?;
        let body = self
            .world
            .portraits()
            .get(m)
            .is_some_and(|&p| player_panel::shows_body(p));
        b.filter(|_| body)
            .map(|b| button_hint(self.world, m, b, mode(m)).to_string())
    }
}

/// Hover hints (a player panel's parts) show once the pointer has rested this many seconds
/// (design.md, Hints).
const HINT_DWELL: f32 = 0.2;

/// What body part `b` on member `m`'s player panel does with cursor mode `mode` lit, for its
/// hint: as `World::panel_press` decides (with the left arm lit, the right arm throws the
/// hand item, and the head eats or drinks food or a flask in the hand at once).
fn button_hint(world: &World, m: usize, b: Button, mode: Option<Mode>) -> &'static str {
    let hand = world
        .slot(m, HAND)
        .and_then(|i| world.level.objects.get(i))
        .and_then(|o| o.item_kind());
    let attack = mode == Some(Mode::AttackUse);
    match b {
        Button::RingForward => world.ring_arrow_hint(true),
        Button::RingBack => world.ring_arrow_hint(false),
        Button::Walk => "WALK",
        Button::Formation => "LEAD THE PARTY",
        Button::AttackUse => "ATTACK OR USE",
        Button::Take if attack && hand.is_some() => "THROW",
        Button::Take => "TAKE OR OPERATE",
        Button::Head if attack && matches!(hand, Some(ItemKind::Food | ItemKind::Flask)) => {
            "EAT OR DRINK IT NOW"
        }
        Button::Head => "READ, EAT OR DRINK",
    }
}

/// The outline of cell `c` on the floor in window pixels (`THROUGH_INSET` inside its edges), a
/// closed line.
fn cell_outline(cam: &Camera, (w, h): (u32, u32), c: (i32, i32)) -> Vec<(f32, f32)> {
    let vp = cam.view_proj(w, h);
    let (lo, hi) = (THROUGH_INSET, 1.0 - THROUGH_INSET);
    [(lo, lo), (hi, lo), (hi, hi), (lo, hi), (lo, lo)]
        .iter()
        .map(|&(dx, dy)| {
            let q = vp.project_point3(ll_render::glam::Vec3::new(
                c.0 as f32 + dx,
                0.0,
                c.1 as f32 + dy,
            ));
            ((q.x + 1.0) * 0.5 * w as f32, (1.0 - q.y) * 0.5 * h as f32)
        })
        .collect()
}

/// The walker's figure the route line keeps off: half its width and its height above the
/// feet, in retail pixels.
const ROUTE_FIGURE: (f32, f32) = (14.0, 48.0);

/// A route's line in window pixels: the corners of the walk along `pts`
/// (`ll_sim::path::walk_line`: straight on, then diagonal), on the floor, from where it
/// leaves the walker's figure on (the line is drawn over everything: not over the figure,
/// `ROUTE_FIGURE`).
fn route_screen(cam: &Camera, (w, h): (u32, u32), pts: &[(i32, i32)]) -> Vec<(f32, f32)> {
    let Some(&from) = pts.first() else {
        return Vec::new();
    };
    let vp = cam.view_proj(w, h);
    let screen = |p: (i32, i32)| {
        let q = vp.project_point3(ll_render::glam::Vec3::new(
            p.0 as f32 / CELL as f32,
            0.0,
            p.1 as f32 / CELL as f32,
        ));
        ((q.x + 1.0) * 0.5 * w as f32, (1.0 - q.y) * 0.5 * h as f32)
    };
    let feet = screen(from);
    let (fw, fh) = (ROUTE_FIGURE.0 * cam.zoom, ROUTE_FIGURE.1 * cam.zoom);
    let on_figure =
        |q: (f32, f32)| (q.0 - feet.0).abs() < fw && q.1 > feet.1 - fh && q.1 < feet.1 + fw / 2.0;
    let steps: Vec<(i32, i32)> = pts
        .windows(2)
        .flat_map(|pair| ll_sim::path::walk_line(pair[0], pair[1]))
        .skip_while(|&p| on_figure(screen(p)))
        .collect();
    let Some(&first) = steps.first() else {
        return Vec::new();
    };
    let mut corners = vec![first];
    let mut last_dir = None;
    let mut prev = first;
    for &p in &steps[1..] {
        let dir = ((p.0 - prev.0).signum(), (p.1 - prev.1).signum());
        if last_dir.is_some_and(|d| d != dir) {
            corners.push(prev);
        }
        last_dir = Some(dir);
        prev = p;
    }
    corners.push(prev);
    corners.into_iter().map(screen).collect()
}

/// The aiming line (design.md, Aiming): a dashed stroke thicker than the route preview's, in
/// red (all but absent from the ambient colours), ending in a filled arrowhead: a direction,
/// not a destination.
const AIM_WIDTH: f32 = 2.4;
const AIM_DASH: (f32, f32) = (8.0, 5.0);
const AIM_COLOUR: [u8; 3] = [0xE8, 0x1E, 0x1E];
const AIM_ALPHA: f32 = 0.9;
/// The arrowhead's length and half width, in window pixels.
const AIM_HEAD: (f32, f32) = (13.0, 6.0);

/// An aiming line in window pixels (`aim_line`).
struct AimLine {
    stroke: Vec<(f32, f32)>,
    head: [(f32, f32); 3],
}

/// The aiming line for `shot`: from where it leaves the shooter's figure on the floor
/// (`ROUTE_FIGURE`) along its exact flight (`World::trace_launch`) to where it would stop,
/// counting only what the player can see stop it: walls, members, furniture, stairs and
/// teleporters, and creatures in lit cells (a creature in the dark doesn't end the line, as
/// the hints don't name it).
fn aim_line(world: &World, cam: &Camera, (w, h): (u32, u32), shot: AimShot) -> Option<AimLine> {
    let counts = |_: usize, o: &ll_sim::world::Object| {
        !o.beh.monster
            || world
                .level
                .light(o.x.div_euclid(CELL), o.y.div_euclid(CELL))
                > 0
    };
    let t = world.trace_launch(shot.who, shot.launch, shot.at, counts)?;
    let body = world.party.get(shot.who)?.body.clone();
    let vp = cam.view_proj(w, h);
    let screen = |p: (i32, i32)| {
        let q = vp.project_point3(ll_render::glam::Vec3::new(
            p.0 as f32 / CELL as f32,
            0.0,
            p.1 as f32 / CELL as f32,
        ));
        ((q.x + 1.0) * 0.5 * w as f32, (1.0 - q.y) * 0.5 * h as f32)
    };
    let feet = screen((body.x, body.y));
    let (a, tip) = (screen(t.from), screen(t.to));
    // the direction on screen: the velocity's, so a line stopped at once still points
    let ahead = screen((body.x + t.v.0 * 16, body.y + t.v.1 * 16));
    let (dx, dy) = (ahead.0 - feet.0, ahead.1 - feet.1);
    let len = dx.hypot(dy);
    if len < 1e-3 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (hl, hw) = AIM_HEAD;
    let base = (tip.0 - ux * hl, tip.1 - uy * hl);
    let head = [
        tip,
        (base.0 - uy * hw, base.1 + ux * hw),
        (base.0 + uy * hw, base.1 - ux * hw),
    ];
    // the stroke leaves the figure first (it is drawn over everything)
    let (fw, fh) = (ROUTE_FIGURE.0 * cam.zoom, ROUTE_FIGURE.1 * cam.zoom);
    let on_figure =
        |q: (f32, f32)| (q.0 - feet.0).abs() < fw && q.1 > feet.1 - fh && q.1 < feet.1 + fw / 2.0;
    let span = (base.0 - a.0) * ux + (base.1 - a.1) * uy;
    let mut start = a;
    let mut k = 0.0;
    while k < span && on_figure(start) {
        k += 1.0;
        start = (a.0 + ux * k, a.1 + uy * k);
    }
    let stroke = if k < span {
        vec![start, base]
    } else {
        Vec::new()
    };
    Some(AimLine { stroke, head })
}

/// Draw an aiming line (`aim_line`).
fn draw_aim(
    lines: &ll_render::lines::Lines,
    gpu: &ll_render::Gpu,
    view: &ll_render::wgpu::TextureView,
    (w, h): (u32, u32),
    a: &AimLine,
) {
    lines.draw(
        gpu,
        view,
        w,
        h,
        &a.stroke,
        AIM_WIDTH,
        AIM_COLOUR,
        AIM_ALPHA,
        Some(AIM_DASH),
    );
    lines.triangle(gpu, view, w, h, a.head, AIM_COLOUR, AIM_ALPHA);
}

/// Cells to position units.
fn at_cells(c: f32) -> i32 {
    (c * CELL as f32) as i32
}

/// The member the player controls (the wizard; the party comes later).
const ME: usize = 0;

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let title = format!("Lighterlands: {}", self.world.data.game.title());
        let size = self.args.size.unwrap_or(self.settings.window_size());
        let win = WindowSurface::new(el, &self.display, &title, size)?;
        let renderer = Renderer::new(&win.gpu, &self.args.data, win.format())?;
        let hud = Hud::new(&win.gpu, &self.args.data, win.format())?;
        let menu = MenuLayer::new(&win.gpu, &self.args.data, win.format())?;
        // one seat per member, in the corners: the wizard's top left, drawn as the quick-start
        // WARRIOR its sheet is (retail's member 1: green, the warrior's face); made where the
        // bake has the art even with no party yet (the main menu), for retail's pointer
        let seats = if self.playing() {
            Seat::for_party(&self.world, 4)
        } else {
            Vec::new()
        };
        let panels = Panels::new(&win.gpu, &self.args.data, win.format(), &seats)?;
        let mut sheets = Sheets::new(&self.args.data, win.format());
        sheets.show_xp = self.wizard;
        // Shadoworlds: the strip and the classic inventory screen, which stands for the
        // sheets (`--inventory`, `--open` open it on that member)
        let strip = strip::Strip::new(&win.gpu, &self.args.data, win.format())?;
        let screen = party_screen::Screen::new(&win.gpu, &self.args.data, win.format())?;
        if screen.is_some() {
            if let Some(&m) = self.open_at_start.first().filter(|_| self.playing()) {
                self.party_screen = Some(party_screen::Open::new(m));
            }
        } else {
            for &m in &self.open_at_start {
                sheets.set(m, true, true);
            }
        }
        if let Some(c) = self.panel_input.get_mut(ME) {
            for &b in &self.args.press {
                if strip.is_some() {
                    c.press_plain(&mut self.world, ME, Button::ALL[b], 0.0);
                } else {
                    c.press(&mut self.world, ME, Button::ALL[b], 0.0);
                }
                c.release();
            }
        }
        let lines = ll_render::lines::Lines::new(&win.gpu, win.format());
        let damage = damage::Layer::new(&self.args.data, win.format());
        let cinema = cinema::Layer::new(&win.gpu, &self.args.data, win.format())?;
        let tactics = tactics::PlanLayer::new(&win.gpu, &self.args.data, win.format())?;
        let mut formation = formation_panel::FormationPanel::new(&self.args.data, win.format());
        if let Some(f) = &mut formation {
            f.open = self.args.formation_open;
        }
        self.state = Some(WindowState {
            win,
            renderer,
            hud,
            panels,
            sheets,
            strip,
            screen,
            menu,
            lines,
            damage,
            cinema,
            formation,
            tactics,
        });
        if self.settings.fullscreen() {
            self.apply_window();
        }
        Ok(())
    }

    /// Is the world paused (a message up, the game menu open, the game over)?
    fn paused(&self) -> bool {
        self.shown.is_some() || self.menu.is_open() || self.game_over()
    }

    /// The scales in effect for the window now (`settings::Scales`).
    fn scales(&self) -> Scales {
        let size = self.state.as_ref().map_or((1280, 800), |s| s.win.size());
        // Shadoworlds: the corners' span; its sheets to fit when they are on
        if let Some(st) = self.state.as_ref()
            && let Some(strip) = st.strip.as_ref()
        {
            let (w, h) = strip.size();
            let fit = if self.sw_sheets() {
                sheets::fit(size, st.sheets.size(), true)
            } else {
                u32::MAX
            };
            return Scales::of(&self.settings, size, (w as u32, h as u32), fit);
        }
        let panels = self.state.as_ref().and_then(|s| s.panels.as_ref());
        let span = panels.map_or((0, 0), |p| p.art.span());
        let fit = self
            .state
            .as_ref()
            .map_or(1, |s| sheets::fit(size, s.sheets.size(), panels.is_some()));
        Scales::of(&self.settings, size, span, fit)
    }

    /// Shadoworlds with CHEST STORAGE: its members' inventories are sheets in their corners
    /// (`sw_sheet`), not retail's screen.
    fn sw_sheets(&self) -> bool {
        self.settings.compact_sheets() && self.state.as_ref().is_some_and(|s| s.screen.is_some())
    }

    /// Open the game menu: held keys and panel buttons let go (the world waits), the saves
    /// listed afresh.
    fn open_menu(&mut self) {
        self.menu.open();
        self.menu.can_save = !self.game_over();
        self.list_saves();
        self.controls.held.clear();
        for c in &mut self.panel_input {
            c.release();
        }
        self.sheet_hold = None;
    }

    /// Read the saves directory into the menu.
    fn list_saves(&mut self) {
        self.autosave_wait();
        let list = (self.saves_dir.as_deref())
            .map(|d| saves::list(d, &self.world.data, true))
            .unwrap_or_default();
        self.menu.set_saves(list);
    }

    /// What a menu input did: quit, a setting changed (kept in the file too, and applied), a
    /// game started, saved, loaded or left, a save deleted.
    fn menu_outcome(&mut self, el: &ActiveEventLoop, o: Outcome) {
        match o {
            Outcome::Quit => el.exit(),
            Outcome::Changed(id) => self.setting_changed(id),
            Outcome::NewGame => self.new_game(),
            Outcome::Save(name) => {
                self.menu.notice = Some(match self.save_as(&name) {
                    Ok(()) => format!("SAVED AS {name}"),
                    Err(e) => failure("COULD NOT SAVE", &e),
                });
                self.list_saves();
            }
            Outcome::Load(i) => {
                if let Err(e) = self.load(i) {
                    self.menu.notice = Some(failure("COULD NOT LOAD", &e));
                }
            }
            Outcome::Delete(i) => {
                if let Some(s) = self.menu.saves().get(i)
                    && let Err(e) = std::fs::remove_file(&s.path)
                {
                    eprintln!("deleting {}: {e}", s.path.display());
                    self.menu.notice = Some("COULD NOT DELETE IT".into());
                }
                self.list_saves();
            }
            Outcome::MainMenu => self.enter_title(),
            Outcome::KeysChanged => {
                self.saved.set_keys(self.settings.keys().clone());
                if let Some(p) = self.settings_path.clone() {
                    self.saved.save(&p);
                }
            }
            Outcome::None | Outcome::Closed => {}
        }
    }

    /// Save the game under `name` (`saves::write`; between ticks, as the menu pauses the
    /// world).
    fn save_as(&mut self, name: &str) -> Result<()> {
        let dir = self
            .saves_dir
            .as_deref()
            .context("no home directory to save in")?;
        let bytes = self.world.save_game(name, saves::now())?;
        saves::write(dir, name, &bytes)?;
        Ok(())
    }

    /// Write the AUTOSAVE (the view entered another level): the state now, the file in the
    /// background; a failure is only reported on stderr.
    fn autosave(&mut self) {
        let Some(dir) = self.saves_dir.clone() else {
            return;
        };
        let bytes = match self.world.save_game(saves::AUTOSAVE, saves::now()) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("autosave: {e:#}");
                return;
            }
        };
        // one at a time, in order: an older one never lands over a newer one
        self.autosave_wait();
        self.autosaving = Some(std::thread::spawn(move || {
            if let Err(e) = saves::write(&dir, saves::AUTOSAVE, &bytes) {
                eprintln!("autosave: {e:#}");
            }
        }));
    }

    /// Wait for the AUTOSAVE being written, if any.
    fn autosave_wait(&mut self) {
        if let Some(h) = self.autosaving.take() {
            let _ = h.join();
        }
    }

    /// Load listed save `i` and play it: a wizard game in wizard mode, else as a new game
    /// would be (engine.md, Saved games: the settings the world carries set again).
    fn load(&mut self, i: usize) -> Result<()> {
        let s = self.menu.saves().get(i).context("no such save")?;
        let meta = s.meta.clone().context("not a saved game")?;
        let bytes = std::fs::read(&s.path).with_context(|| s.path.display().to_string())?;
        let world = World::load_game(self.world.data.clone(), &bytes)?;
        self.start_game(world, meta.wizard);
        Ok(())
    }

    /// Leave the game for the main menu: the title tune, the saves listed afresh; the world
    /// a stand-in until a game starts.
    fn enter_title(&mut self) {
        let data = self.world.data.clone();
        let level = data.start_level;
        // the title tune, if it plays already (after the ending), carries on
        let keep = self
            .audio
            .as_ref()
            .is_some_and(|a| a.music_playing() == Some(TITLE_MUSIC));
        self.start_game_music(World::new(data, level), false, keep);
        self.title = true;
        self.controls.pan_keys = false;
        self.menu.open_title();
        self.list_saves();
        if let Some(a) = self.audio.as_mut()
            && let Err(e) = a.play_music(TITLE_MUSIC)
        {
            eprintln!("title music: {e:#}");
        }
    }

    /// Play the bake's cinema sequence `id` (`cinema.json`), `then` to follow; false (nothing
    /// changes) when the bake has none such.
    fn play_cinema(&mut self, id: &str, then: AfterCinema) -> bool {
        let Some(seq) = cinema::Sequence::load(&self.args.data, id) else {
            return false;
        };
        self.menu.close();
        self.controls.held.clear();
        // its music from the start (an intro's title tune carries on into the main menu:
        // `play_music` leaves a track already playing alone), else silence
        if let Some(a) = self.audio.as_mut() {
            match &seq.music {
                Some(m) => {
                    if let Err(e) = a.play_music(m) {
                        eprintln!("music: {e:#}");
                    }
                }
                None => a.stop_music(),
            }
        }
        self.handover = None;
        self.cinema = Some(cinema::Playing { seq, t: 0.0, then });
        true
    }

    /// The outro's frame (`outro::Outro::advance`): its world ticks under its own clock, the
    /// view where it looks; over, the ending.
    fn outro_update(&mut self, dt: f32) {
        let Some(mut o) = self.outro.take() else {
            return;
        };
        let hz = self.tick_hz();
        let shown = o.advance(&mut self.world, dt, hz);
        self.outro_black = shown.black;
        self.outro_flash = shown.flash;
        self.cam.focus = Vec2::new(shown.focus.0, shown.focus.1);
        if let Some(y) = shown.yaw {
            self.cam.yaw = y;
        }
        if let Some(z) = shown.zoom {
            let h = self.state.as_ref().map_or(720, |s| s.win.size().1) as f32;
            self.cam.zoom = z * h / outro::ZOOM_HEIGHT;
        }
        self.cam.tick_alpha = if self.settings.smooth_motion() {
            shown.tick_alpha
        } else {
            1.0
        };
        self.cam.residual = self.settings.residual_light(self.world.data.game);
        self.cam.danger = self.settings.danger_signs();
        self.cam.cut_from = cut_cell(&self.world);
        self.cam.highlight = None;
        self.cam.highlight_member = None;
        self.sound_settings();
        self.play_sounds();
        let _ = self.world.take_marks();
        if shown.done {
            self.end_outro();
        } else {
            self.outro = Some(o);
        }
    }

    /// The outro is over (or skipped): the ending, its opening black left out (the outro
    /// ends on black).
    fn end_outro(&mut self) {
        self.outro = None;
        if self.play_cinema("ending", AfterCinema::Title)
            && let Some(c) = self.cinema.as_mut()
        {
            c.t = c.seq.lead_in();
        }
    }

    /// The cinema sequence is over (or skipped): what follows it.
    fn finish_cinema(&mut self) {
        let Some(c) = self.cinema.take() else { return };
        // the main menu comes in through the last picture
        self.handover = Some(0.0);
        match c.then {
            AfterCinema::TitleWaiting if self.title => {
                self.menu_wait = Some(MENU_WAIT);
                self.menu.open_title();
                if let Some(a) = self.audio.as_mut()
                    && let Err(e) = a.play_music(TITLE_MUSIC)
                {
                    eprintln!("title music: {e:#}");
                }
            }
            AfterCinema::Title if self.title => {
                self.menu.open_title();
                if let Some(a) = self.audio.as_mut()
                    && let Err(e) = a.play_music(TITLE_MUSIC)
                {
                    eprintln!("title music: {e:#}");
                }
            }
            AfterCinema::Title | AfterCinema::TitleWaiting => self.enter_title(),
        }
    }

    /// An event while a cinema sequence plays (`App::cinema`): a key or a button skips it (or,
    /// on its last picture, goes on); the frame draws only the sequence. True when handled.
    fn cinema_event(&mut self, ev: &WindowEvent) -> bool {
        match ev {
            WindowEvent::KeyboardInput { event, .. } => {
                let modifier = matches!(
                    event.physical_key,
                    PhysicalKey::Code(
                        KeyCode::AltLeft
                            | KeyCode::AltRight
                            | KeyCode::ShiftLeft
                            | KeyCode::ShiftRight
                            | KeyCode::ControlLeft
                            | KeyCode::ControlRight
                            | KeyCode::SuperLeft
                            | KeyCode::SuperRight
                    )
                );
                if event.state == ElementState::Pressed && !event.repeat && !modifier {
                    self.finish_cinema();
                }
                // modifiers and Alt+Enter (fullscreen) still reach the usual handling
                let alt_enter = self.alt
                    && matches!(
                        event.physical_key,
                        PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
                    );
                !modifier && !alt_enter
            }
            WindowEvent::MouseInput { state, .. } => {
                if *state == ElementState::Pressed {
                    self.finish_cinema();
                }
                true
            }
            WindowEvent::RedrawRequested => {
                self.update();
                // over this frame: the menu draws
                self.draw_cinema()
            }
            _ => false,
        }
    }

    /// Draw the cinema sequence's moment this frame; false when none plays.
    fn draw_cinema(&mut self) -> bool {
        let Some(c) = &self.cinema else {
            return false;
        };
        let moment = c.seq.at(c.t);
        let Some(s) = &mut self.state else {
            return true;
        };
        let size = s.win.size();
        s.cinema.update(&s.win.gpu, &c.seq, &moment, size);
        let Some(frame) = s.win.frame() else {
            return true;
        };
        let view = frame.texture.create_view(&Default::default());
        s.cinema.draw(&s.win.gpu, &view, size.0, size.1);
        s.win.present(frame);
        true
    }

    /// Setting `id` changed in the menu (or by Alt+Enter): write it to the file and apply it.
    /// The scales and smooth movement are read every frame.
    fn setting_changed(&mut self, id: Id) {
        self.saved.set(id, self.settings.get(id));
        // switched off, an open plan goes
        if id == Id::TacticalAction && !self.settings.tactical_action() {
            self.tactics = None;
        }
        if let Some(p) = self.settings_path.clone() {
            self.saved.save(&p);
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
        // fullscreen captures the pointer, a window lets it go
        self.set_capture(self.settings.fullscreen());
    }

    /// Capture the pointer (confined to the window, for edge panning) or let it go. Where
    /// the platform can't confine it (macOS) it stays free; the edges still pan while it
    /// is on them.
    fn set_capture(&mut self, on: bool) {
        self.captured = on;
        let Some(st) = &self.state else { return };
        let mode = if on {
            winit::window::CursorGrabMode::Confined
        } else {
            winit::window::CursorGrabMode::None
        };
        if let Err(e) = st.win.window.set_cursor_grab(mode)
            && on
        {
            eprintln!("pointer capture: {e}");
        }
    }

    /// The farthest the normal game's view zooms out (`zoom_floor`); wizard mode, and a game
    /// without corner panels, keep the wider limit (`ll_input::VIEW_ROWS_FAR`).
    fn zoom_floor(&self, height: f32) -> f32 {
        if self.wizard {
            return 0.0;
        }
        let Some(st) = &self.state else { return 0.0 };
        let size = st.win.size();
        let rect = match &st.strip {
            Some(q) => Some(q.rect_of(&self.world, 0, size, self.scales().panel)),
            None => st.panels.as_ref().and_then(|p| p.rect_of(0, size)),
        };
        zoom_floor(height, rect)
    }

    fn update(&mut self) {
        self.menu.hide_tactical = !self.settings.tactical_action();
        self.menu.advanced = self.settings.advanced();
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        self.dt = dt;
        // a cinema sequence runs alone: no game ticks under it
        if let Some(c) = &mut self.cinema {
            c.t += dt;
            if c.seq.at(c.t).over {
                self.finish_cinema();
            }
            self.sound_settings();
            return;
        }
        if self.outro.is_some() {
            self.outro_update(dt);
            return;
        }
        if self.title {
            // the main menu: no game runs; the volumes still follow the settings
            self.sound_settings();
            return;
        }
        let width = self.state.as_ref().map_or(1280, |s| s.win.config.width) as f32;
        let height = self.state.as_ref().map_or(720, |s| s.win.config.height) as f32;
        // the world waits while a message is up or the game menu is open: no ticks, and
        // the play clock (the panel buttons' holds) stands still; the view may settle
        let paused = self.paused();
        if !paused {
            self.clock += dt;
        }
        // the player's bindings (`bindings.rs`), renewed each frame: the menu may change them
        self.controls.keys = self.settings.keys().cam_keys();
        self.controls
            .update(&mut self.cam, &self.world, dt, width, false);
        // the game's zoom: the default for a new view, always within the limits for the
        // window (a resize keeps the zoom where it can)
        if self.state.is_some() {
            if std::mem::take(&mut self.zoom_fresh) {
                self.cam.zoom = ll_input::default_zoom(height);
            }
            if !self.wizard {
                ll_input::limit_zoom(&mut self.cam, height);
            }
            self.cam.zoom = self.cam.zoom.max(self.zoom_floor(height));
        }
        // the held keys' direction (renewed each frame: the view may turn): in the party game
        // the leader walks it, the party following (D-C19); in wizard mode the leader alone;
        // not while the world waits
        if self.playing() && !paused {
            // a dead leader moves nobody (C8), the held keys included
            // nor while the inventory screen is up (modal: the release still stops a walk)
            let held =
                ll_input::walk_direction(&self.cam, &self.controls.held, &self.controls.keys)
                    .filter(|_| !self.leader_down() && self.party_screen.is_none());
            let me = self.world.leader;
            // the following belongs to the formation walk: with another part chosen, or
            // none, it ends at once (the others finish a walk under way, but take no more;
            // the user, 2026-12-19: before, it lasted through the leader's next action)
            let mode = self.panel_input.get(me).and_then(|c| c.mode);
            if self.world.follow && self.party_game() && mode != Some(Mode::Formation) {
                self.world.stop_follow();
            }
            // the keys walk the leader alone (the following off, as the right leg turns it
            // off), for the careful steps the keys are for; with the formation walk chosen
            // (the left leg) they lead the party (the user, 2026-12-19)
            let lead_party = self.party_game()
                && self.panel_input.get(me).and_then(|c| c.mode) == Some(Mode::Formation);
            if let Some(dir) = held {
                if lead_party {
                    self.world.order_party_heading(Some(dir));
                } else {
                    self.world.stop_follow();
                    self.world.order_heading(me, Some(dir));
                }
                self.key_walking = true;
            } else if self.key_walking {
                self.key_walking = false;
                if self.party_game() {
                    self.world.order_party_heading(None);
                } else {
                    self.world.order_stop(me);
                }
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
            // an attack/use chosen for a hand item that has just been used up (a cast
            // scroll, a bow down to its last charge, an emptied gun) lets go: nothing is left
            // to do with it (D-C33); one chosen for an item already spent stays (an altar)
            let spent = self.world.hand_spent(m);
            if self.spent.len() <= m {
                self.spent.resize(m + 1, spent);
            }
            if c.mode == Some(Mode::AttackUse) && spent && !self.spent[m] {
                c.mode = None;
            }
            self.spent[m] = spent;
        }
        if !paused {
            self.sheet_hold_tick(dt);
        }
        // Shadoworlds' inventory screen: the injectors' animations run; it closes when its
        // shown member dies or falls (`$105A0`–`$105FE`)
        if let Some(open) = &mut self.party_screen {
            if !paused {
                open.tick(dt);
            }
            let shown = open.shown;
            if self
                .world
                .party
                .get(shown)
                .is_none_or(|mb| !mb.alive() || mb.passing())
            {
                self.close_screen();
            }
        }
        // the head lamp's aim (Shadoworlds): the pointer over the world puts the beam's aim
        // on the cell under it, if the leader sees it, in any cursor mode (D-W18); in the
        // examine and attack/use modes the idle leader also turns toward it (retail's)
        let free = self.playing() && !self.menu.is_open() && self.party_screen.is_none();
        let aiming = free && matches!(self.mode(), Some(Mode::AttackUse | Mode::Examine));
        let point = self.world_cursor().filter(|_| free).map(|(size, c)| {
            let p = ll_input::view_point(&self.world, &self.cam, size, c);
            (p.x, p.y)
        });
        self.world.aim_lamp(aiming, point);
        self.type_message(dt);
        // the world runs at a fixed tick: the game's retail rate times TICK RATE
        if !paused {
            self.acc += dt;
            let step = 1.0 / self.tick_hz();
            while self.acc >= step {
                self.world.step();
                self.acc -= step;
                if self.game_over() {
                    // the game stops ticking (retail's ui mode 8): held walks and buttons go
                    self.acc = 0.0;
                    self.controls.held.clear();
                    for c in &mut self.panel_input {
                        c.release();
                    }
                    self.sheet_hold = None;
                    self.held = None;
                    break;
                }
            }
        }
        self.sound_settings();
        self.play_sounds();
        // the hits since the last frame flash in the view, on the panels and the sheets
        // (`damage`); the flashes age while the world runs
        if !paused {
            self.flashes.tick(dt);
        }
        let marks = self.world.take_marks();
        self.flashes.add(&marks, self.world.tick, self.tick_hz());
        // the view entered another level (the leader's): the AUTOSAVE, between ticks; not
        // once the game is lost, nor in wizard mode (a dev tool: its warps would overwrite
        // the player's AUTOSAVE)
        if self.world.level.index != self.level_saved {
            self.level_saved = self.world.level.index;
            if self.playing() && !self.game_over() && !self.wizard_mode() {
                self.autosave();
            }
        }
        // a member's read reached its sign: its message (the world waits while it shows)
        if let Some(i) = self.world.take_read() {
            self.read(i);
        }
        // the game won (Shadowlands: the code-14 lock, party.md, Winning): the ending, once
        if self.world.won && !self.ended {
            self.ended = true;
            match outro::Outro::for_world(&self.world) {
                // the in-game outro first (D-C35), the title tune from its start
                Some(o) => {
                    self.outro = Some(o);
                    self.outro_black = 0.0;
                    self.menu.close();
                    self.controls.held.clear();
                    if let Some(a) = self.audio.as_mut()
                        && let Err(e) = a.play_music(TITLE_MUSIC)
                    {
                        eprintln!("title music: {e:#}");
                    }
                }
                None => {
                    self.play_cinema("ending", AfterCinema::Title);
                }
            }
        }
        // the leader's implied part: what a plain click would do now, pulsing
        let implied = self.implied_mode().map(|m| {
            (
                m,
                player_panel::pulse_step(self.start.elapsed().as_secs_f32()),
            )
        });
        // the body part under the pointer, on whichever member's panel (a click there
        // presses it); not with an item on the cursor (the click drops it) or the menu up
        let hover = self
            .cursor
            .filter(|_| self.held.is_none() && !self.menu.is_open())
            .and_then(|c| self.panel_hit(c))
            .and_then(|(m, b)| Some((m, b?)));
        let lead = self.world.leader;
        // the leader's ground fades in, the others' out (D-V18); not for a party of one
        let many = self.world.party.len() > 1;
        let step = dt / player_panel::GLOW_TIME;
        for (k, c) in self.panel_input.iter_mut().enumerate() {
            let target = if many && k == lead { 1.0 } else { 0.0 };
            c.glow = if c.glow < target {
                (c.glow + step).min(target)
            } else {
                (c.glow - step).max(target)
            };
            c.implied = implied.filter(|_| k == lead);
            c.hover = hover.filter(|&(m, _)| m == k).map(|(_, b)| b);
        }
        // a leader change (the sim hands the lead on when the leader leaves the level)
        // clears the cursor mode (`$A67E`)
        if self.world.leader != self.last_leader {
            self.last_leader = self.world.leader;
            for c in &mut self.panel_input {
                c.mode = None;
            }
        }
        self.follow_held();
        // the wizard is drawn between its last two tick positions, and the view follows that
        // drawn position, smoothly every frame (`CameraFollow`); on another level it is
        // there at once
        // (the improvement can be turned off: retail draws them at their tick positions)
        self.cam.residual = self.settings.residual_light(self.world.data.game);
        self.cam.danger = self.settings.danger_signs();
        self.cam.show_hidden = self.settings.show_hidden();
        self.cam.cut_from = cut_cell(&self.world);
        // (1.0 stands for smoothing off: a smoothed frame stays short of it, or a glide over
        // several ticks would jump to its end)
        self.cam.tick_alpha = if self.settings.smooth_motion() {
            (self.acc * self.tick_hz()).clamp(0.0, 0.999)
        } else {
            1.0
        };
        let lead = self.world.party.get(self.world.leader);
        let here = lead.filter(|m| m.level == self.world.level.index);
        let drawn = here.or(self.world.members_here().next()).map(|m| {
            let (x, y) = ll_render::drawn_at(m, self.cam.tick_alpha);
            Vec2::new(x as f32 / CELL as f32, y as f32 / CELL as f32)
        });
        if let Some(p) = drawn {
            if self.follow_level != self.world.level.index {
                self.follow_level = self.world.level.index;
                // level entry clears the cursor mode and its lit part (`$17FB8`), and the
                // item on the cursor goes back (its slot's object list was the old level's)
                self.set_mode(None);
                self.held = None;
                self.held_item = None;
                self.drag = None;
                self.pawn_drag = None;
                self.follow.look_at(p);
                self.follow.pan = Vec2::ZERO;
                self.cam.focus = p;
            }
            self.follow.track(p);
            // the pointer on an edge pans the view (captured or fullscreen, nothing modal
            // up), never so far the leader leaves the window's middle
            let size = self.state.as_ref().map(|s| s.win.size());
            let edge = (self.captured || self.settings.fullscreen())
                && self.focused
                && !self.menu.is_open()
                && self.party_screen.is_none();
            if let (true, Some(size), Some(c)) = (edge, size, self.cursor)
                && let Some(dir) = ll_input::edge_direction(c, size)
            {
                self.follow.edge_pan(&self.cam, dir, size.1 as f32, dt);
            }
            if let Some(size) = size {
                self.follow.keep(&self.cam, p, size);
            }
            self.follow.update(&mut self.cam, dt);
            ll_input::clamp_focus(&mut self.cam, &self.world);
        }
    }

    /// The sound settings into the world and the mixer, the rules a setting overrides (ITEM
    /// PASSING REACH), PATHFINDING and the BALANCING knobs.
    fn sound_settings(&mut self) {
        let r = self.settings.give_reach();
        self.world.rules.rules_mut().items.give_reach = [r, r];
        self.world.footsteps = self.settings.footsteps();
        self.world.pathfinding = self.settings.pathfinding();
        self.world.balance = self.settings.balance();
        self.world.fixed_ring = self.settings.fixed_inventory();
        self.world.douse_light = self.settings.douse_light();
        // the purse and keyring live on the compact sheet (CHEST STORAGE): off, every pocket
        // empties into its member's free slots, the rest at its feet
        let pockets = self.settings.compact_sheets();
        if let Some(st) = self.state.as_mut() {
            st.sheets.pockets = pockets;
        }
        if !pockets {
            for m in 0..self.world.party.len() {
                self.world.empty_pocket(m);
            }
        }
        let v = (
            self.settings.get(Id::MusicVolume),
            self.settings.get(Id::EffectsVolume),
        );
        if let Some(a) = self.audio.as_mut()
            && self.volumes != Some(v)
        {
            a.set_volumes(
                self.settings.volume(Id::MusicVolume),
                self.settings.volume(Id::EffectsVolume),
            );
            self.volumes = Some(v);
        }
    }

    /// Play the effects the world asked for since the last frame (`ll_sim::sound`), each
    /// placed by where it happened in the view (`placement`); one on another level (a split
    /// party) plays centred and softer.
    fn play_sounds(&mut self) {
        let cues = self.world.take_sounds();
        let Some(audio) = self.audio.as_mut() else {
            return;
        };
        let (w, h) = self.state.as_ref().map_or((1280, 800), |s| s.win.size());
        let vp = self.cam.view_proj(w, h);
        for c in cues {
            let at = if c.level == self.world.level.index {
                let p = vp.project_point3(ll_render::glam::Vec3::new(
                    c.at.0 as f32 / CELL as f32,
                    0.0,
                    c.at.1 as f32 / CELL as f32,
                ));
                placement(p.x, p.y)
            } else {
                ll_audio::Placement {
                    pan: 0.0,
                    gain: OFF_VIEW_GAIN,
                }
            };
            let at = if c.sound == ll_sim::sound::Sound::Footstep {
                ll_audio::Placement {
                    gain: at.gain * FOOTSTEP_GAIN,
                    ..at
                }
            } else {
                at
            };
            audio.play_effect(c.effect, c.slot, at);
        }
    }

    /// Keep the cursor on the same item: newly picked up, remember which object it is; when
    /// the inventory has shifted, find its slot again (its owner's); when no slot holds it
    /// any more (eaten, thrown, burnt out, put down, its owner died…), clear the cursor. Run
    /// after every click and every tick.
    fn follow_held(&mut self) {
        let at = |m: usize, p: Place| self.world.item_at(m, p);
        match (self.held, self.held_item) {
            (None, _) => self.held_item = None,
            (Some((m, p)), None) => {
                self.held_item = at(m, p);
                if self.held_item.is_none() {
                    self.held = None;
                }
            }
            (Some((m, p)), Some(obj)) if at(m, p) == Some(obj) => {}
            (Some((m, _)), Some(obj)) => {
                self.held = self.world.place_of(m, obj).map(|p| (m, p));
                if self.held.is_none() {
                    self.held_item = None;
                }
            }
        }
    }

    /// A sheet's held button, every frame (not while the world waits): the FORCE scales
    /// step at `force_rate` of the time held (`World::force_button`); a ring arrow turns
    /// the ring again every `player_panel::HOLD`, as the player panel's.
    /// Only while the pointer stays on the button (retail tests the zone under the pointer
    /// each frame, `$EB5A`): off it, nothing steps; back on it, the hold goes on.
    fn sheet_hold_tick(&mut self, dt: f32) {
        let now = self.clock;
        let on = self.sheet_hold.is_some_and(
            |h| matches!(self.spot(), Spot::Sheet(m, Some(t)) if m == h.member && t == h.target),
        );
        let Some(h) = &mut self.sheet_hold else {
            return;
        };
        if !on {
            h.acc = 0.0;
            h.acting = false;
            return;
        }
        match h.target {
            Target::Force => {
                h.held += dt;
                h.acc += dt * force_rate(h.held);
                while h.acc >= 1.0 {
                    h.acc -= 1.0;
                    h.acting = self.world.force_button(h.member);
                }
            }
            Target::Ring(n) => {
                if now - h.last >= player_panel::HOLD {
                    h.last = now;
                    self.world.ring_arrow(h.member, n > 0);
                }
            }
            _ => self.sheet_hold = None,
        }
    }

    /// Is there a party to play (the new game's, or the wizard)? Without one the game is a
    /// camera over the running world (a game without a quick-start party); in the main menu
    /// there is no game.
    fn playing(&self) -> bool {
        !self.title && !self.world.party.is_empty()
    }

    /// Wizard mode (`--wizard`, or a wizard game loaded): the WIZARD panel, its tools and
    /// keys.
    /// Ticks per second: the game's retail rate (the rules' `ticks_per_second`) times the
    /// TICK RATE setting.
    fn tick_hz(&self) -> f32 {
        self.world.rules.rules().ticks_per_second * self.settings.tick_scale()
    }

    fn wizard_mode(&self) -> bool {
        self.wizard
    }

    /// The party game (no `--wizard`, the game has a quick-start party): the party follows
    /// the leader in formation, and the game can be lost.
    fn party_game(&self) -> bool {
        self.playing() && !self.wizard
    }

    /// The party game's leader is dead, dying or reviving: as retail (party.md, Choosing the
    /// leader, C8), world clicks and the held keys move nobody until another member's panel
    /// is clicked. Wizard mode keeps acting for whoever leads.
    fn leader_down(&self) -> bool {
        self.party_game()
            && self
                .world
                .party
                .get(self.world.leader)
                .is_none_or(|mb| !mb.alive())
    }

    /// Retail's game over (combat.md, Game over): the party game, every member dead and the
    /// rules' wait passed (`World::game_over`). The world stops; a click starts a new game.
    fn game_over(&self) -> bool {
        self.party_game() && self.world.game_over()
    }

    /// A new game (the main menu's or the game over's NEW GAME, D-C10): the quick-start
    /// party's, or for a game without one the camera over the start level.
    fn new_game(&mut self) {
        let data = self.world.data.clone();
        let world = if self.world.quick_start() {
            match World::new_game(data) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("new game: {e:#}");
                    self.menu.notice = Some(failure("NO NEW GAME", &e));
                    return;
                }
            }
        } else {
            World::new(data.clone(), data.start_level)
        };
        self.start_game(world, false);
    }

    /// Play `world` (a new game, a loaded one, or the main menu's stand-in), in wizard mode
    /// with `wizard`: every piece of the front end's state of the game before goes (the
    /// message, the cursor item and drags, held keys and buttons, tools and pickers, the
    /// sheets, the menu), the panels are seated for its party, the view put on its leader;
    /// the settings the world carries are set again, the title tune stops.
    fn start_game(&mut self, world: World, wizard: bool) {
        self.start_game_music(world, wizard, false);
    }

    /// `start_game`, the music playing on with `keep` (the main menu after the ending).
    fn start_game_music(&mut self, world: World, wizard: bool, keep: bool) {
        self.world = world;
        self.ended = self.world.won;
        self.cinema = None;
        self.menu_wait = None;
        self.outro = None;
        self.flashes.clear();
        self.wizard = wizard;
        self.title = false;
        self.menu.close();
        self.shown = None;
        self.shown_sign = None;
        self.typed = None;
        self.held = None;
        self.held_item = None;
        self.drag = None;
        self.pawn_drag = None;
        self.sheet_hold = None;
        self.party_screen = None;
        self.key_walking = false;
        self.tactics = None;
        self.acc = 0.0;
        self.tool = None;
        self.picker = None;
        self.spawn = None;
        self.hint = None;
        self.route_preview = None;
        self.still = None;
        self.pointer = None;
        self.controls.held.clear();
        self.controls.pan_keys = !self.playing();
        self.panel_input = vec![Control::default(); self.world.party.len()];
        self.last_leader = self.world.leader;
        if let Some(st) = &mut self.state {
            st.renderer.reset_world();
            st.sheets.close_all();
            st.sheets.show_xp = wizard;
            if let Some(p) = &mut st.panels {
                let n = p.art.slots();
                let seats: Vec<Seat> = Seat::for_party(&self.world, 4)
                    .into_iter()
                    .filter(|s| s.slot < n)
                    .collect();
                if let Err(e) = p.set_seats(&st.win.gpu, &seats) {
                    eprintln!("player panels: {e:#}");
                }
            }
        }
        self.cam = initial_camera(&self.world);
        self.zoom_fresh = true;
        self.follow = ll_input::CameraFollow::new(self.cam.focus);
        self.follow_level = self.world.level.index;
        self.level_saved = self.world.level.index;
        self.sound_settings();
        if !keep && let Some(a) = self.audio.as_mut() {
            a.stop_music();
        }
    }

    /// Change the wizard's step size by `n` increments of `STEP_INC` units.
    fn change_step(&mut self, n: i32) {
        let Some(m) = self.world.party.get_mut(ME) else {
            return;
        };
        let k = (m.step + STEP_INC / 2) / STEP_INC + n;
        m.step = (k * STEP_INC).clamp(STEP_INC, STEP_MAX);
    }

    /// Change the wizard's combat level by `n` (0 up to the rules' level cap).
    fn change_combat(&mut self, n: i32) {
        let max = self.world.rules.rules().party.max_level;
        if let Some(m) = self.world.party.get_mut(ME) {
            m.sheet.combat_level = (m.sheet.combat_level + n).clamp(0, max);
        }
    }

    /// Change the wizard's strength by `n` steps of `STRENGTH_STEP`, from 1 up to the rules'
    /// cap: its max (what regeneration climbs back to) and its current strength both (a
    /// potion's boost running on top is dropped from the current).
    fn change_strength(&mut self, n: i32) {
        let max = self.world.rules.rules().party.max_strength;
        if let Some(m) = self.world.party.get_mut(ME) {
            let s = (m.sheet.max_strength + n * STRENGTH_STEP).clamp(1, max);
            m.sheet.max_strength = s;
            m.sheet.strength = s;
        }
    }

    /// Change the radius of the wizard's own light by `n` half cells: its intensity, whose
    /// bright core reaches intensity / 16 cells (`ll_sim::light`), from `LIGHT_STEP` up to
    /// `LIGHT_MAX` (a full torch's is 2.25 cells).
    fn change_light(&mut self, n: i32) {
        if let Some(g) = self
            .world
            .party
            .get_mut(ME)
            .and_then(|m| m.body.glow.as_mut())
        {
            g.intensity = (g.intensity as i32 + n * LIGHT_STEP).clamp(LIGHT_STEP, LIGHT_MAX) as u8;
        }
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
        self.panel_input.get(self.world.leader).and_then(|c| c.mode)
    }

    fn set_mode(&mut self, mode: Option<Mode>) {
        if let Some(c) = self.panel_input.get_mut(self.world.leader) {
            c.mode = mode;
        }
    }

    /// The member a world click acts for: the owner of the item on the cursor, else the
    /// leader.
    fn actor(&self) -> usize {
        self.held.map_or(self.world.leader, |(m, _)| m)
    }

    /// Flip member `m`'s corner between its panel and its sheet. Opening lets go of the
    /// panel's held button; the leader's cursor mode stays, so a formation walk keeps going
    /// while an inventory is looked at (retail's inventory screen clears it, `$A730`: D-C33;
    /// a right click in the view still lets it go with the leader's buttons flipped away).
    fn toggle_sheet(&mut self, m: usize) {
        let Some(st) = &mut self.state else { return };
        if m >= self.world.party.len() {
            return;
        }
        if st.sheets.toggle(m)
            && let Some(c) = self.panel_input.get_mut(m)
        {
            c.release();
        }
    }

    /// Shadoworlds' inventory screen opens on member `m` (a right press on its face, I for
    /// the leader): a living member on this level (`$BC20`–`$BCA8`). The cursor mode goes
    /// and held buttons let go (retail's mode `$B`); the leader stays.
    fn open_screen(&mut self, m: usize) {
        // alive (`Member::alive`: a mortal above 0 HP; the invulnerable wizard at any HP,
        // which goes below 0) and on the level shown
        let ok = (self.world.party.get(m))
            .is_some_and(|mb| mb.alive() && mb.level == self.world.level.index);
        if !ok || self.state.as_ref().is_none_or(|s| s.screen.is_none()) {
            return;
        }
        self.set_mode(None);
        for c in &mut self.panel_input {
            c.release();
        }
        self.held = None;
        self.drag = None;
        self.pawn_drag = None;
        self.party_screen = Some(party_screen::Open::new(m));
    }

    /// Shadoworlds' inventory screen closes (a right press, Esc, its shown member dying):
    /// the item on the cursor stays where it is (D-W12), and the shown member becomes the
    /// leader (`$1060A`).
    fn close_screen(&mut self) {
        let Some(open) = self.party_screen.take() else {
            return;
        };
        self.held = None;
        self.drag = None;
        self.pawn_drag = None;
        self.make_leader(open.shown);
    }

    /// What window pixel `p` is on of Shadoworlds' strip (none while the inventory screen
    /// shows).
    fn strip_hit(&self, p: (f32, f32)) -> Option<strip::Hit> {
        if self.party_screen.is_some() || !self.playing() {
            return None;
        }
        let st = self.state.as_ref()?;
        st.strip.as_ref()?.hit(&self.world, p, st.win.size())
    }

    /// A left press on Shadoworlds' strip (docs/shadoworlds-ui.md, Clicks). A face panel:
    /// the member becomes the leader with the cursor mode kept (formation walk turning into
    /// walk; none for a dead or sleeping leader, `$BAE6`–`$BBAA`), then its box acts
    /// (`strip_box`) or, on the leader's panel, its ring arrow is pressed. The figure: the
    /// leader presses its part's button (`panel_button_dispatch` `$BD0E`), which ends a pick.
    fn strip_click(&mut self, hit: strip::Hit) {
        use strip::{FaceZone, Hit};
        let now = self.clock;
        match hit {
            Hit::Figure(b) => {
                let m = self.world.leader;
                if let (Some(b), Some(c)) = (b, self.panel_input.get_mut(m)) {
                    self.held = None;
                    c.press_plain(&mut self.world, m, b, now);
                    self.tool = None;
                }
            }
            Hit::Face(m, zone) => {
                // a pick (the item on the cursor) of another member ends with the leader
                // change, unless the click passes it (a box)
                if !matches!(zone, Some(FaceZone::Box(_))) && self.held.is_some_and(|h| h.0 != m) {
                    self.held = None;
                }
                let mode = self.mode().map(|md| match md {
                    Mode::Formation => Mode::Walk,
                    md => md,
                });
                self.make_leader(m);
                let able = (self.world.party.get(m)).is_some_and(|mb| mb.alive() && !mb.asleep);
                self.set_mode(mode.filter(|_| able));
                if let Some(FaceZone::Box(s)) = zone {
                    self.strip_box(m, s);
                }
            }
        }
    }

    /// A click on member `m`'s box for slot `s` on the strip (`$BD60`, `$BD66`): with the
    /// item of a box of the same member on the cursor, the two swap (the same box: back);
    /// with another member's, it is passed over if the two are in giving reach (D-W11), else
    /// the click picks this box instead, as a fresh one; with nothing on the cursor, a box
    /// with an item picks it (retail's mode 5: a world click then puts or throws it, ours as
    /// any item on the cursor, D-C11), the cursor mode ending. A sleeping leader wakes first
    /// (`leader_wake` `$100DC`, before buttons 7 and 8).
    fn strip_box(&mut self, m: usize, s: usize) {
        let leader = self.world.leader;
        if self.world.party.get(leader).is_some_and(|mb| mb.asleep) {
            self.world.set_asleep(leader, false);
        }
        let to = (m, Place::Slot(s));
        let pick = |app: &mut Self| {
            if app.world.slot(m, s).is_some() {
                app.held = Some(to);
                app.set_mode(None);
            }
        };
        match self.held.take() {
            Some(h) if h == to => {}
            Some(h) => {
                if !self.world.move_item(h, to) {
                    pick(self);
                }
            }
            None => pick(self),
        }
    }

    /// The member whose player panel window pixel `p` is on, and the button there: not a
    /// panel whose corner shows the member's sheet.
    fn panel_hit(&self, p: (f32, f32)) -> Option<(usize, Option<Button>)> {
        let st = self.state.as_ref()?;
        let size = st.win.size();
        st.panels
            .as_ref()?
            .hit(p, size)
            .filter(|&(m, _)| !st.sheets.is_open(m))
    }

    /// Is window pixel `p` on any panel (the WIZARD panel, the player panels, the sheets)?
    fn on_panel(&self, p: (f32, f32)) -> bool {
        let Some(st) = &self.state else {
            return false;
        };
        let size = st.win.size();
        st.hud.covers(p, size, self.cam.zoom)
            || st.panels.as_ref().is_some_and(|q| q.covers(p, size))
            || st.sheets.covers(p, size)
            || self.party_screen.is_some()
            || st.strip.as_ref().is_some_and(|q| q.covers(p, size))
            || st.formation.as_ref().is_some_and(|f| f.covers(p, size))
            || (self.tactics.is_some() && st.tactics.contains(p, size))
    }

    /// What is under the pointer, for a drag.
    fn spot(&self) -> Spot {
        let (Some(st), Some(c)) = (&self.state, self.cursor) else {
            return Spot::Elsewhere;
        };
        let size = st.win.size();
        if self.party_screen.is_some() {
            return (st.screen.as_ref())
                .and_then(|q| q.hit(&self.world, c, size))
                .map_or(Spot::Elsewhere, Spot::Screen);
        }
        if let Some(z) = st.hud.zone_at(c, size, self.cam.zoom) {
            return Spot::Hud(z);
        }
        if let Some(h) = self.strip_hit(c) {
            return Spot::Strip(h);
        }
        if let Some((m, _, t)) = st.sheets.hit(c, size) {
            return Spot::Sheet(m, t);
        }
        if let Some((m, _)) = self.panel_hit(c) {
            return Spot::Portrait(m);
        }
        Spot::Elsewhere
    }

    /// The window size and the cursor, when the cursor is on the world (not on a panel).
    fn world_cursor(&self) -> Option<((u32, u32), (f32, f32))> {
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        (!self.on_panel(c)).then_some((st.win.size(), c))
    }

    /// What a click with the normal cursor would do to the object under it.
    fn intent(&self) -> Option<Intent> {
        let (size, c) = self.world_cursor()?;
        if !self.playing() || (self.held.is_some() && !self.settings.item_cursor()) {
            return None;
        }
        let holding = self.held.and_then(|(m, p)| self.world.item_at(m, p));
        let me = self.actor();
        match self.mode() {
            Some(m) => pick_mode_intent(&self.world, &self.cam, (size, c), me, m, holding),
            None if self.settings.context_actions() => {
                pick_intent(&self.world, &self.cam, size, c, me, holding)
            }
            None => None,
        }
    }

    /// Show sign `i`'s message (if it has one), as retail does: in the level palette's box,
    /// all dark when the sign's cell is dark (`msg_dark` `$1C1E`, docs/ui.md, Messages).
    /// Shadoworlds' signs are terminals (D-W20): the text types itself out in the message
    /// box, readable whatever the light (a monitor lights itself).
    fn read(&mut self, i: usize) {
        let Some(lines) = self.world.message(i) else {
            return;
        };
        self.shown = Some(lines.to_vec());
        let (cx, cy) = self.world.level.objects[i].cell();
        let pal = self.world.data.levels[self.world.level.index].palette;
        self.shown_sign = Some((pal, self.world.level.light(cx, cy) == 0));
        self.typed = (self.world.data.game == Game::Shadoworlds).then_some(0.0);
    }

    /// A click or Enter on the message: a terminal still typing shows the rest at once (ours;
    /// retail's typing takes no input), else the message closes. False with no message.
    fn message_click(&mut self) -> bool {
        if self.shown.is_none() {
            return false;
        }
        let total = self.message_chars();
        match self.typed {
            Some(t) if (t as usize) < total => self.typed = Some(total as f32),
            _ => {
                self.shown = None;
                self.typed = None;
            }
        }
        true
    }

    /// The characters of the message shown (what a terminal types).
    fn message_chars(&self) -> usize {
        self.shown
            .as_ref()
            .map_or(0, |l| l.iter().map(|l| l.chars().count()).sum())
    }

    /// Every frame: a terminal types on, its key sound with each new character
    /// (`text_box_print`, sfx `$0B`).
    fn type_message(&mut self, dt: f32) {
        /// Characters a second. The Amiga code waits 2 vblanks a character (`$3152`: 25 a
        /// second on PAL), which looked far too fast to the user against footage of the DOS
        /// version (D-W20); slowed to this.
        const TYPE_RATE: f32 = 12.0;
        let total = self.message_chars() as f32;
        let Some(t) = self.typed.filter(|_| self.shown.is_some()) else {
            return;
        };
        if t >= total {
            return;
        }
        let next = (t + dt * TYPE_RATE).min(total);
        if next.floor() > t.floor() {
            let l = self.world.leader;
            let at = self
                .world
                .party
                .get(l)
                .map_or((0, 0), |m| (m.body.x, m.body.y));
            self.world.play_sound(ll_sim::sound::Sound::TypeKey, at);
        }
        self.typed = Some(next);
    }

    /// While a click would cast (the attack/use cursor with a spell item, or the context
    /// cursor's cast): the target under the pointer, if any. None when no cast is in view.
    fn cast_hover(&self) -> Option<Option<CastTarget>> {
        let casting = self.mode() == Some(Mode::AttackUse) && self.spell_item().is_some();
        let aim = if casting {
            self.cast_preview()
                .filter(|(_, c)| *c != CastClick::Refused)
                .map(|(a, _)| a)
        } else {
            self.context_cast()
        };
        (casting || aim.is_some()).then(|| aim.and_then(|a| a.target))
    }

    /// The party member a cast would land on, under the pointer (LIGHT, HEAL…): highlighted
    /// as a target object is (`Camera::highlight_member`).
    fn hovered_member(&self) -> Option<usize> {
        if self.tool.is_some() || !self.playing() {
            return None;
        }
        match self.cast_hover()?? {
            CastTarget::Member(m) => Some(m),
            CastTarget::Object(_) => None,
        }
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
            Some(Tool::Teleport | Tool::Spawn) => None,
            None if self.playing() => {
                // a cast's target object
                if let Some(t) = self.cast_hover() {
                    return match t? {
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
        if self.game_over() {
            self.game_over_menu();
            return;
        }
        if self.message_click() {
            return;
        }
        let (Some(st), Some(c)) = (&self.state, self.cursor) else {
            return;
        };
        let size = st.win.size();
        // Shadoworlds' inventory screen takes every click while it shows
        if self.party_screen.is_some() {
            let t = st.screen.as_ref().and_then(|q| q.hit(&self.world, c, size));
            if let (Some(t), Some(open)) = (t, self.party_screen.as_mut()) {
                party_screen::click(&mut self.world, open, &mut self.held, t);
                // a swap leaves the swapped-out item on the cursor, in the same place
                // (`click` then learns which item that is)
                self.held_item = None;
            }
            return;
        }
        // the tactical action's plaque: LAUNCH; it takes every click on it
        if st.tactics.contains(c, size) {
            let hit = self
                .tactics
                .as_ref()
                .and_then(|p| st.tactics.hit(p, c, size));
            match hit {
                Some(tactics::Hit::Launch) => self.tactical(),
                Some(tactics::Hit::All) => self.tactical_all(),
                Some(tactics::Hit::Cancel) => self.tactics = None,
                _ => {}
            }
            return;
        }
        // the formation panel: a preset chosen, a pawn lifted or put down
        if let Some(h) = st.formation.as_ref().and_then(|f| f.hit(c, size)) {
            if let Some(f) = self.state.as_mut().and_then(|s| s.formation.as_mut()) {
                f.click(&mut self.world, h);
            }
            return;
        }
        if let Some(z) = st.hud.zone_at(c, size, self.cam.zoom) {
            self.panel_click(z);
            return;
        }
        if let Some(h) = self.strip_hit(c) {
            self.strip_click(h);
            return;
        }
        if let Some((m, _, t)) = st.sheets.hit(c, size) {
            self.sheet_click(m, t);
            return;
        }
        if let Some((m, b)) = self.panel_hit(c) {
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
                // a party member: what decides whether it walks (a debug aid); else the object
                let member = ll_input::pick_member(&self.world, &self.cam, size, c);
                let lines = match member {
                    Some(m) => Some(self.world.describe_member(m)),
                    None => self.hovered().map(|i| self.world.describe(i)),
                };
                if let Some(lines) = lines {
                    self.shown = Some(lines);
                    self.shown_sign = None;
                    self.typed = None;
                }
            }
            Some(Tool::Spawn) => {
                if let Some(sp) = self.spawn.clone() {
                    self.world.spawn(&sp, x, y);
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
            None if self.playing() => self.world_click(),
            None => {
                if let Some(i) = self.hovered() {
                    self.read(i);
                }
            }
        }
    }

    /// A click on the world with the normal cursor (no tool): what `planned_click` says, and
    /// in a forced cursor mode the mode's `acted` once it gave an order.
    /// With the tactical action open (and no item on the cursor), the order goes into its
    /// plan instead, for the member it is for.
    fn world_click(&mut self) {
        let Some(plan) = self.planned_click() else {
            return;
        };
        let forced = self.mode().is_some();
        let me = self.actor();
        if self.tactics.is_some() && self.held.is_none() {
            let text = self.describe_order(me, plan);
            if let Some(t) = &mut self.tactics {
                t.set(me, plan, text);
            }
            if forced {
                self.panel_input[self.world.leader].acted();
            }
            return;
        }
        let acted = self.act_as(me, plan);
        if acted && forced {
            self.panel_input[self.world.leader].acted();
        }
        // focus follows the actor (design.md, Playtest round two): a member given an order
        // through its own item (on the cursor) becomes the leader
        if acted && me != self.world.leader {
            self.make_leader(me);
        }
    }

    /// How the tactical action's plaque says member `me`'s order `plan`: `NAME: ACTION`
    /// and its target's name, if it has one.
    fn describe_order(&self, me: usize, plan: WorldClick) -> String {
        let name = |i: usize| self.world.name_of(i).map(|n| n.to_uppercase());
        let with = |verb: &str, i: usize| match name(i) {
            Some(n) => format!("{verb} {n}"),
            None => verb.to_string(),
        };
        let bow = self
            .world
            .slot(me, HAND)
            .is_some_and(|i| self.world.level.objects[i].item_kind() == Some(ItemKind::Bow));
        let action = match plan {
            WorldClick::Cast(aim) => {
                let spell = self.spell_item_of(me).and_then(|i| {
                    let o = &self.world.level.objects[i];
                    let s = o.params.get("spell").and_then(|v| v.as_u64())?;
                    let r = self.world.rules.rules();
                    r.magic
                        .spells
                        .get(s as usize)
                        .map(|s| s.name.to_uppercase())
                });
                let verb = spell.map_or("CAST".to_string(), |s| format!("CAST {s}"));
                match aim.target {
                    Some(ll_sim::magic::CastTarget::Object(i)) => with(&verb, i),
                    Some(ll_sim::magic::CastTarget::Member(m)) => {
                        let n = self
                            .world
                            .party
                            .get(m)
                            .map_or("", |mb| mb.sheet.name.as_str());
                        format!("{verb} {}", n.to_uppercase())
                    }
                    None => verb,
                }
            }
            WorldClick::Intent(Intent::Attack(i)) => with("ATTACK", i),
            WorldClick::Intent(Intent::Take(i)) => with("TAKE", i),
            WorldClick::Intent(Intent::Operate(_)) => "OPERATE".to_string(),
            WorldClick::Intent(Intent::Use(_)) => "USE THE HAND ITEM".to_string(),
            WorldClick::Intent(Intent::Read(_)) => "READ".to_string(),
            WorldClick::Intent(Intent::Drink(i)) => with("EAT OR DRINK", i),
            WorldClick::Walk(_) => "WALK".to_string(),
            WorldClick::Formation(_) => "LEAD THE PARTY".to_string(),
            WorldClick::Put(_) | WorldClick::PutOrThrow(_) => "PUT OR THROW".to_string(),
            WorldClick::Mount(_) => "HANG THE TORCH".to_string(),
            WorldClick::ShootOrWalk(_) if bow => "SHOOT".to_string(),
            WorldClick::ShootOrWalk(_) => "WALK".to_string(),
        };
        let who = self
            .world
            .party
            .get(me)
            .map_or("", |mb| mb.sheet.name.as_str());
        format!("{}: {action}", who.to_uppercase())
    }

    /// Open the tactical action, or with it open launch its plan: every order given at once
    /// (a party walk first, so the formation doesn't take back a member's own order), for
    /// members still standing on this level; an order that no longer can be (its creature
    /// dead, its item taken) is passed over.
    fn tactical(&mut self) {
        let Some(plan) = self.tactics.take() else {
            self.tactics = Some(tactics::Plan::default());
            return;
        };
        let mut entries = plan.entries;
        entries.sort_by_key(|e| !matches!(e.order, WorldClick::Formation(_)));
        for e in entries {
            let here = self
                .world
                .party
                .get(e.member)
                .is_some_and(|mb| mb.alive() && mb.level == self.world.level.index);
            if !here {
                continue;
            }
            // a party walk is led by its member
            if matches!(e.order, WorldClick::Formation(_)) {
                self.make_leader(e.member);
            }
            self.act_as(e.member, e.order);
        }
    }

    /// EXECUTE BY ALL (design.md, Playtest round two): the plan's one order (`Plan::can_all`)
    /// given to every living member on this level at once, and the plan closed. An attack
    /// is the same creature for all (each to a side of its own, as ever); a walk to a
    /// transport (teleporter, pit, exit) the same point, so each is taken in turn; a walk to
    /// the floor, to each member's own spot in that cell (the landing spots, `party::SPOT`).
    /// Nothing without such a plan.
    fn tactical_all(&mut self) {
        let Some(plan) = self.tactics.as_ref().filter(|p| p.can_all()) else {
            return;
        };
        let order = plan.entries[0].order;
        self.tactics = None;
        // the party's following would take the walkers back to their corners
        self.world.stop_follow();
        for (m, own) in all_orders(&self.world, order) {
            self.act_as(m, own);
        }
    }

    /// The cell a left click now would walk to (`ll_input::walk_target`; design.md, Walking
    /// through walls), for its outline: for a walk or the formation's walk; with CELL UNDER
    /// CURSOR off only one that goes through a wall.
    fn cursor_cell(&self) -> Option<(i32, i32)> {
        if self.menu.is_open() || self.paused() {
            return None;
        }
        let (walker, p) = match self.planned_click()? {
            WorldClick::Walk(p) => (self.actor(), p),
            WorldClick::Formation(p) => (self.world.leader, p),
            _ => return None,
        };
        let (size, c) = self.world_cursor()?;
        ll_input::walk_target(&self.world, &self.cam, size, c, walker)
            .filter(|t| (t.through || self.settings.cursor_cell()) && t.point == p)
            .map(|t| (t.point.0.div_euclid(CELL), t.point.1.div_euclid(CELL)))
    }

    /// What a left click on the world would do now, for the wizard's normal cursor: the
    /// pointer is the gauntlet exactly when there is something (`pointer_target`). Retail
    /// takes a click only on a cell the leader sees (`ll_input::Sight`: objects by the point
    /// a click on them stands for, the floor by its cell; a click on a wall face means the
    /// floor in front of it, `ll_input::floor_click`); a refused click does nothing. Walking
    /// is the exception (D-C11): it goes to any floor point of the map, seen or not, a wall
    /// face meaning the floor in front of it, or behind it when the walker stands beyond the
    /// wall (`ll_input::walk_click`; design.md, Walking through walls).
    /// - An item on the cursor acts only with ITEMS AS CURSOR (D-C21).
    /// - A forced cursor mode (party.md, Commands and the leader; interaction.md, From click
    ///   to action), only that mode's own action: walk and formation walk to any floor point; take takes an item or pulls a lever; attack/use with a scroll
    ///   or book casts (command 8, `cast_preview`), else attacks a creature, uses the hand item
    ///   on what takes it, or at a floor point shoots (a bow) or walks (`ui_cmd_attack`,
    ///   interaction.md O12, a wall face included); put/throw puts near (not on a wall face,
    ///   `$B50A`–`$B51A`) or throws; examine reads, drinks or eats.
    /// - No part selected: with ACTION CONTEXT AWARENESS the context cursor (D-C11): a cast
    ///   at a figure it fits (`context_cast`), else the object's intent
    ///   (`ll_input::pick_intent`), else the floor: the item on the cursor put down there
    ///   (seen floor, not a wall face; beyond reach only with WALK TO DROP, D-C22), or the
    ///   leader's walk alone (anywhere on the map). Without it, nothing (retail).
    fn planned_click(&self) -> Option<WorldClick> {
        let (size, c) = self.world_cursor()?;
        if !self.playing() || self.tool.is_some() || self.game_over() || self.leader_down() {
            return None;
        }
        // an item on the cursor acts in the world only with ITEMS AS CURSOR (D-C21)
        if self.held.is_some() && !self.settings.item_cursor() {
            return None;
        }
        let me = self.actor();
        let sight = ll_input::Sight::of(&self.world, me);
        let floor = ll_input::floor_click(&self.world, &self.cam, size, c, &sight);
        // walking goes anywhere on the map, seen or not (unlike retail's visible cells), and
        // through a wall the walker stands beyond (`ll_input::walk_target`)
        let walk = |m| ll_input::walk_click(&self.world, &self.cam, size, c, m);
        let item = self.held.is_some() || self.world.slot(me, HAND).is_some();
        let Some(mode) = self.mode() else {
            // no part selected: nothing in retail; ACTION CONTEXT AWARENESS acts by what is
            // under the pointer (D-C11)
            if !self.settings.context_actions() {
                return None;
            }
            if let Some(aim) = self.context_cast() {
                return Some(WorldClick::Cast(aim));
            }
            if let Some(i) = self.intent() {
                return Some(WorldClick::Intent(i));
            }
            if let Some(p) = self.mount_here(&sight, self.settings.walk_to_drop()) {
                return Some(WorldClick::Mount(p));
            }
            if self.held.is_some() {
                // put it down there: walking there with WALK TO DROP (D-C22), else only
                // within reach of where the member stands (retail's put, `$B4E4`)
                let f = floor.filter(|f| f.walks())?;
                let (x, y) = f.point;
                let near = self.world.put_near(me, x, y);
                return (self.settings.walk_to_drop() || near).then_some(WorldClick::Put(f.point));
            }
            // the floor: the leader walks there alone (the right leg's walk; the party
            // follows with the left leg's: D-C19)
            return walk(me).map(WorldClick::Walk);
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
            // the left leg: the leader, the party following (D-C19); in wizard mode a walk (the
            // leader walks, any companions keep their places)
            (Mode::Formation, _) if self.party_game() => {
                walk(self.world.leader).map(WorldClick::Formation)
            }
            (Mode::Walk | Mode::Formation, _) => walk(me).map(WorldClick::Walk),
            (Mode::Take, Some(i @ (Intent::Take(_) | Intent::Operate(_))))
            | (Mode::AttackUse, Some(i @ (Intent::Attack(_) | Intent::Use(_))))
            | (Mode::Examine, Some(i @ (Intent::Read(_) | Intent::Drink(_)))) => {
                Some(WorldClick::Intent(i))
            }
            // a bow or gun that can fire shoots at any point: the click sets only a
            // direction (D-C31); else retail's walk to a visible floor point
            (Mode::AttackUse, _) if self.world.can_shoot(me) => {
                self.free_aim(me).map(WorldClick::ShootOrWalk)
            }
            (Mode::AttackUse, _) => floor.map(|f| WorldClick::ShootOrWalk(f.point)),
            // a put on the floor near, else a throw toward any point (D-C31)
            (Mode::PutThrow, _) if item => {
                // a torch on a wall face within reach hangs there (`$B50A`)
                if let Some(p) = self.mount_here(&sight, false) {
                    return Some(WorldClick::Mount(p));
                }
                let p = self.free_aim(me)?;
                if self.world.put_near(me, p.0, p.1) {
                    floor
                        .filter(|f| f.puts())
                        .map(|f| WorldClick::PutOrThrow(f.point))
                } else {
                    Some(WorldClick::PutOrThrow(p))
                }
            }
            _ => None,
        }
    }

    /// The route preview (design.md, Pathfinding; the debug setting ROUTE PREVIEW): once the
    /// pointer has rested on a target a click would walk to (`ROUTE_DWELL`, `click_walk`), the line along the way the walker would take, in window
    /// pixels, and its opacity (fading in); none when there is no way. Planned only then,
    /// and again when the walker, its position, the target or the tick changes.
    /// Note where the pointer comes to rest (`App::still`), once a frame: moving more than
    /// `STILL` window pixels starts the rest again.
    fn track_still(&mut self) {
        let Some(c) = self.cursor else {
            self.still = None;
            return;
        };
        match self.still {
            Some((p, _)) if (p.0 - c.0).hypot(p.1 - c.1) <= STILL => {}
            _ => self.still = Some((c, Instant::now())),
        }
    }

    /// How long the pointer has rested, in seconds (0 off the window).
    fn rested(&self) -> f32 {
        self.still.map_or(0.0, |(_, t)| t.elapsed().as_secs_f32())
    }

    /// The hover hint on a player panel (`HintAt::panel_hint`), once the pointer has rested
    /// `HINT_DWELL` seconds there: its text and the pointer. None while a right-click hint
    /// is open, an item is on the cursor or a drag is under way.
    fn panel_hover(&self) -> Option<(String, (f32, f32))> {
        if self.rested() < HINT_DWELL
            || self.hint.is_some()
            || self.held.is_some()
            || self.drag.is_some()
        {
            return None;
        }
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        // Shadoworlds' strip: the figure's parts and the leader's ring arrows
        match self.strip_hit(c) {
            Some(strip::Hit::Figure(Some(b))) => {
                return Some((strip::button_hint(&self.world, b).to_string(), c));
            }
            Some(_) => return None,
            None => {}
        }
        let at = HintAt {
            world: &self.world,
            cam: &self.cam,
            sheets: &st.sheets,
            panels: st.panels.as_ref(),
            hud: &st.hud,
            size: st.win.size(),
        };
        let mode = |m: usize| self.panel_input.get(m).and_then(|c| c.mode);
        Some((at.light_hint(c).or_else(|| at.panel_hint(c, mode))?, c))
    }

    /// The hint for what is under the pointer (`HintAt::hint`): None with the menu open, a
    /// message up or the game over, or where there is nothing to name.
    fn hint_here(&self) -> Option<String> {
        if self.menu.is_open() || self.paused() || self.party_screen.is_some() {
            return None;
        }
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        if st
            .strip
            .as_ref()
            .is_some_and(|q| q.covers(c, st.win.size()))
        {
            return None;
        }
        let at = HintAt {
            world: &self.world,
            cam: &self.cam,
            sheets: &st.sheets,
            panels: st.panels.as_ref(),
            hud: &st.hud,
            size: st.win.size(),
        };
        at.hint(c)
    }

    /// Who would walk where for the click under the pointer: a walk, the formation's lead,
    /// and every order that walks up to its object or point first (take, pull, use, read,
    /// drink, attack, put); None when the click walks nowhere.
    fn click_walk(&self) -> Option<(usize, (i32, i32))> {
        use ll_sim::items::Act;
        let me = self.actor();
        let act = match self.planned_click()? {
            WorldClick::Walk(p) => return Some((me, p)),
            WorldClick::Formation(p) => return Some((self.world.leader, p)),
            WorldClick::ShootOrWalk(p) => {
                return (!self.world.can_shoot(me)).then_some((me, p));
            }
            WorldClick::Put(p) => Act::Put(p.0, p.1, None),
            WorldClick::Mount(p) => Act::Mount(p.0, p.1, None),
            WorldClick::Intent(i) => match i {
                Intent::Read(i) => Act::Read(i),
                Intent::Attack(i) => Act::Attack(i),
                Intent::Take(i) => Act::Take(i),
                Intent::Operate(i) => Act::Operate(i),
                Intent::Use(i) => Act::Use(i, None),
                Intent::Drink(i) => Act::Examine(i),
            },
            WorldClick::Cast(_) | WorldClick::PutOrThrow(_) => return None,
        };
        Some((me, self.world.walk_goal(me, act)?))
    }

    fn route_line(&mut self, (w, h): (u32, u32)) -> (Vec<(f32, f32)>, f32) {
        let none = (Vec::new(), 0.0);
        let rest = self.rested() - ROUTE_DWELL;
        if rest < 0.0 || !self.settings.route_preview() || self.menu.is_open() || self.paused() {
            return none;
        }
        let Some((walker, goal)) = self.click_walk() else {
            return none;
        };
        let Some(mb) = self.world.party.get(walker) else {
            return none;
        };
        let goal = (ll_sim::party::snap(goal.0), ll_sim::party::snap(goal.1));
        let key = (
            walker,
            (mb.body.x, mb.body.y),
            goal,
            self.world.tick,
            self.world.pathfinding,
        );
        if self.route_preview.as_ref().is_none_or(|(k, _)| *k != key) {
            let pts = self.world.preview_route(walker, goal.0, goal.1);
            self.route_preview = Some((key, pts));
        }
        let Some((_, Some(pts))) = &self.route_preview else {
            return none;
        };
        let fade = (rest / ROUTE_FADE).min(1.0);
        (route_screen(&self.cam, (w, h), pts), ROUTE_ALPHA * fade)
    }

    /// The part the leader's figure pulses (ACTION CONTEXT AWARENESS, with no part
    /// selected): while the leader is committed to an action, that action's
    /// (`committed_mode`), until it is done; otherwise the action a plain click would give
    /// now: its left arm for a cast, an attack or a use; its right arm to take or pull; its
    /// head to read or drink; its right leg to walk. None for a put or a throw (both arms
    /// would mean a throw cursor) or when the click would do nothing.
    fn implied_mode(&self) -> Option<Mode> {
        if self.mode().is_some() || !self.settings.context_actions() || self.menu.is_open() {
            return None;
        }
        if let Some(committed) = self.committed_mode() {
            return committed;
        }
        if self.actor() != self.world.leader {
            return None;
        }
        match self.planned_click()? {
            WorldClick::Cast(_) | WorldClick::Intent(Intent::Attack(_) | Intent::Use(_)) => {
                Some(Mode::AttackUse)
            }
            WorldClick::Intent(Intent::Take(_) | Intent::Operate(_)) => Some(Mode::Take),
            WorldClick::Intent(Intent::Read(_) | Intent::Drink(_)) => Some(Mode::Examine),
            WorldClick::Walk(_) => Some(Mode::Walk),
            WorldClick::Formation(_) => Some(Mode::Formation),
            WorldClick::Put(_)
            | WorldClick::PutOrThrow(_)
            | WorldClick::ShootOrWalk(_)
            | WorldClick::Mount(_) => None,
        }
    }

    /// What the leader is committed to now, as the part it acts with: the action under way
    /// (its item script), the order it walks to carry out, its attack (walking up, swinging
    /// or shooting), its cast, else a walk (the right leg; the left with the party
    /// following). Some(None) for a put or throw (no part shown); None when it is free.
    fn committed_mode(&self) -> Option<Option<Mode>> {
        use ll_sim::items::Act;
        let mb = self.world.party.get(self.world.leader)?;
        if !mb.alive() || mb.asleep {
            return None;
        }
        let of = |a: Act| match a {
            Act::Take(_) | Act::Operate(_) => Some(Mode::Take),
            Act::Use(..) | Act::Attack(_) | Act::Shoot(..) | Act::Cast(_) => Some(Mode::AttackUse),
            Act::Examine(_) | Act::Read(_) => Some(Mode::Examine),
            Act::Put(..) | Act::Throw(..) | Act::Mount(..) => None,
        };
        if let Some((a, _)) = mb.acting {
            return Some(of(a));
        }
        if let Some(o) = mb.order {
            return Some(of(o.act));
        }
        if mb.attack.is_some() || mb.cast.is_some() {
            return Some(Some(Mode::AttackUse));
        }
        if mb.target.is_some() || mb.heading.is_some() {
            let walk = if self.world.follow && self.party_game() {
                Mode::Formation
            } else {
                Mode::Walk
            };
            return Some(Some(walk));
        }
        None
    }

    /// Carry out a planned world click (`planned_click`) for member `me` (the click's
    /// `actor`, or a tactical action's member). Whether it gave an order.
    fn act_as(&mut self, me: usize, plan: WorldClick) -> bool {
        // with ITEMS AS CURSOR the item on the cursor is used where it is (design.md,
        // Playtest round two: the order names it, `items::With`), the cursor let go once the
        // order is taken; retail's way puts it into the hand first (`bring_to_hand`)
        if let Some(with) = self.cursor_with(me) {
            let w = &mut self.world;
            let taken = match plan {
                WorldClick::Intent(Intent::Use(i)) => w.order_use_with(me, i, with),
                WorldClick::Put((x, y)) => w.order_put_with(me, x, y, with),
                WorldClick::Mount((x, y)) => w.order_mount_with(me, x, y, with),
                WorldClick::PutOrThrow((x, y)) => w.order_put_or_throw_with(me, x, y, with),
                WorldClick::Cast(aim) => {
                    let (x, y) = aim.point;
                    w.order_cast_with(me, x, y, aim.target, with) != CastClick::Refused
                }
                // the rest acts as without an item on the cursor
                _ => return self.act_plain(me, plan),
            };
            if taken {
                self.held = None;
            }
            return taken;
        }
        self.act_plain(me, plan)
    }

    /// The item on the cursor as the `items::With` of member `me`'s order, when it is used
    /// where it is (ITEMS AS CURSOR, D-C21; design.md, Playtest round two): an item `me`
    /// carries. None: no item on the cursor, another member's, or retail's way.
    fn cursor_with(&self, me: usize) -> Option<ll_sim::items::With> {
        let (hm, p) = self.held.filter(|_| self.settings.item_cursor())?;
        (hm == me)
            .then(|| self.world.item_at(me, p))
            .flatten()
            .map(Some)
    }

    /// `act_as` the retail way: an item on the cursor goes into the hand first.
    fn act_plain(&mut self, me: usize, plan: WorldClick) -> bool {
        let bring = |s: &mut Self| cursor::bring_to_hand(&mut s.world, me, &mut s.held);
        match plan {
            WorldClick::Cast(aim) => self.cast_click(me, aim),
            // reading walks to the sign first; its message shows on arrival (`play_reads`)
            WorldClick::Intent(Intent::Read(i)) => self.world.order_read(me, i),
            WorldClick::Intent(Intent::Attack(i)) => self.world.order_attack(me, i),
            WorldClick::Intent(Intent::Take(i)) => self.world.order_take(me, i),
            WorldClick::Intent(Intent::Operate(i)) => self.world.order_operate(me, i),
            WorldClick::Intent(Intent::Use(i)) => {
                (bring(self) || self.world.slot(me, HAND).is_none()) && self.world.order_use(me, i)
            }
            WorldClick::Intent(Intent::Drink(i)) => self.world.order_examine(me, i),
            WorldClick::Walk((x, y)) => {
                // the leader alone: the right leg's walk ends the party's following (D-C19)
                if me == self.world.leader {
                    self.world.stop_follow();
                }
                self.world.order_walk(me, x, y);
                true
            }
            WorldClick::Formation((x, y)) => {
                self.world.order_lead_walk(x, y);
                true
            }
            WorldClick::Put((x, y)) => bring(self) && self.world.order_put(me, x, y),
            WorldClick::Mount((x, y)) => bring(self) && self.world.order_mount(me, x, y),
            WorldClick::PutOrThrow((x, y)) => {
                bring(self) && self.world.order_put_or_throw(me, x, y)
            }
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

    /// A left click on member `m`'s player panel, on button `b`. With an item on the cursor
    /// it is dropped there (`cursor::portrait_drop`: eaten or drunk, else into the member's
    /// hand). Else that member becomes the leader and presses the button (ui.md, Buttons:
    /// `$A68A`, `$A7DA`). A press leaves the tools.
    fn player_panel_click(&mut self, m: usize, b: Option<Button>) {
        if m >= self.panel_input.len() {
            return;
        }
        if self.held.is_some() {
            cursor::portrait_drop(&mut self.world, &mut self.held, m);
            return;
        }
        self.make_leader(m);
        let (Some(b), Some(c)) = (b, self.panel_input.get_mut(m)) else {
            return;
        };
        c.press(&mut self.world, m, b, self.clock);
        self.tool = None;
    }

    /// Member `m` becomes the leader (a click on its panel, or its sheet's name strip), dead
    /// or alive; one on another level takes the game there (`World::set_leader`, the
    /// leader-level check).
    fn make_leader(&mut self, m: usize) {
        if m != self.world.leader {
            // retail has one cursor mode, reset to 0 on a leader change (`$A67E`): the old
            // leader's goes, the new one starts with none
            for c in &mut self.panel_input {
                c.mode = None;
            }
            // in wizard mode a key walk was the old leader's: it stops (the held keys move
            // the new one); in the party game the held walk goes on with the new leader (the
            // next frame's `order_party_heading` takes the old one's away)
            if self.key_walking && !self.party_game() {
                self.key_walking = false;
                self.world.order_stop(self.world.leader);
            }
            self.world.set_leader(m);
            self.last_leader = self.world.leader;
        }
    }

    /// A left click on member `m`'s sheet, on `t` (sheets.rs): slots and container boxes
    /// alike pick up, put back, swap and give (`cursor::place_click`), the mouth eats or
    /// drinks, the eye puts to sleep or wakes; the ring's arrows and the FORCE scales act at
    /// once and again while held (`sheet_hold_tick`).
    fn sheet_click(&mut self, m: usize, t: Option<Target>) {
        // anywhere on the sheet that acts on nothing (its ground, the stats, the faces) makes
        // its member the leader, as the panel it stands for does; not with an item on the
        // cursor, so moving items between sheets never passes the lead (D-C24)
        let Some(t) = t else {
            if self.held.is_none() {
                self.make_leader(m);
            }
            return;
        };
        // the name strip: the panel's own click (the panel is flipped away)
        if t == Target::Member {
            if self.held.is_some() {
                cursor::portrait_drop(&mut self.world, &mut self.held, m);
            } else {
                self.make_leader(m);
            }
            return;
        }
        let w = &mut self.world;
        // a member on another level: its items are in that level's list (the sheet shows
        // none), so only the eye acts
        let here = w.party.get(m).is_some_and(|mb| mb.level == w.level.index);
        if !here && t != Target::Sleep {
            return;
        }
        match t {
            Target::Slot(s) => cursor::place_click(w, &mut self.held, m, Place::Slot(s)),
            Target::Content(k) => cursor::place_click(w, &mut self.held, m, Place::Content(k)),
            // Shadoworlds' injector: its own rule (a flask empties and stays on the cursor)
            Target::Mouth if self.state.as_ref().is_some_and(|s| s.screen.is_some()) => {
                if let Some(h) = self.held
                    && w.inject(m, h) == ll_sim::items::Inject::Consumed
                {
                    self.held = None;
                }
            }
            Target::Mouth => {
                cursor::mouth(w, &mut self.held, m);
            }
            Target::Sleep => {
                let asleep = w.party[m].asleep;
                w.set_asleep(m, !asleep);
            }
            Target::Ring(n) => {
                w.ring_arrow(m, n > 0);
                self.sheet_hold = Some(SheetHold {
                    member: m,
                    target: t,
                    last: self.clock,
                    acc: 0.0,
                    held: 0.0,
                    acting: false,
                });
            }
            Target::Force => {
                let acting = w.force_button(m);
                self.sheet_hold = Some(SheetHold {
                    member: m,
                    target: t,
                    last: self.clock,
                    acc: 0.0,
                    held: 0.0,
                    acting,
                });
            }
            Target::Member => {}
            Target::Store(c, k) => cursor::place_click(w, &mut self.held, m, Place::In(c, k)),
            Target::Scroll(n) => {
                if let Some(st) = self.state.as_mut() {
                    st.sheets.scroll_by(m, n);
                }
            }
            // an item carried onto the purse or keyring tab is put away there (a coin or key:
            // the sim refuses anything else), else the tab is shown
            Target::Tab(tab) if tab.pocket() && self.held.is_some() => {
                cursor::place_click(w, &mut self.held, m, Place::Pocket(usize::MAX));
            }
            Target::Tab(tab) => {
                if let Some(st) = self.state.as_mut() {
                    st.sheets.set_tab(m, tab);
                }
            }
            // the purse or keyring: an item carried there is put away (at the end); a click
            // on a row takes its newest out onto the cursor
            Target::Pocket(_) if self.held.is_some() => {
                // its own pocket's item goes back where it was
                if matches!(self.held, Some((hm, Place::Pocket(_))) if hm == m) {
                    self.held = None;
                } else {
                    cursor::place_click(w, &mut self.held, m, Place::Pocket(usize::MAX));
                }
            }
            Target::Pocket(Some(k)) => {
                cursor::place_click(w, &mut self.held, m, Place::Pocket(k));
            }
            Target::Pocket(None) => {}
        }
    }

    /// Would a left click on the world act now (retail's gauntlet, ui.md, The pointer)? Exactly
    /// when `planned_click` has something to do (D-C11).
    fn pointer_target(&self) -> bool {
        self.planned_click().is_some()
    }

    /// Set the window's pointer for this frame: the tools' crosshair; with player panel art
    /// and the wizard, retail's sword or gauntlet in the level's palette, each of its
    /// pixels the player panel scale square (a retail pixel), its hotspot the bake's (made
    /// into window cursors once); in Shadoworlds its arrow, its reticle in the examine and
    /// attack/use modes (open where a click would act), its inventory screen's arrow; else
    /// the system's arrow. Over the game menu the sword (Shadoworlds: the arrow).
    fn update_pointer(&mut self, el: &ActiveEventLoop) {
        let target = !self.menu.is_open() && self.pointer_target();
        let pal = self.world.data.levels[self.world.level.index].palette;
        let (playing, tool) = (self.playing(), self.tool.is_some() && !self.menu.is_open());
        let scale = self.scales().panel;
        let aiming =
            !self.menu.is_open() && matches!(self.mode(), Some(Mode::AttackUse | Mode::Examine));
        let screen = self.party_screen.is_some() && !self.menu.is_open();
        let Some(st) = &mut self.state else { return };
        let mut want = if tool {
            Pointer::Crosshair
        } else if (playing || self.title) && st.strip.is_some() {
            if screen {
                Pointer::SwScreen(scale)
            } else if aiming {
                Pointer::Sw(strip::Pointer::Reticle(target), pal, scale)
            } else {
                Pointer::Sw(strip::Pointer::Arrow, pal, scale)
            }
        } else if (playing || self.title) && st.panels.is_some() {
            Pointer::Retail(target, pal, scale)
        } else {
            Pointer::Arrow
        };
        if self.pointer == Some(want) {
            return;
        }
        if !matches!(want, Pointer::Arrow | Pointer::Crosshair)
            && !self.pointers.contains_key(&want)
        {
            let image = match want {
                Pointer::Retail(t, p, s) => (st.panels.as_mut())
                    .and_then(|q| q.art.pointer(t, p))
                    .map(|i| (i, s)),
                Pointer::Sw(k, p, s) => (st.strip.as_mut())
                    .and_then(|q| q.pointer(k, p))
                    .map(|i| (i, s)),
                Pointer::SwScreen(s) => (st.screen.as_mut())
                    .and_then(|q| q.pointer())
                    .map(|i| (i, s)),
                Pointer::Arrow | Pointer::Crosshair => None,
            };
            let made = image.and_then(|((img, (hx, hy)), f)| {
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
                    self.pointers.insert(want, c);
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
            p => {
                if let Some(c) = self.pointers.get(&p) {
                    st.win.window.set_cursor(c.clone());
                }
            }
        }
        self.pointer = Some(want);
    }

    /// The spell item a cast click would use (magic.md, The click): the item on the cursor
    /// (the click puts it into the hand first), else the hand item, if it is a scroll or a
    /// book and the game has magic.
    fn spell_item(&self) -> Option<usize> {
        self.spell_item_of(self.world.leader)
    }

    /// `spell_item` for member `me`: the item on the cursor, else `me`'s hand item.
    fn spell_item_of(&self, me: usize) -> Option<usize> {
        if !self.world.rules.rules().magic.available {
            return None;
        }
        let item = match self.held {
            Some((m, p)) => self.world.item_at(m, p)?,
            None => self.world.slot(me, HAND)?,
        };
        let kind = self.world.level.objects[item].item_kind();
        matches!(kind, Some(ItemKind::Scroll | ItemKind::Book)).then_some(item)
    }

    /// Where the torch a click would hang is to go (`WorldClick::Mount`; interaction.md, Put
    /// or throw; D-C32): with the pointer on a wall face whose point in front the leader sees
    /// (`ll_input::mount_click`), the torch on the cursor, else in the hand (the context
    /// cursor: only one on the cursor, with ITEMS AS CURSOR), where `World::can_mount` lets
    /// it hang, within put reach (retail's near, `World::put_near`) unless `anywhere` (WALK
    /// TO DROP, D-C22).
    fn mount_here(&self, sight: &ll_input::Sight, anywhere: bool) -> Option<(i32, i32)> {
        let me = self.actor();
        let item = match self.held {
            Some((m, p)) => self.world.item_at(m, p)?,
            None if self.mode().is_some() => self.world.slot(me, HAND)?,
            None => return None,
        };
        let (size, c) = self.world_cursor()?;
        let p = ll_input::mount_click(&self.world, &self.cam, size, c)?;
        (sight.sees(p.0, p.1)
            && self.world.can_mount(item, p.0, p.1)
            && (anywhere || self.world.put_near(me, p.0, p.1)))
        .then_some(p)
    }

    /// The point a ranged click at the cursor aims at for member `m` (design.md, Aiming;
    /// D-C31): the floor under the pointer anywhere on the map, seen or not, in front of a
    /// wall face clicked (`ll_input::view_point`), then on the lattice and locked onto the
    /// eight ways (`aim_from`).
    fn free_aim(&self, m: usize) -> Option<(i32, i32)> {
        let (size, c) = self.world_cursor()?;
        let p = ll_input::view_point(&self.world, &self.cam, size, c);
        Some(self.aim_from(m, (at_cells(p.x), at_cells(p.y))))
    }

    /// Point `p` as an aim from where member `m` stands (`ll_sim::aim::snap_aim`).
    fn aim_from(&self, m: usize, p: (i32, i32)) -> (i32, i32) {
        match self.world.party.get(m) {
            Some(mb) => ll_sim::aim::snap_aim((mb.body.x, mb.body.y), p),
            None => p,
        }
    }

    /// What a left click now would launch (`planned_click`), for the aiming line: a flying
    /// spell cast, a shot at a creature or a point, a throw. None for anything else.
    fn aim_shot(&self) -> Option<AimShot> {
        use ll_sim::aim::Launch;
        let me = self.actor();
        let (launch, at) = match self.planned_click()? {
            WorldClick::Cast(aim) => {
                let item = self.spell_item()?;
                (Launch::Spell(self.world.flying_spell(me, item)?), aim.point)
            }
            WorldClick::ShootOrWalk(p) => (self.world.hand_launch(me)?, p),
            WorldClick::PutOrThrow(p) if !self.world.put_near(me, p.0, p.1) => (Launch::Throw, p),
            WorldClick::Intent(Intent::Attack(i)) => {
                let launch = self.world.hand_launch(me)?;
                if !matches!(launch, Launch::Bow | Launch::Gun) {
                    return None;
                }
                let o = self.world.level.objects.get(i)?;
                (launch, (o.x, o.y))
            }
            _ => return None,
        };
        Some(AimShot {
            who: me,
            launch,
            at,
        })
    }

    /// The aiming line for what a click now would launch (`aim_shot`): its stroke and
    /// arrowhead in window pixels.
    fn aim_line(&self, size: (u32, u32)) -> Option<AimLine> {
        if self.menu.is_open() || self.paused() {
            return None;
        }
        let shot = self.aim_shot()?;
        aim_line(&self.world, &self.cam, size, shot)
    }

    /// Where a cast click at the cursor aims, and what it would do (`World::cast_click`).
    fn cast_preview(&self) -> Option<(ll_input::CastAim, CastClick)> {
        let item = self.spell_item()?;
        let (size, c) = self.world_cursor()?;
        let me = self.actor();
        let mut aim = ll_input::cast_aim(&self.world, &self.cam, size, c, me);
        if !aim.on_figure {
            // on the 1/8-cell lattice as retail's click; a spell that flies also locks onto
            // the eight ways (`ll_sim::aim::snap_aim`)
            let p = aim.point;
            aim.point = match self.world.flying_spell(me, item) {
                Some(_) => self.aim_from(me, p),
                None => (ll_sim::party::snap(p.0), ll_sim::party::snap(p.1)),
            };
        }
        let (x, y) = aim.point;
        let click = self.world.cast_click(me, item, x, y, aim.target);
        Some((aim, click))
    }

    /// The cast the context cursor makes (D-C11): with nothing on the cursor and a scroll or
    /// book in the hand, a click on a figure is retail's cast click when the spell fits it:
    /// a castable spell that acts on a member, on a party member; any other castable spell,
    /// on a creature; a book whose page can't be cast turns its page on either. Anything
    /// else (the floor, items, levers, a member with a ball spell…) keeps its plain meaning,
    /// so the wizard still walks; the attack/use cursor casts anywhere.
    fn context_cast(&self) -> Option<ll_input::CastAim> {
        if self.held.is_some() || self.mode().is_some() || !self.settings.context_actions() {
            return None;
        }
        let (aim, click) = self.cast_preview()?;
        if !aim.on_figure {
            return None;
        }
        cursor::context_cast_fits(&self.world, self.actor(), &aim, click).then_some(aim)
    }

    /// A cast click (the attack/use cursor with a spell item, or `context_cast`): the item on
    /// the cursor goes into the hand, then `World::order_cast`. A click the sim would refuse
    /// (not visible, spent, above the caster's level) does nothing, as retail. Whether it did
    /// something.
    fn cast_click(&mut self, me: usize, aim: ll_input::CastAim) -> bool {
        let Some(item) = self.spell_item_of(me) else {
            return false;
        };
        let (x, y) = aim.point;
        if self.world.cast_click(me, item, x, y, aim.target) == CastClick::Refused {
            return false;
        }
        cursor::bring_to_hand(&mut self.world, me, &mut self.held)
            && self.world.order_cast(me, x, y, aim.target) != CastClick::Refused
    }

    /// A click on a panel.
    /// The WIZARD panel while the picker is open (`picker_lines`).
    fn picker_lines(&self) -> Option<(Vec<String>, ui::Style)> {
        Some(picker_lines(&self.world, self.picker.as_ref()?))
    }

    /// Back a list in the picker: from a type's variants to the types, else closed.
    fn picker_back(&mut self) {
        self.picker = match self.picker.take() {
            Some(Picker {
                pick: Pick::Variants(_),
                ..
            }) => Some(Picker {
                pick: Pick::Items,
                page: 0,
            }),
            _ => None,
        };
    }

    /// A click on row `n` (text column `col`) of the open picker: an entry arms the SPAWN
    /// tool with it (closing the picker) or opens a type's variants; the page arrows turn
    /// the page; BACK goes back a list (Esc too).
    fn picker_click(&mut self, n: usize, col: Option<usize>) {
        let Some(p) = self.picker.clone() else { return };
        let mut entries = picker_entries(&self.world, &p.pick);
        let pages = entries.len().div_ceil(PICKER_PAGE).max(1);
        let shown = entries
            .len()
            .saturating_sub(p.page * PICKER_PAGE)
            .min(PICKER_PAGE);
        if (1..=shown).contains(&n) {
            match entries.swap_remove(p.page * PICKER_PAGE + n - 1).1 {
                PickerEntry::Arm(s) => {
                    self.spawn = Some(s);
                    self.tool = Some(Tool::Spawn);
                    self.set_mode(None);
                    self.picker = None;
                }
                PickerEntry::Open(pick) => self.picker = Some(Picker { pick, page: 0 }),
            }
            return;
        }
        let nav = shown + 1;
        if pages > 1 && n == nav {
            let line = format!("< PAGE {}/{} >", p.page + 1, pages);
            let at = |ch| line.find(ch).map(|i| line[..i].chars().count());
            let d: i32 = match col {
                c if c.is_some() && c == at('<') => -1,
                c if c.is_some() && c == at('>') => 1,
                _ => return,
            };
            let page = (p.page as i32 + d).rem_euclid(pages as i32) as usize;
            self.picker = Some(Picker { page, ..p });
            return;
        }
        if n == nav + usize::from(pages > 1) {
            self.picker_back();
        }
    }

    fn panel_click(&mut self, z: Zone) {
        let w = &mut self.world;
        match z {
            Zone::Menu(n, col) if self.picker.is_some() => self.picker_click(n, col),
            Zone::Menu(n, col) => {
                let magic = has_magic(w);
                match menu(magic).get(n) {
                    Some(
                        &l @ (Line::Step
                        | Line::Magic
                        | Line::Combat
                        | Line::Strength
                        | Line::Light
                        | Line::Time),
                    ) => {
                        // the arrows
                        let line = &menu_lines(&w.party[ME], magic, w.day.phase)[n];
                        let at = |ch| line.find(ch).map(|i| line[..i].chars().count());
                        let d = match col {
                            c if c.is_some() && c == at('<') => -1,
                            c if c.is_some() && c == at('>') => 1,
                            _ => return,
                        };
                        match l {
                            Line::Step => self.change_step(d),
                            Line::Magic => self.change_magic(d),
                            Line::Combat => self.change_combat(d),
                            Line::Strength => self.change_strength(d),
                            Line::Light => self.change_light(d),
                            _ => {
                                let p = self.world.day.phase.index() as i32 + d;
                                self.world
                                    .set_time(Phase::from_index(p.rem_euclid(4) as usize));
                            }
                        }
                    }
                    Some(Line::Tool(t)) => self.toggle_tool(*t),
                    Some(Line::Recharge) => {
                        w.recharge_scrolls(ME);
                    }
                    // the selected SPAWN line again: back to the normal cursor (as a second
                    // click on a tool); else open its picker
                    Some(&Line::Spawn(monsters)) => {
                        let armed = self.tool == Some(Tool::Spawn)
                            && self.spawn.as_ref().is_some_and(|s| s.monster == monsters);
                        if armed {
                            self.tool = None;
                        } else {
                            let pick = if monsters {
                                Pick::Monsters
                            } else {
                                Pick::Items
                            };
                            self.picker = Some(Picker { pick, page: 0 });
                        }
                    }
                    Some(Line::Damage) | None => {}
                }
            }
        }
    }

    /// Esc: close the message, else drop the item off the cursor, else close the open
    /// sheets, else leave the tool; false when there was nothing to close. The cursor mode
    /// stays (a second press of its part deselects it, D-C23).
    fn escape(&mut self) -> bool {
        if self.hint.take().is_some() || self.shown.take().is_some() || self.held.take().is_some() {
            return true;
        }
        // the tactical action's plan is dropped
        if self.tactics.take().is_some() {
            return true;
        }
        if self.party_screen.is_some() {
            self.close_screen();
            return true;
        }
        if (self.state.as_mut().and_then(|s| s.formation.as_mut())).is_some_and(|f| f.drop_lifted())
        {
            return true;
        }
        if self.picker.is_some() {
            self.picker_back();
            return true;
        }
        if self.state.as_mut().is_some_and(|s| s.sheets.close_all()) {
            return true;
        }
        if let Some(t) = self.tool {
            self.toggle_tool(t);
            return true;
        }
        false
    }

    /// A key while a menu is open: it takes them all. A held key repeats only the moves
    /// (up, down, left, right) and Backspace in a name: a held Esc or Enter acts once. On
    /// the save page the keys are text (`text`, the key's characters), but for the arrows,
    /// Enter, Esc, Backspace and Delete.
    fn menu_key(&mut self, el: &ActiveEventLoop, code: KeyCode, repeat: bool, text: Option<&str>) {
        use menu::Key;
        // the controls page waiting for a key to bind takes the next, whatever it is
        if self.menu.capturing() {
            if !repeat {
                let o = self.menu.capture(code, &mut self.settings);
                self.menu_outcome(el, o);
            }
            return;
        }
        let k = match code {
            KeyCode::ArrowUp => Key::Up,
            KeyCode::ArrowDown => Key::Down,
            KeyCode::ArrowLeft => Key::Left,
            KeyCode::ArrowRight => Key::Right,
            KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
            KeyCode::Escape => Key::Back,
            KeyCode::Backspace => Key::Erase,
            KeyCode::Delete => Key::Delete,
            KeyCode::PageUp | KeyCode::PageDown => {
                let n = menu::LIST_ROWS as i32 - 1;
                self.menu
                    .scroll_by(if code == KeyCode::PageUp { -n } else { n });
                return;
            }
            _ if self.menu.typing() => {
                if let Some(t) = text {
                    self.menu.type_text(t);
                }
                return;
            }
            KeyCode::Space => Key::Enter,
            // the move bindings move too; the menu key again resumes, from any page (the
            // main menu has no game to resume)
            _ => match self.settings.keys().action(code) {
                Some(Action::MoveUp) => Key::Up,
                Some(Action::MoveDown) => Key::Down,
                Some(Action::MoveLeft) => Key::Left,
                Some(Action::MoveRight) => Key::Right,
                Some(Action::Menu) if !repeat && !self.menu.in_title() => {
                    self.menu.close();
                    return;
                }
                _ => return,
            },
        };
        let erase = k == Key::Erase && self.menu.typing();
        if repeat && matches!(k, Key::Enter | Key::Back | Key::Erase | Key::Delete) && !erase {
            return;
        }
        let o = self.menu.key(k, &mut self.settings);
        self.menu_outcome(el, o);
    }

    /// The game over's menu (after retail's message and a click, D-C10): load the latest
    /// save, a new game, the main menu, quit.
    fn game_over_menu(&mut self) {
        // listed first: the page's first selectable line depends on whether there is a
        // save to load
        self.list_saves();
        self.menu.open_alone(Page::GameOver);
    }

    /// A key in play (the menu closed): the fixed keys (`bindings.rs`), then the
    /// action bound to it (`act`), then wizard mode's development keys.
    fn key(&mut self, code: KeyCode, repeat: bool) {
        let action = self.settings.keys().action(code);
        let esc = code == KeyCode::Escape;
        if self.game_over() && !(esc || action == Some(Action::Menu)) {
            return;
        }
        // the inventory screen is modal, as retail's loop (`inv_input` reads none of the
        // play keys): only closing it, the game menu and the view's reset
        if self.party_screen.is_some()
            && !(esc
                || matches!(
                    action,
                    Some(Action::Menu | Action::Inventory | Action::ResetView)
                ))
        {
            return;
        }
        match code {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.message_click();
                return;
            }
            // Esc closes what is open, one thing per press; with nothing left it asks whether
            // to leave for the main menu (D-C14; quitting is the main menu's)
            KeyCode::Escape => {
                if !repeat && !self.escape() {
                    self.open_menu();
                    self.menu.open_alone(Page::ConfirmExit);
                }
                return;
            }
            _ => {}
        }
        if let Some(a) = action {
            self.key_action(a, repeat);
            return;
        }
        if !self.wizard_mode() {
            // 1–4: the member of that number (fixed keys, `bindings.rs`)
            let number = [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
            ]
            .iter()
            .position(|&k| k == code);
            if let Some(m) = number.filter(|_| !repeat && self.playing()) {
                self.choose_member(m);
            }
            return;
        }
        let tool_key = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
        ]
        .iter()
        .position(|&k| k == code);
        match code {
            KeyCode::Comma => self.change_step(-1),
            KeyCode::Period => self.change_step(1),
            _ if !repeat && tool_key.is_some() => {
                self.toggle_tool(TOOLS[tool_key.unwrap()].0);
            }
            KeyCode::Digit5 if !repeat && has_magic(&self.world) => {
                self.world.recharge_scrolls(ME);
            }
            _ => {}
        }
    }

    /// The leader's inventory opened or closed (the INVENTORY key): Shadoworlds' classic
    /// screen, else its sheet.
    fn toggle_inventory(&mut self) {
        if self.party_screen.is_some() {
            self.close_screen();
        } else if self.state.as_ref().is_some_and(|s| s.screen.is_some()) && !self.sw_sheets() {
            self.open_screen(self.world.leader);
        } else {
            self.toggle_sheet(self.world.leader);
        }
    }

    /// The party member whose figure is under the pointer in the view (`pick_member`), in
    /// play.
    fn member_under_pointer(&self) -> Option<usize> {
        if !self.playing() || !matches!(self.spot(), Spot::Elsewhere) {
            return None;
        }
        let (st, c) = (self.state.as_ref()?, self.cursor?);
        ll_input::pick_member(&self.world, &self.cam, st.win.size(), c)
    }

    /// Member `m` chosen by its number (keys 1–4; design.md, Playtest round two): it becomes
    /// the leader; the leader chosen again opens or closes its inventory.
    fn choose_member(&mut self, m: usize) {
        if m >= self.world.party.len() {
            return;
        }
        if m == self.world.leader {
            self.toggle_inventory();
        } else {
            self.make_leader(m);
        }
    }

    /// Action `a`'s key pressed (`repeat`: held, repeating). The moves, turns and zooms
    /// act while held (`CameraControl`, `walk_direction`), not here.
    fn key_action(&mut self, a: Action, repeat: bool) {
        let playing = self.playing();
        match a {
            Action::Menu if !repeat => self.open_menu(),
            // the formation presets (retail's `formation_keys` `$E048`)
            _ if a.formation().is_some() && playing && !repeat => {
                self.world.select_formation(a.formation().unwrap_or(0));
            }
            Action::ResetView => {
                self.controls.reset(&mut self.cam);
                self.zoom_fresh = true;
                self.follow.pan = Vec2::ZERO;
            }
            Action::FormationPanel if playing && !repeat => {
                if let Some(f) = self.state.as_mut().and_then(|s| s.formation.as_mut()) {
                    f.toggle();
                }
            }
            Action::Inventory if playing && !repeat => self.toggle_inventory(),
            Action::EatDrink if playing && !repeat => {
                let me = self.world.leader;
                cursor::mouth(&mut self.world, &mut None, me);
            }
            Action::Torch if playing && !repeat => {
                self.world.light_button(self.world.leader);
            }
            Action::Lamp if playing && !repeat => {
                self.world.lamp_button(self.world.leader);
            }
            Action::Tactical
                if playing && !repeat && !self.game_over() && self.settings.tactical_action() =>
            {
                self.tactical()
            }
            Action::TacticalAll if playing && !repeat && !self.game_over() => self.tactical_all(),
            Action::PrevItem if playing => self.world.rotate_ring(self.world.leader, -1),
            Action::NextItem if playing => self.world.rotate_ring(self.world.leader, 1),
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
        if self.cinema.is_some() && self.cinema_event(&ev) {
            return;
        }
        // the outro: a key or button goes on to the ending
        if self.outro.is_some() {
            match &ev {
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed && !event.repeat {
                        self.end_outro();
                    }
                    return;
                }
                WindowEvent::MouseInput { state, .. } => {
                    if *state == ElementState::Pressed {
                        self.end_outro();
                    }
                    return;
                }
                _ => {}
            }
        }
        // the title picture's wait: a key or button brings the menu up (and does no more)
        if self.menu_wait.is_some() {
            match &ev {
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed && !event.repeat =>
                {
                    self.menu_wait = None;
                    return;
                }
                WindowEvent::MouseInput { state, .. } => {
                    if *state == ElementState::Pressed {
                        self.menu_wait = None;
                    }
                    return;
                }
                _ => {}
            }
        }
        // the pointer's capture (design.md, The game's view): a click in a game captures it
        // (kept inside the window, for edge panning), Esc and a lost focus let it go
        match &ev {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } if !self.title && !self.captured => self.set_capture(true),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                    && self.captured =>
            {
                self.set_capture(false)
            }
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                if !focused && self.captured {
                    self.set_capture(false);
                }
            }
            _ => {}
        }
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
                        self.menu_key(el, code, event.repeat, event.text.as_deref())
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
                    && let Some((line, col)) = s.menu.at(p, s.win.size())
                {
                    let sc = self.scales();
                    self.menu.hover_at(line, col, &self.settings, &sc);
                }
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::ModifiersChanged(m) => {
                self.shift = m.state().shift_key();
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
            } => {
                // a press that picks an item up may become a drag; it closes the hint
                self.hint = None;
                let before = self.held;
                let at = self.spot();
                let lifted = |s: &Option<WindowState>| {
                    s.as_ref()
                        .and_then(|s| s.formation.as_ref())
                        .and_then(|f| f.lifted())
                };
                let pawn_before = lifted(&self.state);
                self.click();
                // a press that lifts a pawn may become a drag too
                self.pawn_drag =
                    (pawn_before.is_none() && lifted(&self.state).is_some()).then(|| Drag {
                        from: Spot::Elsewhere,
                        at: Instant::now(),
                        pos: self.cursor.unwrap_or_default(),
                    });
                self.drag = (before.is_none() && self.held.is_some() && self.cursor.is_some())
                    .then(|| Drag {
                        from: at,
                        at: Instant::now(),
                        pos: self.cursor.unwrap_or_default(),
                    });
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                for c in &mut self.panel_input {
                    c.release();
                }
                self.sheet_hold = None;
                // a pawn dragged and let go over another cell goes there, as a click would
                if let Some(drag) = self.pawn_drag.take()
                    && drag.counts(self.cursor, self.scales().panel)
                    && let (Some(st), Some(c)) = (&mut self.state, self.cursor)
                {
                    let size = st.win.size();
                    if let Some(f) = st.formation.as_mut()
                        && let Some(h @ formation_panel::Hit::Cell(..)) = f.hit(c, size)
                    {
                        f.click(&mut self.world, h);
                    }
                }
                // a drag let go over another slot, box, mouth or member's panel puts the item
                // there, as a click would
                if let Some(drag) = self.drag.take()
                    && drag.counts(self.cursor, self.scales().panel)
                {
                    let from = drag.from;
                    let to = self.spot();
                    let drop = match to {
                        Spot::Sheet(_, Some(_)) | Spot::Portrait(_) => true,
                        Spot::Strip(strip::Hit::Face(_, Some(strip::FaceZone::Box(_)))) => true,
                        Spot::Screen(
                            party_screen::Target::Place(..) | party_screen::Target::Injector(_),
                        ) => true,
                        Spot::Sheet(_, None)
                        | Spot::Hud(_)
                        | Spot::Strip(_)
                        | Spot::Screen(_)
                        | Spot::Elsewhere => false,
                    };
                    if drop && to != from && self.held.is_some() {
                        self.click();
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                // right click: with an item on the cursor, put it back; else in the view with
                // a part chosen on the leader's panel, let it go (D-C33); else close the open
                // hint, or open the hint for what is under the pointer in the view (a lit
                // item or creature: design.md, Hints); else on a member's player panel flip
                // its corner to the member's sheet, the cursor mode kept (retail opens that
                // member's inventory screen, clearing the lit part: `$A730`), on a sheet
                // flip it back to the panel; at the game over, any button opens its menu
                if self.game_over() {
                    self.game_over_menu();
                    return;
                }
                // on the tactical action's plaque: the order under it taken out
                if let (Some(st), Some(c)) = (&self.state, self.cursor)
                    && st.tactics.contains(c, st.win.size())
                {
                    let hit =
                        (self.tactics.as_ref()).and_then(|p| st.tactics.hit(p, c, st.win.size()));
                    if let (Some(plan), Some(tactics::Hit::Entry(k))) = (&mut self.tactics, hit) {
                        plan.remove(k);
                    }
                    return;
                }
                // Shadoworlds: a right press closes the inventory screen anywhere
                // (`$107BC`); on a face of the strip it opens the screen on that member
                // (`$BC20`), with or without an item on the cursor
                if self.party_screen.is_some() {
                    self.close_screen();
                    return;
                }
                // on the formation panel: a lifted pawn goes back, else the panel slides out
                // or back
                let on_formation = match (&self.state, self.cursor) {
                    (Some(st), Some(c)) => {
                        let size = st.win.size();
                        st.formation.as_ref().is_some_and(|f| f.covers(c, size))
                    }
                    _ => false,
                };
                if on_formation {
                    if let Some(f) = self.state.as_mut().and_then(|s| s.formation.as_mut())
                        && !f.drop_lifted()
                    {
                        f.toggle();
                    }
                    return;
                }
                // a right press on any member's corner opens the inventory screen on that
                // member (on the leader's figure: the leader)
                if let Some(h) = self.cursor.and_then(|c| self.strip_hit(c)) {
                    let m = match h {
                        strip::Hit::Face(m, _) => m,
                        strip::Hit::Figure(_) => self.world.leader,
                    };
                    self.hint = None;
                    // with CHEST STORAGE its sheet in its corner, else the screen
                    if self.sw_sheets() {
                        self.toggle_sheet(m);
                    } else {
                        self.open_screen(m);
                    }
                    return;
                }
                if self.held.is_none() {
                    // in the view, a part chosen on the leader's panel lets go (D-C33), the
                    // open hint closing with it; with none, the hint as before
                    let closed = self.hint.take().is_some();
                    if matches!(self.spot(), Spot::Elsewhere) && self.mode().is_some() {
                        self.set_mode(None);
                        return;
                    }
                    if closed {
                        return;
                    }
                    // on another member's figure in the view: it becomes the leader
                    // (design.md, Playtest round two)
                    if let Some(m) = self.member_under_pointer()
                        && m != self.world.leader
                    {
                        self.make_leader(m);
                        return;
                    }
                    if let (Some(t), Some(c)) = (self.hint_here(), self.cursor) {
                        self.hint = Some((t, c));
                        return;
                    }
                }
                self.held = None;
                self.drag = None;
                self.pawn_drag = None;
                if let Spot::Portrait(m) | Spot::Sheet(m, _) = self.spot() {
                    self.toggle_sheet(m);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } if self.game_over() && !self.menu.is_open() => {
                // the other buttons (middle, back, forward): any button opens its menu
                self.game_over_menu();
            }
            // keys released while another window had the focus never arrive: none is held
            WindowEvent::Focused(false) => self.controls.held.clear(),
            // over a menu the wheel scrolls its list
            WindowEvent::MouseWheel { delta, .. } if self.menu.is_open() => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                let n = d.abs().round().max(1.0) as i32;
                self.menu.scroll_by(if d > 0.0 { -n } else { n });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                // over a sheet's storage the wheel scrolls it, elsewhere it zooms
                let over = match (&mut self.state, self.cursor) {
                    (Some(st), Some(c)) => {
                        let size = st.win.size();
                        st.sheets.wheel(c, size, d)
                    }
                    _ => false,
                };
                if !over {
                    ll_input::wheel_zoom(&mut self.cam, d);
                    if let Some(st) = &self.state {
                        let h = st.win.size().1 as f32;
                        if !self.wizard {
                            ll_input::limit_zoom(&mut self.cam, h);
                        }
                        self.cam.zoom = self.cam.zoom.max(self.zoom_floor(h));
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.update();
                self.update_pointer(el);
                // a sequence that began in this update (the ending after the outro, or the
                // win itself): drawn now, not a frame of the game behind it
                if self.draw_cinema() {
                    return;
                }
                if self.outro.is_some() {
                    // the outro: the world alone, no panels or pointer, the fade over it
                    let time = self.start.elapsed().as_secs_f32();
                    let (black, flash) = (self.outro_black, self.outro_flash);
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
                    if flash > 0.0 {
                        s.cinema.draw_white(&s.win.gpu, &view, w, h, flash);
                    }
                    if black > 0.0 {
                        s.cinema.draw_black(&s.win.gpu, &view, w, h, black);
                    }
                    s.win.present(frame);
                    return;
                }
                if self.title {
                    // the main menu: the title picture and the menu, no world
                    let sc = self.scales();
                    let Some(s) = &mut self.state else { return };
                    let size = s.win.size();
                    s.menu
                        .update(&s.win.gpu, &self.menu, &self.settings, &sc, size);
                    let Some(frame) = s.win.frame() else { return };
                    let view = frame.texture.create_view(&Default::default());
                    // after the intro the title picture alone first (`MENU_WAIT`)
                    match self.menu_wait.as_mut() {
                        Some(left) => {
                            *left -= self.dt;
                            s.menu.draw_picture(&s.win.gpu, &view, size.0, size.1);
                            if *left <= 0.0 {
                                self.menu_wait = None;
                            }
                        }
                        None => s.menu.draw(&s.win.gpu, &view, size.0, size.1),
                    }
                    // a sequence's last picture fading out over it
                    if let Some(t) = self.handover.as_mut() {
                        *t += self.dt;
                        let k = 1.0 - *t / cinema::HANDOVER;
                        if k <= 0.0 {
                            self.handover = None;
                        } else {
                            s.cinema.draw_fading(&s.win.gpu, &view, size.0, size.1, k);
                        }
                    }
                    s.win.present(frame);
                    return;
                }
                self.cam.highlight = if self.menu.is_open() || self.game_over() {
                    None
                } else if self.playing() || self.tool.is_some() {
                    self.hovered()
                } else {
                    None
                };
                self.cam.highlight_member = if self.menu.is_open() || self.game_over() {
                    None
                } else {
                    self.hovered_member()
                };
                let time = self.start.elapsed().as_secs_f32();
                let magic = has_magic(&self.world);
                let phase = self.world.day.phase;
                // (Shadoworlds' inventory screen hides the WIZARD panel while it shows)
                let wizard = (self.world.party.first())
                    .filter(|_| self.wizard_mode() && self.party_screen.is_none())
                    .map(|m| match self.picker_lines() {
                        Some(p) => p,
                        None => {
                            let tool = self
                                .tool
                                .and_then(|t| TOOLS.iter().position(|&(x, _)| x == t));
                            let spawn = (self.tool == Some(Tool::Spawn))
                                .then(|| self.spawn.as_ref().map(|s| s.monster))
                                .flatten();
                            (menu_lines(m, magic, phase), menu_style(tool, magic, spawn))
                        }
                    });
                // (the game over's menu stands in its message's place)
                let over = (self.game_over() && !self.menu.is_open())
                    .then(|| game_over_lines(&self.world));
                let sc = self.scales();
                let dt = self.dt;
                let input = sheets::Input {
                    held: self.held,
                    cursor: self.cursor,
                    reach_of: self.actor(),
                    force: self
                        .sheet_hold
                        .filter(|h| h.target == Target::Force)
                        .map(|h| (h.member, h.acting)),
                    ring: self.sheet_hold.and_then(|h| match h.target {
                        Target::Ring(n) => Some((h.member, n)),
                        _ => None,
                    }),
                    glow: self.panel_input.iter().map(|c| c.glow).collect(),
                    damage: self.flashes.members(self.world.party.len()),
                };
                let size = self.state.as_ref().map_or((1, 1), |s| s.win.size());
                self.track_still();
                let (route, route_alpha) = self.route_line(size);
                let aim = self.aim_line(size);
                let through = self
                    .cursor_cell()
                    .map(|c| cell_outline(&self.cam, size, c))
                    .unwrap_or_default();
                let hover = self.panel_hover();
                let hint = (self.hint.as_ref())
                    .map(|(t, p)| (t.as_str(), *p))
                    .or(hover.as_ref().map(|(t, p)| (t.as_str(), *p)))
                    .filter(|_| !self.menu.is_open() && !self.paused());
                let formation_shown = self.playing() && self.party_screen.is_none();
                let Some(s) = &mut self.state else { return };
                s.hud.set_scale(sc.plaque);
                let pal = self.world.data.levels[self.world.level.index].palette;
                let message = match &over {
                    // the game over: retail's message box, always readable (`$17E36`;
                    // Shadoworlds' terminal box, `$1ABD2`)
                    Some(l) if self.world.data.game == Game::Shadoworlds => Some((
                        &l[..],
                        ui::Style::Terminal {
                            look: ui::SignLook::TERMINAL,
                            typed: usize::MAX,
                        },
                    )),
                    Some(l) => Some((&l[..], s.hud.sign_style(pal, false))),
                    None => self.shown.as_deref().map(|l| {
                        let style = match (self.shown_sign, self.typed) {
                            // a terminal lights itself (D-W20)
                            (Some(_), Some(t)) => ui::Style::Terminal {
                                look: ui::SignLook::TERMINAL,
                                typed: t as usize,
                            },
                            (Some((pal, dark)), None) => s.hud.sign_style(pal, dark),
                            (None, _) => ui::Style::Plaque,
                        };
                        (l, style)
                    }),
                };
                if let Some(p) = &mut s.panels {
                    p.scale = sc.panel;
                }
                let size = s.win.size();
                {
                    // Shadoworlds' sheets stand in its corners (`strip`)
                    let (panels, strip, world) = (&s.panels, &s.strip, &self.world);
                    let panel_of = |m| match strip {
                        Some(q) => Some(q.rect_of(world, m, size, sc.panel)),
                        None => panels.as_ref().and_then(|p| p.rect_of(m, size)),
                    };
                    let gpu = &s.win.gpu;
                    s.sheets.compact = self.settings.compact_sheets();
                    s.sheets
                        .update(gpu, &self.world, &input, size, &panel_of, sc.panel, dt);
                }
                let v = View {
                    held: self.held,
                    menu: wizard.as_ref().map(|(l, st)| (&l[..], *st)),
                    message,
                    cursor: self.cursor,
                    menu_band: s
                        .panels
                        .as_ref()
                        .and_then(|p| menu_band(p, &s.sheets, size)),
                    scale: sc.plaque,
                    hint,
                };
                s.menu
                    .update(&s.win.gpu, &self.menu, &self.settings, &sc, size);
                let Some(frame) = s.win.frame() else { return };
                let view = frame.texture.create_view(&Default::default());
                let (w, h) = s.win.size();
                if let Err(e) =
                    s.renderer
                        .render(&s.win.gpu, &self.world, &self.cam, &view, w, h, time)
                {
                    eprintln!("render: {e:#}");
                }
                s.lines.draw(
                    &s.win.gpu,
                    &view,
                    w,
                    h,
                    &route,
                    ROUTE_WIDTH,
                    ROUTE_COLOUR,
                    route_alpha,
                    Some(ROUTE_DASH),
                );
                draw_through(&s.lines, &s.win.gpu, &view, (w, h), &through);
                if let Some(a) = &aim {
                    draw_aim(&s.lines, &s.win.gpu, &view, (w, h), a);
                }
                let flashes = &mut self.flashes;
                let gpu = &s.win.gpu;
                s.damage
                    .update(gpu, &self.world, &self.cam, flashes, (w, h), sc.panel);
                s.damage.draw(&s.win.gpu, &view, w, h);
                s.sheets.draw(&s.win.gpu, &view, w, h);
                if let Some(f) = &mut s.formation
                    && formation_shown
                {
                    let world = &self.world;
                    let corners: Vec<_> = [2, 3]
                        .into_iter()
                        .filter_map(|m| match &s.strip {
                            Some(q) => Some(q.rect_of(world, m, (w, h), sc.panel)),
                            None => s.panels.as_ref().and_then(|p| p.rect_of(m, (w, h))),
                        })
                        .map(|(x, y, w, h)| (x as f32, y as f32, w as f32, h as f32))
                        .collect();
                    let open = s.sheets.open_rects((w, h));
                    let at = self.cursor;
                    f.update(&s.win.gpu, world, (w, h), sc.panel, &corners, &open, at, dt);
                    f.draw(&s.win.gpu, &view, w, h);
                }
                let damage = input.damage;
                if let Some(p) = &mut s.panels {
                    let sheets = &s.sheets;
                    let flipped = |m| sheets.is_open(m);
                    let ctl = &self.panel_input;
                    p.update(&s.win.gpu, &self.world, ctl, &damage, (w, h), &flipped);
                    p.draw(&s.win.gpu, &view, w, h);
                }
                // Shadoworlds: the strip, or the inventory screen over the dimmed view
                let lead = self.panel_input.get(self.world.leader);
                let si = strip::Input {
                    mode: lead.and_then(|c| c.mode),
                    implied: lead.and_then(|c| c.implied),
                    held: self.held,
                    damage: damage.clone(),
                };
                if let Some(q) = &mut s.strip {
                    if self.party_screen.is_none() && !self.world.party.is_empty() {
                        let sheets = &s.sheets;
                        let flipped = |m| sheets.is_open(m);
                        let gpu = &s.win.gpu;
                        q.update(gpu, &self.world, &si, (w, h), sc.panel, dt, &flipped);
                        q.draw(&s.win.gpu, &view, w, h);
                    } else {
                        q.hide(&s.win.gpu);
                    }
                }
                if let Some(q) = &mut s.screen {
                    let open = self.party_screen.as_ref();
                    let (world, held) = (&self.world, self.held);
                    q.update(&s.win.gpu, world, open, held, &damage, (w, h), sc.panel);
                    q.draw(&s.win.gpu, &view, w, h);
                }
                s.hud
                    .update(&s.win.gpu, &self.world, &v, (w, h), self.cam.zoom);
                s.hud.draw(&s.win.gpu, &view, w, h, self.cam.zoom);
                let label =
                    |a: Action| (self.settings.keys().keys(a)[0]).and_then(bindings::key_label);
                let keys = (label(Action::Tactical), label(Action::TacticalAll));
                let plan = self.tactics.as_ref().filter(|_| !self.menu.is_open());
                let gpu = &s.win.gpu;
                s.tactics
                    .update(gpu, plan, keys, sc.plaque, (w, h), self.cursor);
                s.tactics.draw(&s.win.gpu, &view, w, h);
                s.menu.draw(&s.win.gpu, &view, w, h);
                s.win.present(frame);
            }
            _ => {}
        }
    }

    /// Leaving: an AUTOSAVE still being written is finished first.
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.autosave_wait();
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
            let n = (0..world.rules.rules().items.container_slots)
                .find(|&n| world.content(i, n).is_some_and(|p| has(world, p)))?;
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

/// `--chest`: a new chest into the wizard's hand (the hand item into the pack), holding its
/// spare torch and ration (moved from the pack), so a shot shows a chest open in the hand.
fn chest_at_start(world: &mut World) -> Result<()> {
    if world.slot(ME, HAND).is_some() {
        let moved = (1..SLOTS).any(|k| world.slot(ME, k).is_none() && world.move_slot(ME, HAND, k));
        anyhow::ensure!(moved, "--chest: no free pack slot for the hand item");
    }
    world
        .give_new_item(ME, "tchest", HAND, serde_json::json!({}))
        .context("--chest: no chest type")?;
    for k in 1..SLOTS {
        let kind = world.slot_object(ME, k).and_then(|o| o.item_kind());
        if matches!(kind, Some(ItemKind::Torch | ItemKind::Food)) {
            world.slot_to_container(ME, k);
        }
    }
    Ok(())
}

/// `--chests N`: N chests into the wizard's free pack slots, each filled with assorted items,
/// the first with a spellbook of three scrolls in place of its dagger (a dev aid for the
/// sheets' storage and spells).
fn chests_at_start(world: &mut World, n: usize) -> Result<()> {
    const FILL: [&str; 6] = ["tcoin", "tkey", "tfood", "tflask", "tdagger", "tscroll"];
    for k in 0..n {
        let slot = (1..ll_sim::items::RING)
            .find(|&s| world.slot(ME, s).is_none())
            .context("--chests: the pack is full")?;
        let chest = world
            .give_new_item(ME, "tchest", slot, serde_json::json!({}))
            .context("--chests: no chest type")?;
        for (j, t) in FILL.iter().enumerate().take(6 - k % 3) {
            let at = (world.party[ME].body.x, world.party[ME].body.y);
            let params = serde_json::json!({"charges": 50, "spell": (k + j) % 10});
            let t = if k == 0 && *t == "tdagger" {
                "tbook"
            } else {
                t
            };
            let i = world.place(t, at.0, at.1, params);
            world.level.objects[i].frame = ((k + j) % 3) as u16;
            world.level.objects[i].carried = true;
            world.level.objects[chest].contents.push(Some(i));
            if t == "tbook" {
                for p in 0..3 {
                    let params = serde_json::json!({"charges": 50, "spell": p + 4});
                    let sc = world.place("tscroll", at.0, at.1, params);
                    world.level.objects[sc].carried = true;
                    world.level.objects[i].contents.push(Some(sc));
                }
            }
        }
    }
    Ok(())
}

/// `--torch`: a new full torch into the leader's hand (the hand item into the pack), lit (it
/// rises to its full light over its first ticks).
fn torch_at_start(world: &mut World) -> Result<()> {
    let m = world.leader;
    anyhow::ensure!(m < world.party.len(), "--torch needs a party");
    if world.slot(m, HAND).is_some() {
        let moved = (1..SLOTS).any(|k| world.slot(m, k).is_none() && world.move_slot(m, HAND, k));
        anyhow::ensure!(moved, "--torch: no free pack slot for the hand item");
    }
    world
        .give_new_item(
            m,
            "ttorch",
            HAND,
            serde_json::json!({"charges": 36, "max": 36}),
        )
        .context("--torch: no torch type")?;
    anyhow::ensure!(world.toggle_torch(m), "--torch: the torch doesn't light");
    Ok(())
}

/// `--outro`: the game won where it stands, as in play: the ending key used on the level's
/// ending lock (a new key, its use request), the world ticked until it is won.
fn win_at_start(world: &mut World) -> Result<()> {
    let code = world.rules.rules().items.ending_key_code;
    let lock = (0..world.level.objects.len())
        .find(|&i| {
            let o = &world.level.objects[i];
            o.beh.uses == Some(ll_sim::behaviour::UseOn::Key) && o.code == code
        })
        .context("--outro: no ending lock on this level")?;
    let key = (0..world.level.objects.len())
        .find(|&i| {
            let o = &world.level.objects[i];
            o.item_kind() == Some(ItemKind::Key) && o.code == code
        })
        .context("--outro: no ending key on this level")?;
    world.level.objects[lock].request = Some(Some(key));
    for _ in 0..400 {
        if world.won {
            return Ok(());
        }
        world.step();
    }
    bail!("--outro: the lock didn't win the game")
}

/// `--shoot`: the hand item goes into the pack, a new bow (50 charges) into the hand, and it
/// shoots once at the floor point `at` (cells), as a Ctrl+click.
fn shoot_at_start(world: &mut World, (x, y): (f32, f32), gun: Option<(u16, u16)>) -> Result<()> {
    // a gun body's barrel goes into slot 1, so the hand item doesn't
    let first_free = if gun.is_some() { 2 } else { 1 };
    if world.slot(ME, HAND).is_some() {
        let moved = (first_free..SLOTS)
            .any(|k| world.slot(ME, k).is_none() && world.move_slot(ME, HAND, k));
        anyhow::ensure!(moved, "--shoot: no free pack slot for the hand item");
    }
    match gun {
        Some((body, barrel)) => {
            let g = world
                .rules
                .rules()
                .guns
                .clone()
                .context("--gun: the game has no guns")?;
            anyhow::ensure!(
                world.slot(ME, 1).is_none(),
                "--gun: slot 1 (the barrel's) isn't free"
            );
            let json = |frame: u16| serde_json::json!({"frame": frame, "charges": 50, "max": 50});
            world
                .give_new_item(ME, &g.body, HAND, json(body))
                .context("--gun: no gun body type")?;
            world
                .give_new_item(ME, &g.barrel, 1, json(barrel))
                .context("--gun: no barrel type")?;
        }
        None => {
            world
                .give_new_item(
                    ME,
                    "tbow",
                    HAND,
                    serde_json::json!({"charges": 50, "max": 50}),
                )
                .context("--shoot: no bow type")?;
        }
    }
    let (px, py) = ((x * CELL as f32) as i32, (y * CELL as f32) as i32);
    anyhow::ensure!(
        world.order_shoot(ME, px, py),
        "--shoot: the bow doesn't fire"
    );
    Ok(())
}

/// The rows the WIZARD panel keeps to when a member's panel holds the top-right corner: at
/// the right edge, between what stands in the top-right and bottom-right corners (the
/// panel, or the sheet in its place), with the margin each side.
fn menu_band(p: &Panels, sheets: &Sheets, size: (u32, u32)) -> Option<(i32, i32)> {
    if !p.slot_taken(1) {
        return None;
    }
    let m = player_panel::MARGIN;
    let reach = |slot: usize| -> Option<i32> {
        let r = p.art.slot_rect(slot, size, p.scale)?;
        let member = p.seats().find(|s| s.slot == slot).map(|s| s.member);
        let sheet = member.filter(|&k| sheets.is_open(k)).map(|_| {
            let dims = sheets.size();
            let (_, _, s) = sheets::place(r, size, p.scale, dims);
            dims.1 * s as i32
        });
        Some(sheet.unwrap_or(r.3) + m)
    };
    let top = m + reach(1)?;
    let bottom = size.1 as i32 - m - reach(3).unwrap_or(0);
    Some((top, bottom))
}

/// Where the leader stands (cells), else the first member on the current level.
fn leader_at(world: &World) -> Option<Vec2> {
    let lead = world.party.get(world.leader);
    lead.filter(|m| m.level == world.level.index)
        .or(world.members_here().next())
        .map(|m| Vec2::new(m.body.x as f32 / CELL as f32, m.body.y as f32 / CELL as f32))
}

/// The game-over message's lines (the rules' `party.game_over_text`, retail's `$17EAC`).
fn game_over_lines(world: &World) -> Vec<String> {
    world.rules.rules().party.game_over_text.clone()
}

/// Damage `--kill` does: more than any member's HP and FORCE's share.
const KILL_DAMAGE: u32 = 10_000;

/// A line of the wizard panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    /// The step size, with arrows.
    Step,
    /// The magic level, with arrows (a game with magic).
    Magic,
    /// The combat level, with arrows.
    Combat,
    /// Strength (and the max it regenerates to), with arrows.
    Strength,
    /// The radius of the wizard's own light, with arrows.
    Light,
    /// The day phase, with arrows: each jumps to the start of the next or previous phase.
    Time,
    /// The damage taken in all.
    Damage,
    Tool(Tool),
    /// Recharge every carried scroll (a game with magic; key 5).
    Recharge,
    /// Open the SPAWN picker: monsters (true) or items.
    Spawn(bool),
}

/// The wizard panel's lines, in order: the step size, the magic level, the day phase, the
/// damage taken, the tools, RECHARGE; the magic ones only in a game with magic.
fn menu(magic: bool) -> Vec<Line> {
    let mut v = vec![Line::Step];
    if magic {
        v.push(Line::Magic);
    }
    v.push(Line::Combat);
    v.push(Line::Strength);
    v.push(Line::Light);
    v.push(Line::Time);
    v.push(Line::Damage);
    v.extend(TOOLS.iter().map(|&(t, _)| Line::Tool(t)));
    if magic {
        v.push(Line::Recharge);
    }
    v.push(Line::Spawn(true));
    v.push(Line::Spawn(false));
    v
}

/// Does the world's game have magic (the wizard panel's magic lines)?
fn has_magic(w: &World) -> bool {
    w.rules.rules().magic.available
}

/// The wizard panel's text (`menu`): the step size in percent of a cell per tick, the
/// magic level and the day phase `time`, with arrows to change them, the damage taken in
/// all, the tools with their keys, RECHARGE with its key.
fn menu_lines(m: &ll_sim::party::Member, magic: bool, time: Phase) -> Vec<String> {
    let pct = m.step as f32 * 100.0 / CELL as f32;
    menu(magic)
        .into_iter()
        .map(|l| match l {
            Line::Step => arrows("STEP:", &trim_pct(pct)),
            Line::Magic => arrows("MAGIK:", &m.sheet.magic_level.to_string()),
            Line::Combat => arrows("COMBAT:", &m.sheet.combat_level.to_string()),
            Line::Strength => arrows("STRENGTH:", &m.sheet.strength.to_string()),
            Line::Light => {
                let i = m.body.glow.map_or(0, |g| g.intensity);
                arrows("LIGHT:", &trim_pct(i as f32 / 16.0))
            }
            Line::Time => arrows("TIME:", time.name()),
            Line::Damage => format!("DMG: {}", m.damage_taken),
            Line::Tool(t) => {
                let k = TOOLS.iter().position(|&(x, _)| x == t).unwrap_or(0);
                format!("{} {}", k + 1, TOOLS[k].1)
            }
            Line::Recharge => format!("{} RECHARGE", TOOLS.len() + 1),
            Line::Spawn(true) => "SPAWN MONSTER".to_string(),
            Line::Spawn(false) => "SPAWN ITEM".to_string(),
        })
        .collect()
}

/// A WIZARD panel line with arrows: the label and the value in fixed columns, so the arrows
/// stay put whatever the value (a click can be repeated on the same spot).
fn arrows(label: &str, value: &str) -> String {
    format!("{label:<9} < {value:>5} >")
}

/// The wizard panel's look: tool `tool` (index into `TOOLS`) selected, or the SPAWN line for
/// monsters (`Some(true)`) or items armed, a rule under the damage line (the header).
fn menu_style(tool: Option<usize>, magic: bool, spawn: Option<bool>) -> ui::Style {
    let lines = menu(magic);
    let at = |l: Line| lines.iter().position(|&x| x == l);
    // one rule, under the header; RECHARGE is just another entry (a rule above the last
    // line reads as a help line in our menus)
    let rules = at(Line::Damage).map_or(0, |k| 1 << k);
    ui::Style::Menu {
        selected: tool
            .and_then(|k| at(Line::Tool(TOOLS[k].0)))
            .or_else(|| spawn.and_then(|k| at(Line::Spawn(k)))),
        rules,
        dim: 0,
        title: false,
        look: ui::Look::Orange,
        split: None,
    }
}

/// The wizard's step size, in position units: whole multiples of 16, the lattice monsters
/// move on (6.25 % of a cell), so the wizard never stands between their positions (D-F5),
/// diagonals included (a step moves the full amount on each axis). From 16 to half a cell:
/// a longer step could carry its box past a wall edge between two ticks.
const STEP_INC: i32 = 0x10;
const STEP_MAX: i32 = 0x80;

/// The wizard's strength changes by this much a click.
const STRENGTH_STEP: i32 = 5;

/// The wizard's own light changes by half a cell of radius (intensity 8), up to 15.5 cells.
const LIGHT_STEP: i32 = 8;
const LIGHT_MAX: i32 = 0xF8;

/// A percentage with up to two decimals and no trailing zeros: 6.25, 12.5, 25.
fn trim_pct(p: f32) -> String {
    let s = format!("{p:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EXECUTE BY ALL (`all_orders`): a walk to the floor sends each member to its own spot in
    /// the cell clicked; a walk onto a teleporter sends all onto it; an attack is the same
    /// creature for all; a dead member gets nothing.
    #[test]
    fn same_for_all_spreads_walks_and_shares_targets() {
        let Some(mut w) = common::synthetic("..........\n..........\n..........\n..........")
        else {
            return;
        };
        let r = w.rules.rules().clone();
        w.party = (r.party.template.iter().enumerate())
            .map(|(n, t)| w.new_member(t, 0, common::at(1.5 + n as f32), common::at(1.5)))
            .collect();
        let at = |x: f32| common::at(x);
        let walks = all_orders(&w, WorldClick::Walk((at(6.3), at(2.7))));
        let spots: Vec<(i32, i32)> = walks
            .iter()
            .map(|(_, o)| match o {
                WorldClick::Walk(p) => *p,
                _ => panic!("{o:?}"),
            })
            .collect();
        assert_eq!(spots.len(), 4);
        for &(x, y) in &spots {
            assert_eq!((x >> 8, y >> 8), (6, 2), "in the cell clicked");
        }
        let mut distinct = spots.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 4, "each to its own spot: {spots:?}");
        // onto a teleporter: the same point for all
        let tele = w.place("ttele", at(8.5), at(1.5), serde_json::json!({}));
        w.level.objects[tele].hidden = false;
        let p = (at(8.5), at(1.5));
        let walks = all_orders(&w, WorldClick::Walk(p));
        assert!(
            walks
                .iter()
                .all(|(_, o)| matches!(o, WorldClick::Walk(q) if *q == p))
        );
        // an attack: the same creature; the dead left out
        w.party[2].life = ll_sim::sheet::Life::Dead;
        let attacks = all_orders(&w, WorldClick::Intent(Intent::Attack(tele)));
        assert_eq!(
            attacks.iter().map(|(m, _)| *m).collect::<Vec<_>>(),
            [0, 1, 3]
        );
        assert!(
            attacks
                .iter()
                .all(|(_, o)| matches!(o, WorldClick::Intent(Intent::Attack(i)) if *i == tele))
        );
    }

    /// An effect's placement: full and centred at the view's centre, panned with its screen
    /// x but never hard to one side, softer to the edges and beyond, never below the floor.
    /// The held FORCE button's pace (`force_rate`), at 60 frames a second: a click (the
    /// press, held 0.2 s) is one step; held a second, under ten; a full scroll's 49 in under 3
    /// seconds; past the ramp, retail's 50 a second.
    #[test]
    fn the_force_button_speeds_up() {
        let steps_in = |secs: f32| {
            let (dt, mut held, mut acc, mut n) = (1.0 / 60.0, 0.0f32, 0.0f32, 1);
            while held + dt <= secs + 1e-4 {
                held += dt;
                acc += dt * force_rate(held);
                while acc >= 1.0 {
                    acc -= 1.0;
                    n += 1;
                }
            }
            n
        };
        assert_eq!(steps_in(0.2), 1, "a click: one point");
        assert!((2..=10).contains(&steps_in(1.0)), "{}", steps_in(1.0));
        let full = (1..=300)
            .find(|&k| steps_in(k as f32 / 60.0) >= 49)
            .unwrap();
        assert!(full as f32 / 60.0 < 3.0, "49 in {} s", full as f32 / 60.0);
        assert_eq!(force_rate(FORCE_DELAY + FORCE_RAMP + 1.0), FORCE_HZ);
    }

    #[test]
    fn effects_are_placed_in_the_view() {
        assert_eq!(placement(0.0, 0.0).gain, 1.0);
        assert_eq!(placement(0.0, 0.0).pan, 0.0);
        let edge = placement(1.0, 0.0);
        assert!((edge.gain - 0.7).abs() < 1e-6 && (edge.pan - 0.6).abs() < 1e-6);
        assert!(placement(-0.5, 0.0).pan < 0.0);
        assert_eq!(placement(0.0, -1.0).gain, placement(1.0, 0.0).gain);
        assert!(placement(2.0, 0.0).gain < 0.7);
        assert_eq!(placement(50.0, 0.0).gain, OFF_VIEW_GAIN);
        assert!((placement(50.0, 0.0).pan - 0.6).abs() < 1e-6);
    }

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
        let l = menu_lines(&w.party[ME], true, w.day.phase);
        assert_eq!(l[0], "STEP:     <  12.5 >");
        assert_eq!(l[1], "MAGIK:    <     4 >");
        assert_eq!(l[3], "STRENGTH: <    20 >");
        assert_eq!(l[4], "LIGHT:    <  2.25 >", "a full torch's");
        assert_eq!(l[5], "TIME:     <   DAY >", "a new world starts at day");
        // the arrows stand in the same columns on every line
        let cols = |t: &str| (t.find('<'), t.find('>'));
        assert!(l[..6].iter().all(|t| cols(t) == cols(&l[0])), "{l:?}");
        assert!(l.iter().any(|t| t == "5 RECHARGE"));
        assert_eq!(l.last().map(String::as_str), Some("SPAWN ITEM"));
        let l = menu_lines(&w.party[ME], false, Phase::Dusk);
        assert_eq!(l.len(), 8 + TOOLS.len());
        assert_eq!(l[4], "TIME:     <  DUSK >");
        assert!(!l.iter().any(|t| t.starts_with("MAGIK")));
        let rules = |magic| match menu_style(Some(0), magic, None) {
            ui::Style::Menu {
                rules, selected, ..
            } => (rules, selected),
            _ => unreachable!(),
        };
        assert_eq!(rules(true), (1 << 6, Some(7)));
        assert_eq!(rules(false), (1 << 5, Some(6)));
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
            set: vec![("plaque_scale".into(), "2".into())],
            ..Args::default()
        };
        let s = session_settings(&a, &file);
        assert!(s.fullscreen());
        assert_eq!(s.get(Id::PlaqueScale), 2);
        let a = Args {
            size: Some((1024, 600)),
            ..Args::default()
        };
        assert!(!session_settings(&a, &file).fullscreen());
    }
}
