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

use crate::world::{Level, Object};
use serde::Deserialize;

/// A light emitter's record light (module class bit 2; party.md, `light_sources`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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

    /// Recompute the light field (`light_reset` `$B70E` + `light_sources` `$B646`): the base
    /// light (outdoors the day phase's, for now always day: 2; else 0), then every emitter
    /// that shines. Light never darkens a cell. Party light (LIGHT, carried torches) comes
    /// with the party's inventory.
    pub fn relight(&mut self) {
        self.relight_with(std::iter::empty());
    }

    /// `relight`, with more emitters: (cell, glow) pairs from outside the level's object list
    /// (party members' light).
    pub fn relight_with(&mut self, extra: impl IntoIterator<Item = ((i32, i32), Glow)>) {
        let base = if self.daylight { 2 } else { 0 };
        let mut field = vec![base; (self.width * self.height).max(0) as usize];
        let (w, h) = (self.width, self.height);
        let lit = |field: &mut Vec<u8>, x: i32, y: i32, l: u8| {
            if x >= 0 && y >= 0 && x < w && y < h {
                let c = &mut field[(y * w + x) as usize];
                *c = (*c).max(l);
            }
        };
        let sources: Vec<((i32, i32), Glow)> = self
            .objects
            .iter()
            .filter_map(|o| shining(o).map(|g| (o.cell(), g)))
            .chain(extra)
            .collect();
        for ((cx, cy), g) in sources {
            if g.mark != 0 {
                lit(&mut field, cx, cy, g.mark.min(2));
                continue;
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
                    if (dx, dy) == (0, 0) || line_of_sight(self, (cx, cy), (x, y), 0).is_some() {
                        lit(&mut field, x, y, level);
                    }
                }
            }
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
}
