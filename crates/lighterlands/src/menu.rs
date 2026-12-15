//! The game menu: a modal layer over everything else, opened by P, the pause key
//! (main.rs; P again resumes). While it is open the world is paused. Its pages:
//! - **main**: Resume, Save game, Load game, Exit to main menu, Options, Quit (the three in
//!   the middle don't exist yet: greyed, not selectable);
//! - **quit**: "Quit the game?" No / Yes;
//! - **options**: one entry per settings page (`settings::Group`), each a list of settings
//!   (`settings::SETTINGS`) shown as `LABEL  < VALUE >`.
//!
//! Drawn as a plaque menu in retail's stone look (`ui::Style::Menu`, `ui::Look::Stone`: the
//! beige plaque of retail's title and pause menus; the selected line inverted, inert lines
//! greyed). Mouse: hovering selects, a click activates (on a setting a click on `<` steps
//! back, anywhere else forward). Keys: up / down select, left / right step a setting, Enter
//! activates, Esc goes back a page (from the main page: resumes).
//!
//! `Menu` is the pure state machine (pages, selection, what an input does); `MenuLayer`
//! draws it with an `Overlay` and maps the pointer to its lines.

use crate::settings::{Group, Id, SETTINGS, Scales, Settings};
use anyhow::Result;
use ll_render::Gpu;
use ll_render::ui::{self, Anchor, Overlay};
use std::path::Path;

/// A menu page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    ConfirmQuit,
    Options,
    Group(Group),
}

impl Page {
    /// For `--menu`: main, quit, options, display, sound, interface, enhancements, debug.
    pub fn parse(s: &str) -> Option<Page> {
        Some(match s {
            "main" => Page::Main,
            "quit" => Page::ConfirmQuit,
            "options" => Page::Options,
            "display" => Page::Group(Group::Display),
            "sound" => Page::Group(Group::Sound),
            "interface" => Page::Group(Group::Interface),
            "enhancements" => Page::Group(Group::Enhancements),
            "debug" => Page::Group(Group::Debug),
            _ => return None,
        })
    }
}

/// What an entry does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Resume,
    SaveGame,
    LoadGame,
    MainMenu,
    /// Go to a page.
    Open(Page),
    /// Leave the game (after the confirmation).
    Quit,
    /// Back a page.
    Back,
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
    /// A greyed note.
    Note(&'static str),
    /// An empty line.
    Gap,
}

impl Row {
    fn selectable(self) -> bool {
        matches!(self, Row::Entry { enabled: true, .. } | Row::Setting(_))
    }
}

const NOT_YET: &str = "NOT YET: COMES WITH SAVED GAMES";

fn entry(label: &'static str, action: Action, help: &'static str) -> Row {
    Row::Entry {
        label,
        action,
        enabled: true,
        help,
    }
}

fn inert(label: &'static str, action: Action, help: &'static str) -> Row {
    Row::Entry {
        label,
        action,
        enabled: false,
        help,
    }
}

/// The lines of page `p`.
pub fn rows(p: Page) -> Vec<Row> {
    match p {
        Page::Main => vec![
            Row::Title("GAME PAUSED..."),
            entry("RESUME", Action::Resume, "BACK TO THE GAME (P)"),
            inert("SAVE GAME", Action::SaveGame, NOT_YET),
            inert("LOAD GAME", Action::LoadGame, NOT_YET),
            inert(
                "EXIT TO MAIN MENU",
                Action::MainMenu,
                "NOT YET: THERE IS NO MAIN MENU",
            ),
            entry(
                "OPTIONS",
                Action::Open(Page::Options),
                "DISPLAY, SOUND, INTERFACE, ENHANCEMENTS",
            ),
            entry("QUIT", Action::Open(Page::ConfirmQuit), "LEAVE THE GAME"),
        ],
        Page::ConfirmQuit => vec![
            Row::Title("QUIT THE GAME?"),
            entry("NO", Action::Back, "DON'T QUIT"),
            entry("YES", Action::Quit, "UNSAVED PROGRESS IS LOST"),
        ],
        Page::Options => {
            let mut r = vec![Row::Title("OPTIONS")];
            for g in Group::ALL {
                r.push(entry(g.title(), Action::Open(Page::Group(g)), ""));
            }
            r.push(Row::Gap);
            r.push(entry("BACK", Action::Back, ""));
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
    }
}

/// What an input did, for the caller to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    None,
    /// The menu closed: the game goes on.
    Closed,
    /// Quit was confirmed.
    Quit,
    /// A setting changed (already in the settings).
    Changed(Id),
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
}

/// The menu's state: the pages open (the last shown), each with its selected line. Empty:
/// closed.
#[derive(Clone, Debug, Default)]
pub struct Menu {
    stack: Vec<(Page, usize)>,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// The page shown and its selected line.
    pub fn page(&self) -> Option<(Page, usize)> {
        self.stack.last().copied()
    }

    /// Open on the main page.
    pub fn open(&mut self) {
        self.stack.clear();
        self.push(Page::Main);
    }

