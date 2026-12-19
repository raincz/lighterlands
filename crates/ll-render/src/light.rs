//! The picture's light: a lightmap of the sim's light field (`ll_sim::light::paint_field`),
//! a few texels per cell, and the walls the shader samples it around.
//!
//! The sim's light sources are the one model (design.md, Light: one model for play and
//! picture): the lightmap lights only the cells play lights, with a smooth falloff inside
//! them, so where play is dark the picture is black. For smooth motion the renderer moves
//! each source to where its owner is drawn between ticks and eases its intensity; the cells
//! it lights stay the sim's.
//!
//! The shader (`field_at` in shader.wgsl) samples the lightmap bilinearly but never across a
//! closed edge: of the four texels around a point it keeps those whose cell can be reached
//! from the point's own cell in one step (`step_open`, the sim's cell step), and weighs
//! them anew. `sample` here is the same, on the CPU, for tests.

use ll_sim::light::{Falloff, LightKind, LightOwner, LightSource};
use ll_sim::world::Level;
use ll_sim::{CELL, World};
use std::collections::HashMap;

/// Lightmap texels per cell, each way.
pub const SUB: usize = 4;

/// How long the picture takes to follow a change in a light (a torch lit or put out, LIGHT
/// rising or fading, a burst coming or going), as an exponential time constant in seconds:
/// the sim changes them in steps of a tick.
const EASE_SECONDS: f32 = 0.09;

/// Below this a fading light is dropped.
const GONE: f32 = 0.01;

/// The picture's falloff (`Falloff`; the sim's defaults).
pub fn falloff() -> Falloff {
    Falloff::default()
}

/// A light's colour, by what gives it (design.md, Light: colour).
pub fn tint(kind: LightKind) -> [f32; 3] {
    match kind {
        LightKind::Fire => [1.0, 0.86, 0.64],
        LightKind::Magic => [0.94, 0.96, 1.0],
        LightKind::Spell => [1.0, 0.78, 0.5],
        LightKind::Mark => [0.8, 0.88, 1.0],
    }
}

/// The lights the picture shows, easing towards the sim's: each light's intensity
/// (`LightSource::shown`) and how much of it shows (`LightSource::fade`), so a light comes
/// on from nothing and goes out to nothing.
#[derive(Default)]
pub struct LightEase {
    shown: HashMap<LightOwner, LightSource>,
    clock: Option<(std::time::Instant, usize)>,
}

impl LightEase {
    /// Ease `sources` towards the sim's (the first frame on a level shows them as they are),
    /// and append the lights that are gone while they fade out: as they last were, so they
    /// light the cells they last lit until faded (D-L7).
    pub fn ease(&mut self, sources: &mut Vec<LightSource>, level: usize) {
        let now = std::time::Instant::now();
        let dt = match self.clock {
            Some((t, l)) if l == level => (now - t).as_secs_f32(),
            _ => {
                self.shown.clear();
                f32::INFINITY
            }
        };
        self.clock = Some((now, level));
        self.step(sources, 1.0 - (-dt / EASE_SECONDS).exp(), dt.is_finite());
    }

    /// `ease` by a fraction `k` of the way; `fresh`: a light not seen before rises from
    /// nothing (else it starts as it is).
    fn step(&mut self, sources: &mut Vec<LightSource>, k: f32, fresh: bool) {
        let toward = |from: f32, to: f32, snap: f32| {
            let v = from + (to - from) * k;
            if (v - to).abs() < snap { to } else { v }
        };
        let mut next = HashMap::with_capacity(sources.len());
        for s in sources.iter_mut() {
            let target = s.glow.intensity as f32;
            let (shown, fade) = match self.shown.get(&s.owner) {
                Some(p) => (p.shown, p.fade),
                None if fresh => (0.0, 0.0),
                None => (target, 1.0),
            };
            s.shown = toward(shown, target, 0.05);
            s.fade = toward(fade, 1.0, 0.005);
            next.insert(s.owner, *s);
        }
        for (owner, mut s) in self.shown.drain() {
            if next.contains_key(&owner) {
                continue;
            }
            s.fade = toward(s.fade, 0.0, 0.0);
            if s.fade > GONE {
                sources.push(s);
                next.insert(owner, s);
            }
        }
        self.shown = next;
    }
}

/// The world's light sources as drawn: party members' lights, and the torches they carry,
/// at the member's drawn position (`drawn_at`), `alpha` of the way between ticks.
pub fn drawn_sources(world: &World, alpha: f32) -> Vec<LightSource> {
    let mut carrier: HashMap<usize, usize> = HashMap::new();
    for (k, m) in world.party.iter().enumerate() {
        if m.level == world.level.index {
            for &i in m.slots.iter().flatten() {
                carrier.insert(i, k);
            }
        }
    }
    let mut out = world.light_sources();
    for s in &mut out {
        let member = match s.owner {
            LightOwner::Member(k) | LightOwner::Spell(k) => Some(k),
            LightOwner::Object(i) => carrier.get(&i).copied(),
        };
        if let Some(m) = member.and_then(|k| world.party.get(k)) {
            let (x, y) = crate::drawn_at(m, alpha);
            s.at = (x as f32 / CELL as f32, y as f32 / CELL as f32);
        } else if let LightOwner::Object(i) = s.owner
            && let Some(o) = world.level.objects.get(i)
            && let Some((x, y)) = crate::object_drawn_at(o, alpha)
        {
            // a shining missile or creature: its light where it is drawn
            s.at = (x as f32 / CELL as f32, y as f32 / CELL as f32);
        }
    }
    out
}

