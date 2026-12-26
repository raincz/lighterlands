//! Loads baked images for one level: floor/wall texture arrays and a sprite atlas.

use anyhow::{Context, Result};
use ll_sim::data::GameData;
use std::collections::HashMap;
use std::path::Path;

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub fn load_png(p: &Path) -> Result<Image> {
    let img = image::open(p)
        .with_context(|| p.display().to_string())?
        .to_rgba8();
    Ok(Image {
        w: img.width(),
        h: img.height(),
        rgba: img.into_raw(),
    })
}

pub const FLOOR_W: u32 = 32;
/// Floor tile edge styles, cycled with G: the original jagged black gaps, seamless (filled
/// with the average of both sides), grout (that average half-way to black).
pub const FLOOR_EDGE_MODES: [&str; 3] = ["original", "seamless", "grout"];
pub const FLOOR_H: u32 = 16;
pub const WALL_W: u32 = 16;
pub const WALL_H: u32 = 48;

/// Which baked image of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Variant {
    Normal,
    /// straightened wall decal
    Flat,
    /// a railing's posts; the pipe's cross-section (per type, keyed facing 0 frame 0)
    Post,
    Profile,
    /// the party's sprite in member look n's colours (`F_NN.mM.pP.png`)
    Member(u8),
    /// face n of a frame rebuilt by a model (`F_NN.faceN.pP.png`)
    Face(u8),
}

pub struct LevelImages {
    /// The whole level's floor in original screen pixels, one layer per floor edge mode
    /// (see `floor_canvas`), plus the ground tile as a last layer when the level has ground.
    pub floors: Image,
    /// 16 layers of 16×48 (top-aligned), plus the real row count per layer.
    pub walls: Vec<u8>,
    pub wall_rows: [u32; 16],
    pub atlas: Image,
    /// (type name, facing, frame, variant) → atlas rect in pixels (x, y, w, h).
    pub frames: HashMap<(String, usize, usize, Variant), [u32; 4]>,
}

