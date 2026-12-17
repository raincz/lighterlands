//! Damage flashes (design.md, Damage shown where it happens; engine.md, Damage marks): the
//! world's hits (`ll_sim::damage`, drained each frame by `World::take_marks`) become flashes
//! of the panels' damage badges, shown in several places at once so that no hit goes
//! unseen:
//! - in the view, over whatever was hit, following it as it is drawn (`Layer`): a creature's
//!   damage on the damage-dealt badge (green: the party's doing, or a monster's own fireball
//!   among its kind), a member's on the damage-taken badge (red, friendly fire too);
//! - on the member's player panel (Shadowlands) or face panel (Shadoworlds' strip), where
//!   retail shows them;
//! - on its sheet (Shadowlands' classic and compact sheets) and on Shadoworlds' inventory
//!   screen: the damage it dealt over its hand, the damage it took by its health bar.
//!
//! A member's damage dealt is all the damage it did to creatures: blows, arrows, shots,
//! thrown items and spells (retail's panel counts the blows alone; D-V21). Hits on the same
//! target within `STACK` seconds of the first add up into one number; a later hit starts a
//! new number. A number stays `HOLD` seconds, then fades out over `FADE` (retail's panel
//! shows a hit for two redraws, about 1/6 s; D-V21). The flashes age only while the world
//! runs, so a hit just before a pause is still there to see.
//!
//! The look is the panels' own: Shadowlands' badges (`ui/panel.json`, `Art::badge`) and
//! Shadoworlds' reticle and block (`ui/strip.json`, `strip::damage_badge`), drawn at the
//! player panel scale in the view.

use crate::player_panel;
use crate::strip::{self, DamageSpec};
use crate::sw_art::Sheet;
use ll_render::glam::Vec3;
use ll_render::ui::{Anchor, Canvas, Overlay};
use ll_render::{Camera, Gpu};
use ll_sim::damage::{Mark, Struck};
use ll_sim::{CELL, World};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Seconds a number shows in full.
pub const HOLD: f32 = 1.0;
/// Seconds it then fades out over.
pub const FADE: f32 = 0.3;
/// Hits on the same target within this many seconds of the first add up.
pub const STACK: f32 = 0.5;
/// The fade's steps (a panel recomposes once a step, not every frame).
pub const FADE_STEPS: u8 = 8;
/// Window pixels between a creature's drawn top and its badge in the view, at the player
/// panel scale (so many retail pixels).
const LIFT: f32 = 2.0;

/// A damage number at its fade: `step` of `FADE_STEPS` (`FADE_STEPS`: in full).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Badge {
    pub amount: u32,
    pub step: u8,
}

impl Badge {
    /// `amount` in full.
    #[cfg(test)]
    pub fn solid(amount: u32) -> Badge {
        Badge {
            amount,
            step: FADE_STEPS,
        }
    }

    /// Its opacity, 0–1.
    pub fn opacity(self) -> f32 {
        self.step as f32 / FADE_STEPS as f32
    }
}

/// What a member's panel and sheet show: the damage it took and the damage it dealt.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Badges {
    pub taken: Option<Badge>,
    pub dealt: Option<Badge>,
}

/// What a flash counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    /// The damage on what was struck: a creature (shown in the view) or a member (taken:
    /// shown in the view, on its panel and sheet).
    On(Struck),
    /// The damage member `m` dealt to creatures (on its panel and sheet).
    Dealt(usize),
}

/// One number on its way.
#[derive(Clone, Copy, Debug)]
struct Flash {
    key: Key,
    amount: u32,
    /// Seconds since the first hit counted, and since the last.
    first: f32,
    age: f32,
    /// The level of the hit, and where the struck creature was last drawn (position units)
    /// with its sprite's height above its feet (retail pixels): where its badge stays when
    /// it is gone.
    level: usize,
    at: (i32, i32),
    top: f32,
}

impl Flash {
    fn badge(&self) -> Option<Badge> {
        let left = 1.0 - (self.age - HOLD).max(0.0) / FADE;
        let step = (left * FADE_STEPS as f32)
            .ceil()
            .clamp(0.0, FADE_STEPS as f32) as u8;
        (step > 0).then_some(Badge {
            amount: self.amount,
            step,
        })
    }
}

/// The numbers on their way (the App's: the game's, not the window's).
#[derive(Default)]
pub struct Flashes {
    flashes: Vec<Flash>,
}

