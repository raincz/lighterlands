//! Shadoworlds' guns and recharge points (shadoworlds-mechanics.md "Combat and guns";
//! shadoworlds.md, Types: the gun poses; sound.md "Gun shots"). The numbers and types are
//! the rules' `[guns]` (`Rules::guns`, none in Shadowlands); how each projectile flies is its
//! type's `shot` component (bake `types.json`).
//!
//! **The command** (command 6, `cmd_attack` `$15C74`): a pistol (`ItemKind::Bow` in a game
//! with guns) or a gun body (`Guns::body`) with a barrel (`Guns::barrel`) in slot 1 fires if
//! the hand item's charge isn't 0; anything else in the hand doesn't attack. The member's
//! facing is cleared to 0 and its fire script (the pistol's `$11`, the body's `$0C`) entered
//! at its entry for the 8-way aim (the burst entry with a burst barrel); the member then
//! ticks every 3rd game tick (`+0x10` = `$200`), its script stepping once a tick.
//!
//! **The volley** (`party_gun_tick` `$12174`): at the script's event 1 the member gains 20
//! combat XP and shoots (`gun_fire_shot` `$12CDC`); at event 0 it re-aims (`gun_reaim`
//! `$12F6C`), restarting the script toward the target, until the target's HP is 0, the hand
//! item's charge is 0 or the hand is empty. A shot at a floor point plays one run.
//!
//! **A shot:** in burst mode (ctrl `+0x3A` bit 3, left by the last shot) a reload count
//! (ctrl `+0x6B`) skips shot events until it is 0, then is reset by the body frame; it also
//! counts down on the ticks without a shot event. Otherwise one charge off the hand item
//! (clamped at 0, before the allocation), then the projectile the gun table gives
//! (`gun_pick_projectile` `$1307A`), with its damage, at the muzzle offset for the aim, flying
//! toward the target at `shot_speed` (halved in burst mode). Its sound plays later
//! (`gun_shot_sound` `$131D8`, `gun_sound_tick` `$131AE`).
//!
//! **Projectiles** (`Shot`): a wait at frame 0, then flight by the velocity every game tick
//! through the object scan; blocked, a direct hit takes its power less the arrow table at the
//! blocker's defence / 10 off a creature's HP or into a member's pending damage (no roll, XP
//! or alert; members are hit as creatures are: friendly fire), or an area projectile bursts
//! (sfx, `area_effect` with the mine callback at its cell, the party included); then it fades.
//!
//! **Recharge points** (`twcharge+$13E`): a use with a battery, gun body or pistol
//! (`Guns::recharges`) refills it to its maximum and spends one of the machine's uses
//! (record `+0x12`); spent, the machine shows its last frame (frame | 3) and goes dark.
//!
//! Departures (docs/deviations.md): a walk order ends a volley at once (D-C6); a hand that no
//! longer holds a gun that fires, a body without its barrel included, ends it at the next
//! shot (D-T4); a stream never hits the same blocker twice (D-W6); the projectile's drawn
//! height (record `+0x06`, the muzzle tables' first bytes) isn't modelled.

use crate::behaviour::{ItemKind, Shot};
use crate::collision::{self, Avoids, Blocker, Mover};
use crate::combat::{Area, Flight, missile_facing, vec_toward};
use crate::items::HAND;
use crate::light::Glow;
use crate::sound::{Cue, Sound};
use crate::world::{Object, World};

/// The slot a gun body's barrel sits in (the hand's partner box, shadoworlds-ui.md "Slots").
pub const BARREL_SLOT: usize = 1;

/// A gun volley under way (`Attack::gun`): the member's tick rate through it and its aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Volley {
    /// The member's tick period (`+0x10`): `Guns::fire_period` after the command or a re-aim,
    /// 0 (every tick) through a burst.
    pub period: u8,
    /// Game ticks to its next tick (`+0x11`).
    pub countdown: u8,
    /// The 8-way aim, 0 north, clockwise (ctrl `+0xB0`).
    pub aim: u8,
    /// The frame and facing before its last script step (`$13234`/`$13236`): a burst re-aim
    /// puts them back.
    pub before: (u16, u8),
}

/// The gun in a member's hand, to command 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gun {
    /// A pistol (`ItemKind::Bow` in a game with guns): the item index.
    Pistol(usize),
    /// A gun body with a barrel in slot 1.
    Body { body: usize, barrel: usize },
}

