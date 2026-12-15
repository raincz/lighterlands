//! The wizard's SPAWN tools (a debug aid: design.md, Wizard mode): every monster type and
//! every variant of every item type, to place anywhere and check, e.g. against the names
//! table (`crate::names`). An item type's variants are what its inventory icon tells apart
//! (`crate::icon`): its frames, a scroll's spells, a torch's states.

use crate::World;
use crate::behaviour::ItemKind;
use crate::icon::{IconPick, IconState, IconWhen};

/// What sets one variant of a type apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// The type as it comes (full charges, frame 0).
    Plain,
    /// This frame (an icon chosen by frame: food, keys, coins, flasks, shields…).
    Frame(u16),
    /// A scroll of this spell.
    Spell(usize),
    /// Lit (a torch).
    Lit,
    /// Down to its last charge (a burnt-out torch, a cast scroll).
    Spent,
}

/// One thing the SPAWN tools can place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spawnable {
    pub type_name: String,
    pub variant: Variant,
    pub monster: bool,
}

/// The charges a spawned item gets (a torch's fuel, a weapon's condition, a scroll's power).
const CHARGES: i32 = 50;

impl Spawnable {
    /// How the picker lists it: the type id, and what sets the variant apart.
    pub fn label(&self) -> String {
        let t = self.type_name.to_ascii_uppercase();
        match self.variant {
            Variant::Plain => t,
            Variant::Frame(f) => format!("{t} {f}"),
            Variant::Spell(s) => format!("{t} {s}"),
            Variant::Lit => format!("{t} LIT"),
            Variant::Spent => format!("{t} SPENT"),
        }
    }
}

impl World {
    /// Every monster type, by type name.
    pub fn spawnable_monsters(&self) -> Vec<Spawnable> {
        let mut v: Vec<Spawnable> = (self.data.types.iter())
            .filter(|(_, d)| d.behaviour.monster)
            .map(|(t, _)| Spawnable {
                type_name: t.clone(),
                variant: Variant::Plain,
                monster: true,
            })
            .collect();
        v.sort_by(|a, b| a.type_name.cmp(&b.type_name));
        v
    }

    /// Every item type, by type name.
    pub fn spawnable_item_types(&self) -> Vec<String> {
        let mut v: Vec<String> = (self.data.types.iter())
            .filter(|(_, d)| d.behaviour.item.is_some())
            .map(|(t, _)| t.clone())
            .collect();
        v.sort();
        v
    }

    /// The variants of item type `t`: a variant per frame the names table names it by; else
    /// by its icon rule, a variant per frame where the icon goes by frame; per spell, and spent, where it goes by spell; lit and spent where it
    /// has those cases; else the plain one.
    pub fn item_variants(&self, t: &str) -> Vec<Spawnable> {
        let item = |variant| Spawnable {
            type_name: t.to_string(),
            variant,
            monster: false,
        };
        // named by frame: a variant per named frame
        if let Some(n) = crate::names::named_frames(self.data.game, t) {
            return (0..n as u16).map(|f| item(Variant::Frame(f))).collect();
        }
        let Some(rule) = self.data.types.get(t).and_then(|d| d.icon.as_ref()) else {
            return vec![item(Variant::Plain)];
        };
        let picks = |f: fn(&IconPick) -> bool| rule.cases.iter().any(|c| f(&c.icon));
        let when = |w: IconWhen| rule.cases.iter().any(|c| c.when == Some(w));
        if picks(|p| matches!(p, IconPick::Spell { .. })) {
            let n = self.rules.rules().magic.spells.len();
            let mut v: Vec<_> = (0..n).map(|s| item(Variant::Spell(s))).collect();
            v.push(item(Variant::Spent));
            return v;
        }
        if picks(|p| matches!(p, IconPick::Frame { .. })) {
            return (0..rule.images as u16)
                .map(|f| item(Variant::Frame(f)))
                .collect();
        }
        let mut v = vec![item(Variant::Plain)];
        if when(IconWhen::Lit) {
            v.push(item(Variant::Lit));
        }
        if when(IconWhen::Spent) {
            v.push(item(Variant::Spent));
        }
        v
    }

    /// The name `s` goes by (`crate::names`), as a hint would show it once spawned.
    pub fn spawnable_name(&self, s: &Spawnable) -> String {
        let game = self.data.game;
        if s.monster {
            return crate::names::monster_name(game, &s.type_name);
        }
        let mut st = IconState {
            charges: CHARGES,
            readable: true,
            ..Default::default()
        };
        match s.variant {
            Variant::Plain => {}
            Variant::Frame(f) => st.frame = f,
            Variant::Spell(k) => st.spell = Some(k),
            Variant::Lit => st.lit = true,
            Variant::Spent => st.charges = 1,
        }
        let icon = (self.data.types.get(&s.type_name))
            .and_then(|d| d.icon.as_ref())
            .and_then(|r| r.pick(&st))
            .unwrap_or(0);
        let spell = match s.variant {
            Variant::Spell(k) => self.rules.rules().magic.spells.get(k),
            _ => None,
        };
        let spell = spell.map_or("", |s| s.name.as_str());
        crate::names::item_name(game, &s.type_name, icon, st.frame, spell)
    }

    /// Place `s` at (x, y) on the current level; its index. A monster takes the record of
    /// the first of its type the game places (its stats and behaviour), roaming the whole
    /// level, carrying nothing; a type the game never places gets plain defaults.
    pub fn spawn(&mut self, s: &Spawnable, x: i32, y: i32) -> usize {
        if s.monster {
            let mut params = (self.data.objects.iter().flatten())
                .find(|o| o.type_name == s.type_name)
                .map(|o| o.params.clone())
                .filter(|p| p.is_object())
                .unwrap_or_else(|| serde_json::json!({"hp": 40}));
            if let Some(p) = params.as_object_mut() {
                p.remove("carries");
                p.insert("home".into(), serde_json::json!([0, 0]));
                p.insert("range".into(), serde_json::json!([64, 64]));
            }
            return self.place(&s.type_name, x, y, params);
        }
        let mut params = serde_json::json!({"charges": CHARGES});
        if let Variant::Spell(k) = s.variant {
            params["spell"] = serde_json::json!(k);
        }
        let i = self.place(&s.type_name, x, y, params);
        let o = &mut self.level.objects[i];
        match s.variant {
            Variant::Frame(f) => o.frame = f,
            Variant::Spent => o.charges = 1,
            Variant::Lit if o.item_kind() == Some(ItemKind::Torch) => {
                o.lit = true;
                o.glow = Some(crate::light::Glow {
                    intensity: crate::party::WIZARD_LIGHT,
                    mark: 0,
                });
                o.frame = crate::items::torch_frame(o);
            }
            _ => {}
        }
        i
    }
}
