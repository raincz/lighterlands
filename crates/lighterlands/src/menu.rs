//! The menus: the main menu the game starts in, and the game menu, a modal layer over
//! everything else opened by P, the pause key (main.rs; P again resumes). While the game
//! menu is open the world is paused. Their pages:
//! - **title** (the main menu, over retail's title picture; design.md, Front ends: the main
//!   menu): the game's name in large grey letters, then QUICK START | NEW PARTY side by
//!   side (the quick-start party; character creation, greyed: not yet), or for a game
//!   without a ready party a plain New game; Load game, Options, Quit; Esc
//!   asks whether to quit. Retail's boot menu numbers its options and
//!   takes only clicks on buttons 1–3 under them; ours is an ordinary menu (D-C27);
//! - **main** (the game menu): Resume, Save game, Load game, Exit to main menu (asks
//!   first: progress since the last save is lost; Esc in the game asks the same), Options;
//!   no Quit (the game is left through the main menu);
//! - **save**: a name typed into a line (letters, digits, space and a little punctuation,
//!   upper case, `saves::NAME_MAX` long; Backspace erases, Enter, a click or SAVE saves)
//!   over the list of saves, any of which can be picked to be overwritten, SAVE | BACK
//!   under it (SAVE greyed until a name is typed); an existing name asks No / Yes first;
//! - **load**: the saves of this game, newest first, each with its level and date; a save
//!   this build can't load is greyed, the help line says why. From the game menu, loading
//!   asks first (the game in play is lost);
//! - on both lists Delete asks to delete the selected save; a list longer than `LIST_ROWS`
//!   scrolls (the selection moving past its edge, the wheel, a click on its "more" lines);
//! - **game over** (after retail's "YOU HAVE FAILED IN YOUR QUEST" and a click, D-C10):
//!   Load latest save, New game, Exit to main menu, Quit;
//! - **quit**: "Quit the game?" No / Yes;
//! - **options**: one entry per settings page (`settings::Group`), each a list of settings
//!   (`settings::SETTINGS`) shown as `LABEL  < VALUE >`, and the controls page;
//! - **controls**: the key bindings (`bindings.rs`), each action with its two keys, then
//!   greyed what can't be rebound (the game menu's key, Esc, Enter, the mouse); a scrolled
//!   list as the saves'. Left / right choose a key, Enter or a click waits for the key to
//!   put there (Esc cancels; a key bound elsewhere swaps with it), Delete clears it; Reset
//!   to defaults (beside Back) brings every key back.
//!
//! Two choices that belong together are one line of two buttons side by side
//! (`Row::Buttons`; left / right choose, a click takes the half under the pointer): a
//! question's No and Yes, No on the left and chosen first; the controls page's Reset to
//! defaults and Back; the save page's Save (greyed until a name is typed) and Back; the
//! main menu's two new games, Quick start and Create party (greyed: not yet).
//!
//! Drawn as a plaque menu in retail's stone look (`ui::Style::Menu`, `ui::Look::Stone`: the
//! beige plaque of retail's title and pause menus; the selected line inverted, inert lines
//! greyed). Mouse: hovering selects, a click activates (on a setting a click on `<` steps
//! back, anywhere else forward), the wheel scrolls a list. Keys: up / down select, left /
//! right step a setting, Enter activates, Esc goes back a page (from the game menu's main
//! page: resumes).
//!
//! `Menu` is the pure state machine (pages, selection, the listed saves, the name typed,
//! what an input does); `MenuLayer` draws it with `Overlay`s (the plaque; on the title page
//! the title picture behind it and the large name on it; the caret of the name typed) and
//! maps the pointer to its lines. Files are the caller's (`saves.rs`): it gives the listing
//! (`Menu::set_saves`) and acts on the outcomes.

use crate::bindings::{self, ACTIONS, Action as KeyAction, Bindings, FIXED, KEYS};
use crate::saves::{self, Listed, NAME_MAX};
use crate::settings::{Group, Id, SETTINGS, Scales, Settings};
use anyhow::Result;
use ll_render::Gpu;
use ll_render::ui::{self, Anchor, Backdrop, Canvas, Font, Overlay};
use ll_render::winit::keyboard::KeyCode;
use std::path::Path;

/// A menu page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// The main menu, over the title picture.
    Title,
    /// The game menu's first page.
    Main,
    ConfirmQuit,
    Options,
    Group(Group),
    /// The key bindings.
    Controls,
    /// A name typed, over the saves to overwrite.
    Save,
    /// The saves to load.
    Load,
    ConfirmOverwrite,
    ConfirmLoad,
    ConfirmDelete,
    /// Exit to the main menu?
    ConfirmExit,
    /// After the game over's message.
    GameOver,
}

impl Page {
    /// For `--menu`: main, quit, options, display, sound, interface, controls,
    /// enhancements, balancing, debug, save, load, exit, gameover.
    pub fn parse(s: &str) -> Option<Page> {
        Some(match s {
            "main" => Page::Main,
            "quit" => Page::ConfirmQuit,
            "options" => Page::Options,
            "display" => Page::Group(Group::Display),
            "sound" => Page::Group(Group::Sound),
            "interface" => Page::Group(Group::Interface),
            "controls" => Page::Controls,
            "enhancements" => Page::Group(Group::Enhancements),
            "balancing" => Page::Group(Group::Balancing),
            "debug" => Page::Group(Group::Debug),
            "save" => Page::Save,
            "load" => Page::Load,
            "exit" => Page::ConfirmExit,
            "gameover" => Page::GameOver,
            _ => return None,
        })
    }

    /// Does the page show a scrolled list (the saves, the controls)?
    fn lists(self) -> bool {
        matches!(self, Page::Save | Page::Load | Page::Controls)
    }

    /// The list's lines shown at once.
    fn list_rows(self) -> usize {
        if self == Page::Controls {
            CONTROL_ROWS
        } else {
            LIST_ROWS
        }
    }
}

/// What an entry does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Resume,
    NewGame,
    /// Go to a page.
    Open(Page),
    /// Leave the game (after the confirmation).
    Quit,
    /// Back a page.
    Back,
    /// Yes, overwrite: save under the name typed.
    SaveConfirmed,
    /// Yes, load the save asked about.
    LoadConfirmed,
    /// Yes, delete the save asked about.
    DeleteConfirmed,
    /// To the main menu (the game in play is dropped).
    MainMenu,
    /// Load the newest save that can be loaded.
    LoadLatest,
    /// Every key binding back to its default.
    ResetKeys,
    /// Save under the name typed (as Enter on it).
    SaveTyped,
    /// Switch ADVANCED (the options page's corner).
    ToggleAdvanced,
}

/// A line of the controls page's list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    /// An action that can be rebound.
    Bind(KeyAction),
    /// An action shown with its keys, not rebound (`bindings::Binding::locked`).
    Locked(KeyAction),
    /// A fixed control (its index in `bindings::FIXED`).
    Fixed(usize),
}

impl Control {
    /// The controls page's list: the actions to rebind, then what can't be.
    pub fn all() -> Vec<Control> {
        let free = ACTIONS
            .iter()
            .filter(|b| !b.locked)
            .map(|b| Control::Bind(b.action));
        let locked = ACTIONS
            .iter()
            .filter(|b| b.locked)
            .map(|b| Control::Locked(b.action));
        free.chain(locked)
            .chain((0..FIXED.len()).map(Control::Fixed))
            .collect()
    }

    fn label(self) -> &'static str {
        match self {
            Control::Bind(a) | Control::Locked(a) => a.binding().label,
            Control::Fixed(i) => FIXED[i].0,
        }
    }

    fn help(self) -> &'static str {
        match self {
            Control::Bind(a) | Control::Locked(a) => a.binding().help,
            Control::Fixed(i) => FIXED[i].2,
        }
    }
}

/// The controls page's columns: the labels' width and a key's (the widest label a key
/// can have; a fixed control's keys run across both columns).
fn control_widths() -> (usize, usize) {
    let label = Control::all()
        .iter()
        .map(|c| c.label().len())
        .max()
        .unwrap_or(0);
    let key = KEYS.iter().map(|k| k.2.len()).max().unwrap_or(0);
    (label, key)
}

/// The text column where a controls line's second key starts (its `<` or space).
fn second_key_column() -> usize {
    let (lw, kw) = control_widths();
    lw + 2 + (kw + 2) + 2
}

/// One line of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    /// The page's title, a rule under it.
    Title(&'static str),
    /// An entry; a disabled one is greyed and can't be selected.
    Entry {
        label: &'static str,
        action: Action,
        enabled: bool,
        help: &'static str,
    },
    /// A setting, stepped through its choices.
    Setting(Id),
    /// Two buttons side by side (`ui::Split`): the menu's `slot` says which is chosen.
    Buttons(Button, Button),
    /// A greyed note.
    Note(&'static str),
    /// An empty line.
    Gap,
    /// A line of the room the game's name takes over the main menu (`BANNER_ROWS` of them;
    /// `MenuLayer` draws the name).
    Banner,
    /// The save name being typed.
    Name,
    /// A listed save (its index in the listing).
    Save(usize),
    /// A line of the controls (its index in `Control::all`).
    Control(usize),
    /// The save a question is about, greyed.
    Subject,
    /// Whether the list goes on above (true) or below: a greyed line, empty when it doesn't.
    More(bool),
}

impl Row {
    fn selectable(self) -> bool {
        matches!(
            self,
            Row::Entry { enabled: true, .. }
                | Row::Buttons(..)
                | Row::Setting(_)
                | Row::Name
                | Row::Save(_)
                | Row::Control(_)
        )
    }

    /// A scrolled list's item: its index in the list.
    fn item(self) -> Option<usize> {
        match self {
            Row::Save(i) | Row::Control(i) => Some(i),
            _ => None,
        }
    }
}

/// One of a `Row::Buttons`' two buttons. A disabled one is greyed: it can be chosen (its
/// help says why it is greyed) but does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Button {
    pub label: &'static str,
    pub action: Action,
    pub help: &'static str,
    pub enabled: bool,
}

/// A button that works.
const fn button(label: &'static str, action: Action, help: &'static str) -> Button {
    Button {
        label,
        action,
        help,
        enabled: true,
    }
}

/// A question's answers: No (back, `no` its help) and Yes (`yes`, its help).
fn no_yes(no: &'static str, yes: Action, yes_help: &'static str) -> Row {
    Row::Buttons(button("NO", Action::Back, no), button("YES", yes, yes_help))
}

/// Lines the game's name takes at the top of the main menu: the name in letters twice the
/// font's size over the first two, the third the gap to the entries.
pub const BANNER_ROWS: usize = 3;

/// Saves shown at once in a list; a longer one scrolls.
pub const LIST_ROWS: usize = 10;

/// Controls shown at once on the controls page (it fits a 720-row window at the plaque's
/// Auto 3X).
pub const CONTROL_ROWS: usize = 14;