impl Gun {
    fn hand(self) -> usize {
        match self {
            Gun::Pistol(h) | Gun::Body { body: h, .. } => h,
        }
    }
}

/// A gun shot's sound waiting to play (`gun_sound_countdown` `$1322C`, id `$1322E`, slot
/// `$13230`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShotSound {
    pub effect: u8,
    pub slot: u8,
    /// Passes to wait: it plays when the count goes below 0.
    pub countdown: i8,
    /// A delay-0 sound (`tflame`'s `$0A`): a shot that flushes it schedules none (`$131FE`).
    pub swallows: bool,
    pub at: (i32, i32),
    pub level: usize,
}

impl World {
    /// The gun in member `m`'s hand, if the game has guns and the hand holds one that can
    /// fire: a pistol, or a gun body with a barrel in slot 1 (`$15CA0`–`$15CC2`).
    pub(crate) fn gun(&self, m: usize) -> Option<Gun> {
        let g = self.rules.rules().guns.as_ref()?;
        let hand = self.slot(m, HAND)?;
        let o = self.slot_object(m, HAND)?;
        if o.item_kind() == Some(ItemKind::Bow) {
            return Some(Gun::Pistol(hand));
        }
        let barrel = self.slot(m, BARREL_SLOT)?;
        let b = self.slot_object(m, BARREL_SLOT)?;
        (o.type_name == g.body && b.type_name == g.barrel)
            .then_some(Gun::Body { body: hand, barrel })
    }

    /// Member `m` holds a gun that fires now: its charge isn't 0 (`$15CF8`, `$15D62`).
    pub(crate) fn gun_ready(&self, m: usize) -> bool {
        self.gun(m).is_some() && self.slot_object(m, HAND).is_some_and(|o| o.charges > 0)
    }

    /// The command (`$15CFE`–`$15D60`, `$15D68`–`$15DCA`): the facing cleared, the fire
    /// script entered at the aim's entry toward `at`, the member ticking at the fire period
    /// from the next game tick. None without a gun.
    pub(crate) fn start_volley(&mut self, m: usize, at: (i32, i32)) -> Option<Volley> {
        let gun = self.gun(m)?;
        let g = self.rules.rules().guns.as_ref()?;
        let mb = &self.party[m];
        let aim = missile_facing(at.0 - mb.body.x, at.1 - mb.body.y);
        let (script, entry) = match gun {
            Gun::Pistol(h) => (
                g.pistol_script,
                g.pistol_entry(aim, self.level.objects[h].frame),
            ),
            Gun::Body { barrel, .. } => {
                let burst = self.level.objects[barrel].frame as i32 == g.burst_barrel;
                (g.body_script, g.body_entry(aim, burst))
            }
        };
        let period = g.fire_period;
        let mb = &mut self.party[m];
        mb.body.facing = 0;
        let before = (mb.body.frame, mb.body.facing);
        self.start_member_script_at(m, script, entry);
        Some(Volley {
            period,
            countdown: 0,
            aim,
            before,
        })
    }

    /// Member `m`'s volley this tick (`$12174`): on its tick, a script step; event 1 gives
    /// the XP and shoots, a tick without it counts the burst reload down; event 0 re-aims.
    /// True: the member stands firing (it doesn't walk).
    pub(crate) fn gun_tick(&mut self, m: usize) -> bool {
        let Some(mut a) = self.party[m].attack else {
            return false;
        };
        let Some(mut v) = a.gun else {
            return false;
        };
        self.party[m].target = None;
        if let Some(i) = a.target
            && let Some(o) = self.level.objects.get(i).filter(|o| !o.gone)
        {
            a.point = (o.x, o.y);
        }
        if v.countdown > 0 {
            v.countdown -= 1;
            a.gun = Some(v);
            self.party[m].attack = Some(a);
            return true;
        }
        v.countdown = v.period;
        v.before = (self.party[m].body.frame, self.party[m].body.facing);
        a.gun = Some(v);
        self.party[m].attack = Some(a);
        self.member_script_step(m);
        let events = self.party[m].body.anim.events;
        if events & 2 != 0 {
            let xp = self
                .rules
                .rules()
                .guns
                .as_ref()
                .map_or(0, |g| g.xp_per_shot);
            let sh = &mut self.party[m].sheet;
            sh.combat_xp = sh.combat_xp.saturating_add(xp);
            self.gun_shot(m);
        } else {
            let mb = &mut self.party[m];
            mb.gun_reload = mb.gun_reload.saturating_sub(1);
        }
        if events & 1 != 0 && self.party[m].attack.is_some_and(|a| a.gun.is_some()) {
            self.gun_reaim(m);
        }
        true
    }

