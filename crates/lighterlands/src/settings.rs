//! The player's settings: the options of the game menu (`menu.rs`) and the key bindings
//! (`bindings.rs`), kept between runs in the game folder, and the scale rules the interface
//! settings resolve with.
//!
//! **The platform** is the `common_game_settings` crate:
//! - **The files** (`layered`): `lighterlands.json`, sparse, holding only what the player set
//!   (an option never touched is absent and follows the game's default as it changes; one
//!   set stays set, even to today's default), over `lighterlands.json.defaults`, every
//!   option with its default, written by the game and rewritten when `DEFAULTS_VERSION`
//!   changes. Both sit in the game folder (`ll_import::pipeline::PATHS`: `LL_ROOT`, else a
//!   working directory holding `gamedata/` or the config, else the executable's folder;
//!   `LL_CONFIG_DIR` moves them). A menu change writes that one option (`Settings::save`).
//! - **The table** (`registry`): an option is one row of `SPECS` (its path in `Config`, page,
//!   label, help, choices, retail's value), in `Id` order; its doc comment says where it is
//!   read. A new option, an improvement over retail included, is a field of `Config`, a row
//!   there, an `Id`, and the code that reads it; bump `DEFAULTS_VERSION`.
//! - `--set PATH=VALUE` (or the bare option name: `--set darkness=pitch`) sets one for a run
//!   only (`Settings::set_text`).
//!
//! The scales, in two units (engine.md, lighterlands; design.md, Front ends):
//! - the **player panel scale** counts screen pixels per *retail* pixel (3X: the 48×60
//!   member panel drawn 144×180); Auto follows the window: below 1280×720 2X, from 1280×720
//!   3X, from 1920×1080 4X, from 2560×1440 5X, from 3840×2160 8X (both sides must reach the
//!   step; about a fifth to a quarter of the window's height), stepped down until the
//!   panels' bounding box in the corners fits and until an inventory sheet fits its quarter
//!   of the window (`sheets::fit`): the panels and the sheets share this one scale, so Auto
//!   is 2X at 1280×720 and 1280×800, 3X at 1920×1080, 5X at 2560×1440, 7X at 3840×2160;
//! - the **plaque scale** (menus, the WIZARD panel, messages, the cursor item) counts screen
//!   pixels per retail pixel too (a glyph of retail's small font 5×5, advancing 6), whole
//!   steps so the font stays crisp; Auto: below 1280×720 2X, from 1280×720 3X, from
//!   1920×1080 4X, from 2560×1440 5X, from 3840×2160 8X.

use crate::bindings::{Bindings, Keys};
use common_game_settings::bindings::Device;
use common_game_settings::layered::ConfigFile;
use common_game_settings::registry::{
    self, Choice, Class, Lit, Registry, Spec, Widget, edit, snapshot,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The menu page a setting is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Display,
    Sound,
    Interface,
    Enhancements,
    /// Knobs of the game's balance, retail's at their defaults (the user, 2026-12-20: to be
    /// grouped into named presets later). Chosen at a game's start: changing them in play
    /// is cheating, so the page hides behind ADVANCED.
    Balancing,
    /// Aids for troubleshooting, all off by default.
    Debug,
    /// Settings on no page of their own (ADVANCED, the options page's switch).
    Menu,
}

impl Group {
    /// The settings pages, in the options page's order.
    pub const ALL: [Group; 6] = [
        Group::Display,
        Group::Sound,
        Group::Interface,
        Group::Enhancements,
        Group::Balancing,
        Group::Debug,
    ];

    /// Shown only with ADVANCED on (the options page's switch): what isn't for normal
    /// tweaking.
    pub fn advanced(self) -> bool {
        REGISTRY.advanced.contains(&self.title())
    }

    /// The page's title (and its entry on the options page).
    pub fn title(self) -> &'static str {
        match self {
            Group::Display => "DISPLAY",
            Group::Sound => "SOUND",
            Group::Interface => "INTERFACE",
            Group::Enhancements => "ENHANCEMENTS",
            Group::Balancing => "BALANCING",
            Group::Debug => "DEBUG",
            Group::Menu => "",
        }
    }

    /// A line shown on the page under its settings (None: nothing to say; no page has one
    /// since the sound came, 2026-12-13).
    pub fn note(self) -> Option<&'static str> {
        None
    }
}

/// The settings, by name. The order is `SPECS`'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    WindowMode,
    WindowSize,
    MusicVolume,
    EffectsVolume,
    Footsteps,
    PanelScale,
    PlaqueScale,
    CursorCell,
    SmoothMotion,
    Darkness,
    ContextActions,
    ItemCursor,
    WalkToDrop,
    Pathfinding,
    GiveReach,
    ChestStorage,
    FixedInventory,
    TacticalAction,
    DouseLight,
    DangerSigns,
    RoutePreview,
    TickRate,
    ShowHidden,
    FoodRate,
    WaterRate,
    LightRate,
    Advanced,
}

/// The window sizes offered, applied in windowed mode as winit logical sizes (physical on
/// a display at 100%; on a HiDPI display the window, and with it the Auto scales, which
/// read the physical size, come out larger).
pub const WINDOW_SIZES: [(u32, u32); 5] = [
    (1280, 720),
    (1280, 800),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
];

