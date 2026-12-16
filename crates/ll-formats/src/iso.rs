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

/// Does straightening keep the picture? A short image whose outline happens to fit the
/// slope test but isn't slanted (a round dome or box on the wall) comes out a sliver:
/// Shadoworlds' light sensor (9 px high, 16 wide) and card reader became 2-row strips
/// keeping a third of their pixels. False when the flat copy is under 4 rows and keeps
/// less than half the opaque pixels; decals with parts standing off the wall (levers,
/// locks, torches) and thin ones (the light strip) keep theirs.
pub fn straighten_keeps(px: &[u8], w: usize, h: usize, slant: Slant) -> bool {
    let before = px.iter().filter(|&&v| v != 0).count();
    let (flat, rows) = straighten(px, w, h, slant);
    let after = flat.iter().filter(|&&v| v != 0).count();
    rows >= 4 || after * 2 >= before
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

/// An axis-aligned box seen at the original projection (furniture: desks, beds, cabinets),
/// fitted to a frame's silhouette. All in original pixels and cells, relative to the object's
/// position: screen = (16(x + z), 8(z − x)) per cell, y down; heights in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxFit {
    /// Footprint centre (x, z) and half-extents (x, z), in cells.
    pub centre: (f32, f32),
    pub half: (f32, f32),
    /// Top face height above the floor, px.
    pub height_px: f32,
    /// How far the sides (legs) stand in from the top's edge along x and z, in cells (a
    /// table top overhangs its legs); see `box_fit`.
    pub inset: (f32, f32),
}

/// What each pixel of a box frame is: the top face, the side along map z (the face at
/// −x, drawn '\'), the side along map x (at +z, drawn '/'), something standing on the box
/// (above its top), the drawn shadow (dropped), or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxPixel {
    Empty,
    Top,
    SideZ,
    SideX,
    Above,
    /// The drawn shadow falling on the top face (the monitor's): filled from the top.
    TopShadow,
    /// The drawn shadow on the floor or seen through the sides: dropped.
    Shadow,
}

/// The drawn shadow of a frame: black pixels with nothing lit beside them (as `split_rail`
/// finds them) that connect to the outside of the image. Black enclosed by the object (a
/// cabinet's handle groove, a monitor's screen) is part of the object, as is a short dark gap
/// with the object right above and below it (a leg in the dark). `edge`: a bit mask of
/// colour indices that the shadow's soft edge is drawn in (Shadowlands' dark teal); pixels of
/// those colours touching the shadow join it.
pub fn outer_shadow(px: &[u8], w: usize, h: usize, black: u8, edge: u16) -> Vec<bool> {
    // candidates: black (or edge-coloured) pixels with nothing of the object beside them
    let shadowy = |v: u8| v == black || (v < 16 && edge & (1 << v) != 0);
    let cand: Vec<bool> = (0..w * h)
        .map(|i| {
            let (c, r) = (i % w, i / w);
            let lit = |j: usize| px[j] != 0 && !shadowy(px[j]);
            px[i] == black
                && !((c > 0 && lit(i - 1))
                    || (c + 1 < w && lit(i + 1))
                    || (r > 0 && lit(i - w))
                    || (r + 1 < h && lit(i + w)))
        })
        .collect();
    let mut out = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w * h)
        .filter(|&i| {
            let (c, r) = (i % w, i / w);
            cand[i]
                && (c == 0
                    || r == 0
                    || c + 1 == w
                    || r + 1 == h
                    || px[i - 1] == 0
                    || px[i + 1] == 0
                    || px[i - w] == 0
                    || px[i + w] == 0)
        })
        .collect();
    while let Some(i) = stack.pop() {
        if out[i] {
            continue;
        }
        out[i] = true;
        let (c, r) = (i % w, i / w);
        for (ok, j) in [
            (c > 0, i.wrapping_sub(1)),
            (c + 1 < w, i + 1),
            (r > 0, i.wrapping_sub(w)),
            (r + 1 < h, i + w),
        ] {
            if ok && cand[j] && !out[j] {
                stack.push(j);
            }
        }
    }
    // the soft edge: edge-coloured pixels touching the shadow
    let is_edge = |i: usize| px[i] != 0 && px[i] < 16 && edge & (1 << px[i]) != 0;
    let touches = |i: usize| {
        let (c, r) = (i % w, i / w);
        (c > 0 && out[i - 1])
            || (c + 1 < w && out[i + 1])
            || (r > 0 && out[i - w])
            || (r + 1 < h && out[i + w])
    };
    let grown: Vec<usize> = (0..w * h)
        .filter(|&i| !out[i] && is_edge(i) && touches(i))
        .collect();
    for i in grown {
        out[i] = true;
    }
    // bridges: a short dark gap with the object directly above and below it is a leg or post
    // in the dark (a stool's leg under its seat), not shadow on the floor
    const BRIDGE: usize = 3;
    let object = |i: usize| px[i] != 0 && !out[i];
    let keep: Vec<usize> = (0..w * h)
        .filter(|&i| {
            let (c, r) = (i % w, i / w);
            out[i]
                && (1..=BRIDGE).any(|d| r >= d && object((r - d) * w + c))
                && (1..=BRIDGE).any(|d| r + d < h && object((r + d) * w + c))
        })
        .collect();
    for i in keep {
        out[i] = false;
    }
    out
}

