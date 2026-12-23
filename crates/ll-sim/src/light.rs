//! Cell light and line of sight.
//!
//! Line of sight is retail's cell trace (`los_trace` `$15770`, docs/monsters.md, Line of
//! sight), used by the monster AI and, as design.md decides (D-L3), to limit light.
//!
//! The light field holds per cell 0 dark, 1 dim, 2 bright, as retail's map flag bits 0–1
//! (party.md, Light), and drives play: the monsters' light-zone step reads it. It follows
//! design.md's model (D-L2, D-L3) rather than retail's spreading tree: a source of intensity
//! I lights a cell bright when 16·d ≤ I and dim when 16·(d − 1) ≤ I (d = the distance
//! between cell centres in cells), if the cell is in its line of sight. That gives retail's
//! counts exactly for torches (21 bright and 16 dim at `$24`, 13/16 at `$20`, 5/8 at `$10`,
//! 1/8 below) and roughly for brighter sources (29/20 at `$30` against 29/24, 113/36 at `$60`
//! against 113/40; party.md, Spreading). Recomputed every tick, so
//! light follows its source (D-L5).
//!
//! Under the emitters lies the base light (`light_reset` `$B70E`): on an outdoor level (the
//! bake's `daylight`) the day phase's (`DayClock`), else 0.
//!
//! The same sources (`LightSource`, `World::light_sources`) and the same spread make the
//! picture's light field (`paint_field`, `field`): play's lit cells with a smooth falloff
//! inside them (`Falloff`), 0 wherever play is dark (design.md, Light: one model for play
//! and picture; D-L1, D-L7).

use crate::rules::Day;
use crate::world::{Level, Object};
use serde::Deserialize;

/// A day phase (`$358C8`), in retail's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Phase {
    pub const ALL: [Phase; 4] = [Phase::Dawn, Phase::Day, Phase::Dusk, Phase::Night];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Phase {
        Phase::ALL[i % 4]
    }

    pub fn name(self) -> &'static str {
        match self {
            Phase::Dawn => "DAWN",
            Phase::Day => "DAY",
            Phase::Dusk => "DUSK",
            Phase::Night => "NIGHT",
        }
    }

    pub fn parse(s: &str) -> Option<Phase> {
        Phase::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(s))
    }
}

/// Retail's day clock (`$B608`, party.md "Day and night"): a phase and the ticks left in it,
/// counted down at the start of every game tick on any level; at 0 the phase advances
/// (dawn, day, dusk, night, dawn…) and its countdown starts at the phase's length. Lengths
/// and base light come from the rules (`[day]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DayClock {
    pub phase: Phase,
    /// Ticks left in the phase (`$358CE`), 1..=its length.
    pub countdown: u32,
}

impl DayClock {
    /// The beginning of phase `p`.
    pub fn at(day: &Day, p: Phase) -> DayClock {
        DayClock {
            phase: p,
            countdown: day.phase_ticks[p.index()],
        }
    }

    /// A new game's clock: the beginning of the rules' start phase (retail: day, `$3846`).
    pub fn new_game(day: &Day) -> DayClock {
        DayClock::at(day, Phase::from_index(day.start_phase as usize))
    }

    /// One game tick; true when the phase changed (retail sets `light_dirty`).
    pub fn tick(&mut self, day: &Day) -> bool {
        self.countdown = self.countdown.saturating_sub(1);
        if self.countdown > 0 {
            return false;
        }
        *self = DayClock::at(day, Phase::from_index(self.phase.index() + 1));
        true
    }

    /// The phase's base light on an outdoor level: 0 dark, 1 dim, 2 bright.
    pub fn base_light(&self, day: &Day) -> u8 {
        day.base_light[self.phase.index()]
    }

    /// How far into its phase the clock is, 0 at the beginning to 1 at the end; `alpha`
    /// (0-1) moves it on between ticks (the renderer's frame).
    pub fn progress(&self, day: &Day, alpha: f32) -> f32 {
        let len = day.phase_ticks[self.phase.index()].max(1) as f32;
        ((len - self.countdown as f32 + alpha) / len).clamp(0.0, 1.0)
    }
}

/// A light emitter's record light (module class bit 2; party.md, `light_sources`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct Glow {
    /// `+0x23`, or `+0x2D` for creatures.
    pub intensity: u8,
    /// Record `+0x07` bit 3: lights only its own cell, 1 dim (`+0x15` bit 1) or 2 bright;
    /// 0 spreads.
    #[serde(default)]
    pub mark: u8,
}

/// Is the edge on cell (x, y)'s low-x (west) / low-y (north) side closed? Off the map
/// counts as closed.
fn west(lvl: &Level, x: i32, y: i32) -> bool {
    lvl.tile(x, y).is_none_or(|t| t.block_west)
}
fn north(lvl: &Level, x: i32, y: i32) -> bool {
    lvl.tile(x, y).is_none_or(|t| t.block_north)
}

