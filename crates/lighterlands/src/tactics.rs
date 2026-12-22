//! Tactical action (design.md, Tactical action): orders planned for several members, then
//! launched together. Its key (Space by default, `bindings::Action::Tactical`) opens a small
//! plaque at the window's left edge; while it is open a world click doesn't act but goes
//! into the plan, one line per member (`NAME: ACTION TARGET`, a member's new order taking
//! its line's place), at most one per member. The plaque ends in two buttons side by side: LAUNCH
//! (a click, or the key again) gives every order at once; CANCEL (or Esc) drops the plan; a right click on a line takes it out. Above them
//! EXECUTE BY ALL (a click, or its key, G by default) gives the plan's one order, when it has
//! exactly one that means the same for anyone (an attack, a walk), to every member at once
//! (`Plan::can_all`, `App::tactical_all`, `all_orders`; design.md, Playtest round two). The world keeps
//! running meanwhile: it is real time, the plan only makes the orders start together.
//!
//! `Plan` is the state (the orders, as `WorldClick`s the front end carries out with
//! `App::act_as`); `PlanLayer` draws it in the menus' stone plaque and maps the pointer to
//! its lines.

use crate::WorldClick;
use anyhow::Result;
use ll_render::Gpu;
use ll_render::ui::{self, Anchor, Overlay};
use std::path::Path;

/// One member's planned order and how the plaque says it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub member: usize,
    pub order: WorldClick,
    pub text: String,
}

/// The plan: the orders in the order they were given, one per member.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub entries: Vec<Entry>,
}

/// What a spot of the plaque is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// An order (its index in `Plan::entries`).
    Entry(usize),
    /// EXECUTE BY ALL: the one order given to every member (`Plan::can_all`).
    All,
    Launch,
    Cancel,
}

/// The plaque's least width in characters, so it doesn't jump with every order.
const MIN_WIDTH: usize = 26;

/// The CANCEL button's label (Esc, which drops the plan, is a fixed key).
const CANCEL: &str = "CANCEL (ESC)";

/// The LAUNCH button's label, with the key that launches (`key`) if it has one.
fn launch_label(key: Option<&str>) -> String {
    match key {
        Some(k) => format!("LAUNCH ({k})"),
        None => "LAUNCH".to_string(),
    }
}

/// The EXECUTE BY ALL line's label, with its key (`key`) if it has one.
fn all_label(key: Option<&str>) -> String {
    match key {
        Some(k) => format!("EXECUTE BY ALL ({k})"),
        None => "EXECUTE BY ALL".to_string(),
    }
}

/// The plaque's distance from the window's left edge (retail pixels at the plaque scale).
const EDGE: i32 = 3;

impl Plan {
    /// Member `member`'s order: in place of its earlier one, else after the others.
    pub fn set(&mut self, member: usize, order: WorldClick, text: String) {
        let e = Entry {
            member,
            order,
            text,
        };
        match self.entries.iter_mut().find(|e| e.member == member) {
            Some(old) => *old = e,
            None => self.entries.push(e),
        }
    }

    /// Take order `k` out.
    pub fn remove(&mut self, k: usize) {
        if k < self.entries.len() {
            self.entries.remove(k);
        }
    }

    /// Can the plan's one order go to every member (EXECUTE BY ALL; design.md, Playtest round
    /// two)? Exactly one order, and one that means the same for anyone: an attack on a
    /// creature, a walk, the attack cursor's shot or walk at a point.
    pub fn can_all(&self) -> bool {
        matches!(
            self.entries.as_slice(),
            [Entry {
                order: WorldClick::Intent(crate::Intent::Attack(_))
                    | WorldClick::Walk(_)
                    | WorldClick::ShootOrWalk(_),
                ..
            }]
        )
    }

    /// The EXECUTE BY ALL line: under the title and the orders (or the note there are none).
    fn all_line(&self) -> usize {
        1 + self.entries.len().max(1)
    }

    /// The buttons' line: under EXECUTE BY ALL.
    fn buttons_line(&self) -> usize {
        self.all_line() + 1
    }

