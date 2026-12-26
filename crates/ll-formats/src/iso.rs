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

/// Screen pixels per world unit vertically (S·cos 30°, with S·√2 = 32).
pub const PX_PER_UNIT: f32 = 19.595_918;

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