/// Fit a box to a frame (palette indices, 0 transparent; `shadow` its drawn shadow, as
/// `outer_shadow` finds it) from its silhouette without the shadow and its feet.
/// - The leftmost and rightmost columns give the left and right top corners (−x, −z) and
///   (+x, +z): their spread is the footprint's size, and their heights differ by
///   16·(half.x − half.z) rows, which tells its proportions.
/// - Legs: the lowest pixels near the far left and far right, inside the outermost columns,
///   are the feet of the back-left and right legs, standing on the floor at diagonally
///   opposite corners: their floor points give the centre, and where they stand inside the
///   footprint the legs' inset under the top (a table's overhang).
/// - A solid box (the outermost columns reach the floor): its art flattens the bottom
///   corners, so the lowest row, its front corner on the floor, places it.
/// - With the centre on the floor known, the top corners give the top's height.
pub fn box_fit(
    px: &[u8],
    w: usize,
    h: usize,
    x_off: i16,
    y_off: i16,
    shadow: &[bool],
) -> Option<BoxFit> {
    let solid = |c: usize, r: usize| px[r * w + c] != 0 && !shadow[r * w + c];
    let cols: Vec<usize> = (0..w).filter(|&c| (0..h).any(|r| solid(c, r))).collect();
    let (c0, c1) = (*cols.first()?, *cols.last()?);
    let top_row = |c: usize| (0..h).find(|&r| solid(c, r));
    let low_row = |c: usize| (0..h).rev().find(|&r| solid(c, r));
    let row_y = |r: usize| -(h as f32) + y_off as f32 + r as f32;
    let (xl, xr) = (x_off as f32 + c0 as f32, x_off as f32 + c1 as f32 + 1.0);
    let (yl, yr) = (row_y(top_row(c0)?), row_y(top_row(c1)?));
    let s = (xr - xl) / 32.0;
    let d = (yl - yr) / 16.0;
    if s <= 0.0 || d.abs() >= s {
        return None;
    }
    let half = ((s + d) / 2.0, (s - d) / 2.0);
    // a foot: among the outermost columns, the outermost one reaching within two rows of the
    // lowest (a leg's outer edge; for a solid box its bottom corner, as the bottom edge slants
    // half a row per column); its floor point (screen x, y down → (x, z) with x + z = X/16,
    // z − x = Y/8)
    let foot = |cs: Vec<usize>| -> Option<(usize, (f32, f32))> {
        let lowest = cs.iter().filter_map(|&c| low_row(c)).max()?;
        let c = *cs
            .iter()
            .find(|&&c| low_row(c).is_some_and(|r| r + 2 >= lowest))?;
        let x = x_off as f32 + c as f32 + 0.5;
        let y = row_y(low_row(c)?) + 1.0;
        Some((c, ((x / 16.0 - y / 8.0) / 2.0, (x / 16.0 + y / 8.0) / 2.0)))
    };
    let (cl, fl) = foot((c0..=(c0 + 3).min(c1)).collect())?;
    let (cr, fr) = foot((c1.saturating_sub(3).max(c0)..=c1).rev().collect())?;
    let (centre, inset) = if cl > c0 || cr < c1 {
        // legs, standing in under the top: their feet give the centre and the inset
        let centre = ((fl.0 + fr.0) / 2.0, (fl.1 + fr.1) / 2.0);
        let inset = (
            (fl.0 - (centre.0 - half.0)).clamp(0.0, half.0 * 0.5),
            (fl.1 - (centre.1 - half.1)).clamp(0.0, half.1 * 0.5),
        );
        (centre, inset)
    } else {
        // a solid box: its bottom corners are the silhouette's, and its art flattens them;
        // the lowest row, the front corner (−x, +z) on the floor, places it
        let r = (0..h).rev().find(|&r| (0..w).any(|c| solid(c, r)))?;
        let yc = row_y(r) + 1.0 - 8.0 * s;
        let (sum, diff) = ((xl + xr) / 32.0, yc / 8.0);
        (((sum - diff) / 2.0, (sum + diff) / 2.0), (0.0, 0.0))
    };
    // the centre on the floor shows at y = 8(cz − cx); the top corners `height` above it
    let height_px = 8.0 * (centre.1 - centre.0) - (yl + yr) / 2.0;
    if height_px <= 0.0 {
        return None;
    }
    Some(BoxFit {
        centre,
        half,
        height_px,
        inset,
    })
}

