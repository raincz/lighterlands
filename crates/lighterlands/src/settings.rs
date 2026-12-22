//! The player's settings: the options of the game menu (`menu.rs`), kept between runs in a
//! small text file in the platform's config directory (`settings.toml`: `key = value`
//! lines, a subset of TOML), and the scale rules the interface settings resolve with.
//!
//! A setting is one entry of `SETTINGS`: its id, file key, menu label, page, choices (file
//! value and menu text), default and help line; its doc comment says where it is read. A
//! new option, an improvement over retail included, is one entry there plus the code that
//! reads it.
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

use crate::bindings::{ACTIONS, Bindings};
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
        matches!(self, Group::Enhancements | Group::Balancing | Group::Debug)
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

/// Keys of settings that no longer exist, skipped silently in an old file (rewritten
/// without them at the next save): `portrait_layout`, the panels' layout, gone with the
/// bottom row (the corners are the only layout since 2026-12-09; deviations.md D-C12).
const RETIRED: [&str; 1] = ["portrait_layout"];

/// The settings, by name. The order is `SETTINGS`'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    WindowMode,
    WindowSize,
    MusicVolume,
    EffectsVolume,
    Footsteps,
    PanelScale,
    PlaqueScale,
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

/// One setting: how it is stored, shown and offered.
pub struct Setting {
    pub id: Id,
    /// The key in the settings file.
    pub key: &'static str,
    /// The label in the menu.
    pub label: &'static str,
    pub group: Group,
    /// The choices: the value in the file, the text in the menu.
    pub choices: &'static [(&'static str, &'static str)],
    /// The default choice (index into `choices`).
    pub default: usize,
    /// One line of help, shown while the setting is selected.
    pub help: &'static str,
    /// Stored and shown, but nothing uses it yet (drawn greyed).
    pub inert: bool,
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

/// FOOD, WATER and LIGHT: one point lost every N game ticks (awake; asleep in retail's
/// ratio), retail's marked, OFF last (never: a troubleshooting aid). Both games share these
/// periods (Shadoworlds inherits them; its water never drains).
const FOOD: &[(&str, &str)] = &[
    ("150", "1 PER 150 TICKS"),
    ("300", "1 PER 300 TICKS"),
    ("450", "1 PER 450 TICKS"),
    ("600", "1 PER 600 TICKS (RETAIL)"),
    ("900", "1 PER 900 TICKS"),
    ("1200", "1 PER 1200 TICKS"),
    ("1800", "1 PER 1800 TICKS"),
    ("2400", "1 PER 2400 TICKS"),
    ("off", "OFF"),
];
const WATER: &[(&str, &str)] = &[
    ("125", "1 PER 125 TICKS"),
    ("250", "1 PER 250 TICKS"),
    ("375", "1 PER 375 TICKS"),
    ("500", "1 PER 500 TICKS (RETAIL)"),
    ("750", "1 PER 750 TICKS"),
    ("1000", "1 PER 1000 TICKS"),
    ("1500", "1 PER 1500 TICKS"),
    ("2000", "1 PER 2000 TICKS"),
    ("off", "OFF"),
];
const LIGHT: &[(&str, &str)] = &[
    ("23", "1 PER 23 TICKS"),
    ("46", "1 PER 46 TICKS"),
    ("69", "1 PER 69 TICKS"),
    ("92", "1 PER 92 TICKS (RETAIL)"),
    ("138", "1 PER 138 TICKS"),
    ("184", "1 PER 184 TICKS"),
    ("276", "1 PER 276 TICKS"),
    ("368", "1 PER 368 TICKS"),
    ("off", "OFF"),
];

/// A balancing choice's file value as the sim's rate: a number of ticks, or `off`.
fn rate(value: &str) -> ll_sim::Rate {
    value
        .parse()
        .map_or(ll_sim::Rate::Never, ll_sim::Rate::Every)
}

const VOLUMES: &[(&str, &str)] = &[
    ("0", "0"),
    ("10", "10"),
    ("20", "20"),
    ("30", "30"),
    ("40", "40"),
    ("50", "50"),
    ("60", "60"),
    ("70", "70"),
    ("80", "80"),
    ("90", "90"),
    ("100", "100"),
];

/// Every setting, in menu order within its page.
pub const SETTINGS: [Setting; 26] = [
    // read by main.rs (`App::apply_window`): at start and when changed
    Setting {
        id: Id::WindowMode,
        key: "window_mode",
        label: "WINDOW MODE",
        group: Group::Display,
        choices: &[("window", "WINDOW"), ("fullscreen", "FULLSCREEN")],
        default: 0,
        help: "FULLSCREEN: BORDERLESS, AT THE DESKTOP'S SIZE",
        inert: false,
    },
    // read by main.rs (`App::apply_window`), in windowed mode; --size overrides it
    Setting {
        id: Id::WindowSize,
        key: "window_size",
        label: "WINDOW SIZE",
        group: Group::Display,
        choices: &[
            ("1280x720", "1280X720"),
            ("1280x800", "1280X800"),
            ("1600x900", "1600X900"),
            ("1920x1080", "1920X1080"),
            ("2560x1440", "2560X1440"),
        ],
        default: 1,
        help: "THE WINDOW'S SIZE WHEN NOT FULLSCREEN",
        inert: false,
    },
    // read every frame by main.rs (`App::sound_settings`: the mixer's tracks)
    Setting {
        id: Id::MusicVolume,
        key: "music_volume",
        label: "MUSIC VOLUME",
        group: Group::Sound,
        choices: VOLUMES,
        default: 8,
        help: "THE TITLE TUNE",
        inert: false,
    },
    // read every frame by main.rs (`App::sound_settings`: the mixer's tracks)
    Setting {
        id: Id::EffectsVolume,
        key: "effects_volume",
        label: "EFFECTS VOLUME",
        group: Group::Sound,
        choices: VOLUMES,
        default: 8,
        help: "EVERYTHING THAT HAPPENS IN THE WORLD",
        inert: false,
    },
    // read every frame by main.rs (`App::sound_settings`: `World::footsteps`); retail's F
    // key (party.md, Keys), here a setting since F eats
    Setting {
        id: Id::Footsteps,
        key: "footsteps",
        label: "FOOTSTEPS",
        group: Group::Sound,
        choices: &[("on", "ON"), ("off", "OFF")],
        default: 0,
        help: "THE LEADER'S STEPS (RETAIL'S F KEY)",
        inert: false,
    },
    // read every frame by main.rs (`App::scales` → `Panels::scale`, the sheets, the pointer)
    Setting {
        id: Id::PanelScale,
        key: "player_panel_scale",
        label: "PLAYER PANEL SCALE",
        group: Group::Interface,
        choices: &[
            ("auto", "AUTO"),
            ("1", "1X"),
            ("2", "2X"),
            ("3", "3X"),
            ("4", "4X"),
            ("5", "5X"),
            ("6", "6X"),
            ("7", "7X"),
            ("8", "8X"),
        ],
        default: 0,
        help: "PANELS AND SHEETS: SCREEN PX PER RETAIL PX",
        inert: false,
    },
    // read every frame by main.rs (`App::scales` → `Hud::set_scale`, the game menu)
    Setting {
        id: Id::PlaqueScale,
        key: "plaque_scale",
        label: "MENU AND PLAQUE SCALE",
        group: Group::Interface,
        choices: &[
            ("auto", "AUTO"),
            ("1", "1X"),
            ("2", "2X"),
            ("3", "3X"),
            ("4", "4X"),
            ("5", "5X"),
            ("6", "6X"),
            ("7", "7X"),
            ("8", "8X"),
        ],
        default: 0,
        help: "SCREEN PIXELS PER RETAIL PIXEL: MENUS, PLAQUES",
        inert: false,
    },
    // read every frame by main.rs (`App::update`: `Camera::tick_alpha`); deviations.md D-V14
    Setting {
        id: Id::SmoothMotion,
        key: "smooth_motion",
        label: "SMOOTH MOVEMENT",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "DRAW CHARACTERS BETWEEN THEIR TICK STEPS",
        inert: false,
    },
    // read every frame by main.rs (`App::update`: `Camera::residual`); deviations.md D-L8
    Setting {
        id: Id::Darkness,
        key: "darkness",
        label: "DARKNESS",
        group: Group::Enhancements,
        choices: &[("retail", "RETAIL"), ("pitch", "PITCH BLACK")],
        default: 0,
        help: "PITCH BLACK: NOTHING SHOWS WHERE NO LIGHT IS",
        inert: false,
    },
    // read by main.rs (`App::planned_click`, the implied part on the leader's figure);
    // deviations.md D-C11
    Setting {
        id: Id::ContextActions,
        key: "context_actions",
        label: "ACTION CONTEXT AWARENESS",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "A PLAIN CLICK DOES WHAT FITS WHAT IS UNDER IT",
        inert: false,
    },
    // read by main.rs (`App::planned_click`); deviations.md D-C21
    Setting {
        id: Id::ItemCursor,
        key: "item_cursor",
        label: "ITEMS AS CURSOR",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "AN ITEM PICKED UP IN A SHEET ACTS IN THE WORLD",
        inert: false,
    },
    // read by main.rs (`App::planned_click`); deviations.md D-C22
    Setting {
        id: Id::WalkToDrop,
        key: "walk_to_drop",
        label: "WALK TO DROP",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "WALK TO WHERE AN ITEM IS PUT DOWN",
        inert: false,
    },
    // read every frame by main.rs (`App::sound_settings`: `World::pathfinding`); deviations.md
    // D-C3
    Setting {
        id: Id::Pathfinding,
        key: "pathfinding",
        label: "PATHFINDING",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "WALKS FIND THEIR WAY AROUND OBSTACLES",
        inert: false,
    },
    // read every frame by main.rs (`App::apply_settings`: the rules' `items.give_reach`);
    // deviations.md D-C16
    Setting {
        id: Id::GiveReach,
        key: "give_reach",
        label: "ITEM PASSING REACH",
        group: Group::Enhancements,
        choices: &[
            ("1", "1 CELL (RETAIL)"),
            ("2", "2 CELLS"),
            ("3", "3 CELLS"),
            ("4", "4 CELLS"),
            ("5", "5 CELLS"),
        ],
        default: 2,
        help: "HOW FAR APART MEMBERS CAN PASS ITEMS",
        inert: false,
    },
    // read every frame by main.rs (`Sheets::compact`); design.md, Inventory: takes, storage
    // and spells
    Setting {
        id: Id::ChestStorage,
        key: "chest_storage",
        label: "CHEST STORAGE",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "COMPACT SHEET: CHESTS, BOOKS, PURSE, KEYRING",
        inert: false,
    },
    // read by main.rs (`App::sound_settings`, into `World::fixed_ring`); design.md, Fixed
    // inventory order
    Setting {
        id: Id::FixedInventory,
        key: "fixed_inventory",
        label: "FIXED INVENTORY ORDER",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "THE PACK NEVER SHIFTS ITS ITEMS",
        inert: false,
    },
    // read by main.rs (`App::tactical`); design.md, Tactical action
    Setting {
        id: Id::TacticalAction,
        key: "tactical_action",
        label: "TACTICAL ACTION",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "PLAN ORDERS, THEN LAUNCH THEM AT ONCE",
        inert: false,
    },
    // read by main.rs (`App::sound_settings`, into `World::douse_light`); D-C40
    Setting {
        id: Id::DouseLight,
        key: "douse_light",
        label: "DOUSE LIGHT",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "HELD LEFT ARM PAUSES A MEMBER'S LIGHT",
        inert: false,
    },
    // read by main.rs (into `Camera::danger`); design.md, Playtest round two, 5
    Setting {
        id: Id::DangerSigns,
        key: "danger_signs",
        label: "DANGER SIGNS",
        group: Group::Enhancements,
        choices: &[("on", "ON"), ("off", "OFF (RETAIL)")],
        default: 0,
        help: "RIMS ON DEADLY MONSTERS: RED FIRE, AMBER MELEE",
        inert: false,
    },
    // read by main.rs (`App::route_line`); design.md, Pathfinding
    Setting {
        id: Id::RoutePreview,
        key: "route_preview",
        label: "ROUTE PREVIEW",
        group: Group::Debug,
        choices: &[("off", "OFF"), ("on", "ON")],
        default: 0,
        help: "SHOW THE WAY A CLICK WOULD WALK",
        inert: false,
    },
    // read every frame by main.rs (`App::tick_hz`): a multiple of the game's retail rate
    // (the rules' `ticks_per_second`: Shadowlands 16.7, Shadoworlds 23.3; party.md, Time);
    // fractions, as Shadoworlds' font has no full stop
    Setting {
        id: Id::TickRate,
        key: "tick_rate",
        label: "TICK RATE",
        group: Group::Enhancements,
        choices: &[
            ("0.5", "1/2 X"),
            ("0.75", "3/4 X"),
            ("1", "1 X (RETAIL)"),
            ("1.25", "5/4 X"),
            ("1.5", "3/2 X"),
            ("2", "2 X"),
            ("3", "3 X"),
        ],
        default: 2,
        help: "THE GAME'S SPEED, AS A MULTIPLE OF RETAIL'S",
        inert: false,
    },
    // read every frame by main.rs (`Camera::show_hidden`: drawn and picked); the editor's H
    Setting {
        id: Id::ShowHidden,
        key: "show_hidden",
        label: "SHOW HIDDEN",
        group: Group::Debug,
        choices: &[("off", "OFF"), ("on", "ON")],
        default: 0,
        help: "DRAW AND INSPECT HIDDEN OBJECTS, TINTED",
        inert: false,
    },
    // read by main.rs (`App::sound_settings`, into `World::balance`): food's countdown
    // (`World::metabolism`)
    Setting {
        id: Id::FoodRate,
        key: "food_rate",
        label: "FOOD",
        group: Group::Balancing,
        choices: FOOD,
        default: 3,
        help: "FOOD LOST BY EVERY MEMBER",
        inert: false,
    },
    // as FOOD: water's countdown (Shadoworlds' water never drains)
    Setting {
        id: Id::WaterRate,
        key: "water_rate",
        label: "WATER",
        group: Group::Balancing,
        choices: WATER,
        default: 3,
        help: "WATER LOST BY EVERY MEMBER",
        inert: false,
    },
    // read by main.rs (`App::sound_settings`, into `World::balance`): torches' fuel, the
    // LIGHT spell's hold in step
    Setting {
        id: Id::LightRate,
        key: "light_rate",
        label: "LIGHT",
        group: Group::Balancing,
        choices: LIGHT,
        default: 3,
        help: "TORCH FUEL BURNT; THE LIGHT SPELL IN STEP",
        inert: false,
    },
    // read by menu.rs (`Menu::advanced`): the options page shows the advanced pages
    // (`Group::advanced`); switched there, on no page of its own
    Setting {
        id: Id::Advanced,
        key: "advanced",
        label: "ADVANCED",
        group: Group::Menu,
        choices: &[("off", "OFF"), ("on", "ON")],
        default: 0,
        help: "SHOW ENHANCEMENTS, BALANCING AND DEBUG",
        inert: false,
    },
];

impl Id {
    /// Its entry in `SETTINGS`.
    pub fn setting(self) -> &'static Setting {
        &SETTINGS[self as usize]
    }