impl Flashes {
    /// Take in the world's hits, `now` the world's tick at `hz` ticks a second: a hit is as
    /// old as the ticks since it (a shot's numbers from its last ticks show).
    pub fn add(&mut self, marks: &[Mark], now: u64, hz: f32) {
        for k in marks {
            let age = now.saturating_sub(k.tick) as f32 / hz.max(1.0);
            let dealt = match (k.struck, k.by) {
                (Struck::Object { .. }, Some(m)) => Some(Key::Dealt(m)),
                _ => None,
            };
            for key in [Some(Key::On(k.struck)), dealt].into_iter().flatten() {
                self.hit(key, k, age);
            }
        }
    }

    fn hit(&mut self, key: Key, k: &Mark, age: f32) {
        let fresh = Flash {
            key,
            amount: k.amount,
            first: age,
            age,
            level: k.level,
            at: k.at,
            top: 0.0,
        };
        match self.flashes.iter_mut().find(|f| f.key == key) {
            Some(f) if f.first < STACK && f.age <= HOLD + FADE => {
                f.amount = f.amount.saturating_add(k.amount);
                f.age = f.age.min(age);
            }
            Some(f) => {
                *f = Flash {
                    top: f.top,
                    ..fresh
                }
            }
            None => self.flashes.push(fresh),
        }
    }

    /// `dt` seconds of play: the numbers age, those faded out go.
    pub fn tick(&mut self, dt: f32) {
        for f in &mut self.flashes {
            f.first += dt;
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < HOLD + FADE);
    }

    /// Forget every number (a new or loaded game: its indices are another world's).
    pub fn clear(&mut self) {
        self.flashes.clear();
    }

    fn get(&self, key: Key) -> Option<Badge> {
        self.flashes
            .iter()
            .find(|f| f.key == key)
            .and_then(Flash::badge)
    }

    /// Member `m`'s numbers.
    pub fn member(&self, m: usize) -> Badges {
        Badges {
            taken: self.get(Key::On(Struck::Member(m))),
            dealt: self.get(Key::Dealt(m)),
        }
    }

    /// The first `n` members' numbers.
    pub fn members(&self, n: usize) -> Vec<Badges> {
        (0..n).map(|m| self.member(m)).collect()
    }
}

// ----------------------------------------------------------------------------------------
// The badges' art

/// Shadoworlds' damage displays (`ui/strip.json` → `panel`).
#[derive(Deserialize)]
struct StripLayout {
    panel: StripPanel,
}

#[derive(Deserialize)]
struct StripPanel {
    damage_taken: DamageSpec,
    damage_dealt: DamageSpec,
}

/// The bake's damage badges: Shadowlands' panel art or Shadoworlds' strip art.
pub struct Art(Look);

enum Look {
    Panel(Box<player_panel::Art>),
    Strip(Box<(Sheet, StripLayout)>),
}

impl Art {
    /// The bake's, if it has either.
    pub fn load(dir: &Path) -> Option<Art> {
        if let Some(a) = player_panel::Art::load(dir) {
            return Some(Art(Look::Panel(Box::new(a))));
        }
        Sheet::load::<StripLayout>(dir, "strip").map(|(s, l)| Art(Look::Strip(Box::new((s, l)))))
    }

    /// Number `v` on its badge (`taken`: the damage-taken one), in level palette `palette`.
    pub fn badge(&mut self, taken: bool, v: u32, palette: u16) -> Option<Canvas> {
        match &mut self.0 {
            Look::Panel(a) => a.badge(taken, v, palette),
            Look::Strip(b) => {
                let (sheet, l) = &mut **b;
                let d = if taken {
                    &l.panel.damage_taken
                } else {
                    &l.panel.damage_dealt
                };
                strip::damage_badge(sheet, d, v)
            }
        }
    }
}

/// Draw `src` over `dst` with its top-left at (x, y), at opacity `k` (1: its pixels as they
/// are; less: mixed with what is under them, or over the transparent, translucent).
pub fn blend(dst: &mut Canvas, src: &Canvas, x: i32, y: i32, k: f32) {
    let k = k.clamp(0.0, 1.0);
    for sy in 0..src.h {
        for sx in 0..src.w {
            let [r, g, b, a] = src.pixel(sx, sy);
            if a < 128 {
                continue;
            }
            let (dx, dy) = (x + sx, y + sy);
            if k >= 1.0 {
                dst.put(dx, dy, [r, g, b]);
                continue;
            }
            let [dr, dg, db, da] = dst.pixel(dx, dy);
            let mix = |s: u8, d: u8| (d as f32 + (s as f32 - d as f32) * k).round() as u8;
            if da == 0 {
                dst.put(dx, dy, [r, g, b]);
                dst.set_alpha(dx, dy, (255.0 * k).round() as u8);
            } else {
                dst.put(dx, dy, [mix(r, dr), mix(g, dg), mix(b, db)]);
                dst.set_alpha(dx, dy, da.max((255.0 * k).round() as u8));
            }
        }
    }
}