/// `variant`: 0 = source colours, 1–3 = the original's colour-remap light levels.
pub fn load_level(dir: &Path, data: &GameData, level: usize, variant: u32) -> Result<LevelImages> {
    let lf = &data.levels[level];
    let pal = lf.palette;
    let mut tiles = Vec::with_capacity(16);
    for &id in &lf.floor_ids {
        tiles.push(load_png(
            &dir.join(format!("tiles/floor/{id:02}.p{pal}.l{variant}.png")),
        )?);
    }
    let mut floors = floor_canvas(lf, &tiles);
    // the same floor for the views turned a quarter: composed of the bake's turned tiles
    // (`turned_canvas`), one more layer per floor edge mode
    let mut turned_tiles = Vec::with_capacity(16);
    for &id in &lf.floor_ids {
        turned_tiles.push(load_png(
            &dir.join(format!("tiles/floor/{id:02}.p{pal}.l{variant}.turned.png")),
        )?);
    }
    floors.rgba.extend(turned_canvas(lf, &turned_tiles).rgba);
    // the ground around the level: two more layers, the seamless tile at their top left, as
    // drawn and turned
    if let Some(rel) = &lf.ground {
        let g = load_png(&dir.join(rel))?;
        let turned_g = turned_ground(&g);
        for tile in [&g, &turned_g] {
            let mut layer = vec![0u8; (floors.w * floors.h * 4) as usize];
            for y in 0..tile.h.min(floors.h) {
                let (s, d) = ((y * tile.w * 4) as usize, (y * floors.w * 4) as usize);
                let n = (tile.w.min(floors.w) * 4) as usize;
                layer[d..d + n].copy_from_slice(&tile.rgba[s..s + n]);
            }
            floors.rgba.extend(layer);
        }
    }
    let mut walls = vec![0u8; (WALL_W * WALL_H * 4 * 16) as usize];
    let mut wall_rows = [32u32; 16];
    for (slot, &id) in lf.wall_ids.iter().enumerate() {
        let img = load_png(&dir.join(format!("tiles/wall/{id:02}.p{pal}.l{variant}.png")))?;
        let rows = img.h.min(WALL_H);
        wall_rows[slot] = rows;
        let n = (WALL_W * WALL_H * 4) as usize;
        let len = (WALL_W * rows * 4) as usize;
        walls[slot * n..slot * n + len].copy_from_slice(&img.rgba[..len]);
    }

    // Sprite atlas: shelf packing of every frame of every type, in this level's palette.
    // The party's sprite (`member_looks`) goes in once per member look, and as baked only
    // when one of the level's own objects is of its type.
    let mut imgs: Vec<((String, usize, usize, Variant), Image)> = Vec::new();
    for (name, st) in &data.sprites {
        let Some(st) = st else { continue };
        // the palette this type is baked in for the level's (D-V24)
        let pal = st.palette(pal as usize);
        let plain = st.member_looks == 0
            || data
                .objects
                .get(level)
                .is_some_and(|os| os.iter().any(|o| &o.type_name == name));
        for (f, frames) in st.facings.iter().enumerate() {
            for (i, fr) in frames.iter().enumerate() {
                let Some(fr) = fr else { continue };
                if plain {
                    let p = dir.join(format!("sprites/{name}/{f}_{i:02}.p{pal}.png"));
                    if let Ok(img) = load_png(&p) {
                        imgs.push(((name.clone(), f, i, Variant::Normal), img));
                    }
                }
                for m in 0..st.member_looks {
                    let p = dir.join(format!("sprites/{name}/{f}_{i:02}.m{m}.p{pal}.png"));
                    if let Ok(img) = load_png(&p) {
                        imgs.push(((name.clone(), f, i, Variant::Member(m as u8)), img));
                    }
                }
                for k in 0..fr.faces.as_ref().map_or(0, Vec::len) {
                    let p = dir.join(format!("sprites/{name}/{f}_{i:02}.face{k}.p{pal}.png"));
                    if let Ok(img) = load_png(&p) {
                        imgs.push(((name.clone(), f, i, Variant::Face(k as u8)), img));
                    }
                }
                if fr.rail.is_some() {
                    let p = dir.join(format!("sprites/{name}/{f}_{i:02}.post.p{pal}.png"));
                    if let Ok(img) = load_png(&p) {
                        imgs.push(((name.clone(), f, i, Variant::Post), img));
                    }
                }
                if fr.flat.is_some() {
                    let p = dir.join(format!("sprites/{name}/{f}_{i:02}.flat.p{pal}.png"));
                    if let Ok(img) = load_png(&p) {
                        imgs.push(((name.clone(), f, i, Variant::Flat), img));
                    }
                }
            }
        }
    }
    for (name, st) in &data.sprites {
        let has_rail = st.as_ref().is_some_and(|st| {
            st.facings
                .iter()
                .flatten()
                .flatten()
                .any(|fr| fr.rail.is_some())
        });
        let pal = st
            .as_ref()
            .map_or(pal as usize, |st| st.palette(pal as usize));
        if has_rail
            && let Ok(img) = load_png(&dir.join(format!("sprites/{name}/profile.p{pal}.png")))
        {
            imgs.push(((name.clone(), 0, 0, Variant::Profile), img));
        }
    }
    imgs.sort_by(|a, b| b.1.h.cmp(&a.1.h).then(a.0.cmp(&b.0)));
    const AW: u32 = 1024;
    let (mut x, mut y, mut row_h) = (0u32, 0u32, 0u32);
    let mut placed = Vec::with_capacity(imgs.len());
    for (key, img) in &imgs {
        if x + img.w + 1 > AW {
            x = 0;
            y += row_h + 1;
            row_h = 0;
        }
        placed.push((key.clone(), [x, y, img.w, img.h]));
        x += img.w + 1;
        row_h = row_h.max(img.h);
    }
    let ah = (y + row_h + 1).next_power_of_two().max(64);
    let mut atlas = vec![0u8; (AW * ah * 4) as usize];
    let mut frames = HashMap::new();
    for ((key, img), (_, r)) in imgs.iter().zip(&placed) {
        for row in 0..img.h {
            let src = (row * img.w * 4) as usize;
            let dst = (((r[1] + row) * AW + r[0]) * 4) as usize;
            atlas[dst..dst + (img.w * 4) as usize]
                .copy_from_slice(&img.rgba[src..src + (img.w * 4) as usize]);
        }
        frames.insert(key.clone(), *r);
    }
    Ok(LevelImages {
        floors,
        walls,
        wall_rows,
        atlas: Image {
            w: AW,
            h: ah,
            rgba: atlas,
        },
        frames,
    })
}