    /// The end of a volley (`$13068`): the attack off, the member back to its standing
    /// script, ticking every tick.
    fn end_volley(&mut self, m: usize) {
        let mb = &mut self.party[m];
        mb.attack = None;
        self.start_member_script_at(m, 0, 0);
    }

    /// Event 0 of the fire script (`gun_reaim` `$12F6C`): the member ticks every tick; the
    /// volley ends with the hand empty or at charge 0, at a floor point (no target), or
    /// with the target at 0 HP (ours also when it is gone or hidden). Otherwise the aim
    /// toward the target: in burst mode the burst entry, the frame and facing put back as
    /// they were before this step, every tick on; else the facing cleared, the aim's entry
    /// stepped at once and the fire period again.
    fn gun_reaim(&mut self, m: usize) {
        let Some(mut a) = self.party[m].attack else {
            return;
        };
        let Some(mut v) = a.gun else {
            return;
        };
        (v.period, v.countdown) = (0, 0);
        let charged = self.slot_object(m, HAND).is_some_and(|o| o.charges > 0);
        let target = a.target.filter(|&i| {
            self.level.objects.get(i).is_some_and(|o| {
                !o.gone
                    && !o.hidden
                    && !o.carried
                    && o.monster.as_ref().is_some_and(|ai| ai.hp != 0)
            })
        });
        let (gun, Some(i)) = (self.gun(m), target) else {
            self.end_volley(m);
            return;
        };
        let Some(gun) = gun.filter(|_| charged) else {
            self.end_volley(m);
            return;
        };
        let Some(g) = self.rules.rules().guns.as_ref() else {
            return;
        };
        let (tx, ty) = (self.level.objects[i].x, self.level.objects[i].y);
        let mb = &self.party[m];
        v.aim = missile_facing(tx - mb.body.x, ty - mb.body.y);
        a.point = (tx, ty);
        if mb.gun_burst {
            let entry = g.body_entry(v.aim, true);
            let mb = &mut self.party[m];
            (mb.body.frame, mb.body.facing) = v.before;
            mb.body.anim.pos = entry;
            mb.body.anim.wait = 0;
            a.gun = Some(v);
            mb.attack = Some(a);
            return;
        }
        let (script, entry) = match gun {
            Gun::Body { .. } => (g.body_script, g.body_entry(v.aim, false)),
            Gun::Pistol(h) => (
                g.pistol_script,
                g.pistol_entry(v.aim, self.level.objects[h].frame),
            ),
        };
        (v.period, v.countdown) = (g.fire_period, 0);
        let mb = &mut self.party[m];
        mb.body.facing = 0;
        v.before = (mb.body.frame, mb.body.facing);
        a.gun = Some(v);
        mb.attack = Some(a);
        self.start_member_script_at(m, script, entry);
        self.member_script_step(m);
    }