/// One trace step from cell (x, y) by (sx, sy) (each −1, 0 or 1): is it open? A straight
/// step tests the edge it crosses; a diagonal one is open if either L-shaped path around
/// the corner is (`los_step_*` `$158F8-$1599E`).
pub(crate) fn step_open(lvl: &Level, x: i32, y: i32, sx: i32, sy: i32) -> bool {
    let (w, n) = (|a, b| !west(lvl, a, b), |a, b| !north(lvl, a, b));
    match (sx, sy) {
        (1, 0) => w(x + 1, y),
        (-1, 0) => w(x, y),
        (0, 1) => n(x, y + 1),
        (0, -1) => n(x, y),
        (1, -1) => (w(x + 1, y) && n(x + 1, y)) || (n(x, y) && w(x + 1, y - 1)),
        (1, 1) => (n(x, y + 1) && w(x + 1, y + 1)) || (n(x + 1, y + 1) && w(x + 1, y)),
        (-1, 1) => (n(x, y + 1) && w(x, y + 1)) || (n(x - 1, y + 1) && w(x, y)),
        _ => (n(x, y) && w(x, y - 1)) || (n(x - 1, y) && w(x, y)),
    }
}

/// Retail's cell line of sight from cell `from` to cell `to` (`los_trace` `$15770`):
/// `Some(n)`, the number of steps (the larger cell difference), when visible. `range` is
/// the sight range (`+0x2C`), counted down before every step; the target is out of sight
/// when it reaches 0, so it is visible only when `n < range` (0 means 256). Objects, light
/// and sub-cell positions don't matter. Steps go along the major axis, with a diagonal step
/// whenever the 15-bit slope accumulator carries.
pub fn line_of_sight(lvl: &Level, from: (i32, i32), to: (i32, i32), range: u8) -> Option<u32> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (sx, sy) = (dx.signum(), dy.signum());
    let (ax, ay) = (dx.abs(), dy.abs());
    // x-major only when |dx| > |dy|; ties go along y
    let x_major = ax > ay;
    let (n, m) = if x_major { (ax, ay) } else { (ay, ax) };
    if n == 0 {
        return Some(0);
    }
    let slope = (((m + 1) as u32) << 15) / (n + 1) as u32;
    let mut acc = slope >> 1;
    let mut range = range;
    let (mut x, mut y) = from;
    for _ in 0..n {
        range = range.wrapping_sub(1);
        if range == 0 {
            return None;
        }
        acc += slope;
        let (stx, sty) = if acc & 0x8000 != 0 {
            acc &= 0x7fff;
            (sx, sy)
        } else if x_major {
            (sx, 0)
        } else {
            (0, sy)
        };
        if !step_open(lvl, x, y, stx, sty) {
            return None;
        }
        x += stx;
        y += sty;
    }
    Some(n as u32)
}

/// Retail's light tree (`light_tree` `$B932`) as `visibility_flood` (`$C3A4`) walks it at its
/// fixed intensity `$50`: 112 edges, each (parent edge or 255 for the leader's cell, step x,
/// step y), parents first. The tree's nodes whose threshold is above `$50` don't spread, so
/// these are all the edges the flood can take; together they reach the 113 cells of party.md's
/// Visibility (rows 1-7-9-11-11-11-13-11-11-11-9-7-1). Read from the Amiga SKR program.
#[rustfmt::skip]
pub(crate) const VISIBILITY_TREE: [(u8, i8, i8); 112] = [
    (255, 0, -1), (0, 0, -1), (1, 0, -1), (2, 0, -1), (3, 0, -1), (4, 0, -1),
    (3, 1, -1), (3, -1, -1), (255, 1, -1), (8, 0, -1), (9, 0, -1), (10, 0, -1),
    (8, 1, -1), (12, 0, -1), (13, 0, -1), (14, 0, -1), (14, 1, -1), (12, 1, -1),
    (17, 0, -1), (17, 1, -1), (17, 1, 0), (12, 1, 0), (21, 1, 0), (22, 1, -1),
    (22, 1, 0), (8, 1, 0), (25, 1, 0), (26, 1, 0), (255, 1, 0), (28, 1, 0),
    (29, 1, 0), (30, 1, 0), (31, 1, -1), (31, 1, 0), (33, 1, 0), (31, 1, 1),
    (255, 1, 1), (36, 1, 0), (37, 1, 0), (38, 1, 0), (36, 1, 1), (40, 1, 0),
    (41, 1, 0), (42, 1, 0), (42, 1, 1), (40, 1, 1), (45, 1, 0), (45, 1, 1),
    (45, 0, 1), (40, 0, 1), (49, 0, 1), (50, 1, 1), (50, 0, 1), (36, 0, 1),
    (53, 0, 1), (54, 0, 1), (255, 0, 1), (56, 0, 1), (57, 0, 1), (58, 0, 1),
    (59, 1, 1), (59, 0, 1), (61, 0, 1), (59, -1, 1), (255, -1, 1), (64, 0, 1),
    (65, 0, 1), (66, 0, 1), (64, -1, 1), (68, 0, 1), (69, 0, 1), (70, 0, 1),
    (70, -1, 1), (68, -1, 1), (73, 0, 1), (73, -1, 1), (73, -1, 0), (68, -1, 0),
    (77, -1, 0), (78, -1, 1), (78, -1, 0), (64, -1, 0), (81, -1, 0), (82, -1, 0),
    (255, -1, 0), (84, -1, 0), (85, -1, 0), (86, -1, 0), (87, -1, 1), (87, -1, 0),
    (89, -1, 0), (87, -1, -1), (255, -1, -1), (92, 0, -1), (93, 0, -1), (94, 0, -1),
    (92, -1, 0), (96, -1, 0), (97, -1, 0), (92, -1, -1), (99, 0, -1), (100, 0, -1),
    (101, 0, -1), (101, -1, -1), (99, -1, 0), (104, -1, 0), (105, -1, 0), (105, -1, -1),
    (99, -1, -1), (108, 0, -1), (108, -1, 0), (108, -1, -1),
];