/// The first and last columns of `c` with a pixel drawn (a badge's picture inside its
/// canvas); None if it is empty.
pub fn opaque_columns(c: &Canvas) -> Option<(i32, i32)> {
    let drawn = |x: i32| (0..c.h).any(|y| c.pixel(x, y)[3] >= 128);
    let first = (0..c.w).find(|&x| drawn(x))?;
    let last = (0..c.w).rev().find(|&x| drawn(x))?;
    Some((first, last))
}

// ----------------------------------------------------------------------------------------
// In the view

/// The flashes over the creatures and members in the view: one overlay each, kept for
/// reuse.
pub struct Layer {
    art: Option<Art>,
    overlays: Vec<Overlay>,
    shown: usize,
    dir: PathBuf,
    format: ll_render::wgpu::TextureFormat,
}

impl Layer {
    pub fn new(dir: &Path, format: ll_render::wgpu::TextureFormat) -> Layer {
        Layer {
            art: Art::load(dir),
            overlays: Vec::new(),
            shown: 0,
            dir: dir.to_path_buf(),
            format,
        }
    }

    /// Place this frame's badges: over each creature or member of the level shown that was
    /// hit (its drawn position, `Camera::tick_alpha`), above its sprite, at `scale` window
    /// pixels per retail pixel; none off the window. A creature gone since keeps its badge
    /// where it was last drawn.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        cam: &Camera,
        flashes: &mut Flashes,
        size: (u32, u32),
        scale: u32,
    ) {
        self.shown = 0;
        let Some(art) = self.art.as_mut() else {
            return;
        };
        let (w, h) = size;
        let vp = cam.view_proj(w, h);
        let pal = world.data.levels[world.level.index].palette;
        let s = scale.max(1) as f32;
        for f in &mut flashes.flashes {
            let Key::On(struck) = f.key else { continue };
            let Some(b) = f.badge() else { continue };
            // a creature's badge stays on the level it was hit on; a member's follows the
            // member (a pit fall marks the level fallen from, then lands it on the next)
            if !matches!(struck, Struck::Member(_)) && f.level != world.level.index {
                continue;
            }
            let taken = matches!(struck, Struck::Member(_));
            match struck {
                Struck::Member(m) => {
                    let Some(mb) = (world.party.get(m)).filter(|mb| mb.level == world.level.index)
                    else {
                        continue;
                    };
                    f.at = ll_render::drawn_at(mb, cam.tick_alpha);
                    f.top = sprite_top(world, &mb.body);
                }
                Struck::Object { index, id } => {
                    if let Some(o) = world.level.objects.get(index)
                        && o.id == id
                        && !o.gone
                    {
                        f.at = ll_render::object_drawn_at(o, cam.tick_alpha).unwrap_or((o.x, o.y));
                        f.top = sprite_top(world, o);
                    }
                }
            }
            let q = vp.project_point3(Vec3::new(
                f.at.0 as f32 / CELL as f32,
                0.0,
                f.at.1 as f32 / CELL as f32,
            ));
            let (fx, fy) = ((q.x + 1.0) * 0.5 * w as f32, (1.0 - q.y) * 0.5 * h as f32);
            if !(0.0..w as f32).contains(&fx) || !(0.0..h as f32).contains(&fy) {
                continue;
            }
            let Some(c) = art.badge(taken, b.amount, pal) else {
                continue;
            };
            let (bw, bh) = (c.w as f32 * s, c.h as f32 * s);
            let x = fx - bw / 2.0;
            let y = fy - f.top * cam.zoom - LIFT * s - bh;
            if x + bw < 0.0 || y + bh < 0.0 {
                continue;
            }
            if self.overlays.len() <= self.shown {
                match Overlay::new(gpu, &self.dir, self.format) {
                    Ok(o) => self.overlays.push(o),
                    Err(e) => {
                        eprintln!("damage badge: {e:#}");
                        return;
                    }
                }
            }
            let ov = &mut self.overlays[self.shown];
            ov.anchor = Anchor::At(x.round() as i32, y.round() as i32);
            ov.scale = Some(s);
            ov.opacity = b.opacity();
            ov.set_canvas(gpu, Some(&c));
            self.shown += 1;
        }
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        for ov in &self.overlays[..self.shown] {
            ov.draw(gpu, view, w, h, 1.0);
        }
    }
}