    /// The setting with file key `key`.
    pub fn by_key(key: &str) -> Option<Id> {
        SETTINGS.iter().find(|s| s.key == key).map(|s| s.id)
    }
}

/// The value of every setting (an index into its choices), and the key bindings
/// (`bindings.rs`, `key_` lines in the file).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    values: [usize; SETTINGS.len()],
    pub keys: Bindings,
}

impl Default for Settings {
    fn default() -> Self {
        let mut v = [0; SETTINGS.len()];
        for (k, s) in SETTINGS.iter().enumerate() {
            v[k] = s.default;
        }
        Settings {
            values: v,
            keys: Bindings::default(),
        }
    }
}

impl Settings {
    /// Setting `id`'s choice.
    pub fn get(&self, id: Id) -> usize {
        self.values[id as usize]
    }

    /// Set setting `id` to choice `k` (kept within its choices).
    pub fn set(&mut self, id: Id, k: usize) {
        let n = id.setting().choices.len();
        self.values[id as usize] = k.min(n - 1);
    }

    /// Step setting `id` `by` choices, wrapping around.
    pub fn cycle(&mut self, id: Id, by: i32) {
        let n = id.setting().choices.len() as i32;
        let k = (self.get(id) as i32 + by).rem_euclid(n);
        self.values[id as usize] = k as usize;
    }