/// The cells visible from cell `from` (`visibility_flood` `$C3A4`, party.md Visibility): the
/// cell itself, then every cell the light tree reaches from it at intensity `$50` by steps
/// through open edges (a diagonal step passes if either L-shaped path is open, as light does).
/// At most 113 cells, x and y within 6. Light plays no part: a dark cell is as visible as a
/// lit one (R1_magic_1). Cells off the map count as walled.
pub fn visible_cells(lvl: &Level, from: (i32, i32)) -> Vec<(i32, i32)> {
    let mut reached: [Option<(i32, i32)>; VISIBILITY_TREE.len()] = [None; VISIBILITY_TREE.len()];
    let mut out = vec![from];
    for (e, &(parent, sx, sy)) in VISIBILITY_TREE.iter().enumerate() {
        let at = if parent == 255 {
            Some(from)
        } else {
            reached[parent as usize]
        };
        let Some((x, y)) = at else { continue };
        if lvl.tile(x, y).is_some() && step_open(lvl, x, y, sx as i32, sy as i32) {
            let c = (x + sx as i32, y + sy as i32);
            reached[e] = Some(c);
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// The light an emitter gives while it shines: lit, shown, here and not in transit.
fn shining(o: &Object) -> Option<Glow> {
    let g = o.glow?;
    (o.lit && !o.hidden && !o.gone && o.transit == 0).then_some(g)
}

/// What gives a light. Play doesn't care; the picture gives each its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightKind {
    /// A flame: torches (Shadoworlds' flares), wall torches, a burning creature (the
    /// Incendera).
    Fire,
    /// The LIGHT spell and the wizard's own light.
    Magic,
    /// A steady made light: Shadoworlds' strips and rechargers, any other shining fitting.
    Lamp,
    /// Spell objects and shots: a fireball in flight and its burst, lightning, the UNDEAD
    /// bolt, a gun's area burst.
    Spell,
    /// Other one-cell marks (teleporters, altars).
    Mark,
    /// Shadoworlds' head-lamp beam (`crate::lamp`).
    Beam,
}

/// Who a light belongs to, so the picture can follow it between ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightOwner {
    /// The current level's object with this index.
    Object(usize),
    /// Party member k's own light (the wizard's).
    Member(usize),
    /// Party member k's LIGHT spell.
    Spell(usize),
    /// Party member k's head-lamp beam.
    Lamp(usize),
}

/// How a source reaches its cells (`reach`): retail's spread by its `Glow`, or a head-lamp
/// beam's round spot (`crate::lamp`, D-W19).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Shape {
    #[default]
    Spread,
    /// A round spot at the source's point (`LightSource::at`) of `radius` cells and light
    /// `peak` at its centre (0-1). For play it raises every cell it reaches a step (dark to
    /// dim, dim to bright; retail's beam spreads do the same, `light_spread_dim` `$DF9C`),
    /// and with `bright` lights the cell under it bright.
    Spot {
        radius: f32,
        peak: f32,
        bright: bool,
    },
}

/// How far past a spot's radius a cell's centre may lie and still be one it reaches: its
/// soft edge, so the picture's disc isn't cut by the cells' mask.
pub const SPOT_EDGE: f32 = 0.35;

/// A light source: everything the cell light and the light field are computed from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSource {
    /// The cell it lights from (play: the light spreads from its centre).
    pub cell: (i32, i32),
    /// Where it shines from, in cells (sub-cell; the picture's falloff is centred here).
    pub at: (f32, f32),
    /// Its record light (play).
    pub glow: Glow,
    /// The intensity the picture's falloff uses: `glow.intensity`, or the renderer's eased
    /// value of it.
    pub shown: f32,
    /// How much of its light the picture shows (0-1): 1, or the renderer's fade of a light
    /// coming on or going out.
    pub fade: f32,
    pub kind: LightKind,
    pub owner: LightOwner,
    /// How it reaches its cells (play and picture alike).
    pub shape: Shape,
}