/// The rows of a straightened side face that belong to the top's slab (apron): the top rows
/// filled across most of the face. The rest is legs (and rails).
pub fn box_slab_rows(img: &[u8], w: usize, rows: usize) -> usize {
    let filled = |r: usize| (0..w).filter(|&c| img[r * w + c] != 0).count();
    let widest = (0..rows).map(filled).max().unwrap_or(0);
    (0..rows).find(|&r| filled(r) * 2 < widest).unwrap_or(rows)
}

/// A box's two shown sides, each split into its slab (the top's thickness, on the top's edge
/// plane) and its legs (on the plane `inset` in, under the top's overhang); straightened
/// images `rows` high whose columns are the frame's.
pub struct BoxSides {
    pub rows: usize,
    pub slab_z: Vec<u8>,
    pub slab_x: Vec<u8>,
    pub legs_z: Vec<u8>,
    pub legs_x: Vec<u8>,
    /// The legs for the copies on the opposite planes, without the leg at their first end:
    /// that corner's leg is the other shown side's (one leg per corner).
    pub legs_z_copy: Vec<u8>,
    pub legs_x_copy: Vec<u8>,
}

/// A copy of a legs image without the leg nearest its first (left) end: the first group of
/// columns filled in most rows below the slab, cleared below the slab.
fn without_first_leg(legs: &[u8], w: usize, rows: usize, slab: usize) -> Vec<u8> {
    let mut out = legs.to_vec();
    let n = rows.saturating_sub(slab);
    if n == 0 {
        return out;
    }
    let is_leg = |c: usize| (slab..rows).filter(|&r| legs[r * w + c] != 0).count() * 2 >= n;
    let Some(first) = (0..w).find(|&c| is_leg(c)) else {
        return out;
    };
    // the leg and its outline: a pixel either side
    let last = (first..w)
        .take_while(|&c| is_leg(c))
        .last()
        .unwrap_or(first);
    for c in first.saturating_sub(1)..(last + 2).min(w) {
        for r in slab..rows {
            out[r * w + c] = 0;
        }
    }
    out
}

