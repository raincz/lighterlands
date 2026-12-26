//! The cutaway: which walls are cut down to an outline so the floor around the leader shows
//! (engine.md, Cutaway; retail's rule in shadoworlds.md, "The cut rule": Shadowlands SKR
//! `$C6FC`, Shadoworlds `$E2FE`, confirmed in the emulator).
//!
//! Retail's fixed view sits toward +y/−x. From the leader's cell (x, y) it cuts:
//! - a block toward the viewer: the north walls of rows y+1..y+5 in columns x−5..x, and the
//!   west walls of columns x..x−4 in rows y..y+5;
//! - along open corridors running away from the viewer: while the leader's cell, then the
//!   next, is open to the north, up to 6 rows, the west walls of columns x..x−5 in that row;
//!   while it is open to the east, up to 6 columns, the north walls of rows y+1..y+6.
//!
//! Our view turns, so the rule is stated per wall family and camera direction. A wall is
//! only ever cut when it stands between the leader and the camera: the camera sees one face,
//! the leader's cell lies wholly on the other side. So a wall whose face both see is never
//! cut. For each family (north edges, west edges):
//! - the camera's side across the wall is the sign of the camera direction on that axis;
//!   the walls cut lie 1..5 edges from the leader's cell on that side;
//! - along the wall, they reach 0..5 cells toward the camera's side, and on the far side as
//!   many cells as the view is turned from retail's diagonal toward this axis (none at
//!   retail's diagonal, 5 when the camera looks straight along the axis);
//! - the corridor runs, 1..6 edges deep, go away from the camera along the wall's axis;
//! - a family seen nearly edge-on (its walls hide nothing) isn't cut.
//!
//! At the default view this is retail's rule exactly. Not copied: retail's screen-fixed
//! diamond that clips the cut (`$E0EE`/`$C540`), since walls off screen don't matter.
//!
//! Nothing on top: a wall comes down only when it stands between the leader and the camera
//! (the way-ahead cut along the leader's facing, 2026-12-17, was dropped on 2026-12-26: walls
//! blinked as the leader turned, e.g. the lone gravestone on level 1 vanished in front of a
//! leader who wanted to read it; D-V17).

use crate::Camera;
use ll_sim::World;

/// How far the block reaches across the walls (edges from the leader's cell).
const DEPTH: i32 = 5;
/// How far it reaches along them, toward the camera's side.
const SPAN: i32 = 5;
/// How far a corridor run reaches, and how deep it cuts.
const RUN: i32 = 6;
/// A family whose axis the camera direction meets below this is seen edge-on.
const EDGE_ON: f32 = 0.05;
/// Bits of a cell in the mask (and in the shader's `wall_map`, shifted up by 2).
pub const CUT_WEST: u8 = 1;
pub const CUT_NORTH: u8 = 2;
/// A tall stairs cell whose doorway wall is cut: drawn as its wireframe.
pub const CUT_STAIRS: u8 = 4;

/// The camera's side across a family of walls, from the camera direction on its axis.
fn side(v: f32) -> i32 {
    if v < 0.0 { -1 } else { 1 }
}

/// The edge line `d` edges from cell coordinate `c` on side `s` (`d` ≥ 1 lies on that side).
fn edge_line(s: i32, c: i32, d: i32) -> i32 {
    if s > 0 { c + d } else { c + 1 - d }
}

/// How many edges edge line `k` lies from cell coordinate `c` on side `s` (`edge_line`'s
/// inverse): 1 or more when it is on that side.
fn depth_of(s: i32, c: i32, k: i32) -> i32 {
    if s > 0 { k - c } else { c + 1 - k }
}

/// Is a family of walls whose axis the camera direction meets at `v` seen face on enough to
/// be cut (not edge-on)?
fn faced(v: f32) -> bool {
    v.abs() >= EDGE_ON
}