impl LightSource {
    /// A source at position (x, y) in position units, giving `glow`.
    pub fn new(x: i32, y: i32, glow: Glow, kind: LightKind, owner: LightOwner) -> LightSource {
        LightSource {
            cell: (x.div_euclid(crate::CELL), y.div_euclid(crate::CELL)),
            at: (x as f32 / crate::CELL as f32, y as f32 / crate::CELL as f32),
            glow,
            shown: glow.intensity as f32,
            fade: 1.0,
            kind,
            owner,
            shape: Shape::Spread,
        }
    }
}

/// Where source `s` reaches, with its level there (1 dim, 2 bright): `spread` by its glow,
/// or for a beam's spot (`Shape::Spot`) its own cell (2 if `bright`, else 1) and every cell
/// whose centre lies within the radius and `SPOT_EDGE` of its point and that its cell sees
/// (walls cut it as any light), at 1.
pub fn reach(lvl: &Level, s: &LightSource, mut f: impl FnMut(i32, i32, u8)) {
    let Shape::Spot { radius, bright, .. } = s.shape else {
        return spread(lvl, s.cell, s.glow, f);
    };
    let (cx, cy) = s.cell;
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < lvl.width && y < lvl.height;
    let reach = radius + SPOT_EDGE;
    let r = reach.ceil() as i32 + 1;
    for dy in -r..=r {
        for dx in -r..=r {
            let (x, y) = (cx + dx, cy + dy);
            let d = ((x as f32 + 0.5 - s.at.0).powi(2) + (y as f32 + 0.5 - s.at.1).powi(2)).sqrt();
            if !inside(x, y) {
                continue;
            }
            if (dx, dy) == (0, 0) {
                f(x, y, if bright { 2 } else { 1 });
            } else if d <= reach && line_of_sight(lvl, (cx, cy), (x, y), 0).is_some() {
                f(x, y, 1);
            }
        }
    }
}

/// Where a source of `glow` at cell `c` reaches, with its level there (1 dim, 2 bright):
/// `f(x, y, level)` once per reached cell (D-L2, D-L3; see the module comment). Cells off
/// the map are skipped.
pub fn spread(lvl: &Level, (cx, cy): (i32, i32), g: Glow, mut f: impl FnMut(i32, i32, u8)) {
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < lvl.width && y < lvl.height;
    if g.mark != 0 {
        if inside(cx, cy) {
            f(cx, cy, g.mark.min(2));
        }
        return;
    }
    let i = g.intensity as i32;
    // bright: 16·d <= I; dim: 16·(d − 1) <= I, i.e. d <= I/16 + 1
    let r = i / 16 + 1;
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = 256 * (dx * dx + dy * dy);
            let level = if d2 <= i * i {
                2
            } else if d2 <= (i + 16) * (i + 16) {
                1
            } else {
                continue;
            };
            let (x, y) = (cx + dx, cy + dy);
            if inside(x, y)
                && ((dx, dy) == (0, 0) || line_of_sight(lvl, (cx, cy), (x, y), 0).is_some())
            {
                f(x, y, level);
            }
        }
    }
}

/// The picture's light falloff: how bright the light of a source is at a distance, on top
/// of the cell light's shape (design.md, Light: one model for play and picture). A source
/// of intensity I has a bright core out to I/16 cells (play's bright disc), falling from 1
/// at the source to `edge` at its rim, then a dim tail that fades to 0 `reach` cells past
/// play's dim rim (I/16 + 1). It is only ever drawn in cells the source lights for play, so
/// where play is dark the picture is black.
///
/// The falloff is centred on where the source is (`LightSource::at`, which moves smoothly),
/// but the cells it may light are play's. So that their square edges don't show, a cell
/// the source lights fades out towards a neighbour it doesn't light: to 0 at their common
/// edge (`paint_field`). Towards a neighbour behind a closed edge it doesn't fade: light
/// reaches the wall, and the wall stops it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Falloff {
    /// The light at the bright core's rim (0-1).
    pub edge: f32,
    /// The tail's curve: (1 − t)^tail from the core's rim (t 0) to its end (t 1).
    pub tail: f32,
    /// How far past play's dim rim the tail ends, in cells.
    pub reach: f32,
    /// The least light anywhere in a cell the source lights (so a lit cell is never black).
    pub least: f32,
    /// A one-cell mark's light, dim and bright, at its centre.
    pub mark: [f32; 2],
}

impl Default for Falloff {
    fn default() -> Self {
        Falloff {
            edge: 0.55,
            tail: 1.3,
            reach: 0.6,
            least: 0.001,
            mark: [0.3, 0.8],
        }
    }
}