/// The level's floor as the original draws it: every cell's 32×16 diamond blitted at its
/// screen position. The diamonds tile the plane exactly (no overlaps, no gaps), so each pixel,
/// including those straddling a cell edge, belongs to exactly one tile, and stays a whole
/// pixel when the floor is mapped onto 3D cells.
///
/// Pixel (X, Y) covers world points with X = 16(x + z), Y = 8(z − x + width); cell (cx, cz)'s
/// tile has its top-left at (16(cx + cz), 8(cz − cx + width) − 8): the top row (cz = 0,
/// cx = width − 1) starts at Y = 0. The shader uses the same
/// mapping. Three layers: retail, seamless and grout (`FLOOR_EDGE_MODES`).
/// Subsamples per side of a resampled pixel (`turned_ground`).
const TURN_SAMPLES: usize = 3;

/// The colour most of a pixel's subsamples have (RGBA as one word; see-through counts as a
/// colour of its own), ties to the earliest: the subsamples come centre first. No colour is
/// made up, as in the library's straightening.
fn majority(samples: &[u32]) -> u32 {
    let mut best = (0, samples[0]);
    for (k, &c) in samples.iter().enumerate() {
        if samples[..k].contains(&c) {
            continue;
        }
        let n = samples[k..].iter().filter(|&&d| d == c).count();
        if n > best.0 {
            best = (n, c);
        }
    }
    best.1
}

/// The subsample offsets inside a pixel, centre first.
fn subsamples() -> Vec<(f32, f32)> {
    let n = TURN_SAMPLES;
    let mut o: Vec<(f32, f32)> = (0..n * n)
        .map(|k| {
            (
                ((k % n) as f32 + 0.5) / n as f32,
                ((k / n) as f32 + 0.5) / n as f32,
            )
        })
        .collect();
    o.sort_by(|a, b| {
        let d = |p: &(f32, f32)| (p.0 - 0.5).powi(2) + (p.1 - 0.5).powi(2);
        d(a).total_cmp(&d(b))
    });
    o
}

/// The ground tile (seamless on the original's cell lattice, period 32 × 16) for the turned
/// views (`turned_canvas`), resampled here (the ground is no tile the bake turns), its pixels square in the turned grid. The ground repeats once a
/// cell, so any 32 × 16 window of the turned grid is a period: the tile is the window at the
/// origin, and the shader repeats it without the original lattice's offset.
fn turned_ground(g: &Image) -> Image {
    let (tw, th) = (g.w as i32, g.h as i32);
    let at = |x: f32, z: f32| -> u32 {
        // the shader's lattice: (X mod 32, (Y + 8) mod 16) of the original grid
        let (px, py) = (
            (16.0 * (x + z)).floor() as i32,
            (8.0 * (z - x)).floor() as i32,
        );
        let (u, v) = (px.rem_euclid(tw), (py + 8).rem_euclid(th));
        let i = ((v * tw + u) * 4) as usize;
        u32::from_le_bytes([g.rgba[i], g.rgba[i + 1], g.rgba[i + 2], g.rgba[i + 3]])
    };
    let sub = subsamples();
    let mut rgba = vec![0u8; (tw * th * 4) as usize];
    let mut samples = vec![0u32; sub.len()];
    for j in 0..th {
        for i in 0..tw {
            for (k, &(dx, dy)) in sub.iter().enumerate() {
                let (a, b) = ((i as f32 + dx) / 16.0, (j as f32 + dy) / 8.0);
                samples[k] = at((a + b) / 2.0, (b - a) / 2.0);
            }
            let d = ((j * tw + i) * 4) as usize;
            rgba[d..d + 4].copy_from_slice(&majority(&samples).to_le_bytes());
        }
    }
    Image {
        w: g.w,
        h: g.h,
        rgba,
    }
}

pub fn floor_canvas(lf: &ll_sim::data::LevelFile, tiles: &[Image]) -> Image {
    compose_floor(lf, tiles, false)
}