/// Split and tidy a box's sides. Single-pixel holes in the slab rows (where the shadow removal
/// took the apron's dithered dark pixels) are filled from the left. The side along map z
/// gives up its leg columns at the front corner: that leg belongs to the side along map x.
pub fn box_sides(fr: &crate::module::Frame, cls: &[BoxPixel], fit: &BoxFit) -> BoxSides {
    let w = fr.width;
    let edge = BoxFit {
        inset: (0.0, 0.0),
        ..*fit
    };
    let split = |along_x: bool| {
        let (mut slab, rows) = box_side(fr, cls, &edge, along_x);
        let n = box_slab_rows(&slab, w, rows);
        let (mut legs, _) = box_side(fr, cls, fit, along_x);
        for v in &mut slab[n * w..] {
            *v = 0;
        }
        for v in &mut legs[..n * w] {
            *v = 0;
        }
        for r in 0..n {
            for c in 1..w.saturating_sub(1) {
                let i = r * w + c;
                if slab[i] == 0 && slab[i - 1] != 0 && slab[i + 1] != 0 {
                    slab[i] = slab[i - 1];
                }
            }
        }
        if !along_x {
            let front =
                16.0 * (fit.centre.0 - fit.half.0 + fit.centre.1 + fit.half.1) - fr.x_off as f32;
            let from = (front - 1.0).max(0.0) as usize;
            for r in n..rows {
                for c in from..w {
                    legs[r * w + c] = 0;
                }
            }
        }
        let copy = without_first_leg(&legs, w, rows, n);
        (slab, legs, copy, rows)
    };
    let (slab_z, legs_z, legs_z_copy, rows) = split(false);
    let (slab_x, legs_x, legs_x_copy, _) = split(true);
    BoxSides {
        rows,
        slab_z,
        slab_x,
        legs_z,
        legs_x,
        legs_z_copy,
        legs_x_copy,
    }
}

/// Classify every pixel of a box frame by casting its view ray at the fitted box: the first
/// face it meets (top, or one of the two sides facing the original view). Pixels whose ray
/// passes over the box are `Above`; others missing it are assigned to the nearest face, as
/// outlines straddle the fitted edges.
pub fn box_pixels(
    px: &[u8],
    w: usize,
    h: usize,
    x_off: i16,
    y_off: i16,
    shadow: &[bool],
    fit: &BoxFit,
) -> Vec<BoxPixel> {
    let (cx, cz) = fit.centre;
    let (ex, ez) = fit.half;
    let ht = fit.height_px;
    // floor point (x, z) of screen point (X, up) at height hh
    let at = |x: f32, up: f32, hh: f32| {
        let u = up - hh;
        ((x / 16.0 + u / 8.0) * 0.5, (x / 16.0 - u / 8.0) * 0.5)
    };
    let mut out = vec![BoxPixel::Empty; w * h];
    for r in 0..h {
        for c in 0..w {
            let i = r * w + c;
            if px[i] == 0 {
                continue;
            }
            let x = x_off as f32 + c as f32 + 0.5;
            let up = (h as f32 - y_off as f32) - r as f32 - 0.5;
            // how far outside each face's rectangle the ray hits its plane (0 inside)
            let out_of = |v: f32, lo: f32, hi: f32| (lo - v).max(v - hi).max(0.0);
            let (tx, tz) = at(x, up, ht);
            let top = out_of(tx, cx - ex, cx + ex) + out_of(tz, cz - ez, cz + ez);
            // side at x = cx − ex: the height where the ray crosses it
            let hz = up - 8.0 * (2.0 * (cx - ex) - x / 16.0);
            let side_z =
                out_of(hz / 16.0, 0.0, ht / 16.0) + out_of(at(x, up, hz).1, cz - ez, cz + ez);
            let hx = up - 8.0 * (x / 16.0 - 2.0 * (cz + ez));
            let side_x =
                out_of(hx / 16.0, 0.0, ht / 16.0) + out_of(at(x, up, hx).0, cx - ex, cx + ex);
            out[i] = if top == 0.0 {
                BoxPixel::Top
            } else if side_z == 0.0 || side_x == 0.0 {
                // both: the front edge, where they meet; the nearer one
                if side_z == 0.0 && (side_x > 0.0 || hz >= hx) {
                    BoxPixel::SideZ
                } else {
                    BoxPixel::SideX
                }
            } else if up > ht && tx > cx - ex - 0.6 && tz < cz + ez + 0.6 && hz > ht && hx > ht {
                BoxPixel::Above
            } else if top <= side_z.min(side_x) {
                BoxPixel::Top
            } else if side_z <= side_x {
                BoxPixel::SideZ
            } else {
                BoxPixel::SideX
            };
            if shadow[i] {
                out[i] = if out[i] == BoxPixel::Top {
                    BoxPixel::TopShadow
                } else {
                    BoxPixel::Shadow
                };
            }
        }
    }
    out
}

