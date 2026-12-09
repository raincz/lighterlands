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
    /// tall stairs: the ramp (original projection), the doorway and the side (straightened)
    Ramp,
    Entry,
    Side,
    /// the part of a wall object lying on the floor (fountain basin, altar shadow)
    Floor,
    /// a floating object drawn upright (the altar's fire bowl)
    Float,
    /// a railing's posts; the pipe's cross-section (per type, keyed facing 0 frame 0)
    Post,
    Profile,
    /// a furniture box: top face, the sides along map z and x, what stands on it
    BoxTop,
    BoxSideZ,
    BoxSideX,
    /// the sides' slabs (the top's thickness, on the top's edge)
    BoxSlabZ,
    BoxSlabX,
    /// the sides' legs for the copies on the opposite planes (one leg per corner)
    BoxSideZCopy,
    BoxSideXCopy,
    BoxAbove,
    /// the party's sprite in member look n's colours (`F_NN.mM.pP.png`)
    Member(u8),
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
    // the ground around the level: one more layer, the seamless tile at its top left
    if let Some(rel) = &lf.ground {
        let g = load_png(&dir.join(rel))?;
        let mut layer = vec![0u8; (floors.w * floors.h * 4) as usize];
        for y in 0..g.h.min(floors.h) {
            let (s, d) = ((y * g.w * 4) as usize, (y * floors.w * 4) as usize);
            let n = (g.w.min(floors.w) * 4) as usize;
            layer[d..d + n].copy_from_slice(&g.rgba[s..s + n]);
        }
        floors.rgba.extend(layer);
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
                if fr.wedge.is_some() {
                    for (tag, v) in [
                        ("ramp", Variant::Ramp),
                        ("entry", Variant::Entry),
                        ("side", Variant::Side),
                    ] {
                        let p = dir.join(format!("sprites/{name}/{f}_{i:02}.{tag}.p{pal}.png"));
                        if let Ok(img) = load_png(&p) {
                            imgs.push(((name.clone(), f, i, v), img));
                        }
                    }
                }
                for (on, tag, v) in [
                    (fr.floor_part, "floor", Variant::Floor),
                    (fr.float_part.is_some(), "float", Variant::Float),
                ] {
                    if on {
                        let p = dir.join(format!("sprites/{name}/{f}_{i:02}.{tag}.p{pal}.png"));
                        if let Ok(img) = load_png(&p) {
                            imgs.push(((name.clone(), f, i, v), img));
                        }
                    }
                }
                if let Some(bx) = &fr.boxed {
                    let mut parts = vec![
                        ("top", Variant::BoxTop),
                        ("sidez", Variant::BoxSideZ),
                        ("sidex", Variant::BoxSideX),
                        ("slabz", Variant::BoxSlabZ),
                        ("slabx", Variant::BoxSlabX),
                        ("sidezc", Variant::BoxSideZCopy),
                        ("sidexc", Variant::BoxSideXCopy),
                    ];
                    if bx.above.is_some() {
                        parts.push(("above", Variant::BoxAbove));
                    }
                    for (tag, v) in parts {
                        let p = dir.join(format!("sprites/{name}/{f}_{i:02}.{tag}.p{pal}.png"));
                        if let Ok(img) = load_png(&p) {
                            imgs.push(((name.clone(), f, i, v), img));
                        }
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
pub fn floor_canvas(lf: &ll_sim::data::LevelFile, tiles: &[Image]) -> Image {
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
            let (ox, oy) = ((fw / 2) * (cx + cz), (fh / 2) * (cz - cx + mw) - fh / 2);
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
        let (s, d) = (x / 16.0, y / 8.0 - mw as f32);
        (
            ((s - d) / 2.0).floor() as i32,
            ((s + d) / 2.0).floor() as i32,
        )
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