fn entry(label: &'static str, action: Action, help: &'static str) -> Row {
    Row::Entry {
        label,
        action,
        enabled: true,
        help,
    }
}

fn entry_if(enabled: bool, label: &'static str, action: Action, help: &'static str) -> Row {
    Row::Entry {
        label,
        action,
        enabled,
        help,
    }
}

const LOST: &str = "PROGRESS SINCE THE LAST SAVE IS LOST";

/// What an input did, for the caller to act on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    None,
    /// The menu closed: the game goes on.
    Closed,
    /// Quit was confirmed.
    Quit,
    /// A setting changed (already in the settings).
    Changed(Id),
    /// Start a new game.
    NewGame,
    /// Save the game under this name (the menu is back on its first page).
    Save(String),
    /// Load the listed save with this index.
    Load(usize),
    /// Delete the listed save with this index (the menu is back on the list).
    Delete(usize),
    /// Leave the game for the main menu.
    MainMenu,
    /// The key bindings changed (already in the settings).
    KeysChanged,
}

/// A key the menu takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    /// Backspace: erases a character of the name typed, elsewhere as Back.
    Erase,
    /// Delete: on a listed save, asks to delete it.
    Delete,
}

/// The menu's state: the pages open (the last shown), each with its selected line (empty:
/// closed), and what the save pages show: the saves listed, how far the list is scrolled,
/// the name typed, the save a question is about.
#[derive(Clone, Debug, Default)]
pub struct Menu {
    stack: Vec<(Page, usize)>,
    /// The game's name, over the main menu (upper case).
    pub banner: &'static str,
    /// Whether the game in play can be saved (Save game greyed otherwise).
    pub can_save: bool,
    /// The game has a ready-made party (`World::quick_start`): the main menu offers QUICK
    /// START with it beside the NEW GAME of a party of one's own; without, a plain NEW GAME.
    pub quick_start: bool,
    saves: Vec<Listed>,
    scroll: usize,
    name: String,
    /// The listed save a question is about (load, delete, overwrite).
    target: Option<usize>,
    /// Shown in place of the help line until the next key or click (a save made, an
    /// error).
    pub notice: Option<String>,
    /// The key of a controls line chosen (0, 1).
    slot: usize,
    /// Waiting for the key to bind there (`capture`).
    capturing: bool,
    /// The TACTICAL ACTION enhancement is off: its key isn't listed (the front end keeps
    /// this up to date).
    pub hide_tactical: bool,
    /// ADVANCED is on: the options page lists the advanced pages (`Group::advanced`; the
    /// front end keeps this up to date).
    pub advanced: bool,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// The page shown and its selected line.
    pub fn page(&self) -> Option<(Page, usize)> {
        self.stack.last().copied()
    }

    /// Is this the main menu (rather than the game menu)?
    pub fn in_title(&self) -> bool {
        self.stack.first().is_some_and(|&(p, _)| p == Page::Title)
    }

    /// The controls page's list (`Control::all`, less what a switched-off enhancement
    /// hides).
    fn controls(&self) -> Vec<Control> {
        let mut c = Control::all();
        if self.hide_tactical {
            c.retain(|&c| c != Control::Bind(KeyAction::Tactical));
        }
        c
    }

    /// Is the controls page waiting for a key to bind (`capture` takes the next)?
    pub fn capturing(&self) -> bool {
        self.capturing
    }

    /// Is a name being typed (the keys are text)?
    pub fn typing(&self) -> bool {
        self.page().is_some_and(|(p, _)| p == Page::Save)
    }

    /// The saves listed.
    pub fn saves(&self) -> &[Listed] {
        &self.saves
    }

    /// The listing changed (the caller read the directory): the scroll and selection kept
    /// where they still fit.
    pub fn set_saves(&mut self, saves: Vec<Listed>) {
        self.saves = saves;
        if !self.page().is_some_and(|(p, _)| p == Page::Controls) {
            self.scroll = self.scroll.min(self.max_scroll(Page::Load));
        }
        if self.target.is_some_and(|t| t >= self.saves.len()) {
            self.target = None;
        }
        if let Some((p, sel)) = self.page() {
            let rs = self.rows(p);
            if !rs.get(sel).is_some_and(|r| r.selectable()) {
                let first = rs.iter().position(|r| r.selectable()).unwrap_or(0);
                self.stack.last_mut().unwrap().1 = first;
            }
        }
    }

    /// Open the game menu on its main page.
    pub fn open(&mut self) {
        self.open_on(Page::Main, Page::Main);
    }

    /// Open the main menu.
    pub fn open_title(&mut self) {
        self.open_on(Page::Title, Page::Title);
    }

    /// Open the game menu with page `p` shown (back leads through the pages above it to the
    /// main page).
    pub fn open_at(&mut self, p: Page) {
        self.open_on(Page::Main, p);
    }

    /// Open on `root` with page `p` shown above it (back leads through the pages between).
    pub fn open_on(&mut self, root: Page, p: Page) {
        self.stack.clear();
        self.notice = None;
        self.capturing = false;
        self.push(root);
        let between = match p {
            Page::Group(_) | Page::Controls => Some(Page::Options),
            Page::ConfirmOverwrite => Some(Page::Save),
            Page::ConfirmLoad | Page::ConfirmDelete => Some(Page::Load),
            _ => None,
        };
        if let Some(b) = between {
            self.push(b);
        }
        if p != root {
            self.push(p);
        }
    }

    /// Open with only page `p`: back (or No) closes the menu (Esc in the game opens the
    /// quit question this way).
    pub fn open_alone(&mut self, p: Page) {
        self.stack.clear();
        self.notice = None;
        self.capturing = false;
        self.push(p);
    }

    pub fn close(&mut self) {
        self.stack.clear();
        self.capturing = false;
    }

    /// Show page `p`, its first selectable line selected (No on a question). A list starts
    /// at its top, the save page with no name typed.
    fn push(&mut self, p: Page) {
        if p.lists() {
            self.scroll = 0;
        }
        self.slot = 0;
        self.capturing = false;
        if p == Page::Save {
            self.name.clear();
        }
        let first = self
            .rows(p)
            .iter()
            .position(|r| r.selectable())
            .unwrap_or(0);
        self.stack.push((p, first));
    }

    /// Back a page; from the game menu's first page, close; the main menu asks whether to
    /// quit.
    fn back(&mut self) -> Outcome {
        self.capturing = false;
        if self.stack.len() == 1 && self.in_title() {
            self.push(Page::ConfirmQuit);
            return Outcome::None;
        }
        self.stack.pop();
        if self.stack.is_empty() {
            Outcome::Closed
        } else {
            Outcome::None
        }
    }

    /// The items of page `p`'s list.
    fn list_len(&self, p: Page) -> usize {
        match p {
            Page::Controls => self.controls().len(),
            _ => self.saves.len(),
        }
    }

    /// The furthest page `p`'s list scrolls.
    fn max_scroll(&self, p: Page) -> usize {
        self.list_len(p).saturating_sub(p.list_rows())
    }

    /// The control on line `sel` of page `p`.
    fn control_at(&self, p: Page, sel: usize) -> Option<Control> {
        match self.rows(p).get(sel) {
            Some(&Row::Control(i)) => self.controls().get(i).copied(),
            _ => None,
        }
    }

    /// Is a line of two buttons selected?
    fn on_buttons(&self) -> bool {
        self.page()
            .is_some_and(|(p, s)| matches!(self.rows(p).get(s), Some(Row::Buttons(..))))
    }

    /// Select line `k` with text column `col` under the pointer: on a line of two buttons,
    /// the half under it (`settings`, `sc`: for the line's layout).
    pub fn hover_at(&mut self, k: usize, col: Option<usize>, settings: &Settings, sc: &Scales) {
        if self.capturing {
            return;
        }
        self.hover(k);
        let Some((p, sel)) = self.page() else { return };
        if sel != k || !matches!(self.rows(p).get(k), Some(Row::Buttons(..))) {
            return;
        }
        let div = match self.lines(settings, sc).1 {
            ui::Style::Menu { split: Some(s), .. } => s.col,
            _ => return,
        };
        match col {
            Some(c) if c < div => self.slot = 0,
            Some(c) if c > div => self.slot = 1,
            _ => {}
        }
    }

    /// The action of the selected controls line, if it can be rebound.
    fn selected_bind(&self) -> Option<KeyAction> {
        let (p, sel) = self.page()?;
        match self.control_at(p, sel)? {
            Control::Bind(a) => Some(a),
            _ => None,
        }
    }

    /// The key pressed while waiting (`capturing`): it goes to the chosen key of the
    /// selected action (a key bound elsewhere swaps with it, said in the notice). Esc
    /// cancels; a modifier is passed over (still waiting); a key that can't be bound
    /// cancels with a notice.
    pub fn capture(&mut self, k: KeyCode, settings: &mut Settings) -> Outcome {
        if !self.capturing {
            return Outcome::None;
        }
        let modifier = matches!(
            k,
            KeyCode::ShiftLeft
                | KeyCode::ShiftRight
                | KeyCode::ControlLeft
                | KeyCode::ControlRight
                | KeyCode::AltLeft
                | KeyCode::AltRight
                | KeyCode::SuperLeft
                | KeyCode::SuperRight
        );
        if modifier {
            return Outcome::None;
        }
        self.capturing = false;
        self.notice = None;
        let Some(a) = self.selected_bind() else {
            return Outcome::None;
        };
        if k == KeyCode::Escape {
            return Outcome::None;
        }
        let Some(name) = bindings::key_label(k) else {
            self.notice = Some("THAT KEY CAN'T BE BOUND".into());
            return Outcome::None;
        };
        let owner = settings.keys.action(k);
        if let Some(b) = owner.filter(|b| b.binding().locked) {
            self.notice = Some(format!("{name} IS FOR {}", b.binding().label));
            return Outcome::None;
        }
        if !settings.keys.bind(a, self.slot, Some(k)) {
            return Outcome::None;
        }
        // the slot may have moved up (a key into an empty second slot)
        let ks = settings.keys.keys(a);
        self.slot = ks.iter().position(|&x| x == Some(k)).unwrap_or(self.slot);
        if let Some(b) = owner.filter(|&b| b != a) {
            self.notice = Some(format!("{name} TAKEN FROM {}", b.binding().label));
        }
        Outcome::KeysChanged
    }