/// Does the west (`west`) or north wall edge of cell `(cx, cy)` stand between cell `from` and
/// a camera toward `(bx, by)` (unit length): the camera sees one face, the cell lies wholly on
/// the other side? The cut rule's own side test without its reach: a wall it would cut were
/// `from` near enough (and its family not seen edge-on). `ll_input`'s walk through walls
/// asks it of the walker's cell.
pub fn between(from: (i32, i32), (bx, by): (f32, f32), (cx, cy): (i32, i32), west: bool) -> bool {
    if west {
        faced(bx) && depth_of(side(bx), from.0, cx) >= 1
    } else {
        faced(by) && depth_of(side(by), from.1, cy) >= 1
    }
}

/// The cut walls of the current level, per cell: its west edge, its north edge, and for a
/// stairs cell, the stairs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutMask {
    w: i32,
    h: i32,
    bits: Vec<u8>,
}

impl CutMask {
    /// The cut for the camera (`Camera::cut_from`, else the focus cell); none without the
    /// cutaway.
    pub fn of(world: &World, cam: &Camera) -> CutMask {
        let lvl = &world.level;
        let mut m = CutMask {
            w: lvl.width.max(0),
            h: lvl.height.max(0),
            bits: vec![0; (lvl.width.max(0) * lvl.height.max(0)) as usize],
        };
        if !cam.cutaway {
            return m;
        }
        let from = cam
            .cut_from
            .unwrap_or((cam.focus.x.floor() as i32, cam.focus.y.floor() as i32));
        let back = cam.back();
        let back = (back.x, back.z);
        m.block(from, back, DEPTH, SPAN);
        m.runs(world, from, back);
        m.stairs_of(world);
        m
    }

    /// The block from cell `(x, y)` with the camera toward `(bx, by)`, unit length: per family,
    /// `depth` edges across the walls on the camera's side, along them `span` cells toward
    /// the camera's side and on the far side as many as the view is turned toward the axis.
    fn block(&mut self, (x, y): (i32, i32), (bx, by): (f32, f32), depth: i32, span: i32) {
        let far = |lat: f32, perp: f32| {
            let t = (lat.abs() / perp.abs()).min(1.0);
            (span as f32 * (1.0 - t)).round() as i32
        };
        // north edges: across is y, along is x
        if faced(by) {
            let (sy, sx, far) = (side(by), side(bx), far(bx, by));
            for k in -far..=span {
                for d in 1..=depth {
                    self.set(x + sx * k, edge_line(sy, y, d), CUT_NORTH);
                }
            }
        }
        // west edges: across is x, along is y
        if faced(bx) {
            let (sx, sy, far) = (side(bx), side(by), far(by, bx));
            for k in -far..=span {
                for d in 1..=depth {
                    self.set(edge_line(sx, x, d), y + sy * k, CUT_WEST);
                }
            }
        }
    }

    /// The corridor runs from cell `(x, y)`: away from the camera along each family's axis,
    /// while the cells are open, `RUN` deep.
    fn runs(&mut self, world: &World, (x, y): (i32, i32), (bx, by): (f32, f32)) {
        let lvl = &world.level;
        let open_north = |cx: i32, cy: i32| lvl.tile(cx, cy).is_some_and(|t| !t.block_north);
        let open_west = |cx: i32, cy: i32| lvl.tile(cx, cy).is_some_and(|t| !t.block_west);
        // north edges: the corridor away from the camera along x
        if faced(by) {
            let (sy, sx) = (side(by), side(bx));
            let mut cx = x;
            for _ in 0..RUN {
                let open = if sx > 0 {
                    open_west(cx, y)
                } else {
                    open_west(cx + 1, y)
                };
                if !open {
                    break;
                }
                cx -= sx;
                for d in 1..=RUN {
                    self.set(cx, edge_line(sy, y, d), CUT_NORTH);
                }
            }
        }
        // west edges: along y
        if faced(bx) {
            let (sx, sy) = (side(bx), side(by));
            let mut cy = y;
            for _ in 0..RUN {
                let open = if sy > 0 {
                    open_north(x, cy)
                } else {
                    open_north(x, cy + 1)
                };
                if !open {
                    break;
                }
                cy -= sy;
                for d in 1..=RUN {
                    self.set(edge_line(sx, x, d), cy, CUT_WEST);
                }
            }
        }
    }