const C_WINDOW_MODE: &[Choice] = &[
    Choice {
        value: Lit::Str("window"),
        label: "WINDOW",
        help: "",
    },
    Choice {
        value: Lit::Str("fullscreen"),
        label: "FULLSCREEN",
        help: "",
    },
];
const C_WINDOW_SIZE: &[Choice] = &[
    Choice {
        value: Lit::Str("1280x720"),
        label: "1280X720",
        help: "",
    },
    Choice {
        value: Lit::Str("1280x800"),
        label: "1280X800",
        help: "",
    },
    Choice {
        value: Lit::Str("1600x900"),
        label: "1600X900",
        help: "",
    },
    Choice {
        value: Lit::Str("1920x1080"),
        label: "1920X1080",
        help: "",
    },
    Choice {
        value: Lit::Str("2560x1440"),
        label: "2560X1440",
        help: "",
    },
];
const C_MUSIC_VOLUME: &[Choice] = &[
    Choice {
        value: Lit::Int(0),
        label: "0",
        help: "",
    },
    Choice {
        value: Lit::Int(10),
        label: "10",
        help: "",
    },
    Choice {
        value: Lit::Int(20),
        label: "20",
        help: "",
    },
    Choice {
        value: Lit::Int(30),
        label: "30",
        help: "",
    },
    Choice {
        value: Lit::Int(40),
        label: "40",
        help: "",
    },
    Choice {
        value: Lit::Int(50),
        label: "50",
        help: "",
    },
    Choice {
        value: Lit::Int(60),
        label: "60",
        help: "",
    },
    Choice {
        value: Lit::Int(70),
        label: "70",
        help: "",
    },
    Choice {
        value: Lit::Int(80),
        label: "80",
        help: "",
    },
    Choice {
        value: Lit::Int(90),
        label: "90",
        help: "",
    },
    Choice {
        value: Lit::Int(100),
        label: "100",
        help: "",
    },
];
const C_EFFECTS_VOLUME: &[Choice] = &[
    Choice {
        value: Lit::Int(0),
        label: "0",
        help: "",
    },
    Choice {
        value: Lit::Int(10),
        label: "10",
        help: "",
    },
    Choice {
        value: Lit::Int(20),
        label: "20",
        help: "",
    },
    Choice {
        value: Lit::Int(30),
        label: "30",
        help: "",
    },
    Choice {
        value: Lit::Int(40),
        label: "40",
        help: "",
    },
    Choice {
        value: Lit::Int(50),
        label: "50",
        help: "",
    },
    Choice {
        value: Lit::Int(60),
        label: "60",
        help: "",
    },
    Choice {
        value: Lit::Int(70),
        label: "70",
        help: "",
    },
    Choice {
        value: Lit::Int(80),
        label: "80",
        help: "",
    },
    Choice {
        value: Lit::Int(90),
        label: "90",
        help: "",
    },
    Choice {
        value: Lit::Int(100),
        label: "100",
        help: "",
    },
];
const C_PLAYER_PANEL_SCALE: &[Choice] = &[
    Choice {
        value: Lit::Null,
        label: "AUTO",
        help: "",
    },
    Choice {
        value: Lit::Int(1),
        label: "1X",
        help: "",
    },
    Choice {
        value: Lit::Int(2),
        label: "2X",
        help: "",
    },
    Choice {
        value: Lit::Int(3),
        label: "3X",
        help: "",
    },
    Choice {
        value: Lit::Int(4),
        label: "4X",
        help: "",
    },
    Choice {
        value: Lit::Int(5),
        label: "5X",
        help: "",
    },
    Choice {
        value: Lit::Int(6),
        label: "6X",
        help: "",
    },
    Choice {
        value: Lit::Int(7),
        label: "7X",
        help: "",
    },
    Choice {
        value: Lit::Int(8),
        label: "8X",
        help: "",
    },
];
const C_PLAQUE_SCALE: &[Choice] = &[
    Choice {
        value: Lit::Null,
        label: "AUTO",
        help: "",
    },
    Choice {
        value: Lit::Int(1),
        label: "1X",
        help: "",
    },
    Choice {
        value: Lit::Int(2),
        label: "2X",
        help: "",
    },
    Choice {
        value: Lit::Int(3),
        label: "3X",
        help: "",
    },
    Choice {
        value: Lit::Int(4),
        label: "4X",
        help: "",
    },
    Choice {
        value: Lit::Int(5),
        label: "5X",
        help: "",
    },
    Choice {
        value: Lit::Int(6),
        label: "6X",
        help: "",
    },
    Choice {
        value: Lit::Int(7),
        label: "7X",
        help: "",
    },
    Choice {
        value: Lit::Int(8),
        label: "8X",
        help: "",
    },
];
const C_DARKNESS: &[Choice] = &[
    Choice {
        value: Lit::Str("retail"),
        label: "FAINT",
        help: "",
    },
    Choice {
        value: Lit::Str("pitch"),
        label: "PITCH BLACK",
        help: "",
    },
];
const C_GIVE_REACH: &[Choice] = &[
    Choice {
        value: Lit::Int(1),
        label: "1 CELL",
        help: "",
    },
    Choice {
        value: Lit::Int(2),
        label: "2 CELLS",
        help: "",
    },
    Choice {
        value: Lit::Int(3),
        label: "3 CELLS",
        help: "",
    },
    Choice {
        value: Lit::Int(4),
        label: "4 CELLS",
        help: "",
    },
    Choice {
        value: Lit::Int(5),
        label: "5 CELLS",
        help: "",
    },
];
const C_TICK_RATE: &[Choice] = &[
    Choice {
        value: Lit::Float(0.5),
        label: "1/2 X",
        help: "",
    },
    Choice {
        value: Lit::Float(0.75),
        label: "3/4 X",
        help: "",
    },
    Choice {
        value: Lit::Float(1.0),
        label: "1 X",
        help: "",
    },
    Choice {
        value: Lit::Float(1.25),
        label: "5/4 X",
        help: "",
    },
    Choice {
        value: Lit::Float(1.5),
        label: "3/2 X",
        help: "",
    },
    Choice {
        value: Lit::Float(2.0),
        label: "2 X",
        help: "",
    },
    Choice {
        value: Lit::Float(3.0),
        label: "3 X",
        help: "",
    },
];
const C_FOOD_RATE: &[Choice] = &[
    Choice {
        value: Lit::Int(150),
        label: "1 PER 150 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(300),
        label: "1 PER 300 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(450),
        label: "1 PER 450 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(600),
        label: "1 PER 600 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(900),
        label: "1 PER 900 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(1200),
        label: "1 PER 1200 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(1800),
        label: "1 PER 1800 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(2400),
        label: "1 PER 2400 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Null,
        label: "OFF",
        help: "",
    },
];
const C_WATER_RATE: &[Choice] = &[
    Choice {
        value: Lit::Int(125),
        label: "1 PER 125 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(250),
        label: "1 PER 250 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(375),
        label: "1 PER 375 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(500),
        label: "1 PER 500 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(750),
        label: "1 PER 750 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(1000),
        label: "1 PER 1000 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(1500),
        label: "1 PER 1500 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(2000),
        label: "1 PER 2000 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Null,
        label: "OFF",
        help: "",
    },
];
const C_LIGHT_RATE: &[Choice] = &[
    Choice {
        value: Lit::Int(23),
        label: "1 PER 23 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(46),
        label: "1 PER 46 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(69),
        label: "1 PER 69 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(92),
        label: "1 PER 92 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(138),
        label: "1 PER 138 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(184),
        label: "1 PER 184 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(276),
        label: "1 PER 276 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Int(368),
        label: "1 PER 368 TICKS",
        help: "",
    },
    Choice {
        value: Lit::Null,
        label: "OFF",
        help: "",
    },
];