    /// Set setting `key` from its file value `value`.
    pub fn set_by_key(&mut self, key: &str, value: &str) -> Result<(), String> {
        let id = Id::by_key(key).ok_or_else(|| format!("unknown setting {key:?}"))?;
        let s = id.setting();
        let k = s
            .choices
            .iter()
            .position(|(v, _)| v.eq_ignore_ascii_case(value))
            .ok_or_else(|| {
                let all: Vec<&str> = s.choices.iter().map(|c| c.0).collect();
                format!("{key} = {value:?}: not one of {}", all.join(", "))
            })?;
        self.set(id, k);
        Ok(())
    }

    pub fn fullscreen(&self) -> bool {
        self.get(Id::WindowMode) == 1
    }

    pub fn window_size(&self) -> (u32, u32) {
        WINDOW_SIZES[self.get(Id::WindowSize)]
    }

    /// The player panel scale chosen (None: Auto).
    pub fn panel_scale(&self) -> Option<u32> {
        let k = self.get(Id::PanelScale);
        (k > 0).then_some(k as u32)
    }

    /// The plaque scale chosen (None: Auto).
    pub fn plaque_scale(&self) -> Option<u32> {
        let k = self.get(Id::PlaqueScale);
        (k > 0).then_some(k as u32)
    }

