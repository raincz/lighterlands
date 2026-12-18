//! Collision as retail does it (docs/movement.md): the wall test `box_wall_check` `$9B98`
//! with its asymmetric box edges, and the object scan (`$9942`, the party's `$98F4`), shared by
//! every mover.

use crate::behaviour::Touch;
use crate::party::Member;
use crate::world::{Level, Object};

/// Is a box (centre x, y; half-extents hx, hy, low bytes only) free of walls? `$9B98`: four
/// crossing bits from the sub-cell position decide which wall segments inside the box are
/// tested. Touching the low-x or the high-y cell edge counts as reaching the neighbour;
/// touching the high-x or low-y edge does not. Off the map counts as a wall (retail has no
/// extent test: the outer walls close every level).
pub fn wall_free(lvl: &Level, x: i32, y: i32, hx: i32, hy: i32) -> bool {
    let (xl, yl) = (x & 0xff, y & 0xff);
    let (hx, hy) = (hx & 0xff, hy & 0xff);
    let mut k = 0;
    if xl + hx > 0x100 {
        k |= 1; // carries out of the byte with a non-zero result
    }
    if xl - hx <= 0 {
        k |= 2; // borrows, or == 0
    }
    if yl + hy >= 0x100 {
        k |= 4;
    }
    if yl - hy < 0 {
        k |= 8;
    }
    let (cx, cy) = (x >> 8, y >> 8);
    // B(dx, dy, bit): bit 2 = the cell's low-x (west) edge, bit 3 = its low-y (north) edge
    let w = |dx: i32, dy: i32| lvl.tile(cx + dx, cy + dy).is_none_or(|t| t.block_west);
    let n = |dx: i32, dy: i32| lvl.tile(cx + dx, cy + dy).is_none_or(|t| t.block_north);
    let a = |dx: i32, dy: i32| w(dx, dy) || n(dx, dy);
    let blocked = match k {
        0 => false,
        1 => w(1, 0),
        2 => w(0, 0),
        3 => w(0, 0) || w(1, 0),
        4 => n(0, 1),
        5 => w(1, 0) || n(0, 1) || a(1, 1),
        6 => w(0, 0) || a(0, 1) || n(-1, 1),
        7 => w(0, 0) || n(-1, 1) || a(0, 1) || a(1, 1) || w(1, 0),
        8 => n(0, 0),
        9 => a(1, 0) || w(1, -1) || n(0, 0),
        10 => a(0, 0) || n(-1, 0) || w(0, -1),
        11 => a(0, 0) || a(1, 0) || n(-1, 0) || w(0, -1) || w(1, -1),
        12 => n(0, 0) || n(0, 1),
        13 => a(1, 0) || a(1, 1) || w(1, -1) || n(0, 0) || n(0, 1),
        14 => a(0, 0) || a(0, 1) || w(0, -1) || n(-1, 0) || n(-1, 1),
        _ => {
            a(0, 0) || a(1, 0) || a(1, 1) || a(0, 1) || w(0, -1) || n(-1, 0) || w(1, -1) || n(-1, 1)
        }
    };
    !blocked
}

/// An object's box half-extents, swapped when its facing has bit 1 set (`$986C`).
pub fn half_extents(o: &Object) -> (i32, i32) {
    if o.facing & 2 != 0 {
        (o.extent.1, o.extent.0)
    } else {
        o.extent
    }
}

/// Do two boxes overlap? Strict: exactly touching doesn't count (`$9966-$99C6`).
pub fn overlap(a: (i32, i32), ah: (i32, i32), b: (i32, i32), bh: (i32, i32)) -> bool {
    (a.0 - b.0).abs() < ah.0 + bh.0 && (a.1 - b.1).abs() < ah.1 + bh.1
}

/// What stopped a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocker {
    Wall,
    /// An object of the level (index).
    Object(usize),
    /// A party member (index into `World::party`).
    Member(usize),
}

/// Which triggers a mover refuses to step onto (a monster's record: movement.md, Trigger
/// avoidance in the data).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Avoids {
    pub pits: bool,
    pub teleporters: bool,
    pub plates: bool,
}

/// Who is moving, for the object scan's trigger rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mover {
    /// Party member n (`$98F4`): triggers block only when they are also solid (stairs,
    /// exits). Retail skips the other members; ours are solid to each other (D-P10): a
    /// member standing on this level, not hidden and not in transit, blocks. Not with a
    /// wizard in the party (wizard mode), where they pass through each other as retail's.
    Member(usize),
    /// Anything else (`$9942`): the members are scanned first, as objects 0–3 are. Level
    /// object `me` (the mover itself) is skipped. A trigger blocks per `avoids`
    /// (pits, teleporters, plates) or always (stairs, exits), with no old-position exemption.
    Other { me: Option<usize>, avoids: Avoids },
}

/// One step's collision test: walls (`$9B98`), then the object scan (`$9942`, the party's
/// `$98F4`). `to` is the new centre, `from` the reference position (the old one: `$33F46`),
/// `half` the mover's box. Every trigger the box overlaps is marked touched (`+0x07` bit 7)
/// until the scan stops at the first blocker. A solid that already overlapped the box at
/// `from` doesn't block, so overlapping things can separate.
pub fn step_check(
    lvl: &mut Level,
    members: &[Member],
    mover: Mover,
    to: (i32, i32),
    from: (i32, i32),
    half: (i32, i32),
) -> Option<Blocker> {
    let mut touched = Vec::new();
    let hit = scan(
        lvl,
        members,
        mover,
        to,
        from,
        half,
        |_, _| true,
        |i| touched.push(i),
    );
    for i in touched {
        lvl.objects[i].touched = true;
    }
    hit
}