/// One side face of a fitted box, straightened: the side along map z (`along_x` false, the
/// plane x = centre.x − half.x + inset, drawn '\') or along map x (the plane
/// z = centre.z + half.z − inset, drawn '/'). Columns are the frame's; row j is the face at height `height_px − j − 0.5`.
/// Returns (pixels, rows); pixels of other parts are transparent.
pub fn box_side(
    fr: &crate::module::Frame,
    cls: &[BoxPixel],
    fit: &BoxFit,
    along_x: bool,
) -> (Vec<u8>, usize) {
    let (px, w, h, x_off, y_off) = (&fr.pixels, fr.width, fr.height, fr.x_off, fr.y_off);
    let rows = fit.height_px.ceil() as usize;
    let mut out = vec![0u8; w * rows];
    let want = if along_x {
        BoxPixel::SideX
    } else {
        BoxPixel::SideZ
    };
    for c in 0..w {
        let x = x_off as f32 + c as f32 + 0.5;
        for j in 0..rows {
            let hh = fit.height_px - j as f32 - 0.5;
            let up = if along_x {
                hh + 8.0 * (x / 16.0 - 2.0 * (fit.centre.1 + fit.half.1 - fit.inset.1))
            } else {
                hh + 8.0 * (2.0 * (fit.centre.0 - fit.half.0 + fit.inset.0) - x / 16.0)
            };
            let r = ((h as f32 - y_off as f32) - up - 0.5).round();
            if r < 0.0 || r >= h as f32 {
                continue;
            }
            let i = r as usize * w + c;
            if cls[i] == want {
                out[j * w + c] = px[i];
            }
        }
    }
    (out, rows)
}

/// The top face's pixels (frame-sized), with the drawn shadow on it filled from the nearest
/// top pixel.
pub fn box_top(px: &[u8], cls: &[BoxPixel], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    for i in 0..w * h {
        match cls[i] {
            BoxPixel::Top => out[i] = px[i],
            BoxPixel::TopShadow => {
                let (c, r) = ((i % w) as i32, (i / w) as i32);
                let mut best = (i32::MAX, 0u8);
                for j in 0..w * h {
                    if cls[j] == BoxPixel::Top {
                        let (dc, dr) = ((j % w) as i32 - c, (j / w) as i32 - r);
                        let d = dc * dc + dr * dr;
                        if d < best.0 {
                            best = (d, px[j]);
                        }
                    }
                }
                out[i] = best.1;
            }
            _ => {}
        }
    }
    out
}