    /// A volume setting as a gain, 0..=1.
    pub fn volume(&self, id: Id) -> f32 {
        self.get(id) as f32 / (VOLUMES.len() - 1) as f32
    }

    pub fn footsteps(&self) -> bool {
        self.get(Id::Footsteps) == 0
    }

    /// ACTION CONTEXT AWARENESS: a click with no body part selected acts by what is under
    /// it (D-C11).
    pub fn context_actions(&self) -> bool {
        self.get(Id::ContextActions) == 0
    }

    /// ITEMS AS CURSOR: an item on the cursor acts in the world (D-C21).
    pub fn item_cursor(&self) -> bool {
        self.get(Id::ItemCursor) == 0
    }

    /// WALK TO DROP: putting an item down walks to the point (D-C22).
    pub fn walk_to_drop(&self) -> bool {
        self.get(Id::WalkToDrop) == 0
    }

    /// PATHFINDING: the party's walks find their way (D-C3).
    pub fn pathfinding(&self) -> bool {
        self.get(Id::Pathfinding) == 0
    }

    /// SHOW HIDDEN (DEBUG): hidden and never-drawn objects (invisible plates, hidden
    /// teleporters, secret passages) drawn tinted and pickable, so INSPECT reaches them.
    pub fn show_hidden(&self) -> bool {
        self.get(Id::ShowHidden) == 1
    }