    /// Tall stairs go with the wall their doorway is cut through (render.rs: the north wall
    /// of their cell, or mirrored the west wall of the cell east of it).
    fn stairs_of(&mut self, world: &World) {
        for o in &world.level.objects {
            let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
                continue;
            };
            // a model of the stairs (`render::model_stairs`)
            let Some(mirror) = st
                .facings
                .get(st.facing(o.facing as usize))
                .and_then(|fr| fr.get(o.frame as usize))
                .and_then(|i| i.as_ref())
                .and_then(|i| crate::render::model_stairs(o, i))
            else {
                continue;
            };
            let (cx, cy) = (o.x.div_euclid(ll_sim::CELL), o.y.div_euclid(ll_sim::CELL));
            let cut = if mirror {
                self.west(cx + 1, cy)
            } else {
                self.north(cx, cy)
            };
            if cut {
                self.set(cx, cy, CUT_STAIRS);
            }
        }
    }

    fn set(&mut self, x: i32, y: i32, bit: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.bits[(y * self.w + x) as usize] |= bit;
        }
    }

    fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.bits[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    /// Is the west edge of cell (x, y) cut?
    pub fn west(&self, x: i32, y: i32) -> bool {
        self.get(x, y) & CUT_WEST != 0
    }

    /// Is the north edge of cell (x, y) cut?
    pub fn north(&self, x: i32, y: i32) -> bool {
        self.get(x, y) & CUT_NORTH != 0
    }

    /// Is the edge of cell (x, y) cut: its west edge, or its north edge?
    pub fn edge(&self, x: i32, y: i32, west: bool) -> bool {
        if west {
            self.west(x, y)
        } else {
            self.north(x, y)
        }
    }

    /// Is the tall stairs in cell (x, y) cut (drawn as its wireframe)?
    pub fn stairs(&self, x: i32, y: i32) -> bool {
        self.get(x, y) & CUT_STAIRS != 0
    }

    /// The bits per cell, row by row.
    pub fn bits(&self) -> &[u8] {
        &self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ll_sim::world::{Level, Tile};

    fn open_room(w: i32, h: i32) -> Level {
        let tiles = (0..w * h)
            .map(|_| Tile {
                floor: Some(0),
                north: None,
                west: None,
                block_west: false,
                block_north: false,
            })
            .collect();
        Level::test_level(w, h, tiles)
    }

    fn world(lvl: Level) -> Option<World> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/baked");
        let dir = root.join("shadowlands");
        let data = ll_sim::data::GameData::load(&dir).ok()?;
        Some(World::with_level(std::sync::Arc::new(data), lvl))
    }

    fn mask(w: &World, from: (i32, i32), yaw: f32) -> CutMask {
        let cam = Camera {
            yaw,
            cut_from: Some(from),
            ..Camera::default()
        };
        CutMask::of(w, &cam)
    }

    fn cut_edges(m: &CutMask) -> Vec<(i32, i32, bool)> {
        let mut v = Vec::new();
        for y in 0..m.h {
            for x in 0..m.w {
                if m.west(x, y) {
                    v.push((x, y, true));
                }
                if m.north(x, y) {
                    v.push((x, y, false));
                }
            }
        }
        v
    }

    /// At the default view, in a room with walls closing the corridors: retail's block
    /// exactly (shadoworlds.md, The cut rule).
    #[test]
    fn the_default_view_cuts_retails_block() {
        let mut lvl = open_room(30, 30);
        let (x, y) = (15, 10);
        // walls closing both corridor runs at once: north of the leader, east of it
        lvl.tiles[(y * 30 + x) as usize].block_north = true;
        lvl.tiles[(y * 30 + x + 1) as usize].block_west = true;
        let Some(w) = world(lvl) else { return };
        let m = mask(&w, (x, y), crate::DEFAULT_YAW);
        let mut want = Vec::new();
        for r in y + 1..=y + 5 {
            for c in x - 5..=x {
                want.push((c, r, false));
            }
        }
        for c in x - 4..=x {
            for r in y..=y + 5 {
                want.push((c, r, true));
            }
        }
        let mut got = cut_edges(&m);
        want.sort();
        got.sort();
        assert_eq!(got, want);
    }

    /// Open to the north and east: the corridor runs (R4_shadoworlds_1's pattern): west
    /// walls of columns x..x−5 in rows y−1..y−6, north walls of rows y+1..y+6 in columns
    /// x+1..x+6.
    #[test]
    fn open_corridors_extend_the_cut() {
        let Some(w) = world(open_room(40, 40)) else {
            return;
        };
        let (x, y) = (20, 20);
        let m = mask(&w, (x, y), crate::DEFAULT_YAW);
        for k in 1..=6 {
            for c in x - 5..=x {
                assert!(m.west(c, y - k), "west {c},{}", y - k);
            }
            for r in y + 1..=y + 6 {
                assert!(m.north(x + k, r), "north {},{r}", x + k);
            }
        }
        assert!(!m.west(x, y - 7) && !m.north(x + 7, y + 1));
    }

    /// At any yaw, a cut wall stands between the leader and the camera: the camera sees one
    /// face, the leader's cell lies wholly on the other side; and never the leader's own
    /// walls toward the far side.
    #[test]
    fn only_walls_between_the_leader_and_the_camera() {
        let Some(w) = world(open_room(40, 40)) else {
            return;
        };
        let (x, y) = (20, 20);
        for step in 0..72 {
            let yaw = step as f32 * std::f32::consts::TAU / 72.0;
            let m = mask(&w, (x, y), yaw);
            let b = Camera {
                yaw,
                ..Camera::default()
            }
            .back();
            for (cx, cy, west) in cut_edges(&m) {
                // the leader's cell centre, relative to the edge line, against the camera
                let (lead, cam) = if west {
                    (x as f32 + 0.5 - cx as f32, b.x)
                } else {
                    (y as f32 + 0.5 - cy as f32, b.z)
                };
                assert!(lead * cam < 0.0, "yaw {yaw}: edge {cx},{cy} west {west}");
            }
        }
    }

    /// Looking straight along an axis, the cut is symmetric about the leader.
    #[test]
    fn an_axis_view_cuts_both_sides() {
        let Some(w) = world(open_room(40, 40)) else {
            return;
        };
        let (x, y) = (20, 20);
        // the camera at +y: yaw 0 (back = (0, 1))
        let m = mask(&w, (x, y), 0.0);
        for k in 0..=5 {
            assert!(m.north(x - k, y + 1) && m.north(x + k, y + 1), "k {k}");
        }
        assert!(!m.west(x, y) && !m.west(x + 1, y), "west walls edge-on");
    }

    /// The cut is retail's exactly, the side test agreeing with it.
    #[test]
    fn standing_is_retails_cut_and_agrees_with_the_side_test() {
        let Some(w) = world(open_room(40, 40)) else {
            return;
        };
        let (x, y) = (20, 20);
        for step in 0..72 {
            let yaw = step as f32 * std::f32::consts::TAU / 72.0;
            let b = Camera {
                yaw,
                ..Camera::default()
            }
            .back();
            for (cx, cy, west) in cut_edges(&mask(&w, (x, y), yaw)) {
                assert!(between((x, y), (b.x, b.z), (cx, cy), west), "yaw {yaw}");
            }
        }
    }
}