/// The top face as a rectangle over the footprint, `TOP_TEXELS` texels per cell: texel (i, j)
/// is the point (x0 + (i + ½)/n, z1 − (j + ½)/n) of the top (row 0 at the footprint's +z
/// edge), coloured from the frame pixel where that point shows at the original view; points
/// whose pixel isn't the top (its outline at the silhouette, under something standing on it)
/// take the nearest top pixel. `top` is `box_top`'s output. Returns (texels, width, depth).
pub fn box_top_rect(
    top: &[u8],
    fr: &crate::module::Frame,
    fit: &BoxFit,
) -> (Vec<u8>, usize, usize) {
    let n = TOP_TEXELS as f32;
    let (tw, td) = (
        (2.0 * fit.half.0 * n).round().max(1.0) as usize,
        (2.0 * fit.half.1 * n).round().max(1.0) as usize,
    );
    let (w, h) = (fr.width, fr.height);
    let tops: Vec<usize> = (0..w * h).filter(|&i| top[i] != 0).collect();
    let mut out = vec![0u8; tw * td];
    for j in 0..td {
        for i in 0..tw {
            let x = fit.centre.0 - fit.half.0 + (i as f32 + 0.5) / n;
            let z = fit.centre.1 + fit.half.1 - (j as f32 + 0.5) / n;
            let sx = 16.0 * (x + z) - fr.x_off as f32;
            let sy = 8.0 * (z - x) - fit.height_px + h as f32 - fr.y_off as f32;
            let (c, r) = (sx.floor() as i64, sy.floor() as i64);
            let inside = c >= 0 && r >= 0 && (c as usize) < w && (r as usize) < h;
            let k = r.max(0) as usize * w + c.max(0) as usize;
            out[j * tw + i] = if inside && top[k] != 0 {
                top[k]
            } else {
                tops.iter()
                    .min_by_key(|&&t| {
                        let (dc, dr) = ((t % w) as i64 - c, (t / w) as i64 - r);
                        dc * dc + dr * dr
                    })
                    .map_or(0, |&t| top[t])
            };
        }
    }
    (out, tw, td)
}

/// Texels per cell of `box_top_rect`.
pub const TOP_TEXELS: usize = 32;

/// Where something standing on the box (`Above` pixels: a monitor) touches its top: the
/// floor point (x, z) under the middle of its lowest row, in cells from the object.
pub fn box_above_base(
    cls: &[BoxPixel],
    w: usize,
    h: usize,
    x_off: i16,
    y_off: i16,
    fit: &BoxFit,
) -> Option<(f32, f32)> {
    let r = (0..h)
        .rev()
        .find(|&r| (0..w).any(|c| cls[r * w + c] == BoxPixel::Above))?;
    let cols: Vec<usize> = (0..w)
        .filter(|&c| cls[r * w + c] == BoxPixel::Above)
        .collect();
    let c = (cols[0] + cols[cols.len() - 1]) as f32 / 2.0 + 0.5;
    let x = x_off as f32 + c;
    let up = (h as f32 - y_off as f32) - r as f32 - 1.0 - fit.height_px;
    Some(((x / 16.0 + up / 8.0) * 0.5, (x / 16.0 - up / 8.0) * 0.5))
}

/// A railing frame split into its 3D parts (Shadoworlds type 77): a rail lying in a horizontal
/// plane some height above the floor, vertical posts standing on the floor, and the rail's
/// shadow drawn on the floor in black.
#[derive(Debug, Clone)]
pub struct RailSplit {
    /// The rail (and its outline), in frame coordinates.
    pub rail: Vec<u8>,
    /// Posts with their foot plates.
    pub posts: Vec<u8>,
    /// The original drawn shadow (black pixels not touching the rail or a post).
    pub shadow: Vec<bool>,
    pub post_boxes: Vec<PostBox>,
}

/// One post: its pixel box in the frame (columns `x0..x1`, rows `y0..y1`), the foot point
/// (where it stands on the floor, in frame pixels) and the row where it meets the rail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostBox {
    pub x0: usize,
    pub x1: usize,
    pub y0: usize,
    pub y1: usize,
    pub foot: (f32, f32),
    /// Rail centre row above the post: `foot.1 − rail_row` is the rail height in pixels.
    pub rail_row: f32,
}