    /// The plaque's width in characters and the buttons' divider column: each button's
    /// label centred in its half (`launch`, `cancel` their labels).
    fn layout(&self, launch: &str, cancel: &str) -> (usize, usize) {
        let texts = self.entries.iter().map(|e| e.text.len());
        let halves = ui::buttons_width(launch, cancel);
        let width = texts.chain([MIN_WIDTH, halves]).max().unwrap_or(MIN_WIDTH);
        (width, width / 2)
    }

    /// What text column `col` of line `k` is (`launch`, `cancel`: the buttons' labels).
    pub fn hit(&self, k: usize, col: Option<usize>, launch: &str, cancel: &str) -> Option<Hit> {
        if k == self.all_line() {
            self.can_all().then_some(Hit::All)
        } else if k == self.buttons_line() {
            let (_, div) = self.layout(launch, cancel);
            match col? {
                c if c < div => Some(Hit::Launch),
                c if c > div => Some(Hit::Cancel),
                _ => None,
            }
        } else if (1..=self.entries.len()).contains(&k) {
            Some(Hit::Entry(k - 1))
        } else {
            None
        }
    }

    /// The plaque's lines and look: the title over a rule, the orders, a rule, then the two
    /// buttons side by side (`launch`, `cancel` their labels); what is under the pointer
    /// (`hover`: line, column) selected.
    pub fn lines(
        &self,
        (launch, cancel, all): (&str, &str, &str),
        hover: Option<(usize, Option<usize>)>,
    ) -> (Vec<String>, ui::Style) {
        let (width, div) = self.layout(launch, cancel);
        let mut lines = vec![format!("{:<width$}", "TACTICAL ACTION")];
        let mut dim = 0u64;
        if self.entries.is_empty() {
            dim |= 1 << lines.len();
            lines.push("ORDERS GO HERE".to_string());
        }
        lines.extend(self.entries.iter().map(|e| e.text.clone()));
        let rules = 1 | 1 << (lines.len() - 1);
        // EXECUTE BY ALL, centred, greyed unless the plan's one order can go to everyone
        if !self.can_all() {
            dim |= 1 << lines.len();
        }
        lines.push(format!("{all:^width$}"));
        let row = lines.len();
        lines.push(ui::buttons_line(launch, cancel, width).0);
        let hit = hover.and_then(|(k, c)| self.hit(k, c, launch, cancel));
        let selected = match hit {
            Some(Hit::Entry(k)) => Some(k + 1),
            Some(Hit::All) => Some(self.all_line()),
            _ => None,
        };
        let lit = match hit {
            Some(Hit::Launch) => Some(false),
            Some(Hit::Cancel) => Some(true),
            _ => None,
        };
        let style = ui::Style::Menu {
            selected,
            rules,
            dim,
            title: true,
            look: ui::Look::Stone,
            split: Some(ui::Split {
                row,
                col: div,
                lit,
                dim: [false; 2],
            }),
        };
        (lines, style)
    }
}

/// The plan's plaque on the screen: at the window's left edge, centred down, at the plaque
/// scale.
pub struct PlanLayer {
    overlay: Overlay,
    /// Lines shown (the hits are judged against them).
    shown: bool,
    /// The LAUNCH button's label shown (with its key).
    launch: String,
    /// The EXECUTE BY ALL line's label shown (with its key).
    all: String,
}

impl PlanLayer {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Self> {
        Ok(PlanLayer {
            overlay: Overlay::new(gpu, dir, format)?,
            shown: false,
            launch: launch_label(None),
            all: all_label(None),
        })
    }