    /// TICK RATE: the multiple of the game's retail tick rate the game runs at.
    pub fn tick_scale(&self) -> f32 {
        [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0][self.get(Id::TickRate).min(6)]
    }

    /// CHEST STORAGE: the compact inventory sheet, every chest and book carried open on it.
    pub fn compact_sheets(&self) -> bool {
        self.get(Id::ChestStorage) == 0
    }

    /// ROUTE PREVIEW (debug): the way a walk would take, under the pointer.
    /// FIXED INVENTORY ORDER: the pack never shifts (`World::fixed_ring`).
    pub fn fixed_inventory(&self) -> bool {
        self.get(Id::FixedInventory) == 0
    }

    /// TACTICAL ACTION: its key opens the plan (`tactics`).
    pub fn tactical_action(&self) -> bool {
        self.get(Id::TacticalAction) == 0
    }

    /// DANGER SIGNS: dangerous monsters wear rims (`Camera::danger`).
    pub fn danger_signs(&self) -> bool {
        self.get(Id::DangerSigns) == 0
    }

    /// DOUSE LIGHT: the held light button puts out a member's own lights
    /// (`World::douse_light`).
    pub fn douse_light(&self) -> bool {
        self.get(Id::DouseLight) == 0
    }

    /// The BALANCING knobs, for `World::balance`.
    pub fn balance(&self) -> ll_sim::Balance {
        let value = |id: Id| id.setting().choices[self.get(id)].0;
        ll_sim::Balance {
            food: rate(value(Id::FoodRate)),
            water: rate(value(Id::WaterRate)),
            light: rate(value(Id::LightRate)),
        }
    }