/// Every option, in `Id` order (menu order within each page). `faithful` is retail's value
/// (the choice marked RETAIL; for neutral preferences, the default).
pub const SPECS: [Spec; 27] = [
    // read by main.rs (`App::apply_window`): at start and when changed
    Spec {
        path: "display.window_mode",
        domain: "display",
        group: "DISPLAY",
        label: "WINDOW MODE",
        help: "FULLSCREEN: BORDERLESS, AT THE DESKTOP'S SIZE",
        class: Class::Preference,
        widget: Widget::Choice(C_WINDOW_MODE),
        faithful: Lit::Str("window"),
        ..Spec::NEW
    },
    // read by main.rs (`App::apply_window`), in windowed mode; --size overrides it
    Spec {
        path: "display.window_size",
        domain: "display",
        group: "DISPLAY",
        label: "WINDOW SIZE",
        help: "THE WINDOW'S SIZE WHEN NOT FULLSCREEN",
        class: Class::Preference,
        widget: Widget::Choice(C_WINDOW_SIZE),
        faithful: Lit::Str("1280x800"),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::sound_settings`: the mixer's tracks)
    Spec {
        path: "sound.music_volume",
        domain: "sound",
        group: "SOUND",
        label: "MUSIC VOLUME",
        help: "THE TITLE TUNE",
        class: Class::Preference,
        widget: Widget::Choice(C_MUSIC_VOLUME),
        faithful: Lit::Int(80),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::sound_settings`: the mixer's tracks)
    Spec {
        path: "sound.effects_volume",
        domain: "sound",
        group: "SOUND",
        label: "EFFECTS VOLUME",
        help: "EVERYTHING THAT HAPPENS IN THE WORLD",
        class: Class::Preference,
        widget: Widget::Choice(C_EFFECTS_VOLUME),
        faithful: Lit::Int(80),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::sound_settings`: `World::footsteps`); retail's F
    // key (party.md, Keys), here a setting since F eats
    Spec {
        path: "sound.footsteps",
        domain: "sound",
        group: "SOUND",
        label: "FOOTSTEPS",
        help: "THE LEADER'S STEPS (RETAIL'S F KEY)",
        class: Class::Preference,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(true),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::scales` → `Panels::scale`, the sheets, the pointer)
    Spec {
        path: "interface.player_panel_scale",
        domain: "interface",
        group: "INTERFACE",
        label: "PLAYER PANEL SCALE",
        help: "PANELS AND SHEETS: SCREEN PX PER RETAIL PX",
        class: Class::Preference,
        widget: Widget::Choice(C_PLAYER_PANEL_SCALE),
        faithful: Lit::Null,
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::scales` → `Hud::set_scale`, the game menu)
    Spec {
        path: "interface.plaque_scale",
        domain: "interface",
        group: "INTERFACE",
        label: "MENU AND PLAQUE SCALE",
        help: "SCREEN PIXELS PER RETAIL PIXEL: MENUS, PLAQUES",
        class: Class::Preference,
        widget: Widget::Choice(C_PLAQUE_SCALE),
        faithful: Lit::Null,
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::cursor_cell`); design.md, Walking through walls
    Spec {
        path: "interface.cursor_cell",
        domain: "interface",
        group: "INTERFACE",
        label: "CELL UNDER CURSOR",
        help: "OUTLINE THE CELL A CLICK WALKS TO",
        class: Class::Preference,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::update`: `Camera::tick_alpha`); deviations.md D-V14
    Spec {
        path: "enhancements.smooth_motion",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "SMOOTH MOVEMENT",
        help: "DRAW CHARACTERS BETWEEN THEIR TICK STEPS",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::update`: `Camera::residual`); deviations.md D-L8
    Spec {
        path: "enhancements.darkness",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "DARKNESS",
        help: "PITCH BLACK: NOTHING SHOWS WHERE NO LIGHT IS",
        class: Class::Enhancement,
        widget: Widget::Choice(C_DARKNESS),
        faithful: Lit::Str("retail"),
        ..Spec::NEW
    },
    // read by main.rs (`App::planned_click`, the implied part on the leader's figure);
    // deviations.md D-C11
    Spec {
        path: "enhancements.context_actions",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "ACTION CONTEXT AWARENESS",
        help: "A PLAIN CLICK DOES WHAT FITS WHAT IS UNDER IT",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::planned_click`); deviations.md D-C21
    Spec {
        path: "enhancements.item_cursor",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "ITEMS AS CURSOR",
        help: "AN ITEM PICKED UP IN A SHEET ACTS IN THE WORLD",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::planned_click`); deviations.md D-C22
    Spec {
        path: "enhancements.walk_to_drop",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "WALK TO DROP",
        help: "WALK TO WHERE AN ITEM IS PUT DOWN",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::sound_settings`: `World::pathfinding`); deviations.md
    // D-C3
    Spec {
        path: "enhancements.pathfinding",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "PATHFINDING",
        help: "WALKS FIND THEIR WAY AROUND OBSTACLES",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::apply_settings`: the rules' `items.give_reach`);
    // deviations.md D-C16
    Spec {
        path: "enhancements.give_reach",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "ITEM PASSING REACH",
        help: "HOW FAR APART MEMBERS CAN PASS ITEMS",
        class: Class::Enhancement,
        widget: Widget::Choice(C_GIVE_REACH),
        faithful: Lit::Int(1),
        ..Spec::NEW
    },
    // read every frame by main.rs (`Sheets::compact`); design.md, Inventory: takes, storage
    // and spells
    Spec {
        path: "enhancements.chest_storage",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "CHEST STORAGE",
        help: "COMPACT SHEET: CHESTS, BOOKS, PURSE, KEYRING",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::sound_settings`, into `World::fixed_ring`); design.md, Fixed
    // inventory order
    Spec {
        path: "enhancements.fixed_inventory",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "FIXED INVENTORY ORDER",
        help: "THE PACK NEVER SHIFTS ITS ITEMS",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::tactical`); design.md, Tactical action
    Spec {
        path: "enhancements.tactical_action",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "TACTICAL ACTION",
        help: "PLAN ORDERS, THEN LAUNCH THEM AT ONCE",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::sound_settings`, into `World::douse_light`); D-C40
    Spec {
        path: "enhancements.douse_light",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "DOUSE LIGHT",
        help: "HELD LEFT ARM PAUSES A MEMBER'S LIGHT",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (into `Camera::danger`); design.md, Playtest round two, 5
    Spec {
        path: "enhancements.danger_signs",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "DANGER SIGNS",
        help: "RIMS ON DEADLY MONSTERS: RED FIRE, AMBER MELEE",
        class: Class::Enhancement,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::route_line`); design.md, Pathfinding
    Spec {
        path: "debug.route_preview",
        domain: "debug",
        group: "DEBUG",
        label: "ROUTE PREVIEW",
        help: "SHOW THE WAY A CLICK WOULD WALK",
        class: Class::Debug,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read every frame by main.rs (`App::tick_hz`): a multiple of the game's retail rate
    // (the rules' `ticks_per_second`: Shadowlands 16.7, Shadoworlds 23.3; party.md, Time);
    // fractions, as Shadoworlds' font has no full stop
    Spec {
        path: "enhancements.tick_rate",
        domain: "enhancements",
        group: "ENHANCEMENTS",
        label: "TICK RATE",
        help: "THE GAME'S SPEED, AS A MULTIPLE OF RETAIL'S",
        class: Class::Enhancement,
        widget: Widget::Choice(C_TICK_RATE),
        faithful: Lit::Float(1.0),
        ..Spec::NEW
    },
    // read every frame by main.rs (`Camera::show_hidden`: drawn and picked); the editor's H
    Spec {
        path: "debug.show_hidden",
        domain: "debug",
        group: "DEBUG",
        label: "SHOW HIDDEN",
        help: "DRAW AND INSPECT HIDDEN OBJECTS, TINTED",
        class: Class::Debug,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
    // read by main.rs (`App::sound_settings`, into `World::balance`): food's countdown
    // (`World::metabolism`)
    Spec {
        path: "balancing.food_rate",
        domain: "balancing",
        group: "BALANCING",
        label: "FOOD",
        help: "FOOD LOST BY EVERY MEMBER",
        class: Class::Cheat,
        widget: Widget::Choice(C_FOOD_RATE),
        faithful: Lit::Int(600),
        ..Spec::NEW
    },
    // as FOOD: water's countdown (Shadoworlds' water never drains)
    Spec {
        path: "balancing.water_rate",
        domain: "balancing",
        group: "BALANCING",
        label: "WATER",
        help: "WATER LOST BY EVERY MEMBER",
        class: Class::Cheat,
        widget: Widget::Choice(C_WATER_RATE),
        faithful: Lit::Int(500),
        ..Spec::NEW
    },
    // read by main.rs (`App::sound_settings`, into `World::balance`): torches' fuel, the
    // LIGHT spell's hold in step
    Spec {
        path: "balancing.light_rate",
        domain: "balancing",
        group: "BALANCING",
        label: "LIGHT",
        help: "TORCH FUEL BURNT; THE LIGHT SPELL IN STEP",
        class: Class::Cheat,
        widget: Widget::Choice(C_LIGHT_RATE),
        faithful: Lit::Int(92),
        ..Spec::NEW
    },
    // read by menu.rs (`Menu::advanced`): the options page shows the advanced pages
    // (`Group::advanced`); switched there, on no page of its own
    Spec {
        path: "menu.advanced",
        domain: "menu",
        group: "",
        label: "ADVANCED",
        help: "SHOW ENHANCEMENTS, BALANCING AND DEBUG",
        class: Class::Preference,
        widget: Widget::toggle(["", ""]),
        faithful: Lit::Bool(false),
        ..Spec::NEW
    },
];

/// The settings as the file holds them: one section per menu page (`SPECS`' paths).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub display: Display,
    pub sound: Sound,
    pub interface: Interface,
    pub enhancements: Enhancements,
    pub debug: DebugConfig,
    pub balancing: Balancing,
    pub menu: MenuConfig,
    /// The key bindings (`bindings.rs`): `controls.keymap.<action>`.
    pub controls: Controls,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub window_mode: String,
    pub window_size: String,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            window_mode: "window".into(),
            window_size: "1280x800".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub music_volume: u32,
    pub effects_volume: u32,
    pub footsteps: bool,
}

impl Default for Sound {
    fn default() -> Self {
        Sound {
            music_volume: 80,
            effects_volume: 80,
            footsteps: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub player_panel_scale: Option<u32>,
    pub plaque_scale: Option<u32>,
    /// CELL UNDER CURSOR: the faint outline of the cell a walk click goes to, wherever the
    /// pointer is on the world; off: only when the click goes through a wall.
    pub cursor_cell: bool,
}

impl Default for Interface {
    fn default() -> Self {
        Interface {
            player_panel_scale: None,
            plaque_scale: None,
            cursor_cell: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enhancements {
    pub smooth_motion: bool,
    pub darkness: String,
    pub context_actions: bool,
    pub item_cursor: bool,
    pub walk_to_drop: bool,
    pub pathfinding: bool,
    pub give_reach: u32,
    pub chest_storage: bool,
    pub fixed_inventory: bool,
    pub tactical_action: bool,
    pub douse_light: bool,
    pub danger_signs: bool,
    pub tick_rate: f64,
}

impl Default for Enhancements {
    fn default() -> Self {
        Enhancements {
            smooth_motion: true,
            darkness: "retail".into(),
            context_actions: true,
            item_cursor: true,
            walk_to_drop: true,
            pathfinding: true,
            give_reach: 3,
            chest_storage: true,
            fixed_inventory: true,
            tactical_action: true,
            douse_light: true,
            danger_signs: true,
            tick_rate: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugConfig {
    pub route_preview: bool,
    pub show_hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Balancing {
    pub food_rate: Option<u32>,
    pub water_rate: Option<u32>,
    pub light_rate: Option<u32>,
}

impl Default for Balancing {
    fn default() -> Self {
        Balancing {
            food_rate: Some(600),
            water_rate: Some(500),
            light_rate: Some(92),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuConfig {
    pub advanced: bool,
}

/// The defaults file's schema stamp: bump it whenever an option is added, renamed, retyped
/// or its default changes, so a stale `lighterlands.json.defaults` is rewritten.
pub const DEFAULTS_VERSION: u64 = 1;

/// The menu's pages hidden until its ADVANCED switch is on (`Group::advanced`).
pub const REGISTRY: Registry = Registry {
    specs: &SPECS,
    advanced: &["ENHANCEMENTS", "BALANCING", "DEBUG"],
};

/// The key bindings' place in the config.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Controls {
    pub keymap: Bindings,
}

impl Id {
    /// Every setting, in `SPECS`' order.
    pub const ALL: [Id; SPECS.len()] = ALL_IDS;

    /// Its row in `SPECS`.
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }

    /// Its selections as the menu shows them, in order: a switch's OFF and ON, a choice's
    /// labels; on an enhancement or a balancing knob, retail's selection marked `(RETAIL)`
    /// (the settings crate's `faithful_index`).
    pub fn texts(self) -> Vec<String> {
        let spec = self.spec();
        let retail = matches!(spec.class, Class::Enhancement | Class::Cheat)
            .then(|| common_game_settings::menu::faithful_index(spec))
            .flatten();
        spec.labels()
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let l = l.to_uppercase();
                if Some(k) == retail {
                    format!("{l} (RETAIL)")
                } else {
                    l
                }
            })
            .collect()
    }

    /// Its choices' values, for a choice row (a switch has none).
    fn choices(self) -> &'static [Choice] {
        match self.spec().widget {
            Widget::Choice(c) => c,
            _ => &[],
        }
    }

    /// How many selections it has.
    pub fn len(self) -> usize {
        self.spec().labels().len()
    }

    /// Its page.
    pub fn group(self) -> Group {
        let g = self.spec().group;
        Group::ALL
            .into_iter()
            .find(|p| p.title() == g)
            .unwrap_or(Group::Menu)
    }

    /// The setting at config path `path`, or whose path ends with `.name` (`darkness`).
    pub fn by_key(key: &str) -> Option<Id> {
        let k = SPECS.iter().position(|s| s.path == key).or_else(|| {
            let tail = format!(".{key}");
            let mut found = SPECS
                .iter()
                .enumerate()
                .filter(|(_, s)| s.path.ends_with(&tail));
            match (found.next(), found.next()) {
                (Some((k, _)), None) => Some(k),
                _ => None,
            }
        })?;
        Some(ALL_IDS[k])
    }
}

/// Every `Id`, in order.
pub const ALL_IDS: [Id; SPECS.len()] = [
    Id::WindowMode,
    Id::WindowSize,
    Id::MusicVolume,
    Id::EffectsVolume,
    Id::Footsteps,
    Id::PanelScale,
    Id::PlaqueScale,
    Id::CursorCell,
    Id::SmoothMotion,
    Id::Darkness,
    Id::ContextActions,
    Id::ItemCursor,
    Id::WalkToDrop,
    Id::Pathfinding,
    Id::GiveReach,
    Id::ChestStorage,
    Id::FixedInventory,
    Id::TacticalAction,
    Id::DouseLight,
    Id::DangerSigns,
    Id::RoutePreview,
    Id::TickRate,
    Id::ShowHidden,
    Id::FoodRate,
    Id::WaterRate,
    Id::LightRate,
    Id::Advanced,
];

/// The settings: the config, and the options changed since the last save (written one by
/// one, so the file holds only what the player set).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub cfg: Config,
    /// `cfg` as a value tree, for the table's reads (kept in step with `cfg`).
    value: Value,
    /// Config paths changed since the last save.
    dirty: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings::from_config(Config::default())
    }
}

/// A balancing value as the sim's rate: a number of ticks, or never (`null`: OFF).
fn rate(ticks: Option<u32>) -> ll_sim::Rate {
    ticks.map_or(ll_sim::Rate::Never, ll_sim::Rate::Every)
}

impl Settings {
    pub fn from_config(cfg: Config) -> Settings {
        let value = snapshot(&cfg);
        Settings {
            cfg,
            value,
            dirty: Vec::new(),
        }
    }

    /// The key bindings.
    pub fn keys(&self) -> &Bindings {
        &self.cfg.controls.keymap
    }

    /// The key bindings, to change for this run (the session's settings); the file's copy
    /// takes them with `set_keys`, which marks what to save.
    pub fn keys_mut(&mut self) -> &mut Bindings {
        &mut self.cfg.controls.keymap
    }

    /// Replace the key bindings; each action that changed is saved next time.
    pub fn set_keys(&mut self, keys: Bindings) {
        let layout = Keys::LAYOUT;
        for a in layout.listed() {
            if self.cfg.controls.keymap.inner().get(a.id) != keys.inner().get(a.id) {
                self.dirty.push(layout.path_of(a.id));
            }
        }
        self.cfg.controls.keymap = keys;
        self.value = snapshot(&self.cfg);
    }

    /// Setting `id`'s choice (an index into `Id::choices`; 0 for a value none of them is).
    pub fn get(&self, id: Id) -> usize {
        id.spec().index(&self.value).unwrap_or(0)
    }

    /// Change the config through its value tree; on success the option at `path` is saved
    /// next time.
    fn change(
        &mut self,
        path: &'static str,
        f: impl FnOnce(&mut Value) -> Result<(), String>,
    ) -> Result<(), String> {
        edit(&mut self.cfg, f)?;
        self.value = snapshot(&self.cfg);
        if !self.dirty.iter().any(|d| d == path) {
            self.dirty.push(path.to_string());
        }
        Ok(())
    }

    /// Set setting `id` to choice `k` (kept within its choices).
    pub fn set(&mut self, id: Id, k: usize) {
        let n = id.len();
        let spec = id.spec();
        let _ = self.change(spec.path, |v| spec.set_index(v, k.min(n - 1)));
    }

    /// Step setting `id` `by` choices, wrapping around.
    pub fn cycle(&mut self, id: Id, by: i32) {
        let n = id.len() as i32;
        let k = (self.get(id) as i32 + by).rem_euclid(n);
        self.set(id, k as usize);
    }

    /// Set setting `key` (its config path, or its bare name: `darkness`) from text `raw`:
    /// a value as the file writes it (`pitch`, `3`, `true`), `on`/`off` for a switch,
    /// `auto`/`off` for an option that has those, or a choice's label (any case).
    pub fn set_text(&mut self, key: &str, raw: &str) -> Result<(), String> {
        let id = Id::by_key(key).ok_or_else(|| format!("no setting {key:?}"))?;
        let spec = id.spec();
        if matches!(spec.widget, Widget::Toggle { .. }) {
            // on/off, true/false, any case: the crate's
            return self
                .change(spec.path, |v| spec.set_text(v, raw))
                .map_err(|e| format!("{key} = {raw:?}: {e}"));
        }
        // a choice takes one of its own values or labels only (`auto`/`off` for the empty
        // one), never a free value
        let k = id
            .choices()
            .iter()
            .position(|c| {
                let v = c.value.to_value();
                registry::plain(&v).eq_ignore_ascii_case(raw)
                    || c.label.eq_ignore_ascii_case(raw)
                    || (v.is_null() && matches!(raw.to_ascii_lowercase().as_str(), "auto" | "off"))
            })
            .ok_or_else(|| {
                let all: Vec<String> = (id.choices().iter())
                    .map(|c| registry::plain(&c.value.to_value()))
                    .collect();
                format!("{key} = {raw:?}: not one of {}", all.join(", "))
            })?;
        self.change(spec.path, |v| spec.set_index(v, k))
    }

    pub fn fullscreen(&self) -> bool {
        self.cfg.display.window_mode == "fullscreen"
    }

    pub fn window_size(&self) -> (u32, u32) {
        let s = &self.cfg.display.window_size;
        s.split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .unwrap_or(WINDOW_SIZES[1])
    }

    /// The player panel scale chosen (None: Auto).
    pub fn panel_scale(&self) -> Option<u32> {
        self.cfg.interface.player_panel_scale
    }

    /// The plaque scale chosen (None: Auto).
    pub fn plaque_scale(&self) -> Option<u32> {
        self.cfg.interface.plaque_scale
    }

    /// A volume setting as a gain, 0..=1.
    pub fn volume(&self, id: Id) -> f32 {
        let v = match id {
            Id::MusicVolume => self.cfg.sound.music_volume,
            _ => self.cfg.sound.effects_volume,
        };
        v.min(100) as f32 / 100.0
    }

    pub fn footsteps(&self) -> bool {
        self.cfg.sound.footsteps
    }

    /// CELL UNDER CURSOR: outline the cell a walk click goes to wherever the pointer is on
    /// the world (else only through a wall).
    pub fn cursor_cell(&self) -> bool {
        self.cfg.interface.cursor_cell
    }

    /// ACTION CONTEXT AWARENESS: a click with no body part selected acts by what is under
    /// it (D-C11).
    pub fn context_actions(&self) -> bool {
        self.cfg.enhancements.context_actions
    }

    /// ITEMS AS CURSOR: an item on the cursor acts in the world (D-C21).
    pub fn item_cursor(&self) -> bool {
        self.cfg.enhancements.item_cursor
    }

    /// WALK TO DROP: putting an item down walks to the point (D-C22).
    pub fn walk_to_drop(&self) -> bool {
        self.cfg.enhancements.walk_to_drop
    }

    /// PATHFINDING: the party's walks find their way (D-C3).
    pub fn pathfinding(&self) -> bool {
        self.cfg.enhancements.pathfinding
    }

    /// SHOW HIDDEN (DEBUG): hidden and never-drawn objects (invisible plates, hidden
    /// teleporters, secret passages) drawn tinted and pickable, so INSPECT reaches them.
    pub fn show_hidden(&self) -> bool {
        self.cfg.debug.show_hidden
    }

    /// TICK RATE: the multiple of the game's retail tick rate the game runs at.
    pub fn tick_scale(&self) -> f32 {
        self.cfg.enhancements.tick_rate as f32
    }

    /// CHEST STORAGE: the compact inventory sheet, every chest and book carried open on it.
    pub fn compact_sheets(&self) -> bool {
        self.cfg.enhancements.chest_storage
    }

    /// FIXED INVENTORY ORDER: the pack never shifts (`World::fixed_ring`).
    pub fn fixed_inventory(&self) -> bool {
        self.cfg.enhancements.fixed_inventory
    }

    /// TACTICAL ACTION: its key opens the plan (`tactics`).
    pub fn tactical_action(&self) -> bool {
        self.cfg.enhancements.tactical_action
    }

    /// DANGER SIGNS: dangerous monsters wear rims (`Camera::danger`).
    pub fn danger_signs(&self) -> bool {
        self.cfg.enhancements.danger_signs
    }

    /// DOUSE LIGHT: the held light button puts out a member's own lights
    /// (`World::douse_light`).
    pub fn douse_light(&self) -> bool {
        self.cfg.enhancements.douse_light
    }

    /// The BALANCING knobs, for `World::balance`.
    pub fn balance(&self) -> ll_sim::Balance {
        let b = &self.cfg.balancing;
        ll_sim::Balance {
            food: rate(b.food_rate),
            water: rate(b.water_rate),
            light: rate(b.light_rate),
        }
    }

    /// ADVANCED: the options page shows the advanced pages.
    pub fn advanced(&self) -> bool {
        self.cfg.menu.advanced
    }

    /// ROUTE PREVIEW (debug): the way a walk would take, under the pointer.
    pub fn route_preview(&self) -> bool {
        self.cfg.debug.route_preview
    }

    /// ITEM PASSING REACH in position units, both ways (D-C16): 1 to 5 cells.
    pub fn give_reach(&self) -> i32 {
        self.cfg.enhancements.give_reach.clamp(1, 5) as i32 * ll_sim::CELL
    }

    pub fn smooth_motion(&self) -> bool {
        self.cfg.enhancements.smooth_motion
    }

    /// The least light floors and walls of game `game` get in the lit view
    /// (`Camera::residual`): its retail dark cells (`ll_render::residual_light`: faint in
    /// Shadowlands, dim colours in Shadoworlds), or nothing (pitch black).
    pub fn residual_light(&self, game: ll_sim::Game) -> f32 {
        if self.cfg.enhancements.darkness == "pitch" {
            0.0
        } else {
            ll_render::residual_light(game)
        }
    }

    /// The config files at `path` (`lighterlands.json`, the defaults beside it).
    fn file(path: &Path) -> ConfigFile {
        ConfigFile {
            path: path.to_path_buf(),
            version: DEFAULTS_VERSION,
            readme: "The default settings, written by Lighterlands and rewritten when they \
                     change. Don't edit this file: the options menu writes your choices to \
                     lighterlands.json beside it (same structure, only what you set)."
                .into(),
            app: "Lighterlands".into(),
        }
    }

    /// The settings in `path` over the defaults (the defaults file written or refreshed
    /// beside it), or the defaults alone when it is missing or unreadable (said on stderr).
    pub fn load(path: &Path) -> Settings {
        match Settings::file(path).load::<Config>(false) {
            Ok(cfg) => Settings::from_config(cfg),
            Err(e) => {
                eprintln!("{e}; using the default settings");
                Settings::default()
            }
        }
    }

    /// Write the options changed since the last save into `path`, one key each (every
    /// other key in the file stays as it was); a failure is said on stderr, the game goes
    /// on.
    pub fn save(&mut self, path: &Path) {
        let file = Settings::file(path);
        for p in std::mem::take(&mut self.dirty) {
            if let Err(e) = file.persist(&self.cfg, &p) {
                eprintln!("{e}; the settings are not saved");
            }
        }
    }
}

/// The settings file: `lighterlands.json` in the game folder (`LL_CONFIG_DIR` moves it).
pub fn config_path() -> PathBuf {
    ll_import::pipeline::PATHS.config_file()
}

/// The window-size steps of the Auto player panel scale: (width, height, scale); below the
/// first, `PANEL_BASE`. The user's call (2026-12-07): 4X at 1920×1080 (240 of 1080 rows,
/// 22 %), a notch up from the first rule; the other steps keep about that share.
pub const PANEL_STEPS: [(u32, u32, u32); 4] = [
    (1280, 720, 3),
    (1920, 1080, 4),
    (2560, 1440, 5),
    (3840, 2160, 8),
];
const PANEL_BASE: u32 = 2;

/// The window-size steps of the Auto plaque scale, in screen pixels per retail pixel. With
/// retail's small font (5×5 glyphs advancing 6; 2026-12-07) each step is a third above the
/// 8×8 font's (2X, 3X, 4X, 6X), so a character takes the same width as before (4X at
/// 1920×1080: 24 pixels) and its letters, 5 rows against the 8×8 font's 4–5 row lower case,
/// are 20 pixels tall where they were 12–15.
pub const PLAQUE_STEPS: [(u32, u32, u32); 4] = [
    (1280, 720, 3),
    (1920, 1080, 4),
    (2560, 1440, 5),
    (3840, 2160, 8),
];
const PLAQUE_BASE: u32 = 2;

/// The largest step of `steps` whose width and height the window reaches, else `base`.
fn step((w, h): (u32, u32), steps: &[(u32, u32, u32)], base: u32) -> u32 {
    steps
        .iter()
        .filter(|&&(sw, sh, _)| w >= sw && h >= sh)
        .map(|&(_, _, s)| s)
        .max()
        .unwrap_or(base)
}

/// Window pixels kept between the panels and the window's edge (`player_panel::MARGIN`).
const EDGE: u32 = crate::player_panel::MARGIN as u32;

/// The Auto player panel scale (screen pixels per retail pixel) for a window of `w`×`h`:
/// the largest step of `PANEL_STEPS` whose width and height the window reaches (else 2),
/// stepped down while the panels' bounding box in the corners, `span` retail pixels
/// (`player_panel::Art::span`; (0, 0) without panel art), doesn't fit inside the margins.
pub fn auto_panel_scale((w, h): (u32, u32), span: (u32, u32)) -> u32 {
    let mut p = step((w, h), &PANEL_STEPS, PANEL_BASE);
    let fits = |p: u32| p * span.0 + 2 * EDGE <= w && p * span.1 + 2 * EDGE <= h;
    while p > 1 && !fits(p) {
        p -= 1;
    }
    p
}

/// The Auto plaque scale for a window of `w`×`h`: the largest step of `PLAQUE_STEPS` the
/// window reaches on both sides, else 2.
pub fn auto_plaque_scale(size: (u32, u32)) -> u32 {
    step(size, &PLAQUE_STEPS, PLAQUE_BASE)
}

/// The scales in effect: the player panel's (per retail pixel; the inventory sheets' too,
/// one scale for both) and the plaques'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scales {
    pub panel: u32,
    pub plaque: u32,
    /// What Auto would choose, for the menu's "AUTO (3X)".
    pub auto_panel: u32,
    pub auto_plaque: u32,
}

impl Scales {
    /// The scales for a window of `size`: `span` the panels' bounding box
    /// (`auto_panel_scale`), `sheet_fit` the largest scale at which an inventory sheet fits
    /// its quarter of the window (`sheets::fit`). Auto for the player panel is the smaller
    /// of the two, so a panel and the sheet that replaces it share one scale (user,
    /// 2026-12-09); a chosen scale holds for both whatever the fit.
    pub fn of(s: &Settings, size: (u32, u32), span: (u32, u32), sheet_fit: u32) -> Scales {
        let auto_panel = auto_panel_scale(size, span).min(sheet_fit).max(1);
        let auto_plaque = auto_plaque_scale(size);
        Scales {
            panel: s.panel_scale().unwrap_or(auto_panel),
            plaque: s.plaque_scale().unwrap_or(auto_plaque),
            auto_panel,
            auto_plaque,
        }
    }
}

#[cfg(test)]
mod tests {

    /// ITEM PASSING REACH (D-C16): 1 to 5 cells, 3 by default, set from text.
    #[test]
    fn give_reach_in_cells() {
        let mut s = Settings::default();
        assert_eq!(s.give_reach(), 3 * ll_sim::CELL);
        s.set_text("give_reach", "1").unwrap();
        assert_eq!(s.give_reach(), ll_sim::CELL, "retail");
        s.set_text("enhancements.give_reach", "5").unwrap();
        assert_eq!(s.give_reach(), 5 * ll_sim::CELL);
        assert!(s.set_text("give_reach", "6").is_err());
    }

    use super::*;

    /// Shadowlands' panels' bounding box in the corners (x 0–304, y 16–200).
    const SPAN: (u32, u32) = (304, 184);

    /// The user's rule (2026-12-07): below 1280×720 2X, from it 3X, from 1920×1080 4X,
    /// then 5X at 2560×1440 and 8X at 3840×2160, both sides counted.
    #[test]
    fn auto_panel_steps() {
        let a = |w, h| auto_panel_scale((w, h), SPAN);
        assert_eq!(a(1024, 600), 2);
        assert_eq!(a(1279, 720), 2, "one pixel short of the width");
        assert_eq!(a(1280, 719), 2, "one pixel short of the height");
        assert_eq!(a(1280, 720), 3);
        assert_eq!(a(1280, 800), 3);
        assert_eq!(a(1366, 768), 3);
        assert_eq!(a(1919, 1080), 3);
        assert_eq!(a(1920, 1080), 4);
        assert_eq!(a(2560, 1440), 5);
        assert_eq!(a(3840, 2159), 5);
        assert_eq!(a(3840, 2160), 8);
        assert_eq!(a(7680, 4320), 8, "no step past 8X");
        // an ultrawide or a tall window: the smaller side decides
        assert_eq!(a(3440, 1440), 5);
        assert_eq!(a(1080, 1920), 2);
        // still subtler than retail's (60 of 200 rows, 30 %): at most a quarter
        for (w, h) in [
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            assert!(a(w, h) * 60 * 100 <= h * 25, "{w}x{h}");
        }
    }

    /// Auto steps down until the four panels' row fits across (and the corners down).
    #[test]
    fn auto_panel_fits() {
        // a span wider than 4X allows at 1920
        assert_eq!(auto_panel_scale((1920, 1080), (500, 100)), 3);
        assert_eq!(
            auto_panel_scale((1920, 1080), (5000, 100)),
            1,
            "never below 1"
        );
        assert_eq!(
            auto_panel_scale((1920, 1080), (100, 400)),
            2,
            "the height too"
        );
        assert_eq!(auto_panel_scale((1920, 1080), (0, 0)), 4, "no panel art");
    }

    #[test]
    fn auto_plaque_steps() {
        let a = |w, h| auto_plaque_scale((w, h));
        assert_eq!(a(1024, 600), 2);
        assert_eq!(a(1279, 720), 2);
        assert_eq!(a(1280, 719), 2);
        assert_eq!(a(1280, 720), 3);
        assert_eq!(a(1280, 800), 3);
        assert_eq!(a(1366, 768), 3);
        assert_eq!(a(1919, 1080), 3);
        assert_eq!(a(1920, 1079), 3);
        assert_eq!(a(1920, 1080), 4);
        assert_eq!(a(2560, 1440), 5);
        assert_eq!(a(3840, 2159), 5);
        assert_eq!(a(3840, 2160), 8);
        assert_eq!(a(7680, 4320), 8, "no step past 8X");
        assert_eq!(a(2560, 1080), 4, "the smaller side decides");
    }

    /// A choice overrides Auto; the menu's Auto shows what it chose.
    #[test]
    fn scales_follow_the_settings() {
        let mut s = Settings::default();
        let sc = Scales::of(&s, (1920, 1080), SPAN, 8);
        assert_eq!((sc.panel, sc.plaque), (4, 4));
        // a sheet that fits only at 3X caps Auto (the panel and sheet share it)
        let sc = Scales::of(&s, (1920, 1080), SPAN, 3);
        assert_eq!((sc.panel, sc.auto_panel, sc.plaque), (3, 3, 4));
        s.set(Id::PanelScale, 1);
        s.set(Id::PlaqueScale, 2);
        let sc = Scales::of(&s, (1920, 1080), SPAN, 3);
        assert_eq!((sc.panel, sc.plaque, sc.auto_panel), (1, 2, 3));
        assert_eq!(sc.auto_plaque, 4);
        // a chosen scale holds even past the sheet's fit
        s.set(Id::PanelScale, 8);
        assert_eq!(Scales::of(&s, (1280, 720), SPAN, 2).panel, 8);
    }

    #[test]
    fn defaults() {
        let s = Settings::default();
        assert!(!s.fullscreen());
        assert_eq!(s.window_size(), (1280, 800));
        assert_eq!(s.panel_scale(), None);
        assert_eq!(s.plaque_scale(), None);
        assert!(s.smooth_motion());
        assert_eq!(
            s.residual_light(ll_sim::Game::Shadowlands),
            ll_render::RESIDUAL_LIGHT,
            "retail darkness"
        );
        assert_eq!(s.get(Id::MusicVolume), 8, "80");
        assert_eq!(s.volume(Id::MusicVolume), 0.8);
        // the table is in `Id` order, and fits the menu
        for (k, id) in Id::ALL.into_iter().enumerate() {
            assert_eq!(id as usize, k);
            let spec = id.spec();
            assert!(id.len() >= 2, "{}", spec.path);
            assert!(
                !spec.help.is_empty() && spec.help.len() <= 48,
                "{}",
                spec.path
            );
            assert_eq!(Id::by_key(spec.path), Some(id));
        }
    }

    /// The table against `Config`: every path an option, every choice readable back, every
    /// field of `Config` in the table (but the key bindings, which are their own map).
    #[test]
    fn table_matches_the_config() {
        assert_eq!(REGISTRY.check::<Config>(&["controls"]), Ok(()));
        crate::bindings::LAYOUT.check().unwrap();
    }

    /// The menu's texts: a switch is OFF/ON, and on an enhancement or balancing knob retail's
    /// selection carries `(RETAIL)` (from `faithful`, not baked into the labels).
    #[test]
    fn menu_texts_mark_retail() {
        let t = |id: Id| id.texts();
        assert_eq!(t(Id::SmoothMotion), ["OFF (RETAIL)", "ON"]);
        assert_eq!(t(Id::Footsteps), ["OFF", "ON"], "a preference: no mark");
        assert_eq!(t(Id::RoutePreview), ["OFF", "ON"], "a debug aid: no mark");
        assert_eq!(t(Id::Darkness), ["FAINT (RETAIL)", "PITCH BLACK"]);
        assert_eq!(t(Id::GiveReach)[0], "1 CELL (RETAIL)");
        assert_eq!(t(Id::TickRate)[2], "1 X (RETAIL)");
        assert_eq!(t(Id::FoodRate)[3], "1 PER 600 TICKS (RETAIL)");
        assert_eq!(t(Id::WindowSize)[1], "1280X800");
        // a switch's index: 0 off, 1 on
        let mut s = Settings::default();
        assert_eq!(s.get(Id::Pathfinding), 1);
        s.cycle(Id::Pathfinding, 1);
        assert!(!s.pathfinding());
    }

    /// For one run: a path or a bare name; the file's value, on/off, auto or the menu text.
    #[test]
    fn set_text_forms() {
        let mut s = Settings::default();
        s.set_text("darkness", "pitch").unwrap();
        assert_eq!(s.residual_light(ll_sim::Game::Shadoworlds), 0.0);
        s.set_text("chest_storage", "off").unwrap();
        assert!(!s.compact_sheets());
        s.set_text("player_panel_scale", "3").unwrap();
        assert_eq!(s.panel_scale(), Some(3));
        s.set_text("interface.player_panel_scale", "auto").unwrap();
        assert_eq!(s.panel_scale(), None);
        s.set_text("food_rate", "off").unwrap();
        assert_eq!(s.balance().food, ll_sim::Rate::Never);
        s.set_text("tick_rate", "1/2 x").unwrap();
        s.set_text("smooth_motion", "OFF").unwrap();
        assert!(!s.smooth_motion());
        assert_eq!(s.tick_scale(), 0.5);
        s.set_text("window_size", "1920x1080").unwrap();
        assert_eq!(s.window_size(), (1920, 1080));
        assert!(s.set_text("window_size", "999x999").is_err());
        assert!(s.set_text("flux_capacitor", "1").is_err());
        assert!(
            s.set_text("scale", "2").is_err(),
            "a bare name must name one option"
        );
    }

    /// A missing file is the defaults (and writes the defaults file beside it); a save
    /// writes only the options changed, each read back; a choice equal to the default
    /// stays written (absent or set); junk is the defaults.
    #[test]
    fn load_and_save() {
        let dir = std::env::temp_dir().join(format!("ll-settings-{}", std::process::id()));
        let path = dir.join("sub/lighterlands.json");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(dir.join("sub/lighterlands.json.defaults").is_file());
        let mut s = Settings::default();
        s.cycle(Id::PlaqueScale, -1);
        assert_eq!(s.plaque_scale(), Some(8), "wraps around");
        s.set(Id::MusicVolume, 8); // the default, chosen
        // the session's bindings changed in the menu, handed to the file's copy
        let mut session = s.clone();
        session.keys_mut().bind(
            crate::bindings::Action::Torch,
            0,
            Some(ll_render::winit::keyboard::KeyCode::KeyL),
        );
        s.set_keys(session.keys().clone());
        s.save(&path);
        let file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            file,
            serde_json::json!({
                "interface": { "plaque_scale": 8 },
                "sound": { "music_volume": 80 },
                "controls": { "keymap": { "torch": ["KeyL"] } }
            }),
            "only what was set"
        );
        assert_eq!(Settings::load(&path), s);
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x13]).unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "binary junk");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The repository's `lighterlands.json.defaults` (the option reference beside a source
    /// checkout's game folder) is generated output that is also committed: it must match
    /// the code. Rewrite it with `cargo test -p lighterlands -- --ignored
    /// regenerate_tracked_defaults` in the same change as the option (and bump
    /// `DEFAULTS_VERSION`).
    #[test]
    fn tracked_defaults_are_current() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lighterlands.json.defaults");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return; // not in a checkout
        };
        let tracked: serde_json::Value = serde_json::from_str(&text).unwrap();
        let want: serde_json::Value =
            serde_json::from_str(&Settings::file(&path.with_extension("")).baseline::<Config>())
                .unwrap();
        assert_eq!(
            tracked, want,
            "lighterlands.json.defaults is stale: regenerate it"
        );
    }

    #[test]
    #[ignore = "rewrites the committed defaults file; run explicitly"]
    fn regenerate_tracked_defaults() {
        let json = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lighterlands.json");
        let _ = std::fs::remove_file(json.with_extension("json.defaults"));
        Settings::file(&json).ensure_defaults::<Config>().unwrap();
    }
}