    /// The lines of page `p`.
    pub fn rows(&self, p: Page) -> Vec<Row> {
        match p {
            Page::Title => {
                let mut r = vec![Row::Banner; BANNER_ROWS];
                if self.quick_start {
                    // the ready-made party, and one's own made by character creation (greyed:
                    // not yet), side by side
                    r.push(Row::Buttons(
                        button(
                            "QUICK START",
                            Action::NewGame,
                            "A NEW GAME WITH FOUR READY-MADE HEROES",
                        ),
                        Button {
                            enabled: false,
                            ..button("NEW PARTY", Action::NewGame, "NOT AVAILABLE YET")
                        },
                    ));
                } else {
                    r.push(entry("NEW GAME", Action::NewGame, "START A NEW GAME"));
                }
                r.extend([
                    entry(
                        "LOAD GAME",
                        Action::Open(Page::Load),
                        "CONTINUE A SAVED GAME",
                    ),
                    entry("OPTIONS", Action::Open(Page::Options), "SETTINGS"),
                    entry("QUIT", Action::Open(Page::ConfirmQuit), "LEAVE THE GAME"),
                ]);
                r
            }
            Page::Main => vec![
                Row::Title("GAME PAUSED..."),
                entry("RESUME", Action::Resume, "BACK TO THE GAME (P)"),
                entry_if(
                    self.can_save,
                    "SAVE GAME",
                    Action::Open(Page::Save),
                    "SAVE THE GAME UNDER A NAME",
                ),
                entry("LOAD GAME", Action::Open(Page::Load), "LOAD A SAVED GAME"),
                entry(
                    "EXIT TO MAIN MENU",
                    Action::Open(Page::ConfirmExit),
                    "LEAVE THIS GAME FOR THE MAIN MENU",
                ),
                entry(
                    "OPTIONS",
                    Action::Open(Page::Options),
                    "DISPLAY, SOUND, INTERFACE, CONTROLS, ...",
                ),
            ],
            Page::ConfirmQuit => vec![
                Row::Title("QUIT THE GAME?"),
                no_yes("DON'T QUIT", Action::Quit, "UNSAVED PROGRESS IS LOST"),
            ],
            Page::Options => {
                let mut r = vec![Row::Title("OPTIONS")];
                for g in Group::ALL
                    .into_iter()
                    .filter(|g| self.advanced || !g.advanced())
                {
                    r.push(entry(g.title(), Action::Open(Page::Group(g)), ""));
                    if g == Group::Interface {
                        r.push(entry(
                            "CONTROLS",
                            Action::Open(Page::Controls),
                            "SEE AND CHANGE THE KEYS",
                        ));
                    }
                }
                r.push(Row::Gap);
                // BACK, and in the corner the switch that shows the advanced pages
                r.push(Row::Buttons(
                    button("BACK", Action::Back, ""),
                    button(
                        if self.advanced {
                            "[X] ADVANCED"
                        } else {
                            "[ ] ADVANCED"
                        },
                        Action::ToggleAdvanced,
                        "SHOW ENHANCEMENTS, BALANCING AND DEBUG",
                    ),
                ));
                r
            }
            Page::Group(g) => {
                let mut r = vec![Row::Title(g.title())];
                let settings: Vec<Row> = SETTINGS
                    .iter()
                    .filter(|s| s.group == g)
                    .map(|s| Row::Setting(s.id))
                    .collect();
                if settings.is_empty() {
                    r.push(Row::Note("NOTHING HERE YET"));
                }
                r.extend(settings);
                if let Some(n) = g.note() {
                    r.push(Row::Note(n));
                }
                r.push(Row::Gap);
                r.push(entry("BACK", Action::Back, ""));
                r
            }
            Page::Controls => {
                let n = self.controls().len();
                let mut r = vec![Row::Title("CONTROLS"), Row::More(true)];
                let end = (self.scroll + CONTROL_ROWS).min(n);
                r.extend((self.scroll..end).map(Row::Control));
                r.push(Row::More(false));
                r.push(Row::Gap);
                r.push(Row::Buttons(
                    button(
                        "RESET TO DEFAULTS",
                        Action::ResetKeys,
                        "EVERY KEY BACK TO ITS DEFAULT",
                    ),
                    button("BACK", Action::Back, ""),
                ));
                r
            }
            Page::Save | Page::Load => {
                let mut r = vec![Row::Title(if p == Page::Save {
                    "SAVE GAME"
                } else {
                    "LOAD GAME"
                })];
                if p == Page::Save {
                    r.push(Row::Name);
                    r.push(Row::Gap);
                }
                let n = self.saves.len();
                if n == 0 {
                    r.push(Row::Note(if p == Page::Save {
                        "NO SAVES YET"
                    } else {
                        "NO SAVED GAMES"
                    }));
                } else {
                    let long = n > LIST_ROWS;
                    if long {
                        r.push(Row::More(true));
                    }
                    let end = (self.scroll + LIST_ROWS).min(n);
                    r.extend((self.scroll..end).map(Row::Save));
                    if long {
                        r.push(Row::More(false));
                    }
                    r.push(Row::Gap);
                    r.push(Row::Note("DEL: DELETE THE SAVE SELECTED"));
                }
                r.push(Row::Gap);
                if p == Page::Save {
                    // SAVE greyed until a name is typed
                    let named = !saves::clean_name(&self.name).is_empty();
                    r.push(Row::Buttons(
                        Button {
                            enabled: named,
                            ..button("SAVE", Action::SaveTyped, "SAVE UNDER THE NAME TYPED")
                        },
                        button("BACK", Action::Back, ""),
                    ));
                } else {
                    r.push(entry("BACK", Action::Back, ""));
                }
                r
            }
            Page::ConfirmOverwrite => vec![
                Row::Title("OVERWRITE THE SAVE?"),
                Row::Subject,
                no_yes("KEEP IT", Action::SaveConfirmed, "THE OLD SAVE IS REPLACED"),
            ],
            Page::ConfirmLoad => vec![
                Row::Title("LOAD THE SAVE?"),
                Row::Subject,
                no_yes("BACK TO THE LIST", Action::LoadConfirmed, LOST),
            ],
            Page::ConfirmDelete => vec![
                Row::Title("DELETE THE SAVE?"),
                Row::Subject,
                no_yes("KEEP IT", Action::DeleteConfirmed, "IT IS GONE FOR GOOD"),
            ],
            Page::ConfirmExit => vec![
                Row::Title("EXIT TO THE MAIN MENU?"),
                no_yes("STAY IN THE GAME", Action::MainMenu, LOST),
            ],
            Page::GameOver => vec![
                Row::Title("GAME OVER"),
                entry_if(
                    saves::latest(&self.saves).is_some(),
                    "LOAD LATEST SAVE",
                    Action::LoadLatest,
                    "",
                ),
                entry(
                    "QUICK START",
                    Action::NewGame,
                    "A NEW GAME WITH THE READY-MADE PARTY",
                ),
                entry(
                    "EXIT TO MAIN MENU",
                    Action::MainMenu,
                    "LEAVE THIS GAME FOR THE MAIN MENU",
                ),
            ],
        }
    }

    /// Select line `k` of the page shown, if it can be selected (the pointer over it).
    pub fn hover(&mut self, k: usize) {
        let Some((p, _)) = self.page() else { return };
        if self.capturing {
            return;
        }
        if self.rows(p).get(k).is_some_and(|r| r.selectable()) {
            self.stack.last_mut().unwrap().1 = k;
        }
    }

    /// Move the selection `by` selectable lines, wrapping; at a list's edge with more saves
    /// beyond it, the list scrolls instead.
    fn step(&mut self, by: i32) {
        let Some((p, sel)) = self.page() else { return };
        let rs = self.rows(p);
        if let Some(i) = rs.get(sel).and_then(|r| r.item()) {
            let next = sel.checked_add_signed(by as isize).and_then(|k| rs.get(k));
            if by > 0 && next == Some(&Row::More(false)) && i + 1 < self.list_len(p) {
                self.scroll += 1;
                return;
            }
            if by < 0 && next == Some(&Row::More(true)) && i > 0 {
                self.scroll -= 1;
                return;
            }
        }
        let n = rs.len() as i32;
        let mut k = sel as i32;
        for _ in 0..n {
            k = (k + by).rem_euclid(n);
            if rs[k as usize].selectable() {
                // another line starts on its first key or left button
                if k as usize != sel {
                    self.slot = 0;
                }
                self.stack.last_mut().unwrap().1 = k as usize;
                return;
            }
        }
    }

    /// Scroll a list `by` saves (the wheel: up is negative), the selection staying on its
    /// line.
    pub fn scroll_by(&mut self, by: i32) {
        if let Some((p, _)) = self.page()
            && p.lists()
            && !self.capturing
        {
            self.scroll = self
                .scroll
                .saturating_add_signed(by as isize)
                .min(self.max_scroll(p));
        }
    }

    /// Back to the first page (the game menu's main page).
    fn back_to_root(&mut self) {
        self.stack.truncate(1);
    }

    /// Activate the selected line; on a setting, step it `by`.
    fn activate(&mut self, settings: &mut Settings, by: i32) -> Outcome {
        let Some((p, sel)) = self.page() else {
            return Outcome::None;
        };
        match self.rows(p).get(sel) {
            Some(&Row::Setting(id)) => {
                settings.cycle(id, by);
                Outcome::Changed(id)
            }
            Some(Row::Control(_)) => {
                self.capturing = self.selected_bind().is_some();
                Outcome::None
            }
            Some(Row::Name) => self.save_typed(),
            Some(&Row::Save(i)) => {
                let s = &self.saves[i];
                match p {
                    // overwrite it (a file that isn't a save has no name to save under)
                    Page::Save if s.meta.is_some() => {
                        self.name = s.name();
                        self.target = Some(i);
                        self.push(Page::ConfirmOverwrite);
                        Outcome::None
                    }
                    Page::Load if s.loadable() => {
                        if self.in_title() {
                            Outcome::Load(i)
                        } else {
                            self.target = Some(i);
                            self.push(Page::ConfirmLoad);
                            Outcome::None
                        }
                    }
                    _ => Outcome::None,
                }
            }
            Some(&Row::Entry {
                action,
                enabled: true,
                ..
            }) => self.run(action, settings),
            Some(&Row::Buttons(left, right)) => {
                let b = if self.slot == 1 { right } else { left };
                if !b.enabled {
                    return Outcome::None;
                }
                self.run(b.action, settings)
            }
            _ => Outcome::None,
        }
    }

    /// Save under the name typed: asks first when a save has that name; nothing when it is
    /// empty.
    fn save_typed(&mut self) -> Outcome {
        let name = saves::clean_name(&self.name);
        if name.is_empty() {
            return Outcome::None;
        }
        self.name = name.clone();
        match self.saves.iter().position(|s| s.is_named(&name)) {
            Some(i) => {
                self.target = Some(i);
                self.push(Page::ConfirmOverwrite);
                Outcome::None
            }
            None => {
                self.back_to_root();
                Outcome::Save(name)
            }
        }
    }