    /// Open with page `p` shown (back leads through the pages above it to the main page).
    pub fn open_at(&mut self, p: Page) {
        self.open();
        if let Page::Group(_) = p {
            self.push(Page::Options);
        }
        if p != Page::Main {
            self.push(p);
        }
    }

    /// Open with only page `p`: back (or No) closes the menu (Esc in the game opens the
    /// quit question this way).
    pub fn open_alone(&mut self, p: Page) {
        self.stack.clear();
        self.push(p);
    }

    pub fn close(&mut self) {
        self.stack.clear();
    }

    /// Show page `p`, its first selectable line selected (No on the quit page).
    fn push(&mut self, p: Page) {
        let first = rows(p).iter().position(|r| r.selectable()).unwrap_or(0);
        self.stack.push((p, first));
    }

    /// Back a page; from the main page, close.
    fn back(&mut self) -> Outcome {
        self.stack.pop();
        if self.stack.is_empty() {
            Outcome::Closed
        } else {
            Outcome::None
        }
    }

    /// Select line `k` of the page shown, if it can be selected (the pointer over it).
    pub fn hover(&mut self, k: usize) {
        if let Some((p, sel)) = self.stack.last_mut()
            && rows(*p).get(k).is_some_and(|r| r.selectable())
        {
            *sel = k;
        }
    }

    /// Move the selection `by` selectable lines, wrapping.
    fn step(&mut self, by: i32) {
        let Some((p, sel)) = self.stack.last_mut() else {
            return;
        };
        let rs = rows(*p);
        let n = rs.len() as i32;
        let mut k = *sel as i32;
        for _ in 0..n {
            k = (k + by).rem_euclid(n);
            if rs[k as usize].selectable() {
                *sel = k as usize;
                return;
            }
        }
    }

    /// Activate the selected line; on a setting, step it `by`.
    fn activate(&mut self, settings: &mut Settings, by: i32) -> Outcome {
        let Some((p, sel)) = self.page() else {
            return Outcome::None;
        };
        match rows(p).get(sel) {
            Some(&Row::Setting(id)) => {
                settings.cycle(id, by);
                Outcome::Changed(id)
            }
            Some(&Row::Entry {
                action,
                enabled: true,
                ..
            }) => match action {
                Action::Resume => {
                    self.close();
                    Outcome::Closed
                }
                Action::Open(q) => {
                    self.push(q);
                    Outcome::None
                }
                Action::Quit => Outcome::Quit,
                Action::Back => self.back(),
                Action::SaveGame | Action::LoadGame | Action::MainMenu => Outcome::None,
            },
            _ => Outcome::None,
        }
    }

    /// A key.
    pub fn key(&mut self, k: Key, settings: &mut Settings) -> Outcome {
        if !self.is_open() {
            return Outcome::None;
        }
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
            Key::Enter => self.activate(settings, 1),
            Key::Left | Key::Right => {
                let on_setting = self
                    .page()
                    .is_some_and(|(p, s)| matches!(rows(p).get(s), Some(Row::Setting(_))));
                if on_setting {
                    self.activate(settings, if k == Key::Left { -1 } else { 1 })
                } else {
                    Outcome::None
                }
            }
        }
    }

    /// A click on line `k`, text column `col` (of the lines `lines` gave): it selects the
    /// line and activates it; on a setting, a click on its `<` steps back, else forward.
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
        if !rows(p).get(k).is_some_and(|r| r.selectable()) {
            return Outcome::None;
        }
        self.hover(k);
        let back = self.lines(settings, sc).0.get(k).is_some_and(|l| {
            let lt = l.find('<').map(|i| l[..i].chars().count());
            lt.is_some() && lt == col
        });
        self.activate(settings, if back { -1 } else { 1 })
    }

    /// The page's lines and look: the title with a rule under it, the entries (settings as
    /// `LABEL  < VALUE >`, the values in one column), a rule, and the help of the selected
    /// line. Every line is as wide as the widest the page can show, so the plaque keeps its
    /// size while the selection moves.
    pub fn lines(&self, settings: &Settings, sc: &Scales) -> (Vec<String>, ui::Style) {
        let Some((p, sel)) = self.page() else {
            return (Vec::new(), ui::Style::Plaque);
        };
        let rs = rows(p);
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
        let help_of = |r: &Row| match *r {
            Row::Entry { help, .. } => help,
            Row::Setting(id) => id.setting().help,
            _ => "",
        };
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
                Row::Gap => String::new(),
            };
            lines.push(line);
        }
        // the help line, under a rule
        rules |= 1 << (lines.len() - 1);
        dim |= 1 << lines.len();
        lines.push(rs.get(sel).map_or("", help_of).to_string());
        let width = lines
            .iter()
            .map(|l| l.len())
            .chain(rs.iter().map(|r| help_of(r).len()))
            .max()
            .unwrap_or(0);
        lines[0] = format!("{:<width$}", lines[0]);
        let style = ui::Style::Menu {
            selected: Some(sel),
            rules,
            dim,
            title: true,
            // retail's stone plaque, as its title and pause menus (user, 2026-12-07)
            look: ui::Look::Stone,
        };
        (lines, style)
    }
}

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