    /// Show `plan` (None hides it) at plaque scale `scale` on a window of `size`, what is
    /// under `cursor` selected; `keys` the labels of the keys that launch it and give its
    /// order to all.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        plan: Option<&Plan>,
        (key, all_key): (Option<&str>, Option<&str>),
        scale: u32,
        size: (u32, u32),
        cursor: Option<(f32, f32)>,
    ) {
        self.launch = launch_label(key);
        self.all = all_label(all_key);
        let Some(plan) = plan else {
            if self.shown {
                self.overlay.set_message(gpu, None);
                self.shown = false;
            }
            return;
        };
        self.overlay.scale = Some(scale as f32);
        let hover = cursor.and_then(|c| self.at(c, size));
        let (lines, style) = plan.lines((&self.launch, CANCEL, &self.all), hover);
        self.overlay.anchor = Anchor::Center;
        self.overlay.set_message(gpu, Some((&lines, style)));
        self.shown = true;
        if let Some((_, _, _, ph)) = self.overlay.rect(size.0, size.1, 1.0) {
            let y = ((size.1 as f32 - ph) / 2.0).max(0.0) as i32;
            self.overlay.anchor = Anchor::At(EDGE * scale as i32, y);
        }
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        if self.shown {
            self.overlay.draw(gpu, view, w, h, 1.0);
        }
    }

    /// The line and text column under window pixel `p`.
    fn at(&self, p: (f32, f32), (w, h): (u32, u32)) -> Option<(usize, Option<usize>)> {
        let line = self.overlay.line_at(p, w, h, 1.0)?;
        Some((line, self.overlay.column_at(p, w, h, 1.0)))
    }

    /// What of `plan` is under window pixel `p` (the plaque takes every click on it).
    pub fn hit(&self, plan: &Plan, p: (f32, f32), size: (u32, u32)) -> Option<Hit> {
        if !self.shown {
            return None;
        }
        let (k, col) = self.at(p, size)?;
        plan.hit(k, col, &self.launch, CANCEL)
    }

    /// Is window pixel `p` on the plaque?
    pub fn contains(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.shown
            && self
                .overlay
                .rect(w, h, 1.0)
                .is_some_and(|(x, y, rw, rh)| p.0 >= x && p.0 < x + rw && p.1 >= y && p.1 < y + rh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_lines() {
        let (l, c, a) = ("LAUNCH (SPACE)", CANCEL, "EXECUTE BY ALL (G)");
        let mut p = Plan::default();
        let (lines, style) = p.lines((l, c, a), None);
        assert_eq!(lines[1], "ORDERS GO HERE");
        assert_eq!(p.hit(1, Some(0), l, c), None, "the note");
        assert_eq!(lines[2].trim(), a);
        assert_eq!(
            p.hit(2, Some(3), l, c),
            None,
            "EXECUTE BY ALL greyed: no order"
        );
        // the buttons side by side, each centred in its half of the divider
        let (width, div) = p.layout(l, c);
        let b = &lines[3];
        assert_eq!(b.len(), width);
        assert_eq!(&b[div..div + 1], " ", "the divider's column");
        assert!(b[..div].trim() == l && b[div + 1..].trim() == c, "{b:?}");
        assert_eq!(p.hit(3, Some(0), l, c), Some(Hit::Launch));
        assert_eq!(p.hit(3, Some(div), l, c), None);
        assert_eq!(p.hit(3, Some(div + 1), l, c), Some(Hit::Cancel));
        let ui::Style::Menu { split, rules, .. } = style else {
            panic!()
        };
        assert_eq!(split.map(|s| (s.row, s.col, s.lit)), Some((3, div, None)));
        assert_eq!(rules, 0b11, "under the title, over the buttons");
        // orders: one per member, a new one in place of the old
        p.set(1, WorldClick::Walk((0, 0)), "NANOCK: WALK".into());
        assert!(p.can_all(), "one walk: for all");
        assert_eq!(p.hit(2, Some(3), l, c), Some(Hit::All));
        p.set(0, WorldClick::Walk((0, 0)), "HELVER: WALK".into());
        assert!(!p.can_all(), "two orders: not for all");
        p.set(1, WorldClick::Walk((5, 5)), "NANOCK: ATTACK RAT".into());
        let (lines, style) = p.lines((l, c, a), Some((4, Some(width - 1))));
        assert_eq!(lines[1], "NANOCK: ATTACK RAT", "replaced in place");
        assert_eq!(lines[2], "HELVER: WALK");
        assert_eq!(p.hit(2, None, l, c), Some(Hit::Entry(1)));
        let ui::Style::Menu {
            split, selected, ..
        } = style
        else {
            panic!()
        };
        assert_eq!(split.and_then(|s| s.lit), Some(true), "CANCEL lit");
        assert_eq!(selected, None);
        p.remove(0);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.entries[0].member, 0);
    }
}
