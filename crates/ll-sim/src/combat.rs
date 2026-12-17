//! Combat: monster blows and ranged attacks on the party, missiles and their area damage,
//! monster hit points, death and loot (docs/combat.md, docs/monsters.md "Chase, pursuit,
//! attacks", "Death", docs/magic.md "The area effect"). The formulas come from the game's
//! rules (`World::rules`); the retail RNG order is kept: a blow's d100 roll steps the
//! generator and its damage reads the state the roll left (`to_hit` `$115BE`).
//!
//! Departures (docs/deviations.md): area effects hit only the current level (D-S1); events
//! aimed at a freed record are skipped (D-G1, `world::apply_action`). Spells and their other
//! effect objects are in `crate::magic`.

use crate::behaviour::{Attacks, Effect, Ward};
use crate::collision::{self, Avoids, Mover};
use crate::sound::Sound;
use crate::world::{Level, Object, World};

/// A missile in flight (`+0x16/+0x18` velocity, `+0x1E` power, `+0x20` the shooter).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub vx: i32,
    pub vy: i32,
    pub power: i32,
    /// The shooter's object index (no rule reads it).
    pub shooter: Option<usize>,
    /// Bursting: game ticks until the next burst frame (`+0x10 = $0101`: every 2nd tick). A
    /// gun's projectile: ticks left of its launch wait (`Shot::wait`).
    pub wait: u8,
    /// A gun's projectile fired in burst mode (`+0x28`).
    #[serde(default)]
    pub burst: bool,
    /// A gun's projectile that starts a frame late (`+0x2A`, `Guns::late_start`).
    #[serde(default)]
    pub late: bool,
    /// A gun's stream (`Shot::stream`) has hit something; and what it last hit, a member
    /// (true) or an object, so it never hits that again (D-W6).
    #[serde(default)]
    pub struck: Option<(bool, usize)>,
}

/// The burst's frames: 2..=11, removed at 12 (`tfireb+$A4`).
pub(crate) const BURST_FIRST: u16 = 2;
const BURST_END: u16 = 12;
/// A monster missile's speed parameter (`$15612`).
const MISSILE_SPEED: i32 = 0x40;

/// `vec_toward` `$13844`: (dx, dy) scaled to `speed` with |v| ≈ max + min/4; each component
/// `(d·16 / len)·speed >> 4`, the division truncating, the shift flooring. (0, 0) gives
/// (0, speed).
pub fn vec_toward(dx: i32, dy: i32, speed: i32) -> (i32, i32) {
    let (ax, ay) = (dx.abs(), dy.abs());
    let (big, small) = if ay < ax { (ax, ay) } else { (ay, ax) };
    let len = big + (small >> 2);
    if len == 0 {
        return (0, speed);
    }
    (
        ((dx * 16) / len * speed) >> 4,
        ((dy * 16) / len * speed) >> 4,
    )
}

/// `volley_spread` `$14900`: the side balls of a volley, from (vy, −vx) and (−vy, vx), each
/// through three rounds of c = (c + v) >> 1 (arithmetic shifts): about ±8° at 0.88× speed.
pub fn volley_spread(vx: i32, vy: i32) -> [(i32, i32); 2] {
    let spread = |mut c: (i32, i32)| {
        for _ in 0..3 {
            c = ((c.0 + vx) >> 1, (c.1 + vy) >> 1);
        }
        c
    };
    [spread((vy, -vx)), spread((-vy, vx))]
}

/// A launched missile's facing (`projectile_launch` `$140C8`): `(atan256(v) + $50) & $E0`
/// >> 5, atan256 0 = east, clockwise. Only the picture uses it.
pub(crate) fn missile_facing(vx: i32, vy: i32) -> u8 {
    let a = ((vy as f64).atan2(vx as f64) * 128.0 / std::f64::consts::PI).floor() as i32;
    (((a + 0x50) & 0xE0) >> 5) as u8
}

