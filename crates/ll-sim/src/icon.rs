//! Inventory icons (bake `types.json` `icon`; docs/objects.md, Inventory icons): which of a
//! type's 16×16 icons an item shows. Retail picks it with code in the type's module (`+0x04`,
//! `object_icon` `$11C18`); the importer restates that code as an ordered list of cases, and
//! this module evaluates them from the item's state.

use crate::World;
use crate::items::HAND;
use serde::Deserialize;

/// A type's icon rule: how many icons it has (`sprites/<type>/icon_NN.png`) and the cases,
/// tested in order; the first whose `when` holds (or has none) gives the icon.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconRule {
    pub images: usize,
    pub cases: Vec<IconCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconCase {
    #[serde(default)]
    pub when: Option<IconWhen>,
    pub icon: IconPick,
}

/// A condition on the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconWhen {
    /// It is lit (a torch).
    Lit,
    /// Its charges are down to 1 (a burnt-out torch, a cast scroll).
    Spent,
    /// Its spell's minimum magic level is above its holder's (a scroll).
    Unreadable,
    /// The inventory is shown and the item is in the hand of the member it shows (an open
    /// chest or book).
    OpenInShownHand,
    /// The inventory is shown and the item is in some member's hand.
    OpenInAnyHand,
}

/// Which icon a case gives.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum IconPick {
    /// That icon.
    Index(usize),
    /// By the item's frame.
    Frame { frame: FramePick },
    /// By the item's spell: `spell[id]`.
    Spell { spell: Vec<usize> },
}

/// The frame, masked (`frame & mask`), or less `wrap` when at least `wrap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FramePick {
    pub mask: Option<u16>,
    pub wrap: Option<u16>,
}

/// What an icon rule looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IconState {
    pub lit: bool,
    pub charges: i32,
    pub frame: u16,
    pub spell: Option<usize>,
    /// The holder can read its spell (true when it has no holder or no spell).
    pub readable: bool,
    /// In the hand of the member whose inventory is shown.
    pub in_shown_hand: bool,
    /// In some member's hand while an inventory is shown.
    pub in_any_hand: bool,
}

impl IconRule {
    /// The icon for an item in state `s`; None if the rule picks one the type doesn't have
    /// (retail would draw whatever bytes follow).
    pub fn pick(&self, s: &IconState) -> Option<usize> {
        let case = self.cases.iter().find(|c| match c.when {
            None => true,
            Some(IconWhen::Lit) => s.lit,
            Some(IconWhen::Spent) => s.charges == 1,
            Some(IconWhen::Unreadable) => !s.readable,
            Some(IconWhen::OpenInShownHand) => s.in_shown_hand,
            Some(IconWhen::OpenInAnyHand) => s.in_any_hand,
        })?;
        let k = match &case.icon {
            IconPick::Index(k) => *k,
            IconPick::Frame { frame: f } => {
                let mut v = s.frame;
                if let Some(m) = f.mask {
                    v &= m;
                }
                if let Some(w) = f.wrap
                    && v >= w
                {
                    v -= w;
                }
                v as usize
            }
            IconPick::Spell { spell } => *spell.get(s.spell?)?,
        };
        (k < self.images).then_some(k)
    }
}