/// The lightmap of `sources` on `lvl`: rgb light per texel, `SUB`×`SUB` texels per cell,
/// row-major (`lvl.width·SUB` wide). No base light: the shader adds the day's.
pub fn lightmap(lvl: &Level, sources: &[LightSource], fall: &Falloff) -> Vec<[f32; 3]> {
    let n = (lvl.width.max(0) * lvl.height.max(0)) as usize * SUB * SUB;
    let mut map = vec![[0.0f32; 3]; n];
    ll_sim::light::paint_field(lvl, sources, fall, SUB, |i, v, s| {
        let t = tint(s.kind);
        for c in 0..3 {
            map[i][c] += v * t[c];
        }
    });
    map
}

/// Light the cells with no floor (beyond the level's walls, open sky) fully: on a space
/// level (the bake's `sky`) the station's outside faces the light of a sun, so its outer
/// walls and the doors in them show their art (retail draws them black; D-V20). A render
/// matter only: the simulation's cell light, which creatures read, is untouched.
pub fn light_space(lvl: &Level, map: &mut [[f32; 3]]) {
    let w = lvl.width.max(0) as usize;
    for (k, t) in lvl.tiles.iter().enumerate() {
        if t.floor.is_some() {
            continue;
        }
        let (cx, cy) = (k % w.max(1), k / w.max(1));
        for sy in 0..SUB {
            for sx in 0..SUB {
                let i = (cy * SUB + sy) * w * SUB + cx * SUB + sx;
                if let Some(v) = map.get_mut(i) {
                    *v = [1.0; 3];
                }
            }
        }
    }
}

/// The lightmap as RGBA16F texels (alpha 1).
pub fn to_f16(map: &[[f32; 3]]) -> Vec<u16> {
    let one = f16(1.0);
    map.iter()
        .flat_map(|c| [f16(c[0]), f16(c[1]), f16(c[2]), one])
        .collect()
}

/// An f32 as IEEE half bits, for non-negative light values (tiny ones flush to 0, huge
/// ones to the largest half).
pub fn f16(v: f32) -> u16 {
    if v.is_nan() || v <= 6.104e-5 {
        return 0;
    }
    if v >= 65504.0 {
        return 0x7bff;
    }
    let b = v.to_bits();
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    // round to nearest: carry into the exponent when the mantissa overflows
    let h = ((exp as u32) << 10) + ((man + 0x1000) >> 13);
    h.min(0x7bff) as u16
}

/// The cells' closed edges for the shader: bit 0 the west edge, bit 1 the north edge.
pub fn wall_bits(lvl: &Level) -> Vec<u8> {
    lvl.tiles
        .iter()
        .map(|t| t.block_west as u8 | (t.block_north as u8) << 1)
        .collect()
}

/// One step from cell `c` by `d` (each −1, 0 or 1) through the edges `bits` (`wall_bits`,
/// `w` wide, `h` high; off the map closed): the sim's `step_open`, as the shader has it.
fn step_open(bits: &[u8], w: i32, h: i32, c: (i32, i32), d: (i32, i32)) -> bool {
    let get = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            3
        } else {
            bits[(y * w + x) as usize]
        }
    };
    let straight = |(x, y): (i32, i32), (sx, sy): (i32, i32)| match (sx, sy) {
        (1, 0) => get(x + 1, y) & 1 == 0,
        (-1, 0) => get(x, y) & 1 == 0,
        (0, 1) => get(x, y + 1) & 2 == 0,
        (0, -1) => get(x, y) & 2 == 0,
        _ => true,
    };
    if d.0 == 0 || d.1 == 0 {
        return straight(c, d);
    }
    (straight(c, (d.0, 0)) && straight((c.0 + d.0, c.1), (0, d.1)))
        || (straight(c, (0, d.1)) && straight((c.0, c.1 + d.1), (d.0, 0)))
}