/// How high object `o`'s current frame reaches above its feet, in retail pixels (the
/// renderer's `h − y_off`); a member's height if its frame isn't known.
fn sprite_top(world: &World, o: &ll_sim::Object) -> f32 {
    const DEFAULT: f32 = 40.0;
    let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
        return DEFAULT;
    };
    let f = st.facing(o.facing as usize);
    st.facings
        .get(f)
        .and_then(|fs| fs.get(o.frame as usize).or(fs.first()))
        .and_then(|i| i.as_ref())
        .map_or(DEFAULT, |i| (i.h as i32 - i.y_off as i32) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(struck: Struck, amount: u32, by: Option<usize>, tick: u64) -> Mark {
        Mark {
            struck,
            amount,
            by,
            level: 0,
            at: (0, 0),
            tick,
        }
    }

    const ORC: Struck = Struck::Object { index: 7, id: 3 };

    /// A creature hit by member 1 flashes on itself and as member 1's damage dealt; a
    /// member hit flashes as its damage taken. Hits within `STACK` add up; a later one
    /// starts a new number.
    #[test]
    fn hits_add_up_then_start_anew() {
        let mut f = Flashes::default();
        f.add(&[mark(ORC, 5, Some(1), 0)], 0, 10.0);
        f.add(&[mark(Struck::Member(0), 3, None, 0)], 0, 10.0);
        assert_eq!(f.member(1).dealt, Some(Badge::solid(5)));
        assert_eq!(f.member(1).taken, None);
        assert_eq!(f.member(0).taken, Some(Badge::solid(3)));
        assert_eq!(f.get(Key::On(ORC)), Some(Badge::solid(5)));
        f.tick(STACK / 2.0);
        f.add(&[mark(ORC, 4, Some(1), 0)], 0, 10.0);
        assert_eq!(f.member(1).dealt, Some(Badge::solid(9)), "within STACK");
        f.tick(STACK);
        f.add(&[mark(ORC, 2, Some(1), 0)], 0, 10.0);
        assert_eq!(f.member(1).dealt, Some(Badge::solid(2)), "a new number");
    }

    /// A number holds `HOLD` seconds in full, fades out over `FADE`, then goes; a hit's age
    /// counts from its tick.
    #[test]
    fn hold_then_fade() {
        let mut f = Flashes::default();
        f.add(&[mark(Struck::Member(2), 7, None, 0)], 0, 10.0);
        f.tick(HOLD);
        assert_eq!(f.member(2).taken, Some(Badge::solid(7)));
        f.tick(FADE / 2.0);
        let b = f.member(2).taken.unwrap();
        assert!(b.step > 0 && b.step < FADE_STEPS, "{b:?}");
        f.tick(FADE);
        assert_eq!(f.member(2).taken, None);
        assert!(f.flashes.is_empty());
        // ten ticks at 10 Hz: a second old already
        f.add(&[mark(Struck::Member(2), 7, None, 0)], 10, 10.0);
        f.tick(FADE / 2.0);
        assert!(f.member(2).taken.is_some_and(|b| b.step < FADE_STEPS));
    }

    /// Friendly fire: a member hit by another is that member's damage taken, not the
    /// shooter's damage dealt.
    #[test]
    fn friendly_fire_is_taken_not_dealt() {
        let mut f = Flashes::default();
        f.add(&[mark(Struck::Member(1), 6, Some(0), 0)], 0, 10.0);
        assert_eq!(f.member(1).taken, Some(Badge::solid(6)));
        assert_eq!(f.member(0).dealt, None);
    }

    /// `blend` in full puts the source's pixels; at half it mixes them with what is under
    /// them, and over the transparent leaves them half transparent.
    #[test]
    fn blending() {
        let mut src = Canvas::new(1, 1);
        src.put(0, 0, [200, 0, 0]);
        let mut dst = Canvas::new(2, 1);
        dst.put(0, 0, [0, 0, 100]);
        blend(&mut dst, &src, 0, 0, 1.0);
        assert_eq!(dst.pixel(0, 0), [200, 0, 0, 255]);
        dst.put(0, 0, [0, 0, 100]);
        blend(&mut dst, &src, 0, 0, 0.5);
        assert_eq!(dst.pixel(0, 0), [100, 0, 50, 255]);
        blend(&mut dst, &src, 1, 0, 0.5);
        assert_eq!(dst.pixel(1, 0), [200, 0, 0, 128]);
    }
}