impl World {
    /// The inventory icon item `i` (on the current level) shows, by its type's rule; None if
    /// the type has no icons (draw its world sprite instead). `shown`: the member whose
    /// inventory is open.
    pub fn item_icon(&self, i: usize, shown: Option<usize>) -> Option<usize> {
        let o = self.level.objects.get(i)?;
        let rule = self.data.types.get(&o.type_name)?.icon.as_ref()?;
        // the member carrying it, directly or in a container
        let holder = (0..self.party.len()).find(|&m| {
            let mb = &self.party[m];
            mb.level == self.level.index
                && mb
                    .slots
                    .iter()
                    .flatten()
                    .any(|&s| s == i || self.content_slots(s).contains(&Some(i)))
                || mb.pocket.contains(&i)
        });
        let spell = o
            .params
            .get("spell")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize);
        let magic = &self.rules.rules().magic;
        let readable = match (spell.and_then(|s| magic.spells.get(s)), holder) {
            (Some(sp), Some(m)) => sp.min_level <= self.party[m].sheet.magic_level,
            _ => true,
        };
        let in_hand =
            |m: usize| self.party[m].level == self.level.index && self.slot(m, HAND) == Some(i);
        let s = IconState {
            lit: o.lit,
            charges: o.charges,
            frame: o.frame,
            spell,
            readable,
            in_shown_hand: shown.is_some_and(in_hand),
            in_any_hand: shown.is_some() && (0..self.party.len()).any(in_hand),
        };
        rule.pick(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(json: &str) -> IconRule {
        serde_json::from_str(json).unwrap()
    }

    /// Shadowlands' scroll (`tscroll` +$4C): blank (icon 0) when spent or unreadable, else
    /// the spell's icon from `spell_icon_tab` `$13E0C`.
    #[test]
    fn scroll_variants() {
        let r = rule(
            r#"{"images": 5, "cases": [
                {"when": "spent", "icon": 0},
                {"when": "unreadable", "icon": 0},
                {"icon": {"spell": [3, 3, 1, 1, 2, 1, 1, 4, 2, 3, 2, 3, 4, 2, 2]}}]}"#,
        );
        let s = |spell, charges, readable| IconState {
            spell: Some(spell),
            charges,
            readable,
            ..Default::default()
        };
        assert_eq!(r.pick(&s(0, 50, true)), Some(3)); // FIREBALL
        assert_eq!(r.pick(&s(2, 50, true)), Some(1)); // ARMOUR
        assert_eq!(r.pick(&s(4, 50, true)), Some(2)); // FREEZE
        assert_eq!(r.pick(&s(7, 50, true)), Some(4)); // WATERBALL
        assert_eq!(r.pick(&s(4, 50, false)), Some(0)); // too high a level
        assert_eq!(r.pick(&s(0, 1, true)), Some(0)); // spent
        assert_eq!(r.pick(&s(15, 50, true)), None); // no such spell
    }

    /// Shadowlands' torch (`ttorch` +$F4): lit 0, else spent 1, else 2.
    #[test]
    fn torch_variants() {
        let r = rule(
            r#"{"images": 3, "cases": [
                {"when": "lit", "icon": 0}, {"when": "spent", "icon": 1}, {"icon": 2}]}"#,
        );
        let s = |lit, charges| IconState {
            lit,
            charges,
            ..Default::default()
        };
        assert_eq!(r.pick(&s(true, 1)), Some(0));
        assert_eq!(r.pick(&s(false, 1)), Some(1));
        assert_eq!(r.pick(&s(false, 30)), Some(2));
    }

    /// Keys by frame & 7 (Shadowlands) or frame − 9 from 9 on (Shadoworlds); a frame past
    /// the icons gives none.
    #[test]
    fn frame_picks() {
        let sl = rule(r#"{"images": 8, "cases": [{"icon": {"frame": {"mask": 7}}}]}"#);
        let sw = rule(r#"{"images": 9, "cases": [{"icon": {"frame": {"wrap": 9}}}]}"#);
        let food = rule(r#"{"images": 5, "cases": [{"icon": {"frame": {}}}]}"#);
        let f = |frame| IconState {
            frame,
            ..Default::default()
        };
        assert_eq!(sl.pick(&f(15)), Some(7));
        assert_eq!(sw.pick(&f(12)), Some(3));
        assert_eq!(sw.pick(&f(4)), Some(4));
        assert_eq!(food.pick(&f(4)), Some(4));
        assert_eq!(food.pick(&f(5)), None);
    }

    #[test]
    fn open_container() {
        let r = rule(
            r#"{"images": 2, "cases": [{"when": "open_in_shown_hand", "icon": 1}, {"icon": 0}]}"#,
        );
        let open = IconState {
            in_shown_hand: true,
            ..Default::default()
        };
        assert_eq!(r.pick(&open), Some(1));
        assert_eq!(r.pick(&IconState::default()), Some(0));
    }
}