/// Column runs at least this long hold a post (a rail crossing a column is about 4–5 rows).
const POST_RUN: usize = 9;

/// Split a railing frame (palette indices, 0 transparent; `black` is the shadow colour).
///
/// - The shadow is the black pixels with no other opaque pixel beside them (the rail uses
///   black only as a one-pixel outline).
/// - In every column the first run of remaining pixels is rail. A run of `POST_RUN` rows or
///   more is a rail crossing a post: its top (the rail's thickness) stays rail, the rest is post.
/// - Pixels near a post's foot (the base plate) belong to the post; everything else is rail.
pub fn split_rail(px: &[u8], w: usize, h: usize, black: u8) -> RailSplit {
    let at = |x: isize, y: isize| -> u8 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            0
        } else {
            px[y as usize * w + x as usize]
        }
    };
    let mut shadow = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if px[y * w + x] == black {
                let lit = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let v = at(x as isize + dx, y as isize + dy);
                    v != 0 && v != black
                });
                shadow[y * w + x] = !lit;
            }
        }
    }
    let solid = |x: usize, y: usize| px[y * w + x] != 0 && !shadow[y * w + x];
    // column runs of solid pixels
    let runs: Vec<Vec<(usize, usize)>> = (0..w)
        .map(|x| {
            let mut out = Vec::new();
            let mut y = 0;
            while y < h {
                if solid(x, y) {
                    let s = y;
                    while y < h && solid(x, y) {
                        y += 1;
                    }
                    out.push((s, y));
                } else {
                    y += 1;
                }
            }
            out
        })
        .collect();
    // rail thickness: the median first run of columns without a post
    let mut thick: Vec<usize> = runs
        .iter()
        .filter_map(|r| r.first().map(|&(a, b)| b - a))
        .filter(|&n| n < POST_RUN)
        .collect();
    thick.sort();
    let t = thick.get(thick.len() / 2).copied().unwrap_or(4);
    // posts: groups of adjacent columns whose first run is long
    let is_post = |x: usize| runs[x].first().is_some_and(|&(a, b)| b - a >= POST_RUN);
    let mut post_boxes = Vec::new();
    let mut x = 0;
    while x < w {
        if !is_post(x) {
            x += 1;
            continue;
        }
        let x0 = x;
        while x < w && is_post(x) {
            x += 1;
        }
        let cols = x0..x;
        let top = cols.clone().map(|c| runs[c][0].0).min().unwrap();
        let bottom = cols.clone().map(|c| runs[c][0].1).max().unwrap();
        let rail_row = cols
            .clone()
            .map(|c| runs[c][0].0 as f32 + t as f32 / 2.0)
            .sum::<f32>()
            / cols.len() as f32;
        // the base plate spreads a few pixels to the sides at the bottom
        let (bx0, bx1) = (x0.saturating_sub(3), (x + 3).min(w));
        let by1 = (bottom + 2).min(h);
        post_boxes.push(PostBox {
            x0: bx0,
            x1: bx1,
            y0: top + t,
            y1: by1,
            foot: ((x0 + x) as f32 / 2.0, bottom as f32 - 1.0),
            rail_row,
        });
    }
    let mut rail = vec![0u8; w * h];
    let mut posts = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            if !solid(x, y) {
                continue;
            }
            let i = y * w + x;
            // the post's own columns below the rail; its outline and base plate beside it in
            // its lower part (a rail passing nearby stays higher up)
            let in_post = post_boxes.iter().any(|b| {
                let inside = x >= b.x0 && x < b.x1 && y < b.y1;
                let column = is_post(x) && y >= b.y0;
                let beside = x + 1 > b.x0 && x < b.x1 - 1 && y as f32 >= b.foot.1 - 6.0;
                inside && (column || beside)
            });
            if in_post {
                posts[i] = px[i];
            } else {
                rail[i] = px[i];
            }
        }
    }
    RailSplit {
        rail,
        posts,
        shadow,
        post_boxes,
    }
}