/// The floor image for the views turned a quarter from the original's, from the bake's turned
/// tiles (`NN.pP.lL.turned.png`: the impure floor model's from-aside textures, tiles with teeth
/// in the original tiles' layout): composed as the original floor is, on the turned grid.
pub fn turned_canvas(lf: &ll_sim::data::LevelFile, tiles: &[Image]) -> Image {
    compose_floor(lf, tiles, true)
}

/// The floor composed of its tiles, every pixel whole and owned by the tile drawn there, on
/// the original grid (X = 16(x + z), Y = 8(z − x + w)) or the turned one (X' = 16(x − z + h),
/// Y' = 8(x + z)); then its edge modes as layers (as drawn, seamless, grout).
fn compose_floor(lf: &ll_sim::data::LevelFile, tiles: &[Image], turned: bool) -> Image {
    let (mw, mh) = (lf.width as i32, lf.height as i32);
    let (fw, fh) = (FLOOR_W as i32, FLOOR_H as i32);
    let cw = (fw / 2) * (mw + mh) + fw;
    let ch = (fh / 2) * (mw + mh) + fh;
    let mut c = vec![0u8; (cw * ch * 4) as usize];
    for cz in 0..mh {
        for cx in 0..mw {
            let slot = lf.floor[(cz * mw + cx) as usize];
            let Some(t) = usize::try_from(slot).ok().and_then(|s| tiles.get(s)) else {
                continue;
            };
            let (ox, oy) = if turned {
                ((fw / 2) * (cx - cz + mh) - fw / 2, (fh / 2) * (cx + cz))
            } else {
                ((fw / 2) * (cx + cz), (fh / 2) * (cz - cx + mw) - fh / 2)
            };
            for y in 0..fh {
                for x in 0..fw {
                    let si = ((y * fw + x) * 4) as usize;
                    let (px, py) = (ox + x, oy + y);
                    if t.rgba[si + 3] > 127 && px >= 0 && py >= 0 && px < cw && py < ch {
                        let di = ((py * cw + px) * 4) as usize;
                        c[di..di + 4].copy_from_slice(&t.rgba[si..si + 4]);
                    }
                }
            }
        }
    }
    // pixels straddling a cell edge: their corners lie in different cells
    let cell = |x: f32, y: f32| {
        if turned {
            // x − z = X'/16 − h, x + z = Y'/8
            let (a, b) = (x / 16.0 - mh as f32, y / 8.0);
            (
                ((a + b) / 2.0).floor() as i32,
                ((b - a) / 2.0).floor() as i32,
            )
        } else {
            let (s, d) = (x / 16.0, y / 8.0 - mw as f32);
            (
                ((s - d) / 2.0).floor() as i32,
                ((s + d) / 2.0).floor() as i32,
            )
        }
    };
    let seam = |x: i32, y: i32| {
        let (x, y) = (x as f32, y as f32);
        let a = cell(x + 0.01, y + 0.01);
        [(0.99, 0.01), (0.01, 0.99), (0.99, 0.99)]
            .iter()
            .any(|&(dx, dy)| cell(x + dx, y + dy) != a)
    };
    let px = |x: i32, y: i32| -> Option<[f32; 3]> {
        if x < 0 || y < 0 || x >= cw || y >= ch {
            return None;
        }
        let i = ((y * cw + x) * 4) as usize;
        (c[i + 3] > 127).then(|| [c[i] as f32, c[i + 1] as f32, c[i + 2] as f32])
    };
    let layer = (cw * ch * 4) as usize;
    let mut out = vec![0u8; layer * 3];
    out[..layer].copy_from_slice(&c);
    out[layer..2 * layer].copy_from_slice(&c);
    out[2 * layer..].copy_from_slice(&c);
    for y in 0..ch {
        for x in 0..cw {
            if px(x, y).is_none() || !seam(x, y) {
                continue;
            }
            let n: Vec<[f32; 3]> = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter_map(|&(dx, dy)| px(x + dx, y + dy))
                .collect();
            let k = n.len() as f32;
            let avg = [0, 1, 2].map(|j| n.iter().map(|p| p[j]).sum::<f32>() / k);
            let i = ((y * cw + x) * 4) as usize;
            for j in 0..3 {
                out[layer + i + j] = avg[j].round() as u8;
                out[2 * layer + i + j] = (avg[j] / 2.0).round() as u8;
            }
        }
    }
    Image {
        w: cw as u32,
        h: ch as u32,
        rgba: out,
    }
}