/// Which callback an area effect runs (magic.md, The area effect, Callbacks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// `$14440`, fireballs and lightning: `e = d − (d/4)·f`, cut by a fire ward.
    Fire,
    /// `$14490`, waterballs: `e`, raised by the same ward.
    Water,
    /// `$144F0`, mines: `e`, no ward.
    Mine,
    /// `$1451E`, freeze: creatures only (not freeze-proof), their AI countdown `+0x11` raised
    /// by d up to 255; no falloff.
    Freeze,
}

/// The area effect's cells around `c` with their falloff f (`area_occlude` `$14542`, pattern
/// `$14608`): the 13-cell diamond, a straight line cut by the first wall edge on it, a
/// diagonal kept while either L-shaped path to it is open. Walls are the edge blocks, closed
/// doors included.
pub fn area_cells(lvl: &Level, c: (i32, i32)) -> Vec<((i32, i32), usize)> {
    let open = |a: (i32, i32), b: (i32, i32)| -> bool {
        let tile = |p: (i32, i32)| lvl.tile(p.0, p.1);
        let blocked = match (b.0 - a.0, b.1 - a.1) {
            (1, 0) => tile(b).is_none_or(|t| t.block_west),
            (-1, 0) => tile(a).is_none_or(|t| t.block_west),
            (0, 1) => tile(b).is_none_or(|t| t.block_north),
            _ => tile(a).is_none_or(|t| t.block_north),
        };
        !blocked && tile(a).is_some() && tile(b).is_some()
    };
    let at = |dx: i32, dy: i32| (c.0 + dx, c.1 + dy);
    let mut out = vec![(c, 0)];
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        if open(c, at(dx, dy)) {
            out.push((at(dx, dy), 1));
            if open(at(dx, dy), at(2 * dx, 2 * dy)) {
                out.push((at(2 * dx, 2 * dy), 3));
            }
        }
    }
    for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        let via_x = open(c, at(dx, 0)) && open(at(dx, 0), at(dx, dy));
        let via_y = open(c, at(0, dy)) && open(at(0, dy), at(dx, dy));
        if via_x || via_y {
            out.push((at(dx, dy), 2));
        }
    }
    out
}

impl World {
    /// Monster `i` loses `amount` hit points, down to 0 (party blows, missiles, area damage,
    /// the wizard's DAMAGE tool). At 0 it starts dying on its next AI tick (`$154B4`). Whether
    /// this hit brought its HP to 0; false for anything already at 0, without hit points or
    /// no longer here. Not dealt by a party member (`damage_monster_by`).
    pub fn damage_monster(&mut self, i: usize, amount: u32) -> bool {
        self.damage_monster_by(i, amount, None)
    }

    /// `damage_monster`, dealt by party member `by`; a hit that lands is marked
    /// (`crate::damage`).
    pub fn damage_monster_by(&mut self, i: usize, amount: u32, by: Option<usize>) -> bool {
        let Some(o) = self.level.objects.get_mut(i) else {
            return false;
        };
        if o.gone {
            return false;
        }
        let id = o.id;
        let Some(a) = o.monster.as_mut().filter(|a| a.hp != 0) else {
            return false;
        };
        a.hp = (a.hp as u32).saturating_sub(amount) as u16;
        let dead = a.hp == 0;
        self.mark(crate::damage::Struck::Object { index: i, id }, amount, by);
        dead
    }

    /// A melee blow by monster `i` lands on member `m`, in reach (`monster_melee_blow`
    /// `$15142`): `to_hit` with its attack, halved outside its wanted light, against the
    /// member's armour; on a hit, damage by its class `$151B8` with the armour band cut, into
    /// the member's pending damage.
    pub(crate) fn monster_blow(&mut self, i: usize, m: usize) {
        if m >= self.party.len() {
            return;
        }
        // the blow sound, before the roll (`$15172`)
        let o = &self.level.objects[i];
        let (at, blow) = ((o.x, o.y), o.beh.sounds.blow);
        self.sound_effect(Sound::MonsterBlow, blow, at);
        let armour = self.armour(m);
        let a = self.level.objects[i].monster.as_mut().expect("a monster");
        a.blows += 1;
        let div = self.rules.rules().to_hit.monster_dark_attack_div.max(1);
        let attack = a.attack as i32 / if a.out_of_light { div } else { 1 };
        let class = a.damage_class as i32;
        let chance = self.rules.to_hit_chance(attack, armour, None);
        if !self.rules.roll_hit(&mut self.rng, chance) {
            return;
        }
        let d = self.rules.monster_melee_damage(&self.rng, class, armour);
        let a = self.level.objects[i].monster.as_mut().expect("a monster");
        a.hits += 1;
        self.damage_member(m, d.max(0) as u32);
    }