    /// Carry out entry action `action`.
    fn run(&mut self, action: Action, settings: &mut Settings) -> Outcome {
        match action {
            Action::Resume => {
                self.close();
                Outcome::Closed
            }
            Action::NewGame => Outcome::NewGame,
            Action::Open(q) => {
                self.push(q);
                Outcome::None
            }
            Action::Quit => Outcome::Quit,
            Action::Back => self.back(),
            Action::SaveConfirmed => {
                self.back_to_root();
                Outcome::Save(self.name.clone())
            }
            Action::LoadConfirmed => {
                self.stack.pop();
                self.target.map_or(Outcome::None, Outcome::Load)
            }
            Action::DeleteConfirmed => {
                self.stack.pop();
                self.target.take().map_or(Outcome::None, Outcome::Delete)
            }
            Action::MainMenu => Outcome::MainMenu,
            Action::LoadLatest => saves::latest(&self.saves).map_or(Outcome::None, Outcome::Load),
            Action::SaveTyped => self.save_typed(),
            Action::ToggleAdvanced => {
                settings.cycle(Id::Advanced, 1);
                self.advanced = settings.advanced();
                // the pages listed change: the switch stays chosen
                if let Some((p, _)) = self.page()
                    && let Some(k) = self
                        .rows(p)
                        .iter()
                        .position(|r| matches!(r, Row::Buttons(..)))
                {
                    self.stack.last_mut().unwrap().1 = k;
                    self.slot = 1;
                }
                Outcome::Changed(Id::Advanced)
            }
            Action::ResetKeys => {
                settings.keys = Bindings::default();
                self.notice = Some("EVERY KEY IS BACK TO ITS DEFAULT".into());
                Outcome::KeysChanged
            }
        }
    }

    /// Type `text` into the save name (the characters a name takes, upper-cased, up to
    /// `NAME_MAX`); the name's line is selected.
    pub fn type_text(&mut self, text: &str) {
        if !self.typing() {
            return;
        }
        self.notice = None;
        for c in text.chars().filter_map(saves::name_char) {
            if self.name.chars().count() < NAME_MAX {
                self.name.push(c);
            }
        }
        self.select_name();
    }

    /// Select the name's line of the save page.
    fn select_name(&mut self) {
        if let Some((p, _)) = self.page()
            && let Some(k) = self.rows(p).iter().position(|&r| r == Row::Name)
        {
            self.stack.last_mut().unwrap().1 = k;
        }
    }

    /// A key.
    pub fn key(&mut self, k: Key, settings: &mut Settings) -> Outcome {
        if !self.is_open() {
            return Outcome::None;
        }
        self.notice = None;
        match k {
            Key::Up => {
                self.step(-1);
                Outcome::None
            }
            Key::Down => {
                self.step(1);
                Outcome::None
            }
            Key::Back => self.back(),
            Key::Erase if self.typing() => {
                self.name.pop();
                self.select_name();
                Outcome::None
            }
            Key::Erase => self.back(),
            Key::Delete => {
                let (p, sel) = self.page().unwrap();
                if let Some(&Row::Save(i)) = self.rows(p).get(sel) {
                    self.target = Some(i);
                    self.push(Page::ConfirmDelete);
                }
                // a controls line: its chosen key cleared
                if let Some(a) = self.selected_bind()
                    && settings.keys.bind(a, self.slot, None)
                {
                    self.slot = 0;
                    return Outcome::KeysChanged;
                }
                Outcome::None
            }
            Key::Enter => self.activate(settings, 1),
            Key::Left | Key::Right if self.selected_bind().is_some() || self.on_buttons() => {
                self.slot = usize::from(k == Key::Right);
                Outcome::None
            }
            Key::Left | Key::Right => {
                let on_setting = self
                    .page()
                    .is_some_and(|(p, s)| matches!(self.rows(p).get(s), Some(Row::Setting(_))));
                if on_setting {
                    self.activate(settings, if k == Key::Left { -1 } else { 1 })
                } else {
                    Outcome::None
                }
            }
        }
    }

    /// A click on line `k`, text column `col` (of the lines `lines` gave): it selects the
    /// line and activates it; on a setting, a click on its `<` steps back, else forward; on
    /// a list's "more" line, the list scrolls by a page.
    pub fn click(
        &mut self,
        k: usize,
        col: Option<usize>,
        settings: &mut Settings,
        sc: &Scales,
    ) -> Outcome {
        let Some((p, _)) = self.page() else {
            return Outcome::None;
        };
        self.notice = None;
        // a click while waiting for a key cancels the wait
        if self.capturing {
            self.capturing = false;
            return Outcome::None;
        }
        // two buttons: the one clicked (not the divider)
        if let Some(Row::Buttons(..)) = self.rows(p).get(k) {
            self.hover_at(k, col, settings, sc);
            let div = match self.lines(settings, sc).1 {
                ui::Style::Menu { split: Some(s), .. } => s.col,
                _ => return Outcome::None,
            };
            if col.is_none_or(|c| c == div) {
                return Outcome::None;
            }
            return self.activate(settings, 1);
        }
        // a controls line: the key clicked chosen, and waited for
        if let Some(&Row::Control(_)) = self.rows(p).get(k) {
            self.hover(k);
            self.slot = usize::from(col.is_some_and(|c| c >= second_key_column()));
            return self.activate(settings, 1);
        }
        match self.rows(p).get(k) {
            Some(&Row::More(up)) => {
                let n = LIST_ROWS as i32 - 1;
                self.scroll_by(if up { -n } else { n });
                return Outcome::None;
            }
            Some(r) if r.selectable() => {}
            _ => return Outcome::None,
        }
        self.hover(k);
        let back = self.lines(settings, sc).0.get(k).is_some_and(|l| {
            let lt = l.find('<').map(|i| l[..i].chars().count());
            lt.is_some() && lt == col
        });
        self.activate(settings, if back { -1 } else { 1 })
    }

    /// The caret of the name typed: its line, its column and whether the line is selected.
    pub fn caret(&self) -> Option<(usize, usize, bool)> {
        let (p, sel) = self.page()?;
        let k = self.rows(p).iter().position(|&r| r == Row::Name)?;
        Some((k, NAME_LABEL.len() + self.name.chars().count(), k == sel))
    }

    /// The width the save names take in a list.
    fn name_width(&self) -> usize {
        self.saves
            .iter()
            .map(|s| s.name().chars().count())
            .max()
            .unwrap_or(0)
            .max(NAME_MAX)
    }

    /// The help line row `r` of page `p` shows when selected.
    fn help_of(&self, p: Page, r: &Row) -> String {
        match *r {
            Row::Entry {
                action: Action::LoadLatest,
                ..
            } => saves::latest(&self.saves).map_or(String::new(), |i| {
                let s = &self.saves[i];
                let level = s.meta.as_ref().map_or(0, |m| m.level);
                format!("{}, LEVEL {level}, {}", s.name(), s.when)
            }),
            Row::Entry { help, .. } => help.to_string(),
            Row::Buttons(left, right) => if self.slot == 1 { right } else { left }.help.to_string(),
            Row::Setting(id) => id.setting().help.to_string(),
            Row::Name => "TYPE A NAME; ENTER SAVES".to_string(),
            Row::Control(i) => self
                .controls()
                .get(i)
                .map_or(String::new(), |c| c.help().to_string()),
            Row::Save(i) => {
                let s = &self.saves[i];
                match p {
                    Page::Save if s.meta.is_some() => "OVERWRITE IT".into(),
                    _ => s.help(),
                }
            }
            _ => String::new(),
        }
    }