    /// ADVANCED: the options page shows the advanced pages.
    pub fn advanced(&self) -> bool {
        self.get(Id::Advanced) == 1
    }

    pub fn route_preview(&self) -> bool {
        self.get(Id::RoutePreview) == 1
    }

    /// ITEM PASSING REACH in position units, both ways (D-C16): 1 to 5 cells.
    pub fn give_reach(&self) -> i32 {
        (self.get(Id::GiveReach) as i32 + 1) * ll_sim::CELL
    }

    pub fn smooth_motion(&self) -> bool {
        self.get(Id::SmoothMotion) == 0
    }

    /// The least light floors and walls of game `game` get in the lit view
    /// (`Camera::residual`): its retail dark cells (`ll_render::residual_light`: faint in
    /// Shadowlands, dim colours in Shadoworlds), or nothing (pitch black).
    pub fn residual_light(&self, game: ll_sim::Game) -> f32 {
        if self.get(Id::Darkness) == 1 {
            0.0
        } else {
            ll_render::residual_light(game)
        }
    }

    /// Read `key = value` lines (`#` comments, values bare or in double quotes). A line that
    /// can't be read is skipped with a warning; what it set keeps its default.
    pub fn parse(text: &str) -> (Settings, Vec<String>) {
        let mut s = Settings::default();
        let mut warnings = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                warnings.push(format!("line {}: not `key = value`", n + 1));
                continue;
            };
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v);
            let k = k.trim();
            if RETIRED.contains(&k) {
                continue;
            }
            let done = match k.strip_prefix("key_") {
                Some(action) => s.keys.set_by_key(action, v),
                None => s.set_by_key(k, v),
            };
            if let Err(e) = done {
                warnings.push(format!("line {}: {e}", n + 1));
            }
        }
        (s, warnings)
    }

    /// The file's text: every setting, numbers bare, the rest quoted.
    pub fn serialize(&self) -> String {
        let mut out = String::from(
            "# Lighterlands settings, written by the game's options menu.\n\
             # Unknown keys and values are ignored (the default is kept).\n",
        );
        for s in &SETTINGS {
            let v = s.choices[self.get(s.id)].0;
            if v.parse::<u32>().is_ok() {
                out += &format!("{} = {v}\n", s.key);
            } else {
                out += &format!("{} = \"{v}\"\n", s.key);
            }
        }
        out += "# Key bindings: up to two of winit's key names each (\"\" for none).\n";
        for b in ACTIONS.iter().filter(|b| !b.locked) {
            out += &format!("key_{} = \"{}\"\n", b.key, self.keys.value(b.action));
        }
        out
    }

    /// The settings in `path`, or the defaults when it is missing or unreadable (said on
    /// stderr, as is every line skipped).
    pub fn load(path: &Path) -> Settings {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let (s, warnings) = Settings::parse(&text);
                for w in warnings {
                    eprintln!("{}: {w}; using the default", path.display());
                }
                s
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(e) => {
                eprintln!("{}: {e}; using the default settings", path.display());
                Settings::default()
            }
        }
    }

    /// Write the settings to `path` (its directory made if needed); a failure is said on
    /// stderr, the game goes on.
    pub fn save(&self, path: &Path) {
        // written beside it, then renamed over it: a crash mid-write leaves the old file
        let tmp = path.with_extension("toml.tmp");
        let done = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&tmp, self.serialize()))
            .and_then(|_| std::fs::rename(&tmp, path));
        if let Err(e) = done {
            eprintln!("{}: {e}; the settings are not saved", path.display());
        }
    }
}