impl Falloff {
    /// The light of a spreading source of intensity `i` at distance `d` cells, before the
    /// cells' mask (0 past the tail).
    pub fn value(&self, i: f32, d: f32) -> f32 {
        let core = (i / 16.0).max(0.0);
        let end = core + 1.0 + self.reach;
        if d <= core {
            let t = d / core.max(1e-6);
            let s = t * t * (3.0 - 2.0 * t);
            1.0 - (1.0 - self.edge) * s
        } else if d < end {
            let t = (d - core) / (end - core);
            self.edge * (1.0 - t).powf(self.tail)
        } else {
            0.0
        }
    }

    /// A one-cell mark of level `level` (1 dim, 2 bright) at distance `d` from its source.
    pub fn mark_value(&self, level: u8, d: f32) -> f32 {
        let peak = self.mark[(level.clamp(1, 2) - 1) as usize];
        let t = (d / 0.75).clamp(0.0, 1.0);
        peak * (1.0 - 0.6 * t * t * (3.0 - 2.0 * t))
    }

    /// The light of a whole cell level, as a base under the sources (0 dark, 1 dim, 2 bright).
    pub fn level_value(&self, level: u8) -> f32 {
        match level {
            0 => 0.0,
            1 => self.edge * 0.5,
            _ => 1.0,
        }
    }
}

/// Paint the light of `sources` into a field of `sub`×`sub` texels per cell (row-major,
/// `level.width·sub` wide): `add(texel, light, source)` for every texel a source lights.
/// A source lights only the texels of the cells it reaches for play (`spread`), with
/// `fall`'s falloff from its `at`, times its `fade`, faded towards the edges its cells
/// share with open neighbours that no source (nor the day) lights, and never less than
/// `fall.least`; so walls cut its light exactly where they cut play's, a cell play keeps
/// dark gets nothing, and where two sources' cells meet there is no seam.
pub fn paint_field(
    lvl: &Level,
    sources: &[LightSource],
    fall: &Falloff,
    sub: usize,
    mut add: impl FnMut(usize, f32, &LightSource),
) {
    let (lw, lh) = (lvl.width.max(0), lvl.height.max(0));
    let w = lw as usize * sub;
    let inv = 1.0 / sub as f32;
    // every source's cells, and which cells any of them (or the day) lights
    let day = lvl.daylight && lvl.day_light > 0;
    let mut any = vec![day; (lw * lh) as usize];
    let reached: Vec<Vec<(i32, i32, u8)>> = sources
        .iter()
        .map(|s| {
            let mut cells = Vec::new();
            reach(lvl, s, |x, y, l| {
                any[(y * lw + x) as usize] = true;
                cells.push((x, y, l));
            });
            cells
        })
        .collect();
    let lit = |x: i32, y: i32| x >= 0 && y >= 0 && x < lw && y < lh && any[(y * lw + x) as usize];
    for (s, cells) in sources.iter().zip(&reached) {
        for &(x, y, level) in cells {
            // per neighbour (dx, dy in −1..=1): does it hold the light here? Yes if some
            // source lights it too, or a closed edge stands between
            let mut holds = [[1.0f32; 3]; 3];
            for (dy, row) in holds.iter_mut().enumerate() {
                for (dx, h) in row.iter_mut().enumerate() {
                    let (sx, sy) = (dx as i32 - 1, dy as i32 - 1);
                    if (sx, sy) != (0, 0) && step_open(lvl, x, y, sx, sy) && !lit(x + sx, y + sy) {
                        *h = 0.0;
                    }
                }
            }
            for ty in 0..sub {
                for tx in 0..sub {
                    let (fx, fy) = ((tx as f32 + 0.5) * inv, (ty as f32 + 0.5) * inv);
                    let (px, py) = (x as f32 + fx, y as f32 + fy);
                    let d = ((px - s.at.0).powi(2) + (py - s.at.1).powi(2)).sqrt();
                    let v = if let Shape::Spot { radius, peak, .. } = s.shape {
                        // a beam's spot: its peak, eased like any light's intensity, out to
                        // a soft rim past its radius
                        let k = s.shown / s.glow.intensity.max(1) as f32;
                        let t = ((d - 0.55 * radius) / (radius + SPOT_EDGE - 0.55 * radius))
                            .clamp(0.0, 1.0);
                        peak * k * (1.0 - t * t * (3.0 - 2.0 * t))
                    } else if s.glow.mark != 0 {
                        fall.mark_value(level, d)
                    } else {
                        fall.value(s.shown, d)
                    } * s.fade.clamp(0.0, 1.0);
                    // the mask, bilinear between the cell centres around the texel: 1 at
                    // this cell's centre, ½ on an edge to an unlit neighbour, made 0 there
                    let (ox, oy) = (if fx < 0.5 { 0 } else { 1 }, if fy < 0.5 { 0 } else { 1 });
                    let (ux, uy) = (fx + 0.5 - ox as f32, fy + 0.5 - oy as f32);
                    let m = (1.0 - ux) * (1.0 - uy) * holds[oy][ox]
                        + ux * (1.0 - uy) * holds[oy][ox + 1]
                        + (1.0 - ux) * uy * holds[oy + 1][ox]
                        + ux * uy * holds[oy + 1][ox + 1];
                    let m = (2.0 * m - 1.0).clamp(0.0, 1.0);
                    let m = m * m * (3.0 - 2.0 * m);
                    let i = (y as usize * sub + ty) * w + x as usize * sub + tx;
                    add(i, (v * m).max(fall.least), s);
                }
            }
        }
    }
}