    /// A ranged attack is released at member `m` (`$14D9E`): a draw `k = ((rng & $15) + 1)
    /// mod 3` picks an attack, moved on to the first the monster has (single, strike, volley).
    /// Nothing re-checks sight or the target: it aims at the member's position now.
    pub(crate) fn monster_fire(&mut self, i: usize, m: usize) {
        let o = &self.level.objects[i];
        let Some(att) = o.beh.attacks.filter(|a| *a != Attacks::default()) else {
            return;
        };
        let Some(t) = self.party.get(m).map(|mb| (mb.body.x, mb.body.y)) else {
            return;
        };
        let mut k = ((self.rng.next_u32() & 0x15) + 1) as usize % 3;
        let has = [att.single, att.strike, att.volley];
        while !has[k] {
            k = (k + 1) % 3;
        }
        let a = self.level.objects[i].monster.as_ref().expect("a monster");
        let power = a.attack as i32 + self.rules.rules().monsters.ranged_damage_add;
        match k {
            0 => {
                self.launch_at(i, t, power);
            }
            // `$15620` places a `tlightin` at the target; no Shadowlands module has it
            1 => {}
            _ => {
                // `$1569C`: the first ball, then two copies with spread velocities
                let Some(first) = self.launch_at(i, t, power) else {
                    return;
                };
                let f = self.level.objects[first].flight.expect("in flight");
                for (vx, vy) in volley_spread(f.vx, f.vy) {
                    let mut ball = self.level.objects[first].clone();
                    ball.flight = Some(Flight { vx, vy, ..f });
                    self.alloc_object(ball);
                }
            }
        }
    }

    /// Launch monster `i`'s missile (its type's `fires`) from its position toward `t`
    /// (`$155C2`, `projectile_launch` `$140B2`); its index.
    fn launch_at(&mut self, i: usize, t: (i32, i32), power: i32) -> Option<usize> {
        let o = &self.level.objects[i];
        let fires = self.data.types.get(&o.type_name)?.fires.clone()?;
        let (x, y) = (o.x, o.y);
        let (vx, vy) = vec_toward(t.0 - x, t.1 - y, MISSILE_SPEED);
        let def = self.data.types.get(&fires);
        let beh = def.map(|d| d.behaviour).unwrap_or_default();
        // a fireball in flight marks its cell bright (`projectile_launch` `$140B2`, `$B7B8`)
        let glow = (beh.spell_effect == Some(Effect::Fireball)).then_some(crate::light::Glow {
            intensity: 5,
            mark: 2,
        });
        let mut ball = Object {
            beh,
            type_name: fires.clone(),
            x,
            y,
            lit: glow.is_some(),
            glow,
            facing: missile_facing(vx, vy),
            flight: Some(Flight {
                vx,
                vy,
                power,
                shooter: Some(i),
                wait: 0,
                ..Flight::default()
            }),
            ..Object::blank()
        };
        if let Some(Some(st)) = self.data.sprites.get(&fires)
            && let Some([ex, ey]) = st.extent
        {
            ball.extent = (ex as i32, ey as i32);
        }
        if let Some(a) = self.level.objects[i].monster.as_mut() {
            a.shots += 1; // only a missile that really leaves counts
        }
        Some(self.alloc_object(ball))
    }

    /// A new runtime object (`object_alloc` `$11120`): into the slot of a spent missile,
    /// arrow or spell object, else appended. Only their slots are reused, so gate and carried
    /// indices stay valid.
    pub(crate) fn alloc_object(&mut self, o: Object) -> usize {
        let objects = &mut self.level.objects;
        match objects.iter().position(|s| s.gone && s.runtime()) {
            Some(k) => {
                objects[k] = o;
                k
            }
            None => {
                objects.push(o);
                objects.len() - 1
            }
        }
    }