/// The settings file: `$XDG_CONFIG_HOME/lighterlands/settings.toml` (else `~/.config/…`) on
/// Linux and other Unixes, `~/Library/Application Support/lighterlands/settings.toml` on
/// macOS, `%APPDATA%\lighterlands\settings.toml` on Windows. None when there is no home.
pub fn config_path() -> Option<PathBuf> {
    let env = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let dir = if cfg!(windows) {
        env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))?
    };
    Some(dir.join("lighterlands").join("settings.toml"))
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

    /// ITEM PASSING REACH (D-C16): 1 to 5 cells, 3 by default, set from the file's value.
    #[test]
    fn give_reach_in_cells() {
        let mut s = Settings::default();
        assert_eq!(s.give_reach(), 3 * ll_sim::CELL);
        s.set_by_key("give_reach", "1").unwrap();
        assert_eq!(s.give_reach(), ll_sim::CELL, "retail");
        s.set_by_key("give_reach", "5").unwrap();
        assert_eq!(s.give_reach(), 5 * ll_sim::CELL);
        assert!(s.set_by_key("give_reach", "6").is_err());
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
        // the registry is in `Id` order
        for (k, st) in SETTINGS.iter().enumerate() {
            assert_eq!(st.id as usize, k, "{}", st.key);
            assert!(st.default < st.choices.len());
            assert!(!st.help.is_empty() && st.help.len() <= 48, "{}", st.key);
        }
    }

    /// Written and read back, every setting at every value comes back.
    #[test]
    fn serialize_round_trip() {
        let mut s = Settings::default();
        s.set(Id::WindowMode, 1);
        s.set(Id::WindowSize, 3);
        s.set(Id::MusicVolume, 3);
        s.set(Id::PanelScale, 4);
        s.set(Id::SmoothMotion, 1);
        s.set(Id::Darkness, 1);
        s.keys.bind(
            crate::bindings::Action::Torch,
            0,
            Some(ll_render::winit::keyboard::KeyCode::KeyL),
        );
        let text = s.serialize();
        assert!(text.contains("key_torch = \"KeyL\"\n"), "{text}");
        assert!(text.contains("key_move_up = \"KeyW ArrowUp\"\n"), "{text}");
        assert!(text.contains("music_volume = 30\n"), "{text}");
        assert!(text.contains("window_mode = \"fullscreen\"\n"), "{text}");
        assert!(text.contains("darkness = \"pitch\"\n"), "{text}");
        assert_eq!(s.residual_light(ll_sim::Game::Shadoworlds), 0.0);
        let (back, warnings) = Settings::parse(&text);
        assert_eq!(back, s);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(Settings::parse("").0, Settings::default());
    }

    /// A damaged file: each bad line is skipped with a warning, the rest is read.
    #[test]
    fn parse_tolerates_damage() {
        let text = "# hand-edited\n\
                    plaque_scale = 2   # trailing comment\n\
                    nonsense\n\
                    window_size = \"999x999\"\n\
                    flux_capacitor = 1\n\
                    player_panel_scale = AUTO\n\
                    \u{fffd}\u{fffd} = \"\n";
        let (s, w) = Settings::parse(text);
        assert_eq!(s.plaque_scale(), Some(2));
        assert_eq!(s.panel_scale(), None);
        assert_eq!(
            s.window_size(),
            (1280, 800),
            "the bad value keeps the default"
        );
        assert_eq!(w.len(), 4, "{w:?}");
        assert!(w[0].starts_with("line 3"), "{w:?}");
        // a retired key (the portrait layout, D-C12) is skipped without a warning
        let (s, w) = Settings::parse("portrait_layout = \"corners\"\nplaque_scale = 3\n");
        assert_eq!(s.plaque_scale(), Some(3));
        assert!(w.is_empty(), "{w:?}");
    }

    /// A missing file is the defaults, silently; an unreadable one too; a save makes the
    /// directory.
    #[test]
    fn load_and_save() {
        let dir = std::env::temp_dir().join(format!("ll-settings-{}", std::process::id()));
        let path = dir.join("sub/settings.toml");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&path), Settings::default());
        let mut s = Settings::default();
        s.cycle(Id::PlaqueScale, -1);
        assert_eq!(s.plaque_scale(), Some(8), "wraps around");
        s.save(&path);
        assert_eq!(Settings::load(&path), s);
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x13]).unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "binary junk");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