/// A railing's rail as straight runs in its plane: (x0, z0, x1, z1) in cells, relative to the
/// object's position. Runs lie along map x or map z (the kit's pieces are straight runs,
/// corners, T-pieces and crosses).
pub type RailRun = [f32; 4];

/// The rail's centre lines, from its pixels (`rail`, as `split_rail` gives it). Each pixel is
/// laid onto the rail's plane `height_px` above the floor (the inverse of the original
/// projection, as the renderer's raised floor decal does). Points along map x share their z
/// (within the band the rail's thickness smears them over), and the other way round.
pub fn rail_runs(
    rail: &[u8],
    w: usize,
    h: usize,
    x_off: i16,
    y_off: i16,
    height_px: f32,
) -> Vec<RailRun> {
    let mut pts = Vec::new();
    for r in 0..h {
        for c in 0..w {
            if rail[r * w + c] != 0 {
                let x = x_off as f32 + c as f32 + 0.5;
                let up = -(y_off as f32) + h as f32 - r as f32 - 0.5 - height_px;
                pts.push(((x / 16.0 + up / 8.0) * 0.5, (x / 16.0 - up / 8.0) * 0.5));
            }
        }
    }
    if pts.is_empty() {
        return Vec::new();
    }
    const BAND: f32 = 0.3;
    let mut runs = Vec::new();
    // along x: constant z (.1); along z: constant x (.0)
    for along_x in [true, false] {
        let key = |p: &(f32, f32)| if along_x { p.1 } else { p.0 };
        let pos = |p: &(f32, f32)| if along_x { p.0 } else { p.1 };
        let mut keys: Vec<f32> = pts.iter().map(key).collect();
        keys.sort_by(f32::total_cmp);
        // the densest window of width BAND
        let (mut best, mut j) = ((0usize, 0usize), 0usize);
        for i in 0..keys.len() {
            while keys[i] - keys[j] > BAND {
                j += 1;
            }
            if i + 1 - j > best.1 - best.0 {
                best = (j, i + 1);
            }
        }
        let (lo, hi) = (keys[best.0], keys[best.1 - 1]);
        let band: Vec<&(f32, f32)> = pts.iter().filter(|p| (lo..=hi).contains(&key(p))).collect();
        let mut along: Vec<f32> = band.iter().map(|p| pos(p)).collect();
        along.sort_by(f32::total_cmp);
        let (a0, a1) = (along[0], along[along.len() - 1]);
        // a run is long; a band crossed by a run the other way is only as long as it is wide
        if band.len() * 5 < pts.len() || a1 - a0 < BAND + 0.15 {
            continue;
        }
        let k = band.iter().map(|p| key(p)).sum::<f32>() / band.len() as f32;
        runs.push(if along_x {
            [a0, k, a1, k]
        } else {
            [k, a0, k, a1]
        });
    }
    runs
}

/// The shadow's screen offset from its rail (x right, y down), common to all frames of a
/// type: the shift that best lays the rail pixels onto the drawn shadow pixels.
pub fn rail_shadow_offset(frames: &[(&RailSplit, usize, usize)]) -> (i32, i32) {
    let mut best = ((0, 0), 0usize);
    for sy in 0..24i32 {
        for sx in -10..=10i32 {
            let mut score = 0;
            for (s, w, h) in frames {
                let (w, h) = (*w as i32, *h as i32);
                for y in 0..h {
                    for x in 0..w {
                        let (rx, ry) = (x - sx, y - sy);
                        if s.shadow[(y * w + x) as usize]
                            && rx >= 0
                            && ry >= 0
                            && rx < w
                            && ry < h
                            && s.rail[(ry * w + rx) as usize] != 0
                        {
                            score += 1;
                        }
                    }
                }
            }
            if score > best.1 {
                best = ((sx, sy), score);
            }
        }
    }
    best.0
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
