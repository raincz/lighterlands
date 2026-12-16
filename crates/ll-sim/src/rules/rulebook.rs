//! The in-game rulebook, generated from the rule data so it can't drift from what the game does
//! (design.md "Rules as data, and an in-game rulebook"). Demonstration sections: stats, to-hit
//! and damage, spells.
//!
//! TODO(balance.md "Survival", "Torches", "Monsters in the data"): food, light and monster pages.

use super::{Bands, Rules};
use std::fmt::Write;

/// The rulebook as Markdown.
pub fn render(r: &Rules) -> String {
    let mut s = String::new();
    stats(&mut s, r);
    combat(&mut s, r);
    if r.magic.available {
        spells(&mut s, r);
    }
    s
}

fn band_label(from: i32, to: Option<i32>, first: bool) -> String {
    match (first, to) {
        (true, Some(t)) => format!("up to {t}"),
        (_, None) => format!("{from}+"),
        (false, Some(t)) if t == from => format!("{from}"),
        (false, Some(t)) => format!("{from}–{t}"),
    }
}

/// A two-row Markdown table of a band step function.
fn band_table(s: &mut String, head: &str, row: &str, b: &Bands, fmt: impl Fn(i32) -> String) {
    let mut h = format!("| {head} |");
    let mut sep = String::from("|---|");
    let mut v = format!("| {row} |");
    for (i, (from, to, val)) in b.ranges().enumerate() {
        let _ = write!(h, " {} |", band_label(from, to, i == 0));
        sep.push_str("---|");
        let _ = write!(v, " {} |", fmt(val));
    }
    let _ = writeln!(s, "{h}\n{sep}\n{v}\n");
}

fn signed(v: i32) -> String {
    match v {
        0 => "0".into(),
        v if v > 0 => format!("+{v}"),
        v => format!("−{}", -v),
    }
}

fn stats(s: &mut String, r: &Rules) {
    let p = &r.party;
    let x = &r.experience;
    let c = &p.creation;
    let _ = writeln!(s, "# Rules\n\n## Characters\n");
    let _ = writeln!(
        s,
        "- **COMBAT LVL** raises your chance to hit. **MAGIC LVL** decides which spells you can \
         cast and how strong they are. Both go up to {}.",
        p.max_level
    );
    let _ = writeln!(
        s,
        "- **STRENGTH** adds to melee damage and sets how much you can carry: strength + {} kg. \
         Carrying more halves your walking speed.",
        p.carry_base_kg
    );
    if r.force.soaks {
        let _ = writeln!(
            s,
            "- **FORCE** (at most {}) shields your health: it takes up to half + {} of every hit \
             until it runs out.",
            p.max_force, r.force.soak_add
        );
    }
    let _ = writeln!(
        s,
        "- **New characters** start with combat level {}–{}, magic level {}–{}, strength {}–{} \
         and {}–{} HP.\n",
        c.combat_level[0],
        c.combat_level[1],
        c.magic_level[0],
        c.magic_level[1],
        c.strength[0],
        c.strength[1],
        c.hp[0],
        c.hp[1]
    );
    let _ = writeln!(s, "### Experience\n");
    let _ = writeln!(
        s,
        "- **Combat XP:** +{} per swing or bow shot, +{} × the damage of each melee hit.",
        x.combat_per_swing, x.combat_per_damage
    );
    let _ = writeln!(
        s,
        "- **Magic XP:** the scroll's power + {} per cast.\n",
        x.magic_per_cast
    );
    let n = x.combat_to_next.len().max(x.magic_to_next.len());
    let mut h = String::from("| Level |");
    let mut sep = String::from("|---|");
    let mut cr = String::from("| combat XP to next |");
    let mut mr = String::from("| magic XP to next |");
    for i in 0..n {
        let last = i + 1 == n;
        let _ = write!(h, " {}{} |", i + 1, if last { "+" } else { "" });
        sep.push_str("---|");
        let _ = write!(cr, " {} |", x.combat_to_next.get(i));
        let _ = write!(mr, " {} |", x.magic_to_next.get(i));
    }
    let _ = writeln!(s, "{h}\n{sep}\n{cr}\n{mr}\n");
    let _ = writeln!(
        s,
        "Each combat level adds {}–{} to max strength and {}–{} to max HP; each magic level adds \
         {}–{} to max HP (at most {}).\n",
        x.combat_level_strength[0],
        x.combat_level_strength[1],
        x.combat_level_hp[0],
        x.combat_level_hp[1],
        x.magic_level_hp[0],
        x.magic_level_hp[1],
        p.max_hp
    );
}