    /// One shot (`gun_fire_shot` `$12CDC`, event 1): the burst reload; one charge off the
    /// hand item; the projectile the gun table gives, at the muzzle, toward the aim point;
    /// its sound.
    fn gun_shot(&mut self, m: usize) {
        let Some(g) = self.rules.rules().guns.clone() else {
            return;
        };
        let Some(gun) = self.gun(m) else {
            // the hand no longer holds a gun that fires (retail fires on with whatever is
            // there, a missing barrel reading `$FFFF` damage: D-T4)
            self.end_volley(m);
            return;
        };
        let hand = gun.hand();
        let hand_frame = self.level.objects[hand].frame as i32;
        let mb = &mut self.party[m];
        if mb.gun_burst {
            if mb.gun_reload != 0 {
                mb.gun_reload -= 1;
                return;
            }
            mb.gun_reload = g.burst_reload.at(hand_frame);
        }
        let Some(a) = mb.attack else {
            return;
        };
        let aim = a.gun.map_or(0, |v| v.aim);
        let at = a.point;
        let o = &mut self.level.objects[hand];
        o.charges = (o.charges - g.charge_per_shot).max(0);
        // the gun table (`gun_pick_projectile` `$1307A`)
        let (ty, damage, burst, late) = match gun {
            Gun::Pistol(_) => (g.pistol_shot.clone(), g.pistol_damage, false, false),
            Gun::Body { barrel, .. } => {
                let bf = self.level.objects[barrel].frame as i32;
                let late = g
                    .late_start
                    .iter()
                    .any(|&[b, r]| b == hand_frame.min(3) && r == bf);
                (
                    g.body_shot(hand_frame, bf).to_string(),
                    g.damage(hand_frame, bf),
                    bf == g.burst_barrel,
                    late,
                )
            }
        };
        let mb = &mut self.party[m];
        mb.gun_burst = burst;
        mb.shots += 1;
        let (x, y) = (mb.body.x, mb.body.y);
        let speed = if burst {
            g.shot_speed >> 1
        } else {
            g.shot_speed
        };
        let (vx, vy) = vec_toward(at.0 - x, at.1 - y, speed);
        let def = self.data.types.get(&ty);
        let beh = def.map(|d| d.behaviour).unwrap_or_default();
        let shot = beh.shot.unwrap_or_default();
        let [mx, my] = shot.muzzle[(aim & 7) as usize];
        let mut p = Object {
            beh,
            type_name: ty.clone(),
            x: x + mx as i32,
            y: y + my as i32,
            facing: aim & 7,
            flight: Some(Flight {
                vx,
                vy,
                power: damage,
                shooter: None,
                wait: shot.wait,
                burst,
                late,
                struck: None,
            }),
            by: Some(m),
            ..Object::blank()
        };
        p.prev = (p.x, p.y);
        if let Some(Some(st)) = self.data.sprites.get(&ty)
            && let Some([ex, ey]) = st.extent
        {
            p.extent = (ex as i32, ey as i32);
        }
        self.alloc_object(p);
        let [effect, slot, delay] = g.shot_sound(&ty);
        self.gun_shot_sound(m, effect, slot, delay);
    }

    /// A shot's sound (`gun_shot_sound` `$131D8`): one still pending plays now, and if it
    /// was a delay-0 sound the new shot schedules none; otherwise the new one waits `delay`
    /// passes.
    fn gun_shot_sound(&mut self, m: usize, effect: u8, slot: u8, delay: u8) {
        if let Some(p) = self.gun_sound.take() {
            self.gun_cue(p);
            if p.swallows {
                return;
            }
        }
        let mb = &self.party[m];
        self.gun_sound = Some(ShotSound {
            effect,
            slot,
            countdown: delay as i8,
            swallows: delay == 0,
            at: (mb.body.x, mb.body.y),
            level: mb.level,
        });
    }

    /// The pending shot sound's count, at the start of a game tick (`gun_sound_tick`
    /// `$131AE`, before the objects tick): it plays when the count goes below 0.
    pub(crate) fn gun_sound_tick(&mut self) {
        let Some(mut p) = self.gun_sound.take() else {
            return;
        };
        p.countdown -= 1;
        if p.countdown < 0 {
            self.gun_cue(p);
        } else {
            self.gun_sound = Some(p);
        }
    }

    fn gun_cue(&mut self, p: ShotSound) {
        self.cue(Cue {
            sound: Sound::GunShot,
            effect: p.effect,
            slot: Some(p.slot),
            at: p.at,
            level: p.level,
            tick: self.tick,
        });
    }

    // ------------------------------------------------------------------------------------
    // Projectiles

