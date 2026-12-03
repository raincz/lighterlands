//! Helpers for the original's 2:1 isometric art: detecting and removing the fixed wall slant.
//!
//! Anything drawn on a wall is sheared by exactly one pixel row per two columns: `\` on edges
//! along map y, `/` on edges along map x (see docs/levels.md, "Projection"). Shifting every
//! column back gives the flat texture, losslessly.

/// Direction of the slant as drawn on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slant {
    /// `\`: the face lies on an edge along map y (the stored wall face).
    Down,
    /// `/`: the face lies on an edge along map x (the mirrored wall face).
    Up,
}

/// Rows a column is shifted up when straightening.
pub fn column_shift(slant: Slant, w: usize, c: usize) -> usize {
    match slant {
        Slant::Down => c / 2,
        Slant::Up => (w - 1 - c) / 2,
    }
}

/// Least-squares slope of the per-column top and bottom edges of opaque (non-zero) pixels.
fn edge_slopes(px: &[u8], w: usize, h: usize) -> Option<(f32, f32, usize)> {
    let mut pts_top = Vec::new();
    let mut pts_bot = Vec::new();
    for c in 0..w {
        let col: Vec<usize> = (0..h).filter(|&r| px[r * w + c] != 0).collect();
        if let (Some(&t), Some(&b)) = (col.first(), col.last()) {
            pts_top.push((c as f32, t as f32));
            pts_bot.push((c as f32, b as f32));
        }
    }
    if pts_top.len() < 6 {
        return None;
    }
    // ignore the outermost columns: outlines and handles often break the slope there
    let k = pts_top.len();
    let (pts_top, pts_bot) = (pts_top[1..k - 1].to_vec(), pts_bot[1..k - 1].to_vec());
    let slope = |pts: &[(f32, f32)]| {
        let n = pts.len() as f32;
        let (sx, sy) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let (mx, my) = (sx / n, sy / n);
        let (num, den) = pts.iter().fold((0.0, 0.0), |a, p| {
            (a.0 + (p.0 - mx) * (p.1 - my), a.1 + (p.0 - mx).powi(2))
        });
        if den == 0.0 { 0.0 } else { num / den }
    };
    Some((slope(&pts_top), slope(&pts_bot), pts_top.len()))
}

/// Detect a wall slant: either the top or the bottom outline must follow ±½ px per column.
pub fn detect_slant(px: &[u8], w: usize, h: usize) -> Option<Slant> {
    let (top, bot, _) = edge_slopes(px, w, h)?;
    let near = |s: f32, t: f32| (s - t).abs() < 0.12;
    if near(top, 0.5) || near(bot, 0.5) {
        Some(Slant::Down)
    } else if near(top, -0.5) || near(bot, -0.5) {
        Some(Slant::Up)
    } else {
        None
    }
}

/// Remove the slant. Returns the flat image (same width) and its height.
pub fn straighten(px: &[u8], w: usize, h: usize, slant: Slant) -> (Vec<u8>, usize) {
    let max_shift = (w - 1) / 2;
    let rows = h.saturating_sub(max_shift).max(1);
    let mut out = vec![0u8; w * rows];
    for c in 0..w {
        let s = column_shift(slant, w, c);
        for r in 0..rows {
            if let Some(&v) = px.get((r + s) * w + c) {
                out[r * w + c] = v;
            }
        }
    }
    (out, rows)
}

/// Height above the floor of the flat image's top edge, in original screen pixels
/// (divide by `S·cos 30°` for world units), given the frame's draw offsets.
///
/// Derivation: a point at screen offset (x, y↑) from the anchor lies on the wall at
/// along = x / 16 cells and height·S·cos30 = y↑ ∓ 8·along (− for `/`, + for `\`). Averaging the
/// half-pixel steps of the shear gives a constant top edge.
pub fn flat_top_px(slant: Slant, w: usize, h: usize, x_off: i16, y_off: i16) -> f32 {
    let y_top = -(y_off as f32) + h as f32; // top of the image, y up from the anchor
    let x0 = x_off as f32;
    match slant {
        // height = y↑ + 8·(x/16): column c is shifted up by c/2
        Slant::Down => y_top + x0 / 2.0 + 0.25,
        // height = y↑ − 8·(x/16): column c is shifted up by (w−1−c)/2
        Slant::Up => y_top - x0 / 2.0 - (w as f32 - 1.0) / 2.0 - 0.25,
    }
}

/// One straightened face of a split object (see `stairs_wedge`).
pub struct Face {
    pub w: usize,
    pub h: usize,
    /// Height above the floor of the face's top edge, in original screen pixels.
    pub top_px: f32,
    pub pixels: Vec<u8>,
}