/// The light field of the level's cell light at `sub`×`sub` texels per cell: the base light
/// (`Falloff::level_value`) plus every source's light (`paint_field`), summed. It is 0
/// exactly in the cells the cell light keeps dark.
pub fn field(lvl: &Level, sources: &[LightSource], fall: &Falloff, sub: usize) -> Vec<f32> {
    let base = fall.level_value(if lvl.daylight { lvl.day_light } else { 0 });
    let mut f = vec![base; (lvl.width.max(0) * lvl.height.max(0)) as usize * sub * sub];
    paint_field(lvl, sources, fall, sub, |i, v, _| f[i] += v);
    f
}

impl Level {
    /// The light of cell (x, y): 0 dark, 1 dim, 2 bright; off the map dark.
    pub fn light(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        self.light
            .get((y * self.width + x) as usize)
            .copied()
            .unwrap_or(0)
    }

    /// The level's own light sources: its objects that shine (`light_sources` `$B646`).
    pub fn sources(&self) -> Vec<LightSource> {
        self.objects
            .iter()
            .enumerate()
            .filter_map(|(k, o)| {
                let g = shining(o)?;
                let kind = if o.beh.spell_effect.is_some() || o.flight.is_some() {
                    LightKind::Spell
                } else if g.mark != 0 {
                    LightKind::Mark
                } else if o.arch == crate::Archetype::Torch || o.beh.monster {
                    LightKind::Fire
                } else {
                    LightKind::Lamp
                };
                Some(LightSource::new(o.x, o.y, g, kind, LightOwner::Object(k)))
            })
            .collect()
    }

    /// Recompute the light field (`light_reset` `$B70E` + `light_sources` `$B646`) from the
    /// level's own sources (`Level::sources`); see `relight_from`.
    pub fn relight(&mut self) {
        let s = self.sources();
        self.relight_from(&s);
    }