/// `step_check` without side effects (no trigger is marked), for predictions such as the
/// front end's aiming line: only the level's objects `counts` accepts take part (members and
/// walls always do); `touch` hears of every trigger the box overlaps, in scan order, up to
/// the first blocker.
#[allow(clippy::too_many_arguments)]
pub fn probe(
    lvl: &Level,
    members: &[Member],
    mover: Mover,
    to: (i32, i32),
    from: (i32, i32),
    half: (i32, i32),
    counts: impl Fn(usize, &Object) -> bool,
    touch: impl FnMut(usize),
) -> Option<Blocker> {
    scan(lvl, members, mover, to, from, half, counts, touch)
}

/// The step test shared by `step_check` and `probe`.
#[allow(clippy::too_many_arguments)]
fn scan(
    lvl: &Level,
    members: &[Member],
    mover: Mover,
    to: (i32, i32),
    from: (i32, i32),
    half: (i32, i32),
    counts: impl Fn(usize, &Object) -> bool,
    mut touch: impl FnMut(usize),
) -> Option<Blocker> {
    if !wall_free(lvl, to.0, to.1, half.0, half.1) {
        return Some(Blocker::Wall);
    }
    let solid_blocks = |o: &Object| {
        let oh = half_extents(o);
        overlap(to, half, (o.x, o.y), oh) && !overlap(from, half, (o.x, o.y), oh)
    };
    let me = match mover {
        Mover::Member(me) => {
            // with a wizard in the party (wizard mode) the members pass through each other
            // as retail's do
            let wizard = members.iter().any(|mb| mb.powers.view_follows);
            for (m, mb) in members.iter().enumerate() {
                if !wizard
                    && m != me
                    && mb.level == lvl.index
                    && !mb.body.hidden
                    && mb.body.transit == 0
                    && solid_blocks(&mb.body)
                {
                    return Some(Blocker::Member(m));
                }
            }
            None
        }
        Mover::Other { me, .. } => {
            // members are objects 0–3: solid, never triggers
            for (m, mb) in members.iter().enumerate() {
                if mb.level == lvl.index && !mb.body.hidden && solid_blocks(&mb.body) {
                    return Some(Blocker::Member(m));
                }
            }
            me
        }
    };
    for (i, o) in lvl.objects.iter().enumerate() {
        if Some(i) == me || o.hidden || o.gone || !(o.beh.trigger || o.beh.solid) {
            continue;
        }
        if !counts(i, o) {
            continue;
        }
        let oh = half_extents(o);
        if !overlap(to, half, (o.x, o.y), oh) {
            continue;
        }
        if o.beh.trigger {
            touch(i);
            if let Mover::Other { avoids, .. } = mover {
                let blocks = match o.beh.touch {
                    Some(Touch::Drop) => avoids.pits,
                    Some(Touch::Send) => avoids.teleporters,
                    Some(Touch::Weigh) => avoids.plates,
                    None => true, // stairs, exits
                };
                if blocks {
                    return Some(Blocker::Object(i));
                }
            }
        }
        if o.beh.solid && !overlap(from, half, (o.x, o.y), oh) {
            return Some(Blocker::Object(i));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Tile;

    /// A 3×3 level whose middle cell has walls on its west and east edges (a one-cell
    /// corridor running north-south).
    fn corridor() -> Level {
        let mut tiles = vec![Tile::default(); 9];
        tiles[4].block_west = true; // (1,1) west edge
        tiles[5].block_west = true; // (2,1) west edge = (1,1) east edge
        Level::test_level(3, 3, tiles)
    }

    /// movement.md, Consequence for big monsters: in a one-cell corridor a 0x40 box fits
    /// only at xl in [0x41, 0xC0]; a 0x80 box fits nowhere.
    #[test]
    fn one_cell_corridor_fits() {
        let lvl = corridor();
        let fits: Vec<i32> = (0..0x100)
            .filter(|&xl| wall_free(&lvl, 0x100 + xl, 0x180, 0x40, 0x40))
            .collect();
        assert_eq!((fits[0], *fits.last().unwrap()), (0x41, 0xC0));
        assert_eq!(fits.len(), 0x80);
        assert!((0..0x100).all(|xl| !wall_free(&lvl, 0x100 + xl, 0x180, 0x80, 0x80)));
    }

    /// The box edges are asymmetric: touching the low-x edge reaches the neighbour, touching
    /// the high-x edge doesn't; on y it is the other way round.
    #[test]
    fn touching_edges() {
        let mut tiles = vec![Tile::default(); 9];
        tiles[4].block_west = true; // (1,1) west
        tiles[4].block_north = true; // (1,1) north
        tiles[5].block_west = true; // (1,1) east
        tiles[7].block_north = true; // (1,1) south
        let lvl = Level::test_level(3, 3, tiles);
        let c = 0x100;
        assert!(
            !wall_free(&lvl, c + 0x40, c + 0x80, 0x40, 0x10),
            "xl == hx reaches west"
        );
        assert!(
            wall_free(&lvl, c + 0xC0, c + 0x80, 0x40, 0x10),
            "xl + hx == 0x100 doesn't"
        );
        assert!(
            wall_free(&lvl, c + 0x80, c + 0x40, 0x10, 0x40),
            "yl == hy doesn't reach north"
        );
        assert!(
            !wall_free(&lvl, c + 0x80, c + 0xC0, 0x10, 0x40),
            "yl + hy == 0x100 reaches south"
        );
    }
}