/// Screen pixels per world unit vertically (S·cos 30°, with S·√2 = 32).
pub const PX_PER_UNIT: f32 = 19.595_918;

/// How high the stairs' ramp meets the back wall, in screen pixels (21 px ≈ 1.07 units, ⅔ of
/// the 32-row wall). Fitted so the ramp plane passes just above the stepped silhouette.
pub const STAIRS_RISE_PX: f32 = 21.0;

/// The doorway opening in frame 0's entry face: columns [1, 14) (column 0 and 14–15 are the
/// jambs), up to 31 px above the floor (the lintel is the wall's top row).
pub const STAIRS_DOOR_COLS: (usize, usize) = (1, 14);
pub const STAIRS_DOOR_TOP_PX: f32 = 31.0;

/// Tall stairs split into real 3D pieces (see `stairs_wedge`).
pub struct Wedge {
    /// false: the ramp climbs to the cell's north edge, the doorway is on the north wall and
    /// the visible side is the west edge (frame 0). true: the mirror image (frame 1) — the
    /// ramp climbs to the east edge, doorway on the east wall, visible side on the south edge.
    pub mirror: bool,
    /// Ramp height at the doorway wall, in screen pixels.
    pub rise_px: f32,
    /// The ramp's pixels in the original frame (same size; everything else transparent).
    /// Drawn by inverting the projection onto the ramp plane, like floor decals.
    pub ramp: Vec<u8>,
    /// The doorway above the ramp, straightened on its wall. Anchored at the wall's start
    /// corner: (x, y) for north ('/'), (x + 1, y) for east ('\\').
    pub entry: Face,
    /// The vertical triangle under the ramp on the open front side, straightened. Anchored at
    /// (x, y) for west ('\\'), (x, y + 1) for south ('/').
    pub side: Face,
    /// The doorway opening: entry-face columns [a, b) (along the wall from its start corner)
    /// and its top in screen pixels above the floor; it starts at the ramp (`rise_px`).
    pub door_cols: (usize, usize),
    pub door_top_px: f32,
}

/// Split a 32-wide cell-centred tall-stairs frame into a ramp, the doorway it leads to and
/// the triangle under its front side.
///
/// Geometry, in cell-relative coordinates from the centre (du along map x, dv along map y,
/// h up; frame-0 orientation): the ramp runs from the floor at dv = +½ up to `rise_px` at the
/// north wall (dv = −½); the doorway is that wall above the ramp; the side is the vertical
/// triangle at du = −½ below the ramp. Each opaque pixel goes to the first piece its view ray
/// hits (side, then ramp, then doorway); anything left over is given to the ramp, whose plane
/// extends past the cell. At the default view the three pieces reproduce the frame exactly.
pub fn stairs_wedge(px: &[u8], w: usize, h: usize, x_off: i16, y_off: i16) -> Option<Wedge> {
    if w != 32 || h <= 16 || x_off != -16 {
        return None;
    }
    // Which way round: the doorway (the top rows) is on the left in frame 0.
    let top = |c0: usize| -> usize {
        (0..8.min(h))
            .flat_map(|r| (c0..c0 + 16).map(move |c| (r, c)))
            .filter(|&(r, c)| px[r * w + c] != 0)
            .count()
    };
    let mirror = top(16) > top(0);
    let k = STAIRS_RISE_PX;
    let hgt = k / PX_PER_UNIT;
    let (ax, ay) = (-(x_off as f32), h as f32 - y_off as f32); // anchor in image coordinates
    let mut ramp = vec![0u8; w * h];
    let mut entry = vec![0u8; 16 * h];
    let mut side = vec![0u8; 16 * h];
    let half_px = 0.5 / PX_PER_UNIT;
    for r in 0..h {
        for c in 0..w {
            let v = px[r * w + c];
            if v == 0 {
                continue;
            }
            // classify in frame-0 orientation
            let cc = if mirror { w - 1 - c } else { c };
            let x = cc as f32 + 0.5 - ax;
            let yu = ay - (r as f32 + 0.5);
            // side: plane du = −½
            let dv = x / 16.0 + 0.5;
            let hs = (yu - 8.0 * (-0.5 - dv)) / PX_PER_UNIT;
            let is_side = (-0.5..=0.5).contains(&dv)
                && hs >= -2.0 * half_px
                && hs <= hgt * (0.5 - dv) + half_px;
            // doorway: plane dv = −½, above the ramp
            let du = x / 16.0 + 0.5;
            let he = (yu - 8.0 * (du + 0.5)) / PX_PER_UNIT;
            let rdv = (x / 2.0 - yu + k / 2.0) / (16.0 + k);
            let on_ramp = (-0.5..=0.5).contains(&(x / 16.0 - rdv)) && (-0.5..=0.5).contains(&rdv);
            let is_entry = !on_ramp && (-0.5..=0.5).contains(&du) && he >= hgt - half_px;
            // the half image the vertical pieces come from
            let (hc, in_half) = if mirror {
                (c.wrapping_sub(16), c >= 16)
            } else {
                (c, c < 16)
            };
            if is_side && in_half {
                side[r * 16 + hc] = v;
            } else if is_entry && in_half {
                entry[r * 16 + hc] = v;
            } else {
                ramp[r * w + c] = v;
            }
        }
    }
    // Straighten the vertical pieces on their walls (see stairs geometry above). Offsets are
    // relative to each wall's start corner: the diamond's left vertex is level with the centre
    // and 16 px left of it, the top vertex is 8 px above it, the bottom vertex 8 px below.
    let face = |img: &[u8], slant: Slant, y_off_rel: i16| {
        let (p, fh) = straighten(img, 16, h, slant);
        Face {
            w: 16,
            h: fh,
            top_px: flat_top_px(slant, 16, h, x_off + 16, y_off_rel),
            pixels: p,
        }
    };
    let (entry, side) = if mirror {
        // entry on the east wall from (x+1, y) — the top vertex; side on the south edge from
        // (x, y+1) — the bottom vertex
        (
            face(&entry, Slant::Down, y_off + 8),
            face(&side, Slant::Up, y_off - 8),
        )
    } else {
        // entry on the north wall, side on the west edge, both from (x, y) — the left vertex
        (
            face(&entry, Slant::Up, y_off),
            face(&side, Slant::Down, y_off),
        )
    };
    fill_ramp(&mut ramp, w, h, mirror, ax, ay, k);
    let (a, b) = STAIRS_DOOR_COLS;
    Some(Wedge {
        mirror,
        rise_px: k,
        ramp,
        entry,
        side,
        door_cols: if mirror { (16 - b, 16 - a) } else { (a, b) },
        door_top_px: STAIRS_DOOR_TOP_PX,
    })
}