    /// The page's lines and look: the title with a rule under it, the entries (settings as
    /// `LABEL  < VALUE >`, the values in one column), a rule, and the help of the selected
    /// line (or the notice). Every line is as wide as the widest the page can show, so the
    /// plaque keeps its size while the selection moves and the list scrolls.
    pub fn lines(&self, settings: &Settings, sc: &Scales) -> (Vec<String>, ui::Style) {
        let Some((p, sel)) = self.page() else {
            return (Vec::new(), ui::Style::Plaque);
        };
        let rs = self.rows(p);
        let label_w = rs
            .iter()
            .filter_map(|r| match r {
                Row::Setting(id) => Some(id.setting().label.len()),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let value_w = rs
            .iter()
            .filter_map(|r| match r {
                Row::Setting(id) => (0..id.setting().choices.len())
                    .map(|k| choice_text(*id, k, sc).len())
                    .max(),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let name_w = self.name_width();
        let mut lines = Vec::new();
        let (mut rules, mut dim) = (0u64, 0u64);
        for (k, r) in rs.iter().enumerate() {
            let line = match *r {
                Row::Title(t) => {
                    rules |= 1 << k;
                    t.to_string()
                }
                Row::Entry { label, enabled, .. } => {
                    if !enabled {
                        dim |= 1 << k;
                    }
                    label.to_string()
                }
                // laid out once the page's width is known (below)
                Row::Buttons(left, right) => " ".repeat(ui::buttons_width(left.label, right.label)),
                Row::Setting(id) => {
                    if id.setting().inert {
                        dim |= 1 << k;
                    }
                    // the brackets hug the value; the padding after them keeps the width
                    let v = choice_text(id, settings.get(id), sc);
                    let pad = value_w - v.len();
                    format!("{:<label_w$}  < {v} >{:pad$}", id.setting().label, "")
                }
                Row::Note(n) => {
                    dim |= 1 << k;
                    n.to_string()
                }
                Row::Gap | Row::Banner => String::new(),
                // room for the whole name and the caret after it
                Row::Name => format!("{NAME_LABEL}{:<w$}", self.name, w = NAME_MAX + 1),
                Row::Control(i) => {
                    let c = self.controls()[i];
                    if !matches!(c, Control::Bind(_)) {
                        dim |= 1 << k;
                    }
                    self.control_line(c, settings, k == sel)
                }
                Row::Save(i) => {
                    // greyed: what can't be loaded, or (saving) isn't a save to overwrite
                    let s = &self.saves[i];
                    if !s.loadable() && (p == Page::Load || s.meta.is_none()) {
                        dim |= 1 << k;
                    }
                    self.saves[i].line(name_w)
                }
                Row::Subject => {
                    dim |= 1 << k;
                    match p {
                        Page::ConfirmOverwrite => self.name.clone(),
                        _ => self
                            .target
                            .and_then(|t| self.saves.get(t))
                            .map_or(String::new(), Listed::name),
                    }
                }
                Row::More(up) => {
                    dim |= 1 << k;
                    let n = if up {
                        self.scroll
                    } else {
                        (self.list_len(p)).saturating_sub(self.scroll + p.list_rows())
                    };
                    match (n, up) {
                        (0, _) => String::new(),
                        (n, true) => format!("  ...{n} MORE ABOVE"),
                        (n, false) => format!("  ...{n} MORE BELOW"),
                    }
                }
            };
            lines.push(line);
        }
        // the help line, under a rule; the main menu has none (its entries say enough, and
        // it keeps the plaque small on the title picture), only a notice
        let help = match &self.notice {
            _ if self.capturing => Some("PRESS A KEY; ESC CANCELS".to_string()),
            Some(n) => Some(n.clone()),
            None if p == Page::Title => None,
            None => Some(rs.get(sel).map_or(String::new(), |r| self.help_of(p, r))),
        };
        if let Some(help) = help {
            rules |= 1 << (lines.len() - 1);
            dim |= 1 << lines.len();
            lines.push(help);
        }
        // the widest help the page can show: its rows', and every listed save's; on the
        // main menu, the game's name in its large letters
        let button_helps = (rs.iter())
            .filter(|_| p != Page::Title)
            .flat_map(|r| match r {
                Row::Buttons(l, r) => vec![l.help.len(), r.help.len()],
                _ => Vec::new(),
            });
        let helps = (rs.iter())
            .filter(|_| p != Page::Title)
            .map(|r| self.help_of(p, r).len())
            .chain(button_helps);
        let list_helps = (self.saves.iter().enumerate())
            .filter(|_| matches!(p, Page::Save | Page::Load))
            .map(|(i, _)| self.help_of(p, &Row::Save(i)).len());
        let control_helps = (self.controls().into_iter())
            .filter(|_| p == Page::Controls)
            .map(|c| c.help().len());
        let banner = if p == Page::Title {
            2 * self.banner.chars().count() + 2
        } else {
            0
        };
        let width = lines
            .iter()
            .map(|l| l.len())
            .chain(helps)
            .chain(list_helps)
            .chain(control_helps)
            .chain([banner])
            .max()
            .unwrap_or(0);
        lines[0] = format!("{:<width$}", lines[0]);
        // on the main menu the entries are centred, under its two buttons
        if p == Page::Title {
            for (k, r) in rs.iter().enumerate() {
                if let Row::Entry { label, .. } = r {
                    let pad = width.saturating_sub(label.len()) / 2;
                    lines[k] = format!("{:pad$}{label}", "");
                }
            }
        }
        // the two buttons across the whole width, the chosen one lit when the line is selected
        let mut split = None;
        for (k, r) in rs.iter().enumerate() {
            if let Row::Buttons(left, right) = r {
                let (line, col) = ui::buttons_line(left.label, right.label, width);
                lines[k] = line;
                let lit = (k == sel).then_some(self.slot == 1);
                let dim = [!left.enabled, !right.enabled];
                split = Some(ui::Split {
                    row: k,
                    col,
                    lit,
                    dim,
                });
            }
        }
        let style = ui::Style::Menu {
            selected: Some(sel),
            rules,
            dim,
            // the main menu's heading is the game's name, drawn large (`MenuLayer`)
            title: p != Page::Title,
            // retail's stone plaque, as its title and pause menus (user, 2026-12-07)
            look: ui::Look::Stone,
            split,
        };
        (lines, style)
    }
}

impl Menu {
    /// A controls line: the label, then its two keys in columns (`-`: none); on the
    /// selected line the chosen key in `< >` (`...` while waiting for one).
    fn control_line(&self, c: Control, settings: &Settings, selected: bool) -> String {
        let (lw, kw) = control_widths();
        let (texts, free): ([String; 2], bool) = match c {
            Control::Bind(a) | Control::Locked(a) => {
                let ks = settings.keys.keys(a);
                let t = |s: usize| {
                    ks[s]
                        .and_then(bindings::key_label)
                        .unwrap_or("-")
                        .to_string()
                };
                // a locked action shows only the keys it has
                let second = if ks[1].is_none() && matches!(c, Control::Locked(_)) {
                    String::new()
                } else {
                    t(1)
                };
                ([t(0), second], matches!(c, Control::Bind(_)))
            }
            Control::Fixed(i) => return format!("{:<lw$}   {}", c.label(), FIXED[i].1),
        };
        let cell = |s: usize| {
            let mut t = texts[s].clone();
            if free && selected && self.slot == s {
                if self.capturing {
                    t = "...".into();
                }
                format!("{:<w$}", format!("<{t}>"), w = kw + 2)
            } else {
                format!("{:<w$}", format!(" {t} "), w = kw + 2)
            }
        };
        format!("{:<lw$}  {}  {}", c.label(), cell(0), cell(1))
    }
}

/// The label in front of the name typed.
const NAME_LABEL: &str = "NAME: ";

/// The menu text of choice `k` of setting `id`; Auto shows what it chose ("AUTO (3X)").
fn choice_text(id: Id, k: usize, sc: &Scales) -> String {
    let text = id.setting().choices[k].1;
    let auto = match id {
        Id::PanelScale => Some(sc.auto_panel),
        Id::PlaqueScale => Some(sc.auto_plaque),
        _ => None,
    };
    match auto {
        Some(a) if k == 0 => format!("{text} ({a}X)"),
        _ => text.to_string(),
    }
}

/// The stone plaque's metrics in retail pixels (`ui::Look::Stone`, `ui::Style::Menu`): its
/// frame (two bevel pixels, a face pixel, the groove), the text margins across and down,
/// and the drop shadow.
const FRAME: i32 = 4;
const MARGIN_X: i32 = 3;
const MARGIN_Y: i32 = 2;
const SHADOW: i32 = 3;

/// The game's name on the main menu: grey (the user's call, 2026-12-16), with a light
/// pixel down and right of each of its pixels, as if cut into the stone; the caret: the
/// stone look's ink, or its light ink on the selection band.
const BANNER_INK: [u8; 3] = [84, 84, 76];
const BANNER_LIGHT: [u8; 3] = [204, 238, 238];
const CARET_INK: [u8; 3] = [0, 0, 0];
const CARET_ON_BAND: [u8; 3] = [204, 238, 238];

/// Where the main menu's plaque sits on the title picture (320×200): its bottom at row 183,
/// above the copyright line (184–199), over the lower middle (the dungeon vignette and the
/// credits' inner edges), leaving the logo and the hooded face above it clear (the
/// picture's layout: importer.md, `ui/title.png`).
const TITLE_SIZE: (f32, f32) = (320.0, 200.0);
const TITLE_PLAQUE_BOTTOM: f32 = 184.0;

/// The menus on the screen: the plaque centred over the view at the plaque scale (on the
/// main menu, over the title picture's lower middle), the game's name large on the main
/// menu's plaque, the caret of a name typed, and behind the main menu the title picture
/// at the largest whole scale the window holds, black around it.
/// The engine's identification, shown in the main menu's and the game menu's lower left
/// corner so a bug report carries the version (the user, 2026-12-19): the tag the release
/// was built from, else DEV (build.rs).
pub const ENGINE_ID: &str = concat!("LIGHTERLANDS OSS ENGINE, ", env!("LIGHTERLANDS_VERSION"));

/// The identification's ink and its drop shadow, and its distance from the window's corner
/// (retail pixels at the plaque scale).
const ID_INK: [u8; 3] = [150, 150, 140];
const ID_SHADOW: [u8; 3] = [16, 16, 16];
const ID_MARGIN: i32 = 3;

pub struct MenuLayer {
    overlay: Overlay,
    /// `ENGINE_ID` in the lower left corner while a menu shows.
    id: Overlay,
    banner: Overlay,
    caret: Overlay,
    picture: Overlay,
    /// The bake has a title picture (else the main menu stands on black).
    has_picture: bool,
    font: Option<Font>,
    /// Draw the picture and the banner this frame (the main menu).
    title: bool,
}

impl MenuLayer {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Self> {
        let mut overlay = Overlay::new(gpu, dir, format)?;
        overlay.anchor = Anchor::Center;
        let mut picture = Overlay::new(gpu, dir, format)?;
        // the largest whole scale that fits (`Overlay` shrinks a scale that doesn't)
        picture.scale = Some(1000.0);
        picture.anchor = Anchor::Center;
        // black around the picture, over whatever the frame held
        picture.backdrop = Some(Backdrop {
            colour: [0, 0, 0],
            alpha: 1.0,
            solid: [1e5; 4],
            fade: [0.0; 4],
        });
        let img = ll_render::assets::load_png(&dir.join("ui/title.png")).ok();
        let canvas = match &img {
            Some(img) => {
                let mut c = Canvas::new(img.w, img.h);
                c.image(img, 0, 0);
                // opaque throughout, as the bake writes it
                for y in 0..c.h {
                    for x in 0..c.w {
                        c.set_alpha(x, y, 255);
                    }
                }
                c
            }
            None => {
                let mut c = Canvas::new(1, 1);
                c.put(0, 0, [0, 0, 0]);
                c
            }
        };
        picture.set_canvas(gpu, Some(&canvas));
        let font = Font::load(dir);
        let mut id = Overlay::new(gpu, dir, format)?;
        let adv = font.as_ref().map_or(6, |f| f.advance());
        let gh = font.as_ref().map_or(6, |f| f.height());
        let n = ENGINE_ID.chars().count() as i32;
        let mut c = Canvas::new((n * adv + 1).max(1) as u32, (gh + 1) as u32);
        c.text(font.as_ref(), 1, 1, ENGINE_ID, ID_SHADOW);
        c.text(font.as_ref(), 0, 0, ENGINE_ID, ID_INK);
        id.set_canvas(gpu, Some(&c));
        Ok(MenuLayer {
            overlay,
            id,
            banner: Overlay::new(gpu, dir, format)?,
            caret: Overlay::new(gpu, dir, format)?,
            picture,
            has_picture: img.is_some(),
            font,
            title: false,
        })
    }

    /// Show `menu` (hidden when closed) at `sc.plaque` on a window of `size`.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        menu: &Menu,
        settings: &Settings,
        sc: &Scales,
        size: (u32, u32),
    ) {
        let k = sc.plaque as f32;
        for o in [
            &mut self.overlay,
            &mut self.banner,
            &mut self.caret,
            &mut self.id,
        ] {
            o.scale = Some(k);
        }
        // the identification in the lower left corner (`Anchor::At` keeps it inside)
        let gh = self.font.as_ref().map_or(6, |f| f.height()) + 1;
        let m = ID_MARGIN * sc.plaque as i32;
        self.id.anchor = Anchor::At(m, size.1 as i32 - m - gh * sc.plaque as i32);
        self.title = menu.in_title();
        let Some((page, _)) = menu.page() else {
            self.overlay.set_message(gpu, None);
            self.banner.set_canvas(gpu, None);
            self.caret.set_canvas(gpu, None);
            return;
        };
        let (lines, style) = menu.lines(settings, sc);
        self.overlay.anchor = Anchor::Center;
        self.overlay.set_message(gpu, Some((&lines, style)));
        let (w, h) = size;
        let Some((mut x, mut y, _, ph)) = self.overlay.rect(w, h, 1.0) else {
            return;
        };
        let (adv, gh, pitch) = self
            .font
            .as_ref()
            .map_or((6, 6, 8), |f| (f.advance(), f.height(), f.line()));
        // the plaque's height in retail pixels (`ui::compose_menu`), so its scale on screen
        let rows = lines.len() as i32;
        let panel_h = rows * pitch - (pitch - gh) + 2 * (FRAME + MARGIN_Y) + SHADOW;
        let s = ph / panel_h as f32;
        if page == Page::Title
            && self.has_picture
            && let Some((qx, qy, qw, _)) = self.picture.rect(w, h, 1.0)
        {
            // on the picture's lower middle, its bottom above the copyright line
            let q = qw / TITLE_SIZE.0;
            let bottom = qy + TITLE_PLAQUE_BOTTOM * q;
            y = (bottom - ph).max(0.0).floor();
            x = x.max(qx);
            self.overlay.anchor = Anchor::At(x as i32, y as i32);
        }
        // the game's name, twice the font's size, centred on the plaque's face over the
        // banner's lines
        if page == Page::Title
            && let Some(f) = &self.font
        {
            let n = menu.banner.chars().count() as i32;
            let mut small = Canvas::new((n * adv).max(1) as u32, gh as u32);
            small.text(Some(f), 0, 0, menu.banner, [255, 255, 255]);
            // the letters' width (the last glyph's empty columns left out)
            let tw = (0..small.w)
                .rev()
                .find(|&xx| (0..gh).any(|yy| small.pixel(xx, yy)[3] > 127))
                .map_or(1, |xx| xx + 1);
            let (bw, bh) = (2 * tw + 1, 2 * gh + 1);
            let mut big = Canvas::new(bw as u32, bh as u32);
            for (d, ink) in [(1, BANNER_LIGHT), (0, BANNER_INK)] {
                for yy in 0..gh {
                    for xx in 0..tw {
                        if small.pixel(xx, yy)[3] > 127 {
                            big.fill(2 * xx + d, 2 * yy + d, 2, 2, ink);
                        }
                    }
                }
            }
            let face_w = ((lines[0].len() as i32) * adv + 2 * (FRAME + MARGIN_X)) as f32;
            let bx = x + ((face_w - bw as f32) / 2.0 * s).floor();
            let by = y + ((FRAME + MARGIN_Y + 1) as f32 * s).floor();
            self.banner.anchor = Anchor::At(bx as i32, by as i32);
            self.banner.set_canvas(gpu, Some(&big));
        } else {
            self.banner.set_canvas(gpu, None);
        }
        // the caret after the name typed: a block the size of a letter
        match menu.caret() {
            Some((line, col, sel)) => {
                let mut c = Canvas::new((adv - 1).max(1) as u32, (gh - 1).max(1) as u32);
                c.fill(0, 0, c.w, c.h, if sel { CARET_ON_BAND } else { CARET_INK });
                let cx = x + ((FRAME + MARGIN_X + col as i32 * adv) as f32 * s);
                let cy = y + ((FRAME + MARGIN_Y + line as i32 * pitch) as f32 * s);
                self.caret.anchor = Anchor::At(cx as i32, cy as i32);
                self.caret.set_canvas(gpu, Some(&c));
            }
            None => self.caret.set_canvas(gpu, None),
        }
    }

    /// The title picture alone, without the menu (the main menu's wait after the intro).
    pub fn draw_picture(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.picture.draw(gpu, view, w, h, 1.0);
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        if self.title {
            self.picture.draw(gpu, view, w, h, 1.0);
        }
        self.overlay.draw(gpu, view, w, h, 1.0);
        if self.title {
            self.banner.draw(gpu, view, w, h, 1.0);
        }
        self.caret.draw(gpu, view, w, h, 1.0);
        if self.overlay.rect(w, h, 1.0).is_some() {
            self.id.draw(gpu, view, w, h, 1.0);
        }
    }

    /// The line and text column under window pixel `p`.
    pub fn at(&self, p: (f32, f32), (w, h): (u32, u32)) -> Option<(usize, Option<usize>)> {
        let line = self.overlay.line_at(p, w, h, 1.0)?;
        Some((line, self.overlay.column_at(p, w, h, 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ll_sim::save::{SAVE_FORMAT, SaveMeta};
    use std::path::PathBuf;

    fn sc() -> Scales {
        Scales::of(&Settings::default(), (1920, 1080), (304, 184), 3)
    }

    fn open() -> (Menu, Settings) {
        let mut m = Menu {
            can_save: true,
            ..Menu::default()
        };
        m.open();
        (m, Settings::default())
    }

    /// A listing of `n` saves, newest first, the last `bad` of them of another save format.
    fn listing(n: usize, bad: usize) -> Vec<Listed> {
        (0..n)
            .map(|i| {
                let name = format!("SAVE {i}");
                let unloadable = i + bad >= n;
                Listed {
                    path: PathBuf::from(format!("/nonexistent/{}.sav", saves::file_stem(&name))),
                    meta: Some(SaveMeta {
                        format: if unloadable { 99 } else { SAVE_FORMAT },
                        game: "shadowlands".into(),
                        bake_format: 43,
                        name,
                        level: 1 + i % 13,
                        tick: 0,
                        party: vec!["HELVER".into(), "NANOCK".into()],
                        wizard: false,
                        saved_at: 1_000_000 - i as u64,
                    }),
                    problem: unloadable.then(|| "MADE BY A NEWER VERSION (SAVE FORMAT 99)".into()),
                    when: "2026-12-16 14:05".into(),
                }
            })
            .collect()
    }

    /// The game menu's main page: Resume selected, every entry live, wrapping both ways, no
    /// Quit (leaving is through the main menu);
    /// Save game greyed and skipped when there is nothing to save.
    #[test]
    fn main_page_navigation() {
        let (mut m, mut s) = open();
        assert_eq!(m.page(), Some((Page::Main, 1)), "Resume");
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 2)), "Save game");
        for _ in 0..3 {
            m.key(Key::Down, &mut s);
        }
        assert_eq!(
            m.page(),
            Some((Page::Main, 5)),
            "Options, the last: no Quit in a game"
        );
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 1)), "wraps to Resume");
        m.key(Key::Up, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 5)), "wraps back to Options");
        // hovering the title line selects nothing
        m.hover(0);
        assert_eq!(m.page(), Some((Page::Main, 5)));
        assert_eq!(m.key(Key::Left, &mut s), Outcome::None, "no setting here");
        m.can_save = false;
        m.hover(1);
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 3)), "past the greyed Save game");
        assert_eq!(m.click(2, None, &mut s, &sc()), Outcome::None, "inert");
        assert_eq!(m.page(), Some((Page::Main, 3)));
    }

    /// The main menu: QUICK START | NEW PARTY under the banner (the right greyed: it can
    /// be chosen, but does nothing), Esc asks whether to quit (No back), it never closes.
    #[test]
    fn title_page() {
        let mut m = Menu {
            quick_start: true,
            ..Menu::default()
        };
        let mut s = Settings::default();
        m.open_title();
        assert!(m.in_title());
        assert_eq!(m.page(), Some((Page::Title, BANNER_ROWS)), "the new games");
        // NEW PARTY: chosen, greyed, does nothing
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        let (lines, style) = m.lines(&s, &sc());
        let ui::Style::Menu {
            split: Some(sp), ..
        } = style
        else {
            panic!()
        };
        assert_eq!(
            (sp.row, sp.lit, sp.dim),
            (BANNER_ROWS, Some(true), [false, true])
        );
        let b = &lines[BANNER_ROWS];
        assert!(b[..sp.col].trim() == "QUICK START" && b[sp.col + 1..].trim() == "NEW PARTY");
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Title, BANNER_ROWS + 1)), "Load game");
        m.hover(0);
        assert_eq!(m.page().unwrap().1, BANNER_ROWS + 1);
        assert_eq!(m.key(Key::Back, &mut s), Outcome::None);
        assert_eq!(m.page(), Some((Page::ConfirmQuit, 1)), "No selected");
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert_eq!(m.page().unwrap().0, Page::Title, "No: back");
        assert!(m.is_open());
        m.hover(BANNER_ROWS);
        m.key(Key::Left, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::NewGame);
        // the lines: the banner's empty, no heading band
        let (lines, style) = m.lines(&s, &sc());
        assert!(lines[..BANNER_ROWS].iter().all(|l| l.trim().is_empty()));
        assert!(matches!(style, ui::Style::Menu { title: false, .. }));
        // a game without a ready-made party: a plain New game, Load game right under it
        let mut m = Menu::default();
        m.open_title();
        let (lines, _) = m.lines(&s, &sc());
        assert_eq!(lines[BANNER_ROWS].trim(), "NEW GAME");
        assert_eq!(lines[BANNER_ROWS + 1].trim(), "LOAD GAME");
    }

    /// Loading from the main menu is at once; from the game menu it asks first. A save that
    /// can't be loaded is greyed and does nothing, its help says why.
    #[test]
    fn load_from_title_and_game() {
        let mut s = Settings::default();
        let mut m = Menu {
            quick_start: true,
            ..Menu::default()
        };
        m.open_title();
        m.set_saves(listing(3, 1));
        m.hover(BANNER_ROWS + 1);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page(), Some((Page::Load, 1)), "the newest save");
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Load(0));
        m.key(Key::Down, &mut s);
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Load, 3)));
        let (lines, style) = m.lines(&s, &sc());
        assert!(lines[3].starts_with("SAVE 2"), "{lines:?}");
        assert!(lines[3].contains("LEVEL  3  2026-12-16 14:05"), "{lines:?}");
        assert!(matches!(style, ui::Style::Menu { dim, .. } if dim & 1 << 3 != 0));
        assert!(lines.last().unwrap().starts_with("MADE BY A NEWER VERSION"));
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None, "can't be loaded");
        // from the game menu: No back to the list, Yes loads
        let (mut m, _) = open();
        m.set_saves(listing(3, 1));
        m.hover(3);
        m.key(Key::Enter, &mut s);
        m.key(Key::Down, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert_eq!(m.page(), Some((Page::ConfirmLoad, 2)), "No selected");
        let (lines, _) = m.lines(&s, &sc());
        assert_eq!(lines[1], "SAVE 1");
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page(), Some((Page::Load, 2)), "No: the list again");
        m.key(Key::Enter, &mut s);
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Load(1));
        assert_eq!(m.page().unwrap().0, Page::Load);
    }

    /// A long list scrolls when the selection passes its edge, by the wheel and by a click
    /// on its "more" lines; its plaque keeps its size.
    #[test]
    fn list_scrolls() {
        let (mut m, mut s) = open();
        m.set_saves(listing(LIST_ROWS + 5, 0));
        m.open_at(Page::Load);
        // title, more above, the saves, more below, gap, back
        assert_eq!(m.page(), Some((Page::Load, 2)));
        let (first, _) = m.lines(&s, &sc());
        assert_eq!(first[1].trim(), "", "nothing above");
        assert_eq!(first[LIST_ROWS + 2].trim(), "...5 MORE BELOW");
        for _ in 0..LIST_ROWS - 1 {
            m.key(Key::Down, &mut s);
        }
        assert_eq!(m.page().unwrap().1, LIST_ROWS + 1, "the last line shown");
        m.key(Key::Down, &mut s);
        assert_eq!(m.page().unwrap().1, LIST_ROWS + 1, "scrolled instead");
        let (l, _) = m.lines(&s, &sc());
        assert!(
            l[LIST_ROWS + 1].starts_with(&format!("SAVE {LIST_ROWS}")),
            "{l:?}"
        );
        assert_eq!(l[1].trim(), "...1 MORE ABOVE");
        for _ in 0..5 {
            m.key(Key::Down, &mut s);
        }
        let (l, _) = m.lines(&s, &sc());
        assert!(l[LIST_ROWS + 1].starts_with(&format!("SAVE {}", LIST_ROWS + 4)));
        assert_eq!(
            m.page().unwrap().1,
            LIST_ROWS + 6,
            "past the last save: Back"
        );
        m.scroll_by(-100);
        let (l, _) = m.lines(&s, &sc());
        assert!(l[2].starts_with("SAVE 0"));
        assert_eq!(
            l.iter().map(|x| x.len()).max(),
            first.iter().map(|x| x.len()).max()
        );
        assert_eq!(l.len(), first.len());
        m.click(LIST_ROWS + 2, None, &mut s, &sc());
        let (l, _) = m.lines(&s, &sc());
        assert!(
            l[2].starts_with(&format!("SAVE {}", 5)),
            "a page, as far as it goes"
        );
        m.hover(2);
        m.key(Key::Up, &mut s);
        let (l, _) = m.lines(&s, &sc());
        assert!(l[2].starts_with("SAVE 4"), "scrolled back up: {l:?}");
    }

    /// The save page: typed text (upper-cased, the allowed characters, capped), Backspace,
    /// a new name saves at once, an existing one asks first, as does a listed save picked.
    #[test]
    fn save_names() {
        let (mut m, mut s) = open();
        m.set_saves(listing(2, 0));
        m.hover(2);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page(), Some((Page::Save, 1)), "the name's line");
        assert!(m.typing());
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None, "no name yet");
        m.type_text("my/game!");
        m.key(Key::Erase, &mut s);
        assert_eq!(m.caret(), Some((1, NAME_LABEL.len() + 6, true)));
        let (l, _) = m.lines(&s, &sc());
        assert_eq!(l[1].trim_end(), "NAME: MYGAME");
        m.type_text(&"X".repeat(40));
        assert_eq!(m.caret().unwrap().1, NAME_LABEL.len() + NAME_MAX);
        for _ in 0..NAME_MAX {
            m.key(Key::Erase, &mut s);
        }
        assert_eq!(
            m.page().unwrap().0,
            Page::Save,
            "Backspace erases, never backs out"
        );
        m.type_text("  new  one ");
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Save("NEW ONE".into()));
        assert_eq!(m.page().unwrap().0, Page::Main, "back on the main page");
        // an existing name asks; No goes back to the name
        m.hover(2);
        m.key(Key::Enter, &mut s);
        m.type_text("save 1");
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page(), Some((Page::ConfirmOverwrite, 2)));
        let (l, _) = m.lines(&s, &sc());
        assert_eq!(l[1].trim(), "SAVE 1");
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Save);
        // a listed save picked: overwrite it, Yes saves under its name
        m.key(Key::Down, &mut s);
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Save, 4)), "the second save");
        m.key(Key::Enter, &mut s);
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Save("SAVE 1".into()));
        // typing while a save is selected goes to the name
        m.hover(2);
        m.key(Key::Enter, &mut s);
        m.key(Key::Down, &mut s);
        m.type_text("a");
        assert_eq!(m.page(), Some((Page::Save, 1)));
        // Esc backs out
        m.key(Key::Back, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Main);
        assert!(!m.typing());
    }

    /// Delete on a listed save asks; Yes reports the save and shows the list again.
    #[test]
    fn delete_asks() {
        let (mut m, mut s) = open();
        m.set_saves(listing(2, 0));
        m.open_at(Page::Load);
        m.key(Key::Down, &mut s);
        m.key(Key::Delete, &mut s);
        assert_eq!(m.page(), Some((Page::ConfirmDelete, 2)), "No selected");
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Delete(1));
        assert_eq!(m.page().unwrap().0, Page::Load);
        // the caller lists again: the selection moved to a line that is still there
        let rest = m.saves()[..1].to_vec();
        m.set_saves(rest);
        assert_eq!(m.page(), Some((Page::Load, 1)));
        // Delete off a save does nothing
        m.key(Key::Down, &mut s);
        m.key(Key::Delete, &mut s);
        assert_eq!(m.page(), Some((Page::Load, 5)), "Back");
    }

    /// Exit to main menu asks first; the game over offers the newest loadable save.
    #[test]
    fn exit_and_game_over() {
        let (mut m, mut s) = open();
        m.hover(4);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page(), Some((Page::ConfirmExit, 1)));
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::MainMenu);
        m.open_alone(Page::GameOver);
        assert_eq!(m.page(), Some((Page::GameOver, 2)), "no save: New game");
        let mut v = listing(3, 0);
        v[0].problem = Some("X".into());
        m.set_saves(v);
        m.hover(1);
        let (l, _) = m.lines(&s, &sc());
        assert_eq!(
            l.last().unwrap().trim(),
            "SAVE 1, LEVEL 2, 2026-12-16 14:05"
        );
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Load(1));
        assert_eq!(m.key(Key::Back, &mut s), Outcome::Closed);
    }

    /// Esc in the game with nothing to close: the quit question alone; No or Esc returns to
    /// the game, Yes quits.
    #[test]
    fn quit_question_alone() {
        let (mut m, mut s) = open();
        m.open_alone(Page::ConfirmQuit);
        assert_eq!(m.page(), Some((Page::ConfirmQuit, 1)), "No selected");
        assert_eq!(
            m.key(Key::Enter, &mut s),
            Outcome::Closed,
            "No: back to the game"
        );
        m.open_alone(Page::ConfirmQuit);
        assert_eq!(
            m.key(Key::Back, &mut s),
            Outcome::Closed,
            "Esc: back to the game"
        );
        m.open_alone(Page::ConfirmQuit);
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Quit);
    }

    /// A question's No and Yes: one line, No on the left and chosen first; left / right
    /// choose, a click takes the half under it (not the divider), up / down stay; each
    /// half has its help; only the chosen half is lit.
    #[test]
    fn question_buttons() {
        let (mut m, mut s) = open();
        let sc = sc();
        m.open_alone(Page::ConfirmExit);
        let (lines, style) = m.lines(&s, &sc);
        let ui::Style::Menu {
            split: Some(sp), ..
        } = style
        else {
            panic!()
        };
        assert_eq!((sp.row, sp.lit), (1, Some(false)), "No lit");
        let b = &lines[1];
        assert!(
            b[..sp.col].trim() == "NO" && b[sp.col + 1..].trim() == "YES",
            "{b:?}"
        );
        assert_eq!(lines.last().unwrap().trim(), "STAY IN THE GAME");
        m.key(Key::Down, &mut s);
        m.key(Key::Right, &mut s);
        let (lines, style) = m.lines(&s, &sc);
        let ui::Style::Menu {
            split: Some(sp), ..
        } = style
        else {
            panic!()
        };
        assert_eq!(sp.lit, Some(true), "Yes lit");
        assert_eq!(lines.last().unwrap().trim(), LOST);
        m.key(Key::Left, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Closed, "No");
        // clicks: the divider does nothing, the right half is Yes
        m.open_alone(Page::ConfirmExit);
        assert_eq!(m.click(1, Some(sp.col), &mut s, &sc), Outcome::None);
        assert!(m.is_open());
        assert_eq!(m.click(1, Some(sp.col + 2), &mut s, &sc), Outcome::MainMenu);
        // hovering the left half chooses No again
        m.open_alone(Page::ConfirmExit);
        m.key(Key::Right, &mut s);
        m.hover_at(1, Some(0), &s, &sc);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Closed);
    }

    /// The save page ends in SAVE | BACK: SAVE greyed (and doing nothing) until a name is
    /// typed, then saving as Enter on the name does; BACK goes back.
    #[test]
    fn save_buttons() {
        let (mut m, mut s) = open();
        let sc = sc();
        m.open_at(Page::Save);
        let row = m.rows(Page::Save).len() - 1;
        let split = |m: &Menu, s: &Settings| match m.lines(s, &sc).1 {
            ui::Style::Menu {
                split: Some(sp), ..
            } => sp,
            _ => panic!(),
        };
        assert_eq!(split(&m, &s).row, row);
        assert_eq!(
            split(&m, &s).dim,
            [true, false],
            "nothing typed: SAVE greyed"
        );
        m.hover(row);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        m.type_text("crypt");
        assert_eq!(split(&m, &s).dim, [false, false]);
        m.hover(row);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Save("CRYPT".into()));
        // BACK
        m.open_at(Page::Save);
        m.hover(row);
        m.key(Key::Right, &mut s);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Main);
    }

    /// The options page hides ENHANCEMENTS, BALANCING and DEBUG until the ADVANCED switch,
    /// beside BACK in its corner, is on; switching it keeps it chosen and is a setting
    /// change (saved).
    #[test]
    fn advanced_switch() {
        let (mut m, mut s) = open();
        let sc = sc();
        m.open_at(Page::Options);
        let titles = |m: &Menu, s: &Settings| {
            let (lines, _) = m.lines(s, &sc);
            lines
                .iter()
                .map(|l| l.trim().to_string())
                .collect::<Vec<_>>()
        };
        let t = titles(&m, &s);
        assert!(t.contains(&"DISPLAY".to_string()) && t.contains(&"CONTROLS".to_string()));
        for hidden in ["ENHANCEMENTS", "BALANCING", "DEBUG"] {
            assert!(!t.contains(&hidden.to_string()), "{hidden} hidden: {t:?}");
        }
        let row = m.rows(Page::Options).len() - 1;
        let b = m.lines(&s, &sc).0[row].clone();
        assert!(b.contains("BACK") && b.contains("[ ] ADVANCED"), "{b:?}");
        m.hover(row);
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Changed(Id::Advanced));
        assert!(s.advanced() && m.advanced);
        let t = titles(&m, &s);
        for shown in ["ENHANCEMENTS", "BALANCING", "DEBUG"] {
            assert!(t.contains(&shown.to_string()), "{shown} shown: {t:?}");
        }
        let row = m.rows(Page::Options).len() - 1;
        assert_eq!(
            m.page(),
            Some((Page::Options, row)),
            "the switch stays chosen"
        );
        assert!(m.lines(&s, &sc).0[row].contains("[X] ADVANCED"));
        // BACK on the left
        m.key(Key::Left, &mut s);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Main);
    }

    /// Esc goes back a page, and from the main page closes; Resume closes.
    #[test]
    fn back_and_close() {
        let (mut m, mut s) = open();
        m.hover(5);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert_eq!(m.page().unwrap().0, Page::Options);
        m.key(Key::Enter, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Group(Group::Display));
        assert_eq!(m.key(Key::Back, &mut s), Outcome::None);
        assert_eq!(m.page(), Some((Page::Options, 1)), "the selection kept");
        m.key(Key::Erase, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 5)), "Backspace backs out too");
        assert_eq!(m.key(Key::Back, &mut s), Outcome::Closed);
        assert!(!m.is_open());
        m.open();
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Closed, "Resume");
        assert!(!m.is_open());
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None, "closed: ignored");
    }

    /// The main menu's Quit asks first; No goes back, Yes quits.
    #[test]
    fn quit_confirmation() {
        let mut m = Menu {
            quick_start: true,
            ..Menu::default()
        };
        let mut s = Settings::default();
        m.open_title();
        let quit = BANNER_ROWS + 3;
        assert_eq!(m.click(quit, None, &mut s, &sc()), Outcome::None);
        assert_eq!(m.page(), Some((Page::ConfirmQuit, 1)), "No selected");
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert_eq!(m.page().unwrap().0, Page::Title, "No: back");
        m.click(quit, None, &mut s, &sc());
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Quit);
    }

    /// Settings step with left / right / Enter and with clicks on `<` and elsewhere.
    #[test]
    fn settings_step() {
        let mut m = Menu::default();
        let mut s = Settings::default();
        let sc = sc();
        m.open_at(Page::Group(Group::Interface));
        assert_eq!(m.page(), Some((Page::Group(Group::Interface), 1)));
        assert_eq!(m.key(Key::Right, &mut s), Outcome::Changed(Id::PanelScale));
        assert_eq!(s.panel_scale(), Some(1));
        m.key(Key::Left, &mut s);
        m.key(Key::Left, &mut s);
        assert_eq!(s.panel_scale(), Some(8), "wraps");
        m.key(Key::Enter, &mut s);
        assert_eq!(s.panel_scale(), None, "Enter steps forward: Auto");
        // a click on the plaque scale line's `<`, then on its label
        let (lines, _) = m.lines(&s, &sc);
        let row = 2;
        assert!(lines[row].starts_with("MENU AND PLAQUE SCALE"), "{lines:?}");
        let lt = lines[row].find('<').unwrap();
        assert_eq!(
            m.click(row, Some(lt), &mut s, &sc),
            Outcome::Changed(Id::PlaqueScale)
        );
        assert_eq!(s.plaque_scale(), Some(8), "back from Auto wraps");
        m.click(row, Some(0), &mut s, &sc);
        assert_eq!(s.plaque_scale(), None);
        assert_eq!(m.page(), Some((Page::Group(Group::Interface), row)));
        // back from a page opened directly leads through the options to the main page
        m.key(Key::Back, &mut s);
        assert_eq!(m.page().unwrap().0, Page::Options);
    }

    /// The controls page: left / right choose a key, Enter waits for one (Esc cancels, a
    /// key bound elsewhere swaps), Delete clears; the read-only lines can't be rebound; the
    /// list scrolls to them; Reset to defaults.
    #[test]
    fn controls_page() {
        use crate::bindings::Action as A;
        let mut m = Menu::default();
        let mut s = Settings::default();
        let sc = sc();
        m.open_at(Page::Controls);
        assert_eq!(
            m.page(),
            Some((Page::Controls, 2)),
            "MOVE UP, under the title"
        );
        let (lines, _) = m.lines(&s, &sc);
        assert!(lines[2].starts_with("MOVE UP "), "{lines:?}");
        assert!(
            lines[2].contains("<W>") && lines[2].contains(" UP "),
            "{}",
            lines[2]
        );
        // the second key, then Enter: waiting
        m.key(Key::Right, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert!(m.capturing());
        let (lines, _) = m.lines(&s, &sc);
        assert!(lines[2].contains("<...>"), "{}", lines[2]);
        assert_eq!(lines.last().unwrap().trim(), "PRESS A KEY; ESC CANCELS");
        // modifiers pass, Esc cancels
        assert_eq!(m.capture(KeyCode::ShiftLeft, &mut s), Outcome::None);
        assert!(m.capturing());
        m.capture(KeyCode::Escape, &mut s);
        assert!(!m.capturing());
        assert_eq!(s.keys, Bindings::default());
        // E onto MOVE UP's second key: TURN VIEW RIGHT gets the arrow
        m.key(Key::Enter, &mut s);
        assert_eq!(m.capture(KeyCode::KeyE, &mut s), Outcome::KeysChanged);
        assert_eq!(
            s.keys.keys(A::MoveUp),
            [Some(KeyCode::KeyW), Some(KeyCode::KeyE)]
        );
        assert_eq!(s.keys.keys(A::TurnRight), [Some(KeyCode::ArrowUp), None]);
        assert_eq!(m.notice.as_deref(), Some("E TAKEN FROM TURN VIEW RIGHT"));
        // the game menu's key and Enter can't be taken
        m.key(Key::Enter, &mut s);
        m.capture(KeyCode::KeyP, &mut s);
        assert_eq!(m.notice.as_deref(), Some("P IS FOR GAME MENU"));
        m.key(Key::Enter, &mut s);
        m.capture(KeyCode::Enter, &mut s);
        assert_eq!(m.notice.as_deref(), Some("THAT KEY CAN'T BE BOUND"));
        // Delete clears the chosen key
        assert_eq!(m.key(Key::Delete, &mut s), Outcome::KeysChanged);
        assert_eq!(s.keys.keys(A::MoveUp), [Some(KeyCode::KeyW), None]);
        // a click on the second key's column waits for it; another click cancels
        let col = second_key_column();
        m.click(3, Some(col + 1), &mut s, &sc);
        assert!(m.capturing());
        assert_eq!(m.page(), Some((Page::Controls, 3)), "MOVE DOWN");
        m.click(3, Some(0), &mut s, &sc);
        assert!(!m.capturing());
        // down the list to its end: the read-only lines, greyed, Enter does nothing
        let n = Control::all().len();
        for _ in 0..n {
            m.key(Key::Down, &mut s);
            if m.page().unwrap().1 > 2 + CONTROL_ROWS {
                break;
            }
        }
        m.key(Key::Up, &mut s);
        let (p, sel) = m.page().unwrap();
        assert_eq!(m.control_at(p, sel), Some(Control::Fixed(FIXED.len() - 1)));
        let (lines, style) = m.lines(&s, &sc);
        assert!(lines[sel].starts_with("ZOOM ") && lines[sel].trim_end().ends_with(" WHEEL"));
        let ui::Style::Menu { dim, .. } = style else {
            panic!()
        };
        assert!(dim & (1 << sel) != 0, "greyed");
        m.key(Key::Enter, &mut s);
        assert!(!m.capturing());
        // Reset to defaults
        m.key(Key::Down, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::KeysChanged);
        assert_eq!(s.keys, Bindings::default());
        // the TACTICAL ACTION enhancement off: its key isn't listed
        let n = m.controls().len();
        m.hide_tactical = true;
        assert_eq!(m.controls().len(), n - 1);
        assert!(!m.controls().contains(&Control::Bind(A::Tactical)));
    }

    /// The lines: values in one column, Auto with its choice, inert lines greyed, the
    /// help of the selection last, every line padded to one width.
    #[test]
    fn page_lines() {
        let mut m = Menu {
            can_save: true,
            ..Menu::default()
        };
        let s = Settings::default();
        m.open_at(Page::Group(Group::Interface));
        let (lines, style) = m.lines(&s, &sc());
        assert_eq!(lines[1].trim_end(), "PLAYER PANEL SCALE     < AUTO (3X) >");
        assert_eq!(lines[2].trim_end(), "MENU AND PLAQUE SCALE  < AUTO (4X) >");
        assert_eq!(lines[2].find('<'), lines[1].find('<'));
        assert_eq!(
            lines.last().unwrap(),
            "PANELS AND SHEETS: SCREEN PX PER RETAIL PX"
        );
        let w = lines.iter().map(|l| l.len()).max().unwrap();
        assert_eq!(lines[0].len(), w);
        let ui::Style::Menu {
            selected, rules, ..
        } = style
        else {
            panic!("{style:?}")
        };
        assert_eq!(selected, Some(1));
        assert_eq!(
            rules,
            1 | 1 << (lines.len() - 2),
            "under the title, above the help"
        );
        // the main page greys nothing; the sound page greys nothing
        m.open();
        let (_, st) = m.lines(&s, &sc());
        assert!(matches!(st, ui::Style::Menu { dim, .. } if dim & 0b111110 == 0));
        m.open_at(Page::Group(Group::Sound));
        let (l, st) = m.lines(&s, &sc());
        assert!(l.iter().any(|l| l.starts_with("FOOTSTEPS")));
        assert!(
            matches!(st, ui::Style::Menu { dim, .. } if dim & 0b1110 == 0),
            "{st:?}"
        );
        // a notice stands in for the help until the next key
        m.open();
        m.notice = Some("SAVED AS X".into());
        let (l, _) = m.lines(&s, &sc());
        assert_eq!(l.last().unwrap(), "SAVED AS X");
        m.key(Key::Down, &mut Settings::default());
        assert_eq!(m.notice, None);
    }

    /// Every page fits a 1280×720 window at its Auto plaque scale, 3X (retail pixels: 6 a
    /// character across (the small font), 8 a line, the stone frame 4 and margins 3 across,
    /// 2 down, the shadow 3; the overlay's metrics), with a long list of long names.
    #[test]
    fn pages_fit_720p() {
        let s = Settings::default();
        let sc = Scales::of(&s, (1280, 720), (304, 184), 2);
        let mut saves = listing(LIST_ROWS + 3, 2);
        saves[0].meta.as_mut().unwrap().name = "W".repeat(NAME_MAX);
        for p in [
            Page::Title,
            Page::Main,
            Page::ConfirmQuit,
            Page::Options,
            Page::Group(Group::Display),
            Page::Group(Group::Sound),
            Page::Group(Group::Interface),
            Page::Group(Group::Enhancements),
            Page::Group(Group::Balancing),
            Page::Controls,
            Page::Save,
            Page::Load,
            Page::ConfirmOverwrite,
            Page::ConfirmLoad,
            Page::ConfirmDelete,
            Page::ConfirmExit,
            Page::GameOver,
        ] {
            let mut m = Menu::default();
            m.set_saves(saves.clone());
            m.open_at(p);
            let (lines, _) = m.lines(&s, &sc);
            let w = lines.iter().map(|l| l.len()).max().unwrap() as i32 * 6
                + 2 * (FRAME + MARGIN_X)
                + SHADOW;
            let h = lines.len() as i32 * 8 - 2 + 2 * (FRAME + MARGIN_Y) + SHADOW;
            let k = sc.plaque as i32;
            assert_eq!(k, 3);
            assert!(w * k <= 1280 && h * k <= 720, "{p:?}: {w}x{h}");
        }
    }
}