/// The light at floor point `p` (cells) seen from cell `home`, as the shader's `field_at`
/// samples it: bilinear over the four texels around `p`, keeping only those whose cell is
/// `home` or one step from it through an open edge.
pub fn sample(
    map: &[[f32; 3]],
    bits: &[u8],
    (w, h): (i32, i32),
    p: (f32, f32),
    home: (i32, i32),
) -> [f32; 3] {
    let s = SUB as f32;
    let (tx, ty) = (p.0 * s - 0.5, p.1 * s - 0.5);
    let (ix, iy) = (tx.floor() as i32, ty.floor() as i32);
    let (fx, fy) = (tx - tx.floor(), ty - ty.floor());
    let (mut acc, mut sum) = ([0.0f32; 3], 0.0f32);
    for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (x, y) = (ix + ox, iy + oy);
        let wt = if ox == 1 { fx } else { 1.0 - fx } * if oy == 1 { fy } else { 1.0 - fy };
        let cell = (x.div_euclid(SUB as i32), y.div_euclid(SUB as i32));
        let d = (cell.0 - home.0, cell.1 - home.1);
        if d.0.abs() > 1 || d.1.abs() > 1 || (d != (0, 0) && !step_open(bits, w, h, home, d)) {
            continue;
        }
        let tw = w * SUB as i32;
        let v = if x >= 0 && y >= 0 && x < tw && y < h * SUB as i32 {
            map[(y * tw + x) as usize]
        } else {
            [0.0; 3]
        };
        for c in 0..3 {
            acc[c] += wt * v[c];
        }
        sum += wt;
    }
    acc.map(|a| a / sum.max(1e-4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ll_sim::light::Glow;
    use ll_sim::world::Tile;

    fn level(w: i32, h: i32) -> Level {
        let mut tiles = vec![Tile::default(); (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = &mut tiles[(y * w + x) as usize];
                t.block_west = x == 0;
                t.block_north = y == 0;
            }
        }
        Level::test_level(w, h, tiles)
    }

    fn torch(x: f32, y: f32, i: u8) -> LightSource {
        LightSource::new(
            (x * CELL as f32) as i32,
            (y * CELL as f32) as i32,
            Glow {
                intensity: i,
                mark: 0,
            },
            LightKind::Fire,
            LightOwner::Object(0),
        )
    }

    #[test]
    fn half_floats() {
        assert_eq!(f16(0.0), 0);
        assert_eq!(f16(1.0), 0x3c00);
        assert_eq!(f16(0.5), 0x3800);
        assert_eq!(f16(2.0), 0x4000);
        assert_eq!(f16(0.015), 0x23ae);
        assert_eq!(f16(1e9), 0x7bff);
    }

    /// Sampling never carries light across a closed edge: a torch against a wall lights
    /// its side up to the wall line, and the other side gets nothing, at every point along
    /// the wall (the shader's sampling, D-L1).
    #[test]
    fn no_light_through_walls() {
        let mut lvl = level(12, 8);
        for y in 0..8 {
            lvl.tiles[(y * 12 + 6) as usize].block_west = true; // x = 6 closed
        }
        let s = [torch(5.5, 3.5, 0x24)];
        lvl.relight_from(&s);
        let map = lightmap(&lvl, &s, &falloff());
        let bits = wall_bits(&lvl);
        for k in 0..80 {
            let y = 0.05 + k as f32 * 0.1;
            // just east of the wall, seen from the east cell (a wall face, a floor point)
            let east = sample(&map, &bits, (12, 8), (6.01, y), (6, y as i32));
            assert_eq!(east, [0.0; 3], "y {y}");
            let west = sample(&map, &bits, (12, 8), (5.99, y), (5, y as i32));
            if (2.0..5.0).contains(&y) {
                assert!(west[0] > 0.1, "y {y}: {west:?}");
            }
        }
        // in open ground the sampling is smooth: no step between neighbouring points
        let mut last = sample(&map, &bits, (12, 8), (2.0, 3.5), (2, 3));
        for k in 1..35 {
            let x = 2.0 + k as f32 * 0.1;
            let v = sample(&map, &bits, (12, 8), (x, 3.5), (x as i32, 3));
            assert!((v[0] - last[0]).abs() < 0.2, "x {x}: {last:?} → {v:?}");
            last = v;
        }
    }

    /// Easing: the first frame shows the sim's lights; a new light rises from nothing in
    /// brightness and reach; a light that is gone fades out where it was, then is dropped.
    #[test]
    fn easing_in_and_out() {
        let mut e = LightEase::default();
        let mut s = vec![torch(2.5, 2.5, 0x24)];
        e.step(&mut s, 1.0, false);
        assert_eq!((s[0].shown, s[0].fade), (36.0, 1.0));
        let mut new = torch(4.5, 2.5, 0x24);
        new.owner = LightOwner::Member(0);
        let mut s2 = vec![s[0], new];
        e.step(&mut s2, 0.16, true);
        assert_eq!((s2[0].shown, s2[0].fade), (36.0, 1.0));
        assert!(s2[1].shown < 7.0 && s2[1].fade < 0.2, "{:?}", s2[1]);
        // its light at the source is dim on the first frame
        let lvl = level(8, 6);
        let map = lightmap(&lvl, &s2[1..], &falloff());
        assert!(map.iter().all(|c| c[0] < 0.2));
        // the torch goes out: it fades over a few frames where it was, then is gone
        let mut frames = 0;
        let mut last = 1.0;
        loop {
            let mut s3 = vec![new];
            e.step(&mut s3, 0.16, true);
            let Some(old) = s3.iter().find(|x| x.owner == LightOwner::Object(0)) else {
                break;
            };
            assert!(old.fade < last && old.at == (2.5, 2.5));
            last = old.fade;
            frames += 1;
            assert!(frames < 100);
        }
        assert!(frames > 5, "{frames}");
    }
}