/// The menu on the screen: an overlay centred over the view, at the plaque scale.
pub struct MenuLayer {
    overlay: Overlay,
}

impl MenuLayer {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Self> {
        let mut overlay = Overlay::new(gpu, dir, format)?;
        overlay.anchor = Anchor::Center;
        Ok(MenuLayer { overlay })
    }

    /// Show `menu` (hidden when closed) at `sc.plaque`.
    pub fn update(&mut self, gpu: &Gpu, menu: &Menu, settings: &Settings, sc: &Scales) {
        self.overlay.scale = Some(sc.plaque as f32);
        if !menu.is_open() {
            self.overlay.set_message(gpu, None);
            return;
        }
        let (lines, style) = menu.lines(settings, sc);
        self.overlay.set_message(gpu, Some((&lines, style)));
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.overlay.draw(gpu, view, w, h, 1.0);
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

    fn sc() -> Scales {
        Scales::of(&Settings::default(), (1920, 1080), (304, 184), 3)
    }

    fn open() -> (Menu, Settings) {
        let mut m = Menu::default();
        m.open();
        (m, Settings::default())
    }

    /// The main page: Resume selected, the inert entries skipped, wrapping both ways.
    #[test]
    fn main_page_navigation() {
        let (mut m, mut s) = open();
        assert_eq!(m.page(), Some((Page::Main, 1)), "Resume");
        m.key(Key::Down, &mut s);
        assert_eq!(
            m.page(),
            Some((Page::Main, 5)),
            "past the three inert ones: Options"
        );
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 6)), "Quit");
        m.key(Key::Down, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 1)), "wraps to Resume");
        m.key(Key::Up, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 6)), "wraps back to Quit");
        // hovering an inert or title line selects nothing
        m.hover(2);
        m.hover(0);
        assert_eq!(m.page(), Some((Page::Main, 6)));
        assert_eq!(m.key(Key::Left, &mut s), Outcome::None, "no setting here");
        assert_eq!(m.click(3, None, &mut s, &sc()), Outcome::None, "inert");
        assert_eq!(m.page(), Some((Page::Main, 6)));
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
        m.key(Key::Down, &mut s);
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Quit);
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
        m.key(Key::Back, &mut s);
        assert_eq!(m.page(), Some((Page::Main, 5)));
        assert_eq!(m.key(Key::Back, &mut s), Outcome::Closed);
        assert!(!m.is_open());
        m.open();
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::Closed, "Resume");
        assert!(!m.is_open());
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None, "closed: ignored");
    }

    /// Quit asks first; No goes back, Yes quits.
    #[test]
    fn quit_confirmation() {
        let (mut m, mut s) = open();
        assert_eq!(m.click(6, None, &mut s, &sc()), Outcome::None);
        assert_eq!(m.page(), Some((Page::ConfirmQuit, 1)), "No selected");
        assert_eq!(m.key(Key::Enter, &mut s), Outcome::None);
        assert_eq!(m.page().unwrap().0, Page::Main, "No: back");
        m.click(6, None, &mut s, &sc());
        m.key(Key::Down, &mut s);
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

    /// The lines: values in one column, Auto with its choice, inert lines greyed, the
    /// help of the selection last, every line padded to one width.
    #[test]
    fn page_lines() {
        let mut m = Menu::default();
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
        // the main page greys its three missing entries; the sound page greys nothing
        m.open();
        let (_, st) = m.lines(&s, &sc());
        assert!(matches!(st, ui::Style::Menu { dim, .. } if dim & 0b11100 == 0b11100));
        m.open_at(Page::Group(Group::Sound));
        let (l, st) = m.lines(&s, &sc());
        assert!(l.iter().any(|l| l.starts_with("FOOTSTEPS")));
        assert!(
            matches!(st, ui::Style::Menu { dim, .. } if dim & 0b1110 == 0),
            "{st:?}"
        );
    }

    /// Every page fits a 1280×720 window at its Auto plaque scale, 3X (retail pixels: 6 a
    /// character across (the small font), 8 a line, the stone frame 4 and margins 3 across,
    /// 2 down, the shadow 3; the overlay's metrics).
    #[test]
    fn pages_fit_720p() {
        let s = Settings::default();
        let sc = Scales::of(&s, (1280, 720), (304, 184), 2);
        for p in [
            Page::Main,
            Page::ConfirmQuit,
            Page::Options,
            Page::Group(Group::Display),
            Page::Group(Group::Sound),
            Page::Group(Group::Interface),
            Page::Group(Group::Enhancements),
        ] {
            let mut m = Menu::default();
            m.open_at(p);
            let (lines, _) = m.lines(&s, &sc);
            // stone frame 4, shadow 3
            let w = lines.iter().map(|l| l.len()).max().unwrap() * 6 + 2 * (4 + 3) + 3;
            let h = lines.len() * 8 - 2 + 2 * (4 + 2) + 3;
            let k = sc.plaque as usize;
            assert_eq!(k, 3);
            assert!(w * k <= 1280 && h * k <= 720, "{p:?}: {w}x{h}");
        }
    }
}