/// Make the ramp texture opaque over the whole ramp: the stepped silhouette's notches (and a
/// 2-px margin past the ramp's edges, so edge texels never sample transparency) are filled
/// by growing the neighbouring ramp pixels outwards, preferring the pixel below. The client
/// clips the ramp to its cell, so it renders as a solid rectangle on its plane.
fn fill_ramp(ramp: &mut [u8], w: usize, h: usize, mirror: bool, ax: f32, ay: f32, k: f32) {
    let margin = 2.0 / 16.0;
    let inside = |r: usize, c: usize| {
        let cc = if mirror { w - 1 - c } else { c };
        let x = cc as f32 + 0.5 - ax;
        let yu = ay - (r as f32 + 0.5);
        let dv = (x / 2.0 - yu + k / 2.0) / (16.0 + k);
        let du = x / 16.0 - dv;
        du.abs() <= 0.5 + margin && dv.abs() <= 0.5 + margin
    };
    loop {
        let prev = ramp.to_vec();
        let mut changed = false;
        for r in 0..h {
            for c in 0..w {
                if prev[r * w + c] != 0 || !inside(r, c) {
                    continue;
                }
                let n = [
                    (r + 1 < h).then(|| prev[(r + 1) * w + c]),
                    (c > 0).then(|| prev[r * w + c - 1]),
                    (c + 1 < w).then(|| prev[r * w + c + 1]),
                    (r > 0).then(|| prev[(r - 1) * w + c]),
                ];
                if let Some(v) = n.into_iter().flatten().find(|&v| v != 0) {
                    ramp[r * w + c] = v;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Split a wall object that reaches out over the floor (fountains: a spout on the wall, a
/// basin standing in front of it) along the wall's floor line. Pixels whose centre lies below
/// the line can't be on the wall; they go to the floor part. Returns (wall part, floor part),
/// both the frame's size.
///
/// `slant` says which wall: `Up` ('/', frames 0–3) is anchored at the object's own position
/// (mid-edge), `Down` ('\\', frames 4–7) at the edge 1/8 cell further along x, which is
/// 2 px right and 1 px up on screen.
pub fn split_floor(
    px: &[u8],
    w: usize,
    h: usize,
    x_off: i16,
    y_off: i16,
    slant: Slant,
) -> (Vec<u8>, Vec<u8>) {
    let (mut ax, mut ay) = (-(x_off as f32), h as f32 - y_off as f32);
    if slant == Slant::Down {
        ax += 2.0;
        ay -= 1.0;
    }
    let mut wall = px.to_vec();
    let mut floor = vec![0u8; w * h];
    for r in 0..h {
        for c in 0..w {
            let (x, y) = (c as f32 + 0.5, r as f32 + 0.5);
            let line = match slant {
                Slant::Up => ay - (x - ax) / 2.0,
                Slant::Down => ay + (x - ax) / 2.0,
            };
            if px[r * w + c] != 0 && y > line {
                floor[r * w + c] = px[r * w + c];
                wall[r * w + c] = 0;
            }
        }
    }
    (wall, floor)
}

/// A floating object split from its shadow (see `split_float`).
pub struct FloatSplit {
    /// The object itself, the frame's size.
    pub top: Vec<u8>,
    /// The shadow on the floor, the frame's size.
    pub shadow: Vec<u8>,
    /// The floor point under the shadow's centre relative to the object's position, in cells
    /// along map x and y.
    pub dx: f32,
    pub dz: f32,
}

/// Split a floating object drawn with its shadow on the floor (the altar's fire bowl) at the
/// widest run of empty rows.
pub fn split_float(px: &[u8], w: usize, h: usize, x_off: i16, y_off: i16) -> Option<FloatSplit> {
    let filled: Vec<bool> = (0..h)
        .map(|r| px[r * w..r * w + w].iter().any(|&v| v != 0))
        .collect();
    let first = filled.iter().position(|&f| f)?;
    let last = filled.iter().rposition(|&f| f)?;
    // the widest gap between first and last opaque rows
    let (mut best, mut run_start, mut cut) = (0, None, 0);
    for (r, &full) in filled.iter().enumerate().take(last + 1).skip(first) {
        match (full, run_start) {
            (false, None) => run_start = Some(r),
            (true, Some(s0)) => {
                if r - s0 > best {
                    best = r - s0;
                    cut = r;
                }
                run_start = None;
            }
            _ => {}
        }
    }
    if best < 2 {
        return None;
    }
    let mut top = px.to_vec();
    let mut shadow = vec![0u8; w * h];
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for r in cut..h {
        for c in 0..w {
            let v = px[r * w + c];
            if v != 0 {
                shadow[r * w + c] = v;
                top[r * w + c] = 0;
                sx += c as f32 + 0.5;
                sy += r as f32 + 0.5;
                n += 1.0;
            }
        }
    }
    // shadow centre relative to the object's screen position (x right, y up), then onto the
    // floor: screen = ((x + y)·16, (y − x)·8) per cell, y down
    let (x, yu) = (sx / n + x_off as f32, (h as f32 - y_off as f32) - sy / n);
    let dx = (x / 16.0 + yu / 8.0) / 2.0;
    let dz = (x / 16.0 - yu / 8.0) / 2.0;
    Some(FloatSplit {
        top,
        shadow,
        dx,
        dz,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every opaque pixel lands in exactly one piece, and straightening is lossless.
    #[test]
    fn wedge_partitions_the_frame() {
        let (w, h) = (32usize, 47usize);
        // frame-0 outline: doorway wall on the left, stepped ramp edge on the right, floor
        // edges at the bottom; every pixel a distinct-ish value
        let mut px = vec![0u8; w * h];
        for r in 0..h {
            for c in 0..w {
                let (top, bot) = if c < 16 {
                    ((15 - c) / 2, 39 + c / 2)
                } else {
                    (c + 1, 46 - (c - 16) / 2)
                };
                if r >= top && r <= bot {
                    px[r * w + c] = 1 + ((r * 7 + c * 3) % 250) as u8;
                }
            }
        }
        for flip in [false, true] {
            let mut img = px.clone();
            if flip {
                for r in 0..h {
                    img[r * w..r * w + w].reverse();
                }
            }
            let wd = stairs_wedge(&img, w, h, -16, 8).unwrap();
            assert_eq!(wd.mirror, flip);
            let count = |p: &[u8]| p.iter().filter(|&&v| v != 0).count();
            // every original pixel survives in the ramp (unchanged) or in a straightened face
            let kept = (0..w * h)
                .filter(|&i| img[i] != 0 && wd.ramp[i] == img[i])
                .count();
            assert!(kept + count(&wd.entry.pixels) + count(&wd.side.pixels) >= count(&img));
            // the ramp is solid: its centre column is opaque from the back edge to the front
            let c = if flip { 8 } else { 23 };
            assert!((20..40).all(|r| wd.ramp[r * w + c] != 0));
        }
    }
}