fn combat(s: &mut String, r: &Rules) {
    let t = &r.to_hit;
    let m = &r.melee;
    let _ = writeln!(s, "## Hitting and damage\n");
    let _ = writeln!(
        s,
        "**Chance to hit** (%) = {} + {} × attack − (defence − {}) + weapon bonus, kept within \
         {}–{}. Your attack is your combat level.\n",
        t.base, t.attack_mul, t.defence_offset, t.min, t.max
    );
    band_table(
        s,
        "Weapon condition",
        "to-hit bonus",
        &t.condition_bonus,
        signed,
    );
    let _ = writeln!(
        s,
        "**Melee damage** is the weapon's damage (fists {}–{}), lowered as the weapon wears, plus \
         a strength bonus:\n",
        m.fist[0], m.fist[1]
    );
    band_table(s, "Strength", "damage bonus", &m.strength_bonus, signed);
    let _ = writeln!(s, "Armour then cuts each hit:\n");
    band_table(s, "Armour", "damage cut", &m.armour_cut_div, |k| {
        if k == 0 {
            "none".into()
        } else {
            format!("−1/{k}")
        }
    });
    let _ = writeln!(s, "| Weapon | Damage | Weight (kg) |\n|---|---|---|");
    for (name, w) in &m.weapons {
        let _ = writeln!(
            s,
            "| {} | {}–{} | {} |",
            name.replace('_', " "),
            w.damage[0],
            w.damage[1],
            w.weight_kg
        );
    }
    let _ = writeln!(s);
    let b = &r.bow;
    let _ = writeln!(
        s,
        "**Bow:** each shot costs 1–3 charges; an arrow does {}–{} by your combat and magic \
         levels, less up to {} for the target's armour.\n",
        b.damage.get(0),
        b.damage.get(b.damage.last_index()),
        b.armour.0.iter().max().copied().unwrap_or(0)
    );
}

fn spells(s: &mut String, r: &Rules) {
    let g = &r.magic;
    let _ = writeln!(s, "## Spells\n");
    let _ = writeln!(
        s,
        "A scroll holds one spell and its power (P). Damage spells deal **D = (P + {}) / {} × \
         (magic level / {} + 1)**, never miss and ignore armour.\n",
        g.damage_power_add, g.damage_power_div, g.damage_level_div
    );
    let _ = writeln!(
        s,
        "| Spell | Needs magic level | Damage | Cast time (ticks) |\n|---|---|---|---|"
    );
    for (id, sp) in g.spells.iter().enumerate() {
        let dmg = match (sp.damage, sp.damage_add, sp.projectiles) {
            (0, ..) => "—".to_string(),
            (k, add, n) => {
                let mut d = if k == 1 {
                    "D".to_string()
                } else {
                    format!("{k} × D")
                };
                if add != 0 {
                    let _ = write!(d, " + {add}");
                }
                if n > 1 {
                    d = if d == "D" {
                        format!("{n} × D")
                    } else {
                        format!("{n} × ({d})")
                    };
                }
                if sp.area {
                    d.push_str(", area");
                }
                d
            }
        };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} |",
            sp.name,
            sp.min_level,
            dmg,
            g.cast_script(id).map_or(0, |c| c.release)
        );
    }
    let _ = writeln!(s);
    let n = g.light_intensity.len();
    let _ = writeln!(s, "**LIGHT** by magic level (power 50):\n");
    let mut h = String::from("| Level |");
    let mut sep = String::from("|---|");
    let mut ir = String::from("| intensity |");
    let mut dr = String::from("| duration (ticks) |");
    // Consecutive levels with the same light share a column; the last runs on (clamped).
    let mut l = 0;
    while l < n {
        let light = g.light(l as i32, 50);
        let mut end = l;
        while end + 1 < n && g.light(end as i32 + 1, 50) == light {
            end += 1;
        }
        let label = match (l == end, end + 1 == n) {
            (_, true) => format!("{l}+"),
            (true, _) => l.to_string(),
            _ => format!("{l}–{end}"),
        };
        let _ = write!(h, " {label} |");
        sep.push_str("---|");
        let _ = write!(ir, " {} |", light.intensity);
        let _ = write!(dr, " {} |", light.ticks);
        l = end + 1;
    }
    let _ = writeln!(s, "{h}\n{sep}\n{ir}\n{dr}\n");
    let _ = writeln!(
        s,
        "**FREEZE** holds creatures for P × k + {} ticks (at most {}), k by magic level:\n",
        g.freeze_base, g.freeze_max
    );
    band_table(s, "Magic level", "k", &g.freeze_mul, |k| k.to_string());
}