    /// A gun projectile's tick (its `Shot`), every game tick.
    pub(crate) fn shot_tick(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let (Some(s), Some(mut f)) = (o.beh.shot, o.flight) else {
            return;
        };
        let remove = |o: &mut Object| {
            o.gone = true;
            o.hidden = true;
            o.lit = false;
        };
        // the launch wait at frame 0 (`+0x29`)
        if f.wait > 0 {
            f.wait -= 1;
            o.flight = Some(f);
            if f.wait > 0 {
                return;
            }
            o.frame = s.fly[0] + f.late as u16;
            if !s.step_at_launch {
                return;
            }
        } else if s.stream {
            // a stream (`tflame+$B4`, `tfraz1+$AC`): in burst its frame climbs in flight too,
            // up to its range; otherwise it flies at frame 0 or 1 and fades from 2
            let fading = if f.burst {
                f.struck.is_some()
            } else {
                o.frame >= 2
            };
            if fading || f.burst {
                o.frame += 1;
                if o.frame >= s.end {
                    remove(o);
                    return;
                }
                if fading {
                    return;
                }
            }
        } else if o.frame >= s.hit {
            // the fade (and an area burst's light)
            Self::shot_light(o, &s);
            o.frame += 1;
            if o.frame >= s.end {
                remove(o);
            }
            return;
        } else if s.fly[1] > s.fly[0] {
            o.frame = if o.frame >= s.fly[1] {
                s.fly[0]
            } else {
                o.frame + 1
            };
        }
        // a step through the object scan
        let (from, to) = ((o.x, o.y), (o.x + f.vx, o.y + f.vy));
        let half = collision::half_extents(o);
        let mover = Mover::Other {
            me: Some(i),
            avoids: Avoids::default(),
        };
        let Some(b) = collision::step_check(&mut self.level, &self.party, mover, to, from, half)
        else {
            let o = &mut self.level.objects[i];
            (o.x, o.y) = to;
            return;
        };
        if s.area {
            let o = &mut self.level.objects[i];
            o.frame = s.hit - 1;
            let (at, cell) = ((o.x, o.y), o.cell());
            self.sound(Sound::ShotBurst, at);
            let by = self.level.objects[i].by;
            self.area_effect(cell, f.power, Area::Mine, by);
            let o = &mut self.level.objects[i];
            Self::shot_light(o, &s);
            o.frame = s.hit;
            return;
        }
        let struck = match b {
            Blocker::Object(j) => Some((false, j)),
            Blocker::Member(k) => Some((true, k)),
            Blocker::Wall => None,
        };
        // D-W6: a stream that hits again never hurts the same blocker twice
        if struck.is_none() || struck != f.struck {
            let by = self.level.objects[i].by;
            self.shot_hit(b, f.power, s.min_one, by);
        }
        let o = &mut self.level.objects[i];
        if s.stream {
            f.struck = Some(struck.unwrap_or((false, usize::MAX)));
            o.flight = Some(f);
            o.frame += 1;
            if o.frame >= s.end {
                remove(o);
            }
        } else {
            o.frame = s.hit;
        }
    }

    /// An area burst's light by fade frame (`+0x23`; `+0x15` bit 6 set).
    fn shot_light(o: &mut Object, s: &Shot) {
        if !s.area {
            return;
        }
        let k = o.frame.saturating_sub(s.hit.saturating_sub(1)) as usize;
        let l = s.light.get(k).copied().unwrap_or(0);
        o.lit = true;
        o.glow = Some(Glow {
            intensity: l,
            mark: 0,
        });
    }

    /// A direct hit on what blocked the projectile: a creature (`sentient`) or member with HP
    /// loses `power − T[defence / 10]` (T the arrow table; at least 1 with `min_one`, else
    /// nothing when ≤ 0). No roll, XP or alert. `by`: who fired it (`crate::damage`).
    fn shot_hit(&mut self, b: Blocker, power: i32, min_one: bool, by: Option<usize>) {
        let cut = |w: &World, def: i32| {
            let d = power - w.rules.rules().bow.armour.at(def / 10);
            if min_one { d.max(1) } else { d }
        };
        match b {
            Blocker::Object(j) => {
                let o = &self.level.objects[j];
                let Some(def) = o
                    .monster
                    .as_ref()
                    .filter(|a| o.beh.sentient && a.hp != 0)
                    .map(|a| a.defence as i32)
                else {
                    return;
                };
                let d = cut(self, def);
                if d > 0 {
                    self.damage_monster_by(j, d as u32, by);
                }
            }
            Blocker::Member(k) => {
                if self.party[k].alive() {
                    let d = cut(self, self.armour(k));
                    if d > 0 {
                        self.damage_member_by(k, d as u32, by);
                    }
                }
            }
            Blocker::Wall => {}
        }
    }

    // ------------------------------------------------------------------------------------
    // Recharge points

    /// Item `it` is one a recharge point refills (`Guns::recharges`).
    pub(crate) fn rechargeable(&self, it: &Object) -> bool {
        self.rules
            .rules()
            .guns
            .as_ref()
            .is_some_and(|g| g.recharges.contains(&it.type_name))
    }

    /// A recharge point's use (`twcharge+$13E`): an item it refills is filled to its maximum
    /// and the machine spends a use; spent (`+$182`), it shows its last frame and goes dark.
    /// Anything else, or a spent machine, does nothing.
    pub(crate) fn recharge(&mut self, i: usize, it: usize) {
        if self.level.objects[i].charges <= 0 || !self.rechargeable(&self.level.objects[it]) {
            return;
        }
        let o = &mut self.level.objects[it];
        o.charges = o.max_charges;
        let r = &mut self.level.objects[i];
        r.charges -= 1;
        if r.charges <= 0 {
            r.frame |= 3;
            r.lit = false;
        }
    }
}