    /// A missile's tick (`tfireb+$A4`). In flight it shows frames 0/1 and steps by its
    /// velocity through the object scan (walls, members, solids; stairs and exits block;
    /// pits, plates and teleporters are only marked). Blocked, it bursts: area damage of its
    /// power at its current (unmoved) cell, then burst frames 2–11 every 2nd tick, removed at
    /// 12. The shooter is spared by the old-position rule.
    pub(crate) fn missile_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let Some(f) = o.flight.as_mut() else {
            return;
        };
        let fireball = o.beh.spell_effect == Some(Effect::Fireball);
        if o.frame >= BURST_FIRST {
            if f.wait > 0 {
                f.wait -= 1;
                return;
            }
            f.wait = 1;
            if fireball {
                World::fireball_burst_light(o);
            }
            o.frame += 1;
            if o.frame >= BURST_END {
                o.gone = true;
                o.hidden = true;
            }
            return;
        }
        let f = *f;
        o.frame = (o.frame + 1) & 1;
        let from = (o.x, o.y);
        let to = (o.x + f.vx, o.y + f.vy);
        let half = collision::half_extents(o);
        let mover = Mover::Other {
            me: Some(i),
            avoids: Avoids::default(),
        };
        if collision::step_check(&mut self.level, &self.party, mover, to, from, half).is_none() {
            let o = &mut self.level.objects[i];
            o.x = to.0;
            o.y = to.1;
            return;
        }
        let o = &mut self.level.objects[i];
        o.facing = 0;
        o.frame = BURST_FIRST;
        o.flight.as_mut().expect("in flight").wait = 1;
        if fireball {
            // the impact light `$80` (`tfireb+$160`)
            o.lit = true;
            o.glow = Some(crate::light::Glow {
                intensity: 0x80,
                mark: 0,
            });
        }
        let kind = if o.beh.spell_effect == Some(Effect::Waterball) {
            Area::Water
        } else {
            Area::Fire
        };
        let (cell, at) = (o.cell(), (o.x, o.y));
        // the impact (`tfireb+$138`, `twaterb+$F8`)
        let snd = match kind {
            Area::Water => Sound::WaterballImpact,
            _ => Sound::FireballImpact,
        };
        self.sound(snd, at);
        let by = self.level.objects[i].by;
        self.area_effect(cell, f.power, kind, by);
    }

    /// `area_effect` `$143C2` with the fireball's callback `$14440` (`area_effect` with
    /// `Area::Fire`).
    pub fn area_damage(&mut self, centre: (i32, i32), d: i32) {
        self.area_effect(centre, d, Area::Fire, None);
    }

    /// `area_effect` `$143C2`: every member and creature (`sentient`, HP ≠ 0) on this level
    /// whose cell is in the occluded diamond around `centre` gets the callback `kind` with
    /// `e = d − (d/4)·f`: members take it into pending damage, creatures off their HP (fire
    /// and water through their ward); freeze raises a creature's AI countdown by d instead.
    /// No roll, no armour, no alert. Only this level (D-S1). `by`: the party member whose
    /// missile, spell or shot it is (`crate::damage`).
    pub fn area_effect(&mut self, centre: (i32, i32), d: i32, kind: Area, by: Option<usize>) {
        let cells = area_cells(&self.level, centre);
        let keep = self.rules.rules().magic.area_falloff_quarters.clone();
        let at = |p: (i32, i32)| {
            cells.iter().find(|(c, _)| *c == p).map(|&(_, f)| {
                let q = keep.get(f).copied().unwrap_or(0);
                d - (d / 4) * (4 - q)
            })
        };
        let here = self.level.index;
        if kind != Area::Freeze {
            let hits: Vec<(usize, i32)> = (0..self.party.len())
                .filter(|&m| {
                    let mb = &self.party[m];
                    mb.level == here && !mb.body.hidden && mb.alive()
                })
                .filter_map(|m| at(self.party[m].body.cell()).map(|e| (m, e)))
                .collect();
            for (m, e) in hits {
                self.damage_member_by(m, e.max(0) as u32, by);
            }
        }
        let hits: Vec<(usize, i32)> = (0..self.level.objects.len())
            .filter(|&j| {
                let o = &self.level.objects[j];
                !o.hidden
                    && !o.gone
                    && o.beh.sentient
                    && o.monster.as_ref().is_some_and(|a| a.hp != 0)
            })
            .filter_map(|j| at(self.level.objects[j].cell()).map(|e| (j, e)))
            .collect();
        for (j, e) in hits {
            let ward = self.level.objects[j].beh.ward;
            let e = match (kind, ward) {
                (Area::Freeze, _) => {
                    let o = &mut self.level.objects[j];
                    if !o.beh.freeze_proof
                        && let Some(a) = o.monster.as_mut()
                    {
                        a.countdown = (a.countdown as i32 + d).clamp(0, 255) as u8;
                    }
                    continue;
                }
                (Area::Fire, Some(Ward::Half)) => e / 2,
                (Area::Fire, Some(Ward::Quarter)) => e / 4,
                (Area::Fire, Some(Ward::Full)) => 0,
                (Area::Water, Some(Ward::Half)) => e + e / 4,
                (Area::Water, Some(Ward::Quarter)) => e + e / 2,
                (Area::Water, Some(Ward::Full)) => 2 * e,
                _ => e,
            };
            self.damage_monster_by(j, e.max(0) as u32, by);
        }
    }

    /// Kill monster `i` outright: HP 0, so it dies on its next AI tick.
    pub fn kill_monster(&mut self, i: usize) {
        if let Some(a) = self
            .level
            .objects
            .get_mut(i)
            .and_then(|o| o.monster.as_mut())
        {
            a.hp = 0;
        }
    }

    /// A dying monster's record is freed (event bit 2 of its death script, `$154C6`): gone
    /// for good, its index kept (D-G1), and its carried item dropped where it stands.
    pub(crate) fn free_monster(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        o.gone = true;
        o.hidden = true;
        self.drop_carried(i);
    }

    /// `monster_drop_item` `$113AC`: the carried item is put down at the carrier's position
    /// snapped to 1/8 cell, then nudged 0x20 off any wall a thin probe finds north, east,
    /// south and west, in that order (`drop_nudge` `$9860`; the item's box, swapped by the
    /// carrier's facing). There is no object test and no plate scan.
    fn drop_carried(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let (x, y, facing) = (o.x & !0x1f, o.y & !0x1f, o.facing);
        let Some(c) = o.monster.as_mut().and_then(|a| a.carries.take()) else {
            return;
        };
        let lvl = &mut self.level;
        let Some(item) = lvl.objects.get(c).filter(|it| !it.gone) else {
            return;
        };
        let (hx, hy) = if facing & 2 != 0 {
            (item.extent.1, item.extent.0)
        } else {
            item.extent
        };
        let (mut x, mut y) = (x, y);
        if !collision::wall_free(lvl, x, y - 0x20, 2, hy) {
            y += 0x20;
        }
        if !collision::wall_free(lvl, x + 0x20, y, hx, 2) {
            x -= 0x20;
        }
        if !collision::wall_free(lvl, x, y + 0x20, 2, hy) {
            y -= 0x20;
        }
        if !collision::wall_free(lvl, x - 0x20, y, hx, 2) {
            x += 0x20;
        }
        let item = &mut lvl.objects[c];
        item.carried = false;
        item.x = x;
        item.y = y;
    }

    /// Monster `i`'s carried item follows it (`carried_item_follow` `$FCB8`, after every step
    /// and every move by a pit or teleporter).
    pub(crate) fn carry_follow(&mut self, i: usize) {
        let o = &self.level.objects[i];
        let (x, y) = (o.x, o.y);
        if let Some(c) = o.monster.as_ref().and_then(|a| a.carries)
            && let Some(item) = self.level.objects.get_mut(c)
        {
            item.x = x;
            item.y = y;
        }
    }
}