    /// Recompute the light field from `sources` (the level's and the party's,
    /// `World::light_sources`): the base light (outdoors the day phase's,
    /// `Level::day_light`; else 0), then every source's spread, and last the head-lamp
    /// beams' raising spreads (`Shape`; retail's `light_member` runs after the level's
    /// sources). Light never darkens a cell.
    pub fn relight_from(&mut self, sources: &[LightSource]) {
        let base = if self.daylight { self.day_light } else { 0 };
        let mut field = vec![base; (self.width * self.height).max(0) as usize];
        let w = self.width;
        for s in sources.iter().filter(|s| s.shape == Shape::Spread) {
            spread(self, s.cell, s.glow, |x, y, l| {
                let c = &mut field[(y * w + x) as usize];
                *c = (*c).max(l);
            });
        }
        for s in sources.iter().filter(|s| s.shape != Shape::Spread) {
            reach(self, s, |x, y, l| {
                let c = &mut field[(y * w + x) as usize];
                *c = if l >= 2 { 2 } else { (*c + 1).min(2) };
            });
        }
        self.light = field;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Tile;

    fn open(w: i32, h: i32) -> Level {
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

    fn count(lvl: &Level, l: u8) -> usize {
        lvl.light.iter().filter(|&&c| c == l).count()
    }

    /// party.md, Spreading: the bright counts of torches and LIGHT, and a torch's dim rim
    /// (P1: at fuel 36, rows 3-5-5-5-3 bright with a rim of 16). Torches match retail exactly;
    /// the brighter sources roughly (D-L2).
    #[test]
    fn light_radii() {
        for (i, bright, dim) in [
            (0x24, 21, 16),
            (0x20, 13, 16),
            (0x10, 5, 8),
            (0x0E, 1, 8),
            (0x30, 29, 20),  // retail 29 / 24
            (0x40, 49, 32),  // retail 57 / 24
            (0x60, 113, 36), // retail 113 / 40
            (0x80, 197, 56), // retail 205 / 48
        ] {
            let mut lvl = open(40, 40);
            let mut o = Object::blank();
            o.x = 20 * 256 + 128;
            o.y = 20 * 256 + 128;
            o.lit = true;
            o.glow = Some(Glow {
                intensity: i,
                mark: 0,
            });
            lvl.objects.push(o);
            lvl.relight();
            assert_eq!((count(&lvl, 2), count(&lvl, 1)), (bright, dim), "{i:#x}");
        }
    }

    /// monsters.md, Line of sight: visible iff `n < range`; walls block; a diagonal step
    /// passes if either L-shaped path is open.
    #[test]
    fn sight_range_and_walls() {
        let mut lvl = open(40, 10);
        assert_eq!(line_of_sight(&lvl, (1, 1), (16, 1), 16), Some(15));
        assert_eq!(line_of_sight(&lvl, (1, 1), (17, 1), 16), None, "n = range");
        assert_eq!(line_of_sight(&lvl, (1, 1), (1, 1), 1), Some(0), "own cell");
        assert_eq!(line_of_sight(&lvl, (1, 1), (2, 1), 1), None);
        assert_eq!(
            line_of_sight(&lvl, (1, 1), (30, 5), 0),
            Some(29),
            "0 is 256"
        );
        // a wall on (5,1)'s west edge blocks the row, not the row below
        lvl.tiles[40 + 5].block_west = true;
        assert_eq!(line_of_sight(&lvl, (1, 1), (8, 1), 64), None);
        assert_eq!(line_of_sight(&lvl, (1, 2), (8, 2), 64), Some(7));
        // a diagonal past one closed corner edge still passes by the other path
        let mut lvl = open(10, 10);
        lvl.tiles[(3 * 10 + 4) as usize].block_west = true; // (4,3) west
        assert_eq!(line_of_sight(&lvl, (3, 3), (4, 4), 64), Some(1));
        lvl.tiles[(4 * 10 + 3) as usize].block_north = true; // (3,4) north
        lvl.tiles[(4 * 10 + 4) as usize].block_west = true; // (4,4) west
        assert_eq!(
            line_of_sight(&lvl, (3, 3), (4, 4), 64),
            None,
            "both paths shut"
        );
    }

    fn source(x: f32, y: f32, intensity: u8, mark: u8) -> LightSource {
        LightSource::new(
            (x * 256.0) as i32,
            (y * 256.0) as i32,
            Glow { intensity, mark },
            LightKind::Fire,
            LightOwner::Object(0),
        )
    }

    /// A head-lamp spot (D-W19): it raises every cell it reaches a step (dark to dim, dim to
    /// bright) after the level's sources, lights the cell under it bright when `bright`,
    /// reaches the cells whose centres lie within its radius and soft edge, and walls cut it.
    #[test]
    fn spots_raise_a_step() {
        let mut lvl = open(20, 20);
        let mut beam = source(10.5, 10.5, 64, 0);
        beam.shape = Shape::Spot {
            radius: 1.0,
            peak: 0.5,
            bright: false,
        };
        // a dim mark on (11, 10)
        let dim = source(11.5, 10.5, 0, 1);
        lvl.relight_from(&[beam, dim]);
        assert_eq!(lvl.light(10, 10), 1);
        assert_eq!(lvl.light(11, 10), 2, "dim raised to bright");
        assert_eq!(lvl.light(11, 11), 0, "1.41 from the point: outside 1.35");
        assert_eq!(lvl.light(12, 10), 0);
        beam.shape = Shape::Spot {
            radius: 1.8,
            peak: 0.4,
            bright: true,
        };
        lvl.relight_from(&[beam]);
        assert_eq!(lvl.light(10, 10), 2, "the cell under it bright");
        // (12, 10) is 2 from the point, (12, 11) 2.24: the reach is 1.8 + 0.35
        assert_eq!(
            (lvl.light(12, 10), lvl.light(11, 11), lvl.light(12, 11)),
            (1, 1, 0)
        );
        assert_eq!(lvl.light(13, 10), 0);
        // a wall west of x = 10 cuts the cells beyond it
        lvl.tiles[10 * 20 + 10].block_west = true;
        lvl.relight_from(&[beam]);
        assert_eq!((lvl.light(9, 10), lvl.light(8, 10)), (0, 0));
    }

    /// A 30×20 level with a room wall: x = 12 closed from y 0 to 13, a door gap at y 14,
    /// and a pillar's edges at (5,5).
    fn walled() -> Level {
        let mut lvl = open(30, 20);
        for y in 0..14 {
            lvl.tiles[(y * 30 + 12) as usize].block_west = true;
        }
        lvl.tiles[5 * 30 + 5].block_west = true;
        lvl.tiles[5 * 30 + 5].block_north = true;
        lvl
    }

    /// The picture's light field is play's cell light made continuous: 0 in every texel of
    /// a dark cell, above 0 in every texel of a lit one (design.md, Light: one model).
    #[test]
    fn field_dark_exactly_where_cells_are() {
        let sub = 4;
        let fall = Falloff::default();
        for sources in [
            vec![source(8.5, 6.5, 0x24, 0)],
            vec![source(11.9, 3.1, 0x60, 0)],
            vec![source(4.2, 4.8, 0x30, 0), source(14.5, 14.5, 0x10, 0)],
            vec![
                source(2.5, 2.5, 0, 0),
                source(20.3, 3.7, 0, 2),
                source(25.5, 9.5, 0, 1),
            ],
            vec![source(11.5, 14.5, 0x40, 0)],
        ] {
            let mut lvl = walled();
            lvl.relight_from(&sources);
            let f = field(&lvl, &sources, &fall, sub);
            let w = 30 * sub;
            for cy in 0..20 {
                for cx in 0..30 {
                    let cell = lvl.light(cx, cy);
                    for ty in 0..sub {
                        for tx in 0..sub {
                            let v = f[(cy as usize * sub + ty) * w + cx as usize * sub + tx];
                            assert_eq!(v > 0.0, cell > 0, "({cx},{cy}) light {cell}: {v}");
                        }
                    }
                }
            }
        }
    }

    /// The field peaks at its source, falls off with distance, and stops at walls where the
    /// cell light does: nothing across the room wall, the far side of the door gap lit only
    /// where play's light passes it.
    #[test]
    fn field_peaks_and_walls() {
        let sub = 4;
        let fall = Falloff::default();
        let at = |f: &[f32], x: f32, y: f32| {
            f[(y * sub as f32) as usize * 30 * sub + (x * sub as f32) as usize]
        };
        let s = [source(10.5, 8.5, 0x24, 0)];
        let mut lvl = walled();
        lvl.relight_from(&s);
        let f = field(&lvl, &s, &fall, sub);
        let peak = f.iter().cloned().fold(0.0, f32::max);
        assert!(
            (at(&f, 10.4, 8.4) - peak).abs() < 0.02,
            "peak at the source"
        );
        assert!(peak <= 1.0 + 1e-6 && peak > 0.95);
        // falls off along the row
        let row: Vec<f32> = (0..4).map(|d| at(&f, 10.4 - d as f32, 8.4)).collect();
        assert!(row.windows(2).all(|p| p[0] > p[1]), "{row:?}");
        // the bright core's rim against the dim tail
        assert!(at(&f, 8.4, 8.4) > 0.4 && at(&f, 7.4, 8.4) < 0.3);
        // across the wall at x = 12: dark, though as near as x = 9
        assert_eq!(lvl.light(12, 8), 0);
        assert_eq!(at(&f, 12.1, 8.5), 0.0);
        assert!(at(&f, 11.9, 8.5) > 0.4);
        // the pillar's corner shadows its far side only where line of sight is cut
        let s = [source(3.5, 3.5, 0x30, 0)];
        lvl.relight_from(&s);
        let g = field(&lvl, &s, &fall, sub);
        for cy in 0..20 {
            for cx in 0..30 {
                let v = at(&g, cx as f32 + 0.5, cy as f32 + 0.5);
                let seen = line_of_sight(&lvl, (3, 3), (cx, cy), 0).is_some();
                if !seen {
                    assert_eq!(v, 0.0, "({cx},{cy}) out of sight");
                }
            }
        }
        // a lit room beyond a wall gets no light through it from a torch outside
        let s = [source(13.5, 6.5, 0x24, 0)];
        lvl.relight_from(&s);
        let g = field(&lvl, &s, &fall, sub);
        assert!((0..12).all(|x| at(&g, x as f32 + 0.5, 6.5) == 0.0));
    }

    /// Where two sources' cells meet, the light doesn't dip at their shared edge: a source
    /// fades out only towards cells no light reaches.
    #[test]
    fn no_seam_between_sources() {
        let sub = 4;
        let fall = Falloff::default();
        let s = [source(2.5, 2.5, 0x24, 0), source(9.5, 2.5, 0x24, 0)];
        let mut lvl = open(14, 6);
        lvl.relight_from(&s);
        // cell 5 is lit by the first only, cell 6 by the second only
        let f = field(&lvl, &s, &fall, sub);
        let at = |x: usize| f[(2 * sub + 2) * 14 * sub + x];
        let low = (5 * sub..7 * sub).map(at).fold(f32::MAX, f32::min);
        assert!(low > 0.08, "seam: {low}");
        // and a fading light dims in brightness, not only in reach
        let mut half = s;
        half[0].fade = 0.5;
        let g = field(&lvl, &half, &fall, sub);
        let i = (2 * sub + 2) * 14 * sub + 2 * sub + 2;
        assert!((g[i] - 0.5 * f[i]).abs() < 0.02, "{} vs {}", g[i], f[i]);
    }

    /// The falloff: 1 at the source, the core's rim at `edge`, then a falling tail that ends
    /// `reach` past play's dim rim; a mark lights about its cell.
    #[test]
    fn falloff_shape() {
        let f = Falloff::default();
        assert_eq!(f.value(36.0, 0.0), 1.0);
        assert!((f.value(36.0, 2.25) - f.edge).abs() < 1e-5);
        assert!(f.value(36.0, 3.25) > 0.0, "play's dim rim is lit");
        assert_eq!(f.value(36.0, 3.25 + f.reach), 0.0);
        let mut last = 2.0;
        for k in 0..40 {
            let v = f.value(36.0, k as f32 * 0.1);
            assert!(v <= last, "monotonic");
            last = v;
        }
        assert!(f.mark_value(2, 0.0) > f.mark_value(1, 0.0));
        assert!(f.mark_value(2, 0.7) > 0.0);
    }
}
