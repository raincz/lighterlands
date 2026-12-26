//! The bake: turn a game's composed pieces (`games::Pieces`) into engine-ready assets.
//!
//! Conventions (docs/importer.md): no palettes past this point, all images are RGBA8.
//!
//! Output:
//!   tiles/floor/NN.pP.lL.png  32×16 isometric floor diamond, RGBA
//!   tiles/wall/NN.pP.lL.png   wall face, unsheared to a 16-wide rectangle, RGBA
//!       P = palette (only those a level actually pairs with the tile)
//!       L = 0: source colours; 1..3: the game's three colour-remap tables (light levels)
//!   levels/NN.json          dimensions, tile-slot tables, per-cell floor (-1: none) / north /
//!                           west walls, the sky background or the ground around it, if any
//!   tiles/sky/NN.pP.png     a sky floor tile as a seamless rectangle (Shadoworlds' starfield)
//!   tiles/beyond.pP.png     a program's beyond tile, seamless (Shadowlands' ground)
//!   tiles/ground/NN.pP.png  a level's beyond floor tile as ground, seamless (Shadoworlds)
//!   sprites/<type>/F_NN.pP.png  object sprite frames (facing F, frame NN), RGBA, per level palette
//!   sprites/<type>/F_NN.mM.pP.png  the party's sprite per member look M (its colours)
//!   sprites/<type>/icon_NN.png  inventory icons, 16×16 RGBA in the inventory palette;
//!                           types.json `icon` says which one an item shows
//!   sprites.json            frame anchors (x_off, y_off) and sizes per type and facing
//!   objects/NN.json         per-level objects: decoded fields + raw 48-byte record
//!   logic/NN.json           per-level puzzle gates (inputs → target action), by object index
//!   text.json               in-game messages by id
//!   ui/font.png             the 8×8 UI font, glyphs '!'..'z' in a row, white on transparent
//!   ui/panel.json           the main screen's per-member panel: sizes, zones, buttons, layouts,
//!                           file names and colours per palette (docs/ui.md, docs/importer.md)
//!   ui/panel/NAME[.mM].pP.png  its pieces per member tint M and level palette P
//!   ui/font_small.png       the panel's 6-row font, 8-wide cells from ' ', white on transparent
//!   ui/message.json         the sign message box: colours per level palette, the small font
//!   ui/inventory.json       the retail inventory screen's art: pieces, their meaning, the
//!                           retail layout, colours (docs/ui.md, docs/importer.md)
//!   ui/inventory/NAME.png   its pieces in the inventory palette (background.png opaque)
//!   ui/strip.json           Shadoworlds' main-screen strip (four face panels, the shared
//!                           figure): pieces, where retail draws them, zones, colours
//!   ui/strip/NAME[.pP].png  its pieces in the strip's own palette (`.pP`: the pointers, per
//!                           level palette)
//!   ui/party_inventory.json Shadoworlds' inventory screen (the whole party on one screen)
//!   ui/party_inventory/NAME.png  its pieces in the inventory palette (background.png opaque)
//!   ui/title.png            the title picture, 320×200, opaque, in its own palette
//!   audio/                  music and effects as FLAC, with audio.json (see audio.rs)
//!   bake.json               what was baked, from which source

use crate::games::{self, Pieces};
use anyhow::{Context, Result};
use ll_formats::{huf::HufArchive, iso, level, logic, module, st, text};
use serde::Serialize;
use std::fs;
use std::path::Path;

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    let f = fs::File::create(path)?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// Indexed pixels → RGBA, colour 0 transparent.
fn to_rgba(px: &[u8], pal: &[st::Rgb]) -> Vec<u8> {
    px.iter()
        .flat_map(|&i| {
            if i == 0 {
                [0, 0, 0, 0]
            } else {
                let c = pal[i as usize];
                [c[0], c[1], c[2], 255]
            }
        })
        .collect()
}

/// Undo the isometric shear of a wall face: column c is shifted down by c/2.
fn unshear_wall(px: &[u8], w: usize) -> (Vec<u8>, usize) {
    let h = px.len() / w;
    let shift = (w - 1) / 2;
    let fh = h - shift;
    let mut out = vec![0u8; w * fh];
    for c in 0..w {
        for r in 0..fh {
            out[r * w + c] = px[(r + c / 2) * w + c];
        }
    }
    (out, fh)
}

/// Cut a painted backdrop out of an unsheared wall face (docs/levels.md, Painted backdrops):
/// pixels of the `backdrop` colours that connect (4-neighbours, through backdrop colours) to the
/// face's border or its transparent corner become colour 0; then specks of at most two
/// pixels left standing alone in the cut-out (8-neighbours) go too. Colours inside the
/// object's silhouette survive even when they are backdrop colours: only the connected
/// surround is cut.
fn cut_backdrop(px: &mut [u8], w: usize, backdrop: &[u8]) {
    let h = px.len() / w;
    let open = |v: u8| v == 0 || backdrop.contains(&v);
    let mut cut = vec![false; px.len()];
    let mut stack: Vec<usize> = (0..px.len())
        .filter(|&i| {
            let (x, y) = (i % w, i / w);
            (x == 0 || y == 0 || x + 1 == w || y + 1 == h || px[i] == 0) && open(px[i])
        })
        .collect();
    while let Some(i) = stack.pop() {
        if cut[i] {
            continue;
        }
        cut[i] = true;
        let (x, y) = (i % w, i / w);
        let mut push = |nx: usize, ny: usize| {
            let j = ny * w + nx;
            if !cut[j] && open(px[j]) {
                stack.push(j);
            }
        };
        if x > 0 {
            push(x - 1, y);
        }
        if x + 1 < w {
            push(x + 1, y);
        }
        if y > 0 {
            push(x, y - 1);
        }
        if y + 1 < h {
            push(x, y + 1);
        }
    }
    // the specks: small 8-connected islands of kept pixels
    let mut seen = cut.clone();
    for start in 0..px.len() {
        if seen[start] {
            continue;
        }
        let mut island = vec![];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            island.push(i);
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    let j = ny as usize * w + nx as usize;
                    if !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if island.len() <= 2 {
            island.iter().for_each(|&i| cut[i] = true);
        }
    }
    for (p, c) in px.iter_mut().zip(cut) {
        if c {
            *p = 0;
        }
    }
}

#[derive(Serialize)]
struct LevelJson<'a> {
    /// Palette used to bake this level's tiles (the `P` in tile file names).
    palette: u16,
    width: u16,
    height: u16,
    floor_ids: &'a [u8; 16],
    wall_ids: &'a [u8; 16],
    extra: &'a [u16; 2],
    /// Row-major, `width*height` entries each: local floor slot, or -1 for no floor: the
    /// cells outside the level (see `outside`) and sky cells.
    floor: Vec<i8>,
    /// Local wall slot on the north edge, or -1.
    north: Vec<i8>,
    /// Local wall slot on the west edge, or -1.
    west: Vec<i8>,
    /// Outdoors: the day phase sets every cell's base light (party.md, `light_reset`).
    daylight: bool,
    /// The background where there's no floor: a seamless image to repeat behind the level
    /// (`tiles/sky/…`, `tiles/beyond.pP.png`), or absent for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    sky: Option<String>,
    /// Endless ground around the level and on its cells without floor: a seamless image on
    /// the floor's diamond lattice (`tiles/beyond.pP.png`), or absent for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    ground: Option<String>,
}

/// Cells outside the level. The map stores only north and west walls per cell, so the outer
/// walls on the east and south edges stand on the last column's / last row's inner edges, and
/// those cells lie beyond them; the first column never has a wall at all. In both games no
/// level has a wall or an object in them (save Shadowlands level 1's two signs, placed beyond
/// the map). The originals draw their floor (Shadoworlds: a strip of station floor around
/// space); the engine leaves them out. The walls stored in them stay.
fn outside(w: usize, h: usize, x: usize, y: usize) -> bool {
    x == 0 || x + 1 == w || y + 1 == h
}

/// A floor tile as a seamless rectangle: the diamond tiles the plane on a 32×16 lattice, so
/// each pixel outside the diamond comes from the neighbouring diamond, half a period away.
fn seamless_floor(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let src = if rgba[i + 3] > 127 {
                i
            } else {
                (((y + h / 2) % h) * w + (x + w / 2) % w) * 4
            };
            out[i..i + 4].copy_from_slice(&rgba[src..src + 4]);
            out[i + 3] = 255;
        }
    }
    out
}

#[derive(Serialize)]
struct BakeJson {
    format: u32,
    /// Game id (`ll_sim::Game`): "shadowlands" or "shadoworlds".
    game: &'static str,
    importer: &'static str,
    /// Inputs and code this bake was made from (`pipeline::fingerprint`); a mismatch triggers
    /// a rebake.
    fingerprint: String,
    /// Which medium each piece came from (piece → medium id).
    sources: serde_json::Map<String, serde_json::Value>,
    palettes: usize,
    tile_images: usize,
    levels: usize,
    /// The level a new game starts on (1-based, like the level files).
    start_level: usize,
    object_lists: usize,
}

/// Bakes a game's composed pieces into `out` (which should be empty).
pub fn bake(
    pc: &Pieces,
    out: &Path,
    tracker: crate::audio::Tracker,
    fingerprint: &str,
) -> Result<()> {
    bake_pieces(pc, out, fingerprint)?;
    crate::audio::bake(&pc.audio, tracker, out)
}

/// A colour that moves by more than this (in any channel, of 255) between two palettes counts
/// as a visible difference (D-V24).
const VARIANT_SHIFT: i32 = 20;
/// A type whose frames all have less than this share of their pixels moving visibly between
/// two palettes is drawn the same in both (D-V24).
const VARIANT_SHARE: f32 = 0.10;

/// The palettes a type's frames are written in (`kept`, as few as differ visibly), and for every
/// level palette the one it draws (`map`). How many palettes it meets (`met`): those of the
/// levels it's placed on; the party everywhere. What the party carries looks the same on every
/// level (one variant, its most placed palette; D-V25). D-V24.
struct Variants {
    kept: std::collections::BTreeSet<usize>,
    map: std::collections::BTreeMap<usize, usize>,
    met: usize,
}

fn variants(
    m: &module::Module,
    palettes: &[Vec<st::Rgb>],
    level_palettes: &std::collections::BTreeSet<usize>,
    placed: Option<&std::collections::BTreeMap<usize, usize>>,
    party: bool,
    carried: bool,
) -> Variants {
    let first = *level_palettes.first().unwrap_or(&0);
    // the reference: where most of its objects stand
    let main = placed
        .and_then(|p| {
            p.iter()
                .max_by_key(|&(&pal, &n)| (n, std::cmp::Reverse(pal)))
        })
        .map_or(first, |(&pal, _)| pal);
    let met: std::collections::BTreeSet<usize> = if party {
        level_palettes.clone()
    } else {
        placed
            .map(|p| p.keys().copied().collect())
            .unwrap_or_default()
    };
    let shown = |pal: usize| level_palettes.contains(&pal);
    let mut kept = std::collections::BTreeSet::from([main]);
    if !carried {
        let frames: Vec<&module::Frame> = m.facings.iter().flatten().flatten().collect();
        // the largest share of a frame's pixels whose colour moves visibly from a to b
        let shift = |a: &[st::Rgb], b: &[st::Rgb]| -> f32 {
            frames
                .iter()
                .map(|fr| {
                    let px = fr.pixels.iter().filter(|&&c| c != 0);
                    let n = px.clone().count().max(1);
                    let moved = px
                        .filter(|&&c| {
                            let (x, y) = (a[c as usize & 15], b[c as usize & 15]);
                            (0..3).any(|k| (x[k] as i32 - y[k] as i32).abs() > VARIANT_SHIFT)
                        })
                        .count();
                    moved as f32 / n as f32
                })
                .fold(0.0, f32::max)
        };
        for &pal in met.iter().filter(|&&p| shown(p)) {
            if kept
                .iter()
                .all(|&k| shift(&palettes[k], &palettes[pal]) >= VARIANT_SHARE)
            {
                kept.insert(pal);
            }
        }
    }
    // every level palette draws its own variant if kept, else the nearest kept one by colour
    // (one never met: a spawn, an item carried there), else the reference
    let map = level_palettes
        .iter()
        .map(|&pal| {
            let to = if kept.contains(&pal) {
                pal
            } else if carried {
                main
            } else {
                let dist = |k: usize| -> i64 {
                    (0..16)
                        .map(|c| {
                            (0..3)
                                .map(|j| {
                                    (palettes[k][c][j] as i64 - palettes[pal][c][j] as i64).abs()
                                })
                                .sum::<i64>()
                        })
                        .sum()
                };
                *kept.iter().min_by_key(|&&k| dist(k)).unwrap_or(&main)
            };
            (pal, to)
        })
        .collect();
    Variants {
        kept,
        map,
        met: met.len().max(1),
    }
}

fn bake_pieces(pc: &Pieces, out: &Path, fingerprint: &str) -> Result<()> {
    let palettes: Vec<Vec<st::Rgb>> = pc
        .palettes
        .as_chunks::<32>()
        .0
        .iter()
        .map(|p| st::palette(p, 16))
        .collect();
    // the colour index drawn as black (railing shadows); the same in every palette
    let black = palettes
        .first()
        .and_then(|p| (1..p.len()).find(|&i| p[i] == [0, 0, 0]))
        .unwrap_or(0) as u8;
    // colours a drawn shadow's soft edge may use: the near-black ones (Shadowlands' dark teal
    // 0,36,36); the same in every palette
    let shadow_edge: u16 = palettes.first().map_or(0, |p| {
        (1..p.len().min(16))
            .filter(|&i| {
                let [r, g, b] = p[i];
                i as u8 != black
                    && 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32) < 32.0
            })
            .fold(0, |m, i| m | 1 << i)
    });
    let real_palettes = pc
        .palettes
        .as_chunks::<32>()
        .0
        .iter()
        .filter(|p| p.iter().any(|&b| b != 0))
        .count();

    let levels = level::level_table(&pc.level_table)?;

    // Tiles: only the (tile, palette) pairs some level uses.
    let mut tiles_written = 0;
    for (kind, data, w) in [
        ("floor", &pc.floor_tiles, 32usize),
        ("wall", &pc.wall_tiles, 16),
    ] {
        let arc = HufArchive::parse(data)?;
        let dir = out.join("tiles").join(kind);
        fs::create_dir_all(&dir)?;
        let mut pairs = std::collections::BTreeSet::new();
        for l in &levels {
            let ids = if kind == "floor" {
                &l.floor_ids
            } else {
                &l.wall_ids
            };
            for &id in ids {
                pairs.insert((id as usize, l.extra[0] as usize));
            }
        }
        for (i, p) in pairs {
            let px = arc.decode_pixels(i)?;
            let (px, h) = if kind == "wall" {
                let (mut face, h) = unshear_wall(&px, w);
                if let Some((_, colours)) = pc.wall_backdrops.iter().find(|b| b.0 as usize == i) {
                    cut_backdrop(&mut face, w, colours);
                }
                (face, h)
            } else {
                (px.clone(), px.len() / w)
            };
            let pal = palettes
                .get(p)
                .with_context(|| format!("level palette {p} out of range"))?;
            for l in 0..=pc.light_luts.len() {
                let lit: Vec<u8> = if l == 0 {
                    px.clone()
                } else {
                    px.iter()
                        .map(|&c| pc.light_luts[l - 1][c as usize])
                        .collect()
                };
                let rgba = to_rgba(&lit, pal);
                write_png(
                    &dir.join(format!("{i:02}.p{p}.l{l}.png")),
                    w as u32,
                    h as u32,
                    &rgba,
                )?;
                tiles_written += 1;
                // floor tiles once more for the views a quarter turned (models.rs `turned_tile`)
                if kind == "floor" {
                    let turned = crate::models::turned_tile(&rgba, w, h)
                        .with_context(|| format!("floor tile {i} turned"))?;
                    write_png(
                        &dir.join(format!("{i:02}.p{p}.l{l}.turned.png")),
                        w as u32,
                        h as u32,
                        &turned,
                    )?;
                    // a debug build: an example tile beside the floor model, to work on it
                    if let Some(d) = crate::models::source_dir()
                        && pc.game == "shadowlands"
                        && (i, p, l) == (15, 1, 3)
                    {
                        write_png(&d.join("floor.png"), w as u32, h as u32, &rgba)?;
                    }
                }
            }
        }
    }

    // Levels
    let ldir = out.join("levels");
    fs::create_dir_all(&ldir)?;
    let mut sky_images = std::collections::BTreeSet::new();
    let mut beyond_images = std::collections::BTreeSet::new();
    let mut ground_images = std::collections::BTreeSet::new();
    for (i, l) in levels.iter().enumerate() {
        let mp = pc
            .maps
            .get(i)
            .with_context(|| format!("no map for level {}", i + 1))?;
        let (w, h) = (l.width as usize, l.height as usize);
        let m = level::Map::parse(mp, w, h)?;
        let slot = |o: Option<u8>| o.map_or(-1, |v| v as i8);
        let is_sky = |c: &level::Cell| {
            pc.sky_floor_tiles
                .contains(&l.floor_ids[c.floor as usize & 15])
        };
        let floor: Vec<i8> = m
            .cells
            .iter()
            .enumerate()
            .map(|(k, c)| {
                if outside(w, h, k % w, k / w) || is_sky(c) {
                    -1
                } else {
                    c.floor as i8
                }
            })
            .collect();
        // What shows where the level has no floor (docs/levels.md): the beyond tile, as
        // endless ground, or as the sky when it is a sky tile; a level with sky cells shows
        // the sky in any case.
        let p = l.extra[0];
        let mut sky = None;
        let mut ground = None;
        let sky_tile = |t: u8, sky_images: &mut std::collections::BTreeSet<(u8, u16)>| {
            sky_images.insert((t, p));
            format!("tiles/sky/{t:02}.p{p}.png")
        };
        match &pc.beyond {
            games::Beyond::Program(_) => {
                beyond_images.insert(p);
                ground = Some(format!("tiles/beyond.p{p}.png"));
            }
            games::Beyond::LevelFloorTile => {
                let t = (l.extra[1] >> 8) as u8;
                if pc.sky_floor_tiles.contains(&t) {
                    sky = Some(sky_tile(t, &mut sky_images));
                } else {
                    ground_images.insert((t, p));
                    ground = Some(format!("tiles/ground/{t:02}.p{p}.png"));
                }
            }
            games::Beyond::None => {}
        }
        if sky.is_none()
            && let Some(c) = m.cells.iter().find(|c| is_sky(c))
        {
            sky = Some(sky_tile(
                l.floor_ids[c.floor as usize & 15],
                &mut sky_images,
            ));
        }
        let j = LevelJson {
            palette: l.extra[0],
            width: l.width,
            height: l.height,
            floor_ids: &l.floor_ids,
            wall_ids: &l.wall_ids,
            extra: &l.extra,
            daylight: (pc.daylight)(i, l.extra[0]),
            floor,
            north: m.cells.iter().map(|c| slot(c.north)).collect(),
            west: m.cells.iter().map(|c| slot(c.west)).collect(),
            sky,
            ground,
        };
        fs::write(
            ldir.join(format!("{:02}.json", i + 1)),
            serde_json::to_string(&j)?,
        )?;
    }

    // Sky backgrounds and ground: a floor tile at full light (the engine's base variant,
    // `l3`), as a seamless rectangle
    let arc = HufArchive::parse(&pc.floor_tiles)?;
    for (kind, set) in [("sky", sky_images), ("ground", ground_images)] {
        if set.is_empty() {
            continue;
        }
        let dir = out.join("tiles").join(kind);
        fs::create_dir_all(&dir)?;
        for (t, p) in set {
            let px = arc.decode_pixels(t as usize)?;
            let lit: Vec<u8> = px.iter().map(|&c| pc.light_luts[2][c as usize]).collect();
            let pal = palettes
                .get(p as usize)
                .with_context(|| format!("palette {p}"))?;
            let rgba = seamless_floor(&to_rgba(&lit, pal), 32, px.len() / 32);
            write_png(
                &dir.join(format!("{t:02}.p{p}.png")),
                32,
                (px.len() / 32) as u32,
                &rgba,
            )?;
        }
    }

    // A program's beyond tile, per level palette, in its source colours (the original draws
    // it without the light remap), as a seamless rectangle
    if let games::Beyond::Program(px) = &pc.beyond {
        for p in beyond_images {
            let pal = palettes
                .get(p as usize)
                .with_context(|| format!("palette {p}"))?;
            let rgba = seamless_floor(&to_rgba(px, pal), 32, 16);
            write_png(&out.join(format!("tiles/beyond.p{p}.png")), 32, 16, &rgba)?;
        }
    }

    // Sprites (type modules)
    let sdir = out.join("sprites");
    let mut sprite_index = serde_json::Map::new();
    let mut icon_rules = std::collections::HashMap::new();
    let level_palettes: std::collections::BTreeSet<usize> =
        levels.iter().map(|l| l.extra[0] as usize).collect();
    // Where each type is placed: per kind, how many of its objects stand on levels of each
    // palette (D-V24, `variants`)
    let lists = level::object_lists(&pc.object_lists)?;
    let layout = |k: u16| pc.type_entry(k).map(|t| t.info.record).unwrap_or_default();
    let mut placed: std::collections::HashMap<u16, std::collections::BTreeMap<usize, usize>> =
        std::collections::HashMap::new();
    for (i, recs) in lists.iter().enumerate() {
        let Some(l) = levels.get(i) else { continue };
        for r in recs {
            let kind = level::object_record_as(r, layout).kind;
            *placed
                .entry(kind)
                .or_default()
                .entry(l.extra[0] as usize)
                .or_default() += 1;
        }
    }
    let mut collapsed_types = 0;
    let mut kept_variants = 0;
    for (kind, t) in pc.types.iter().enumerate() {
        let (name, info_t) = (t.name.as_str(), t.info);
        let Some(module_bytes) = &t.module else {
            sprite_index.insert(name.into(), serde_json::Value::Null);
            continue;
        };
        let m = match module::parse(module_bytes) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("warning: module {name}: {e}; no sprites");
                sprite_index.insert(name.into(), serde_json::Value::Null);
                continue;
            }
        };
        let dir = sdir.join(name);
        fs::create_dir_all(&dir)?;
        let looks: &[[u8; 16]] = match &pc.member_looks {
            Some(ml) if ml.type_name == name => &ml.tints,
            _ => &[],
        };
        // Which palettes this type's frames are written in, and which variant each level
        // palette draws (D-V24, `variants`)
        let var = variants(
            &m,
            &palettes,
            &level_palettes,
            placed.get(&(kind as u16)),
            !looks.is_empty(),
            // a carryable item (module class bit 8; objects.md, Inventory icons)
            m.class & 0x0100 != 0,
        );
        if var.kept.len() < var.met {
            collapsed_types += 1;
        }
        kept_variants += var.kept.len();
        // (from here on, this type's own palettes)
        let level_palettes = var.kept.clone();
        // Inventory icons (module +0x04, docs/objects.md Inventory icons): 16×16, in the
        // inventory screen's palette; their rule goes into types.json
        if let Some(ic) = module::icons(module_bytes)
            && let Some(pal) = palettes.get(pc.inventory_palette)
        {
            for (k, px) in ic.images.iter().enumerate() {
                let n = module::ICON_SIZE as u32;
                write_png(
                    &dir.join(format!("icon_{k:02}.png")),
                    n,
                    n,
                    &to_rgba(px, pal),
                )?;
            }
            if ic.unmodelled {
                eprintln!("note: {name}: inventory icon rule not modelled; its first icon is used");
            }
            icon_rules.insert(name.to_string(), icon_rule(&ic, pc.spell_icons));
        }
        // Railings: every frame split into rail, posts and shadow; the rail height and the
        // shadow's offset are common to the type (see iso::split_rail).
        let rails = (info_t.mount == "rail").then(|| rail_type(&m, black));
        if let Some(rl) = &rails {
            // the pipe's cross-section, top side first: one texel column per palette
            for &p in &level_palettes {
                write_png(
                    &dir.join(format!("profile.p{p}.png")),
                    1,
                    rl.profile.len() as u32,
                    &to_rgba(&rl.profile, &palettes[p]),
                )?;
            }
        }
        // models resolved so far for this type, by file (one per model, shared by its frames)
        let mut rebuilt: std::collections::HashMap<&str, crate::models::Rebuilt> =
            std::collections::HashMap::new();
        let mut facings = Vec::new();
        for (f, frames) in m.facings.iter().enumerate() {
            let mut fj = Vec::new();
            for (i, fr) in frames.iter().enumerate() {
                let Some(fr) = fr else {
                    fj.push(serde_json::Value::Null);
                    continue;
                };
                // frames drawn without their drawn shadow (iso::outer_shadow): the engine will
                // draw shadows itself
                let shown = if f == 0 && info_t.shadowless_frames.contains(&(i as u16)) {
                    let sh = iso::outer_shadow(&fr.pixels, fr.width, fr.height, black, shadow_edge);
                    fr.pixels
                        .iter()
                        .zip(&sh)
                        .map(|(&p, &s)| if s { 0 } else { p })
                        .collect()
                } else {
                    fr.pixels.clone()
                };
                for &p in &level_palettes {
                    write_png(
                        &dir.join(format!("{f}_{i:02}.p{p}.png")),
                        fr.width as u32,
                        fr.height as u32,
                        &to_rgba(&shown, &palettes[p]),
                    )?;
                }
                // the party's sprite once more per member look, its colours remapped
                for (m, tint) in looks.iter().enumerate() {
                    let t: Vec<u8> = shown.iter().map(|&c| tint[c as usize & 15]).collect();
                    for &p in &level_palettes {
                        write_png(
                            &dir.join(format!("{f}_{i:02}.m{m}.p{p}.png")),
                            fr.width as u32,
                            fr.height as u32,
                            &to_rgba(&t, &palettes[p]),
                        )?;
                    }
                }
                let mut info = serde_json::json!({"x_off": fr.x_off, "y_off": fr.y_off, "w": fr.width, "h": fr.height});
                // A pose past the direction banks is drawn at the one facing its script sets
                // (module.rs `past_banks`); the renderer doesn't turn it with the view.
                if fr.past_banks {
                    info["fixed"] = true.into();
                }
                // Objects rebuilt as solid shapes by a committed model (models.rs): one texture
                // per face (the model takes the drawn shadow out).
                // A model that fails fails the bake: there is no other way to draw the frame.
                if let Some(md) = crate::models::model(pc.game, name, f, i) {
                    if !rebuilt.contains_key(md.file.as_str()) {
                        let p_ref = *level_palettes.first().unwrap_or(&0);
                        let r = crate::models::rebuild(md, |file| {
                            let (pf, pi) =
                                crate::models::picture_frame(name, file).with_context(|| {
                                    format!("picture {file}: not TYPE/F_NN.png of {name}")
                                })?;
                            let fr = m
                                .facings
                                .get(pf)
                                .and_then(|fs| fs.get(pi))
                                .and_then(|fr| fr.as_ref())
                                .with_context(|| {
                                    format!("picture {file}: {name} has no such frame")
                                })?;
                            let rgba = to_rgba(&fr.pixels, &palettes[p_ref]);
                            // a debug build: the frame raw beside the model (models.rs)
                            if let Some(dir) = crate::models::art_dir(pc.game) {
                                let art = dir.join(file);
                                fs::create_dir_all(art.parent().unwrap_or(&dir))?;
                                write_png(&art, fr.width as u32, fr.height as u32, &rgba)?;
                            }
                            Ok((rgba, fr.width, fr.height))
                        });
                        let r = r.with_context(|| format!("{name}: model {}", md.file))?;
                        for n in &r.notes {
                            eprintln!("note: {name} ({}): {n}", md.file);
                        }
                        rebuilt.insert(md.file.as_str(), r);
                    }
                    let faces = &rebuilt[md.file.as_str()];
                    // the type's other baked palettes: the same texels recoloured (models.rs)
                    let p_ref = *level_palettes.first().unwrap_or(&0);
                    let k = i - md.first;
                    let mut fj_faces = Vec::new();
                    for (n, fc) in faces.faces.iter().enumerate() {
                        for &p in &level_palettes {
                            let texels = crate::models::recolour(
                                &faces.textures[k][n],
                                &palettes[p_ref],
                                &palettes[p],
                            )
                            .with_context(|| format!("model {}, face {}", md.file, fc.name))?;
                            write_png(
                                &dir.join(format!("{f}_{i:02}.face{n}.p{p}.png")),
                                fc.w as u32,
                                fc.h as u32,
                                &texels,
                            )?;
                        }
                        fj_faces.push(serde_json::json!({
                            "origin": fc.origin, "right": fc.right, "down": fc.down,
                        }));
                    }
                    info["faces"] = fj_faces.into();
                    fj.push(info);
                    continue;
                }
                if let Some(rl) = &rails
                    && let Some(Some(sp)) = splits_at(rl, f, i)
                {
                    for &p in &level_palettes {
                        write_png(
                            &dir.join(format!("{f}_{i:02}.post.p{p}.png")),
                            fr.width as u32,
                            fr.height as u32,
                            &to_rgba(&sp.posts, &palettes[p]),
                        )?;
                    }
                    info["rail"] = serde_json::json!({
                        "height_px": rl.height,
                        "shadow": [rl.offset.0, rl.offset.1],
                        "tube_px": rl.tube_px,
                        "runs": rl.runs[f][i],
                        "posts": sp.post_boxes.iter().zip(&rl.posts[f][i]).map(|(b, at)| serde_json::json!({
                            "x0": b.x0, "x1": b.x1, "y0": b.y0, "y1": b.y1,
                            "foot": [b.foot.0, b.foot.1],
                            "at": at,
                        })).collect::<Vec<_>>(),
                    });
                    fj.push(info);
                    continue;
                }
                let wall_px = &fr.pixels;
                let mut forced = None;
                // The portcullis's bars defeat slant detection; its orientation is known from
                // the pixel bank (facing 0: x-edge '/', facing 1: y-edge '\\'). The renderer
                // animates doors from their straightened closed frame.
                if info_t.archetype == "door_lift" {
                    forced = Some(if f == 0 {
                        iso::Slant::Up
                    } else {
                        iso::Slant::Down
                    });
                }
                // Things drawn onto a wall: also bake a straightened ("flat") copy.
                if info_t.on_wall()
                    && let Some(slant) =
                        forced.or_else(|| iso::detect_slant(&fr.pixels, fr.width, fr.height))
                    && (forced.is_some()
                        || iso::straighten_keeps(wall_px, fr.width, fr.height, slant))
                {
                    let (flat, rows) = iso::straighten(wall_px, fr.width, fr.height, slant);
                    for &p in &level_palettes {
                        write_png(
                            &dir.join(format!("{f}_{i:02}.flat.p{p}.png")),
                            fr.width as u32,
                            rows as u32,
                            &to_rgba(&flat, &palettes[p]),
                        )?;
                    }
                    info["flat"] = serde_json::json!({
                        "edge": match slant { iso::Slant::Up => "x", iso::Slant::Down => "z" },
                        "h": rows,
                        "top_px": iso::flat_top_px(slant, fr.width, fr.height, fr.x_off, fr.y_off),
                    });
                }
                // low (descending) stairs lie on the floor (the tall ones are models)
                if info_t.archetype == "stairs" && fr.height <= 16 {
                    info["lies_flat"] = serde_json::json!(true);
                }
                fj.push(info);
            }
            facings.push(fj);
        }
        let mut entry = serde_json::json!({ "facings": facings, "facing_map": m.facing_map, "extent": [m.extent.0, m.extent.1], "class": m.class });
        entry["palettes"] = serde_json::json!(var.map);
        if !looks.is_empty() {
            entry["member_looks"] = looks.len().into();
        }
        if let Some(ml) = pc.member_looks.as_ref().filter(|ml| ml.type_name == name) {
            let sets: Vec<[u16; 2]> = ml.turn_sets.iter().map(|&(a, n)| [a, n]).collect();
            if !sets.is_empty() {
                entry["turn_sets"] = serde_json::json!(sets);
            }
        }
        if let Some((offs, block)) = module::anim_scripts(module_bytes) {
            entry["scripts"] = serde_json::json!({ "offsets": offs, "code": block });
        }
        sprite_index.insert(name.into(), entry);
    }
    println!(
        "sprites: {kept_variants} palette variants kept, {collapsed_types} types collapsed (D-V24)"
    );
    fs::write(
        out.join("sprites.json"),
        serde_json::to_string_pretty(&sprite_index)?,
    )?;

    // What each type does, in the engine's terms (behaviour components)
    let types: serde_json::Map<String, serde_json::Value> = pc
        .types
        .iter()
        .enumerate()
        .map(|(k, t)| {
            let a = t.info.archetype;
            let mut b = (pc.behaviour)(a);
            // solid: module class bit 15 (movement.md, Data the movement code reads)
            let class = sprite_index
                .get(&t.name)
                .and_then(|e| e.get("class"))
                .and_then(|c| c.as_u64())
                .unwrap_or(0);
            if class & 0x8000 != 0 {
                b["solid"] = serde_json::json!(true);
            }
            // module +0x27 (movement.md, Data the movement code reads; ttele+$F2, tpit+$C8,
            // evt_hide $2C78): bit 3 pits pass it by, bit 1 teleporters do, bit 2 a gate hide
            // is deferred one tick. Wall-mounted types (class bit 11) are skipped by both scans.
            let flags = t
                .module
                .as_ref()
                .and_then(|m| m.get(0x27).copied())
                .unwrap_or(0);
            let wall = class & 0x0800 != 0;
            // module +0x27 bit 5: a creature (monsters.md, Module fields: party bumps alert
            // it); +0x36 bit 4: the pursuit speed-up (`$15554`)
            let byte = |off: usize| t.module.as_ref().and_then(|m| m.get(off).copied());
            let ai = byte(0x36).unwrap_or(0);
            for (key, on) in [
                ("pit_proof", flags & 0x08 != 0 || wall),
                ("teleport_proof", flags & 0x02 != 0 || wall),
                ("defers_hide", flags & 0x04 != 0),
                ("sentient", flags & 0x20 != 0),
                (
                    "pursuit_speedup",
                    b.get("monster").is_some() && ai & 0x10 != 0,
                ),
            ] {
                if on {
                    b[key] = serde_json::json!(true);
                }
            }
            // carryable items (module class bit 8; party.md, Inventory): what the profile says
            // the type is, a melee weapon's damage (class bit 0, module `+0x28`/`+0x2A`,
            // combat.md Weapons) and module `+0x36` bit 0 (nothing for an altar or the FORCE
            // button: interaction.md)
            if class & 0x0100 != 0 {
                let word = |off: usize| {
                    t.module
                        .as_ref()
                        .and_then(|m| m.get(off..off + 2))
                        .map_or(0, |w| i16::from_be_bytes([w[0], w[1]]) as i32)
                };
                let mut item = serde_json::json!({
                    "kind": (pc.item_kind)(k as u16).unwrap_or("plain"),
                });
                if class & 0x0001 != 0 {
                    item["melee"] = serde_json::json!([word(0x28), word(0x2a)]);
                }
                if byte(0x36).unwrap_or(0) & 1 != 0 {
                    item["no_condition"] = serde_json::json!(true);
                }
                b["item"] = item;
            }
            // the module's weight (`+0x26`), which level setup writes into every record
            let mut def = serde_json::json!({"archetype": a, "weight": byte(0x26).unwrap_or(0)});
            // a monster's sounds, module +0x38..3B: blow, alert, hurt, death; $FF = none
            // (monsters.md, Module fields; sound.md)
            if b.get("monster").is_some() {
                let mut sounds = serde_json::Map::new();
                for (k, off) in [
                    ("blow", 0x38),
                    ("alert", 0x39),
                    ("hurt", 0x3A),
                    ("death", 0x3B),
                ] {
                    if let Some(id) = byte(off).filter(|&v| v != 0xFF) {
                        sounds.insert(k.into(), serde_json::json!(id));
                    }
                }
                if !sounds.is_empty() {
                    b["sounds"] = serde_json::Value::Object(sounds);
                }
            }
            // monsters' ranged attacks, module +0x37 bits 0-2 (`$14DB0`, monsters.md State 8):
            // one fireball, a strike at the target, a volley of three; the fireball type
            let fireball = pc.fireball.and_then(|k| pc.type_entry(k));
            let attacks = byte(0x37).unwrap_or(0);
            if b.get("monster").is_some() && attacks & 7 != 0 {
                b["attacks"] = serde_json::json!({
                    "single": attacks & 1 != 0,
                    "strike": attacks & 2 != 0,
                    "volley": attacks & 4 != 0,
                });
                if let Some(f) = fireball {
                    def["fires"] = serde_json::json!(f.name);
                }
            }
            // what a spell's object does (magic.md, Effect objects), and the module bits only
            // spells read: `+0x36` bit 5 undead (`tnonmat`, `tpcloud`), `+0x37` bit 7 freeze
            // passes it by (`$1451E`), `+0x25` bits 1 and 7 the fire and water ward (`$14440`,
            // `$14490`; the class word's low byte)
            // a gun projectile's flight (Shadoworlds `tflame` … `tgrenade`, `tmissile`)
            if let Some(shot) = (pc.shots)(k as u16) {
                b["shot"] = shot;
            }
            if let Some(&(_, e)) = pc.spell_effects.iter().find(|&&(id, _)| id as usize == k) {
                b["spell_effect"] = serde_json::json!(e);
            }
            if !pc.spell_effects.is_empty() && b.get("monster").is_some() {
                if ai & 0x20 != 0 {
                    b["undead"] = serde_json::json!(true);
                }
                if attacks & 0x80 != 0 {
                    b["freeze_proof"] = serde_json::json!(true);
                }
                let ward = match (class & 0x0002 != 0, class & 0x0080 != 0) {
                    (true, true) => Some("full"),
                    (true, false) => Some("half"),
                    (false, true) => Some("quarter"),
                    _ => None,
                };
                if let Some(w) = ward {
                    b["ward"] = serde_json::json!(w);
                }
            }
            // the fireball flies until blocked, then bursts (`tfireb+$A4`, magic.md)
            if fireball.is_some_and(|f| f.name == t.name) {
                b["missile"] = serde_json::json!(true);
            }
            // the party bow shoots the arrow, which flies until blocked and hurts what it
            // hits (`party_bow_tick` `$105AA`, `tmissile`; combat.md "The arrow")
            let arrow = pc.arrow.and_then(|k| pc.type_entry(k));
            if let Some(a) = arrow {
                if class & 0x0100 != 0 && (pc.item_kind)(k as u16) == Some("bow") {
                    def["fires"] = serde_json::json!(a.name);
                }
                if a.name == t.name {
                    b["arrow"] = serde_json::json!(true);
                }
            }
            if let Some(icon) = icon_rules.get(&t.name) {
                def["icon"] = icon.clone();
            }
            def["behaviour"] = b;
            (t.name.clone(), def)
        })
        .collect();
    fs::write(
        out.join("types.json"),
        serde_json::to_string_pretty(&types)?,
    )?;

    // Objects and logic
    let gate_tables = logic::gate_tables(&pc.logic)?;
    let odir = out.join("objects");
    let gdir = out.join("logic");
    fs::create_dir_all(&odir)?;
    fs::create_dir_all(&gdir)?;
    for (i, recs) in lists.iter().enumerate() {
        let decoded: Vec<level::ObjectRecord> = recs
            .iter()
            .map(|r| level::object_record_as(r, layout))
            .collect();
        let index_of = |id: u16| decoded.iter().position(|o| o.id == id);
        let gates = &gate_tables[i];
        let gate_of = |off: u16| gates.iter().position(|g| g.offset == off);
        // light emitters (module class bit 2; party.md, light_sources): intensity +0x23, or
        // +0x2D for creatures (module +0x27 bit 5); record +0x07 bit 3 lights only its own
        // cell, dim if +0x15 bit 1, else bright
        let glow = |kind: u16, r: &[u8]| -> serde_json::Value {
            let t = pc.type_entry(kind);
            let class = t
                .and_then(|t| sprite_index.get(&t.name))
                .and_then(|e| e.get("class"))
                .and_then(|c| c.as_u64())
                .unwrap_or(0);
            if class & 0x0004 == 0 {
                return serde_json::Value::Null;
            }
            let creature = t
                .and_then(|t| t.module.as_ref())
                .and_then(|m| m.get(0x27))
                .is_some_and(|f| f & 0x20 != 0);
            let intensity = if creature { r[0x2d] } else { r[0x23] };
            let mark = match (r[0x07] & 0x08 != 0, r[0x15] & 0x02 != 0) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => 2,
            };
            serde_json::json!({"intensity": intensity, "mark": mark})
        };
        let objs: Vec<serde_json::Value> = decoded
            .iter()
            .zip(recs)
            .map(|(o, r)| {
                let params = match &o.params {
                    level::Params::None => serde_json::Value::Null,
                    level::Params::Destination { level, x, y } => serde_json::json!(
                        {"dest_level": level + 1, "dest_x": *x as f32 / 256.0, "dest_y": *y as f32 / 256.0}),
                    level::Params::WeightRange { min, max } => serde_json::json!({"weight_min": min, "weight_max": max}),
                    level::Params::KeyCode(k) => serde_json::json!({"key_code": k}),
                    level::Params::Coins(c) => serde_json::json!({"coins_required": c}),
                    level::Params::Torch { fuel, max_fuel, light } => {
                        serde_json::json!({"fuel": fuel, "max_fuel": max_fuel, "light": light})
                    }
                    level::Params::Item { charges, max } => serde_json::json!({"charges": charges, "max": max}),
                    level::Params::Scroll { charges, max, spell } => {
                        serde_json::json!({"charges": charges, "max": max, "spell": spell})
                    }
                    level::Params::Altar { uses } => serde_json::json!({"uses": uses}),
                    level::Params::Monster(m) => serde_json::json!({
                        "hp": m.hp, "attack": m.attack, "defence": m.defence,
                        "damage": level::MELEE_DAMAGE[m.damage_class as usize],
                        "damage_class": m.damage_class,
                        "scan_nibble": m.scan_nibble, "aggression": m.aggression,
                        "home": [m.home.0, m.home.1], "range": [m.range.0, m.range.1],
                        "carries": m.carries.and_then(index_of), "carries_id": m.carries,
                        "ai_state": m.state, "period": m.period, "countdown": m.countdown,
                        "counter": m.counter, "scan": m.scan, "sight": m.sight,
                        "light_bound": m.light_bound, "wants_light": m.wants_light,
                        "ranged": m.ranged,
                        "avoid_pits": m.avoid_pits, "avoid_teleporters": m.avoid_teleporters,
                        "avoid_plates": m.avoid_plates,
                    }),
                };
                serde_json::json!({
                    "type": pc.type_entry(o.kind).map_or("?", |t| t.name.as_str()),
                    "kind": o.kind,
                    "archetype": pc.type_entry(o.kind).map_or("prop", |t| t.info.archetype),
                    "mount": pc.type_entry(o.kind).map_or("upright", |t| t.info.mount),
                    "inactive": o.inactive,
                    "x": o.x as f32 / 256.0,
                    "y": o.y as f32 / 256.0,
                    "frame": o.frame,
                    "rotated": o.rotated,
                    "on": o.state[0] & 0x10 != 0,
                    "lit": o.state[1] & 0x40 != 0,
                    // state +0x14 bit 3: not drawn (see docs/objects.md, never-drawn objects)
                    "no_draw": o.state[0] & 0x08 != 0,
                    // an input type (module +0x27 bit 0) with record +0x07 bit 2: never drawn
                    // (the draw-list builder skips it: SL `$DE80`, SW `$FBF4`), whatever its
                    // wall or state; nothing writes the bit (objects.md, Not drawn)
                    "undrawn": r.get(7).is_some_and(|b| b & 0x04 != 0)
                        && pc
                            .type_entry(o.kind)
                            .and_then(|t| t.module.as_ref())
                            .and_then(|m| m.get(0x27))
                            .is_some_and(|b| b & 1 != 0),
                    // state +0x14 bit 0: carried by a creature or in a container (objects.md)
                    "carried": o.state[0] & 0x01 != 0,
                    "facing": r[8] & 7,
                    "weight": o.weight,
                    "flags": o.flags,
                    "id": o.id,
                    "contents": o.contents,
                    "outputs": o.outputs.iter().filter_map(|&g| gate_of(g)).collect::<Vec<_>>(),
                    "params": params,
                    "glow": glow(o.kind, r),
                    "raw": r.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                })
            })
            .collect();
        fs::write(
            odir.join(format!("{:02}.json", i + 1)),
            serde_json::to_string_pretty(&objs)?,
        )?;

        let gj: Vec<serde_json::Value> = gates
            .iter()
            .map(|g| {
                serde_json::json!({
                    "all_inputs": g.mode & logic::MODE_ALL_INPUTS != 0,
                    "revert_on_release": g.mode & logic::MODE_REVERT_ON_RELEASE != 0,
                    "inputs": g.inputs.iter().map(|inp| serde_json::json!({
                        "object": index_of(inp.source), "id": inp.source, "reset_delay": inp.reset_delay
                    })).collect::<Vec<_>>(),
                    "target": index_of(g.target),
                    "target_id": g.target,
                    "action": g.action().name(),
                    "action_code": g.action_code,
                    "delay_ticks": g.delay as u32 * 8,
                    "revert_after_ticks": g.revert as u32 * 8,
                })
            })
            .collect();
        fs::write(
            gdir.join(format!("{:02}.json", i + 1)),
            serde_json::to_string_pretty(&gj)?,
        )?;
    }

    // The 8×8 UI font: glyphs '!'..'z' (0x21..0x7A; letters are one case), 1 bit per pixel,
    // 8 bytes each, in the main program: DOS MAIN.EXE at 0x11108, Amiga main at $3018
    // (file offset 0x2018; the Amiga program is extracted next to the data, in amiga-prog-*).
    match &pc.font {
        Some(glyphs) => {
            let n = glyphs.len() / 8;
            let mut rgba = vec![0u8; n * 8 * 8 * 4];
            for g in 0..n {
                for y in 0..8 {
                    let bits = glyphs[g * 8 + y];
                    for x in 0..8 {
                        if bits & (0x80 >> x) != 0 {
                            let i = ((y * n * 8) + g * 8 + x) * 4;
                            rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
            }
            fs::create_dir_all(out.join("ui"))?;
            write_png(&out.join("ui/font.png"), (n * 8) as u32, 8, &rgba)?;
        }
        None => eprintln!(
            "warning: no UI font for this source (ui/font.png); messages show without text"
        ),
    }
    match &pc.panel {
        Some(panel) => {
            // the palettes the levels use: the panel is drawn in the level's palette
            let used: std::collections::BTreeSet<usize> =
                levels.iter().map(|l| l.extra[0] as usize).collect();
            bake_panel(panel, &palettes, &used, out)?;
        }
        None if pc.sheets.is_empty() => eprintln!(
            "note: no main-screen panel art for this source (ui/panel.json); the game keeps its stand-in panel"
        ),
        None => {}
    }
    match &pc.inventory {
        Some(inv) => {
            let pal = palettes
                .get(pc.inventory_palette)
                .context("inventory palette out of range")?;
            bake_inventory(inv, pc.inventory_palette, pal, out)?;
        }
        None if pc.sheets.is_empty() => eprintln!(
            "note: no inventory screen art for this source (ui/inventory.json); the game keeps its own look"
        ),
        None => {}
    }
    if !pc.sheets.is_empty() {
        let used: std::collections::BTreeSet<usize> =
            levels.iter().map(|l| l.extra[0] as usize).collect();
        for sheet in &pc.sheets {
            bake_sheet(sheet, &palettes, &used, out)?;
        }
    }
    match &pc.title {
        Some(t) => bake_title(t, out)?,
        None => eprintln!("note: no title picture for this source (ui/title.png)"),
    }
    bake_cinema(&pc.cinema, &pc.sequences, out)?;
    if let Some(mc) = &pc.message {
        let used: std::collections::BTreeSet<usize> =
            levels.iter().map(|l| l.extra[0] as usize).collect();
        let font = pc.panel.as_ref().and_then(|p| p.font.as_ref());
        let font = font.map(|(first, glyphs)| (*first, glyphs.len()));
        bake_message(mc, font, &palettes, &used, out)?;
    }
    let msgs = text::messages(&pc.text)?;
    let tj: serde_json::Map<String, serde_json::Value> = msgs
        .iter()
        .map(|m| (m.id.to_string(), serde_json::json!(m.lines)))
        .collect();
    fs::write(out.join("text.json"), serde_json::to_string_pretty(&tj)?)?;

    let b = BakeJson {
        format: ll_formats::BAKE_FORMAT,
        game: pc.game,
        importer: concat!("ll-import ", env!("CARGO_PKG_VERSION")),
        fingerprint: fingerprint.to_string(),
        sources: pc
            .provenance
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
            .collect(),
        palettes: real_palettes,
        tile_images: tiles_written,
        levels: levels.len(),
        start_level: pc.start_level + 1,
        object_lists: lists.len(),
    };
    fs::write(out.join("bake.json"), serde_json::to_string_pretty(&b)?)?;
    eprintln!(
        "baked {} levels, {} object lists into {}",
        levels.len(),
        lists.len(),
        out.display()
    );
    Ok(())
}

/// A railing type, split and measured (see `iso::split_rail`, `iso::rail_runs`).
struct RailType {
    splits: Vec<Vec<Option<iso::RailSplit>>>,
    /// Per facing and frame: the rail's centre lines in its plane.
    runs: Vec<Vec<Vec<iso::RailRun>>>,
    /// Per facing and frame: each post's place on the floor (x, z cells from the object), on
    /// the rail lines.
    posts: Vec<Vec<Vec<[f32; 2]>>>,
    /// Rail height above the floor, px (median of the posts' foot-to-rail distance).
    height: f32,
    /// The drawn shadow's screen offset from the rail, px (x right, y down).
    offset: (i32, i32),
    /// The pipe's cross-section (palette indices, top side first) and its width on screen, px.
    profile: Vec<u8>,
    tube_px: f32,
}

/// A type's icon rule for `types.json` (docs/importer.md): the number of icons and the cases
/// tested in order, each `when` (a condition the engine evaluates) and `icon` (an index, or
/// picked by the record's frame or spell).
fn icon_rule(ic: &module::Icons, spell_icons: &[u8]) -> serde_json::Value {
    use module::{IconPick, IconWhen};
    let cases: Vec<serde_json::Value> = ic
        .cases
        .iter()
        .map(|c| {
            let icon = match c.pick {
                IconPick::Index(i) => serde_json::json!(i),
                IconPick::Frame { mask, wrap } => {
                    let mut f = serde_json::json!({});
                    if let Some(m) = mask {
                        f["mask"] = serde_json::json!(m);
                    }
                    if let Some(w) = wrap {
                        f["wrap"] = serde_json::json!(w);
                    }
                    serde_json::json!({ "frame": f })
                }
                IconPick::Spell => serde_json::json!({ "spell": spell_icons }),
            };
            let mut case = serde_json::json!({ "icon": icon });
            if let Some(w) = c.when {
                case["when"] = serde_json::json!(match w {
                    IconWhen::Lit => "lit",
                    IconWhen::Spent => "spent",
                    IconWhen::Unreadable => "unreadable",
                    IconWhen::Open { any: false } => "open_in_shown_hand",
                    IconWhen::Open { any: true } => "open_in_any_hand",
                });
            }
            case
        })
        .collect();
    serde_json::json!({ "images": ic.images.len(), "cases": cases })
}

fn splits_at(rl: &RailType, f: usize, i: usize) -> Option<Option<&iso::RailSplit>> {
    rl.splits.get(f).and_then(|v| v.get(i)).map(Option::as_ref)
}

fn rail_type(m: &module::Module, black: u8) -> RailType {
    let splits: Vec<Vec<Option<iso::RailSplit>>> = m
        .facings
        .iter()
        .map(|frames| {
            frames
                .iter()
                .map(|fr| {
                    fr.as_ref()
                        .map(|fr| iso::split_rail(&fr.pixels, fr.width, fr.height, black))
                })
                .collect()
        })
        .collect();
    let all: Vec<(&iso::RailSplit, usize, usize)> = m
        .facings
        .iter()
        .zip(&splits)
        .flat_map(|(frs, sps)| frs.iter().zip(sps))
        .filter_map(|(fr, sp)| Some((sp.as_ref()?, fr.as_ref()?.width, fr.as_ref()?.height)))
        .collect();
    let median = |mut v: Vec<f32>, default: f32| {
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(default)
    };
    let height = median(
        all.iter()
            .flat_map(|(s, _, _)| s.post_boxes.iter().map(|b| b.foot.1 - b.rail_row))
            .collect(),
        11.0,
    );
    let offset = iso::rail_shadow_offset(&all);
    let mut runs: Vec<Vec<Vec<iso::RailRun>>> = m
        .facings
        .iter()
        .zip(&splits)
        .map(|(frs, sps)| {
            frs.iter()
                .zip(sps)
                .map(|(fr, sp)| match (fr, sp) {
                    (Some(fr), Some(sp)) => {
                        iso::rail_runs(&sp.rail, fr.width, fr.height, fr.x_off, fr.y_off, height)
                    }
                    _ => Vec::new(),
                })
                .collect()
        })
        .collect();
    // every piece's runs on the type's common lines, so neighbouring pieces meet exactly
    let flat = |along_x: bool| -> Vec<f32> {
        runs.iter()
            .flatten()
            .flatten()
            .filter(|r| (r[1] == r[3]) == along_x)
            .map(|r| if along_x { r[1] } else { r[0] })
            .collect()
    };
    let (zx, xz) = (median(flat(true), 0.0), median(flat(false), 0.0));
    for r in runs.iter_mut().flatten().flatten() {
        if r[1] == r[3] {
            (r[1], r[3]) = (zx, zx);
        } else {
            (r[0], r[2]) = (xz, xz);
        }
    }
    // Posts on the rail lines, and runs ending at a post end exactly there: the knee, where
    // the post bends into the pipe. Runs crossing a post (T-pieces) pass through it.
    let mut posts: Vec<Vec<Vec<[f32; 2]>>> = Vec::new();
    for ((frs, sps), rs) in m.facings.iter().zip(&splits).zip(runs.iter_mut()) {
        let mut pf = Vec::new();
        for ((fr, sp), r) in frs.iter().zip(sps).zip(rs.iter_mut()) {
            let (Some(fr), Some(sp)) = (fr, sp) else {
                pf.push(Vec::new());
                continue;
            };
            let mut at = Vec::new();
            for b in &sp.post_boxes {
                let x = fr.x_off as f32 + b.foot.0;
                let up = -(fr.y_off as f32) + fr.height as f32 - (b.foot.1 + 0.5);
                let mut p = [(x / 16.0 + up / 8.0) * 0.5, (x / 16.0 - up / 8.0) * 0.5];
                for run in r.iter() {
                    let along_x = run[1] == run[3];
                    let (k, cross) = if along_x { (run[1], 1) } else { (run[0], 0) };
                    if (p[cross] - k).abs() < 0.2 {
                        p[cross] = k;
                    }
                }
                for run in r.iter_mut() {
                    let along = if run[1] == run[3] { 0 } else { 1 };
                    let (e0, e1) = (along, along + 2);
                    let on_line = (p[1 - along] - run[1 - along]).abs() < 0.01;
                    let (d0, d1) = ((p[along] - run[e0]).abs(), (p[along] - run[e1]).abs());
                    if on_line && d0.min(d1) < 0.3 {
                        run[if d0 < d1 { e0 } else { e1 }] = p[along];
                    }
                }
                at.push(p);
            }
            pf.push(at);
        }
        posts.push(pf);
    }
    // the profile: the pipe's colours as a post shows them across (a straight cut through a
    // vertical pipe, so true width), the commonest 4-pixel run along a post's middle rows,
    // reversed: the original rail has the reddish edge on top, the dark one below
    let mut rows: std::collections::HashMap<Vec<u8>, usize> = std::collections::HashMap::new();
    for (frs, sps) in m.facings.iter().zip(&splits) {
        for (fr, sp) in frs.iter().zip(sps) {
            let (Some(fr), Some(sp)) = (fr, sp) else {
                continue;
            };
            for b in &sp.post_boxes {
                for y in b.y0 + 1..(b.foot.1 as usize).saturating_sub(4) {
                    let row = &sp.posts[y * fr.width + b.x0..y * fr.width + b.x1];
                    let run: Vec<u8> = row.iter().copied().filter(|&v| v != 0).collect();
                    if run.len() == 4 {
                        *rows.entry(run).or_default() += 1;
                    }
                }
            }
        }
    }
    let mut profile = rows
        .into_iter()
        .max_by_key(|(k, n)| (*n, k.clone()))
        .map(|(k, _)| k)
        .unwrap_or_else(|| vec![black; 4]);
    profile.reverse();
    let tube_px = profile.len() as f32;
    RailType {
        splits,
        runs,
        posts,
        height,
        offset,
        profile,
        tube_px,
    }
}

/// The message box (`games::MessageColours`, docs/ui.md, Messages): `ui/message.json`, its
/// colours as RGB per level palette the levels use, and the small font's sheet (written by
/// `bake_panel`) if the source has it.
fn bake_message(
    mc: &games::MessageColours,
    small_font: Option<(u8, usize)>,
    palettes: &[Vec<st::Rgb>],
    used: &std::collections::BTreeSet<usize>,
    out: &Path,
) -> Result<()> {
    let mut colours = serde_json::Map::new();
    for &p in used {
        let pal = palettes
            .get(p)
            .with_context(|| format!("level palette {p} out of range"))?;
        let c = |i: u8| serde_json::json!(pal[i as usize]);
        colours.insert(
            p.to_string(),
            serde_json::json!({
                "face": c(mc.face), "ink": c(mc.ink), "light": c(mc.light),
                "bottom": c(mc.bottom), "right": c(mc.right), "dark": c(mc.dark),
            }),
        );
    }
    let mut j = serde_json::json!({ "colours": colours });
    if let Some((first, count)) = small_font {
        // the sheet `bake_panel` writes: retail's small font, every advance byte 0 (= 6)
        j["font"] = serde_json::json!({
            "file": "ui/font_small.png", "first": first, "count": count,
            "cell": [8, 6], "advance": 6,
        });
    }
    fs::create_dir_all(out.join("ui"))?;
    fs::write(
        out.join("ui/message.json"),
        serde_json::to_string_pretty(&j)?,
    )?;
    Ok(())
}

/// The main screen's per-member panel (`games::PanelPieces`, docs/ui.md): every piece per level
/// palette (and per member tint for the full-size images and faces), the small font, and
/// `ui/panel.json`: the game's description plus file-name templates (`{m}` member, `{p}`
/// palette) and the named colours as RGB per palette.
fn bake_panel(
    pc: &games::PanelPieces,
    palettes: &[Vec<st::Rgb>],
    used: &std::collections::BTreeSet<usize>,
    out: &Path,
) -> Result<()> {
    let dir = out.join("ui/panel");
    fs::create_dir_all(&dir)?;
    let (w, h) = (pc.w, pc.h);
    let opaque = |px: &[u8], pal: &[st::Rgb]| -> Vec<u8> {
        px.iter()
            .flat_map(|&i| {
                let c = pal[i as usize];
                [c[0], c[1], c[2], 255]
            })
            .collect()
    };
    let masked = |px: &[Option<u8>], pal: &[st::Rgb]| -> Vec<u8> {
        px.iter()
            .flat_map(|i| match i {
                Some(i) => {
                    let c = pal[*i as usize];
                    [c[0], c[1], c[2], 255]
                }
                None => [0, 0, 0, 0],
            })
            .collect()
    };
    let mut images = serde_json::Map::new();
    let mut colours = serde_json::Map::new();
    for &p in used {
        let pal = palettes
            .get(p)
            .with_context(|| format!("level palette {p} out of range"))?;
        let mut full: Vec<(&str, &[u8], Option<usize>)> = pc
            .images
            .iter()
            .map(|(n, px)| (*n, px.as_slice(), None))
            .collect();
        for (m, face) in pc.faces.iter().enumerate() {
            full.push(("face", face, Some(m)));
        }
        for (name, px, only) in full {
            for (m, tint) in pc.tints.iter().enumerate() {
                if only.is_some_and(|o| o != m) {
                    continue;
                }
                let t: Vec<u8> = px.iter().map(|&c| tint[c as usize & 15]).collect();
                write_png(
                    &dir.join(format!("{name}.m{m}.p{p}.png")),
                    w as u32,
                    h as u32,
                    &opaque(&t, pal),
                )?;
            }
            images.insert(
                name.into(),
                format!("ui/panel/{name}.m{{m}}.p{{p}}.png").into(),
            );
        }
        for part in &pc.parts {
            let rows = part.px.len() / w;
            write_png(
                &dir.join(format!("part_{}.p{p}.png", part.name)),
                w as u32,
                rows as u32,
                &masked(&part.px, pal),
            )?;
        }
        for (name, sw, px) in &pc.sprites {
            write_png(
                &dir.join(format!("{name}.p{p}.png")),
                *sw as u32,
                (px.len() / sw) as u32,
                &masked(px, pal),
            )?;
            images.insert((*name).into(), format!("ui/panel/{name}.p{{p}}.png").into());
        }
        let named: serde_json::Map<String, serde_json::Value> = pc
            .colours
            .iter()
            .map(|(n, idx)| {
                let rgb: Vec<serde_json::Value> = idx
                    .iter()
                    .map(|&i| serde_json::json!(pal[i as usize]))
                    .collect();
                ((*n).to_string(), serde_json::Value::Array(rgb))
            })
            .collect();
        colours.insert(p.to_string(), named.into());
    }
    let parts: Vec<serde_json::Value> = pc
        .parts
        .iter()
        .map(|part| {
            serde_json::json!({
                "name": part.name,
                "file": format!("ui/panel/part_{}.p{{p}}.png", part.name),
                "x": 0, "y": part.y, "w": w, "h": part.px.len() / w,
            })
        })
        .collect();
    let mut j = pc.layout.clone();
    let o = j.as_object_mut().context("panel layout is not an object")?;
    o.insert("size".into(), serde_json::json!([w, h]));
    o.insert("members".into(), serde_json::json!(pc.tints.len()));
    o.insert("palettes".into(), serde_json::json!(used));
    o.insert("images".into(), images.into());
    o.insert("parts".into(), parts.into());
    o.insert("colours".into(), colours.into());
    if let Some((first, glyphs)) = &pc.font {
        // 8-wide cells (the glyphs use the left 6 columns at most; checked)
        let n = glyphs.len();
        let mut rgba = vec![0u8; n * 8 * 6 * 4];
        for (g, rows) in glyphs.iter().enumerate() {
            for (y, bits) in rows.iter().enumerate() {
                for x in 0..8 {
                    if bits & (0x8000 >> x) != 0 {
                        let i = (y * n * 8 + g * 8 + x) * 4;
                        rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
        write_png(&out.join("ui/font_small.png"), (n * 8) as u32, 6, &rgba)?;
        o.insert(
            "font".into(),
            serde_json::json!({
                "file": "ui/font_small.png", "first": first, "count": n,
                "cell": [8, 6], "advance": 6,
            }),
        );
    }
    fs::write(out.join("ui/panel.json"), serde_json::to_string_pretty(&j)?)?;
    Ok(())
}

/// The intro's and the ending's pieces (`Pieces::cinema`): every frame as shown, opaque RGB
/// at 320×200 in its own palette, as `cinema/<id>/NN.png` (a picture is one frame), and
/// `cinema.json`: `pieces` (id → `kind` "anim" or "picture", `frames`) and `sequences`
/// (`games::Sequence`: id, `steps`, `source`), every time in 50 Hz vblanks.
fn bake_cinema(
    pieces: &[games::CinemaPiece],
    sequences: &[games::Sequence],
    out: &Path,
) -> Result<()> {
    use ll_formats::flicker;
    let mut listed = serde_json::Map::new();
    for p in pieces {
        let dir = out.join("cinema").join(p.id);
        fs::create_dir_all(&dir)?;
        let frames: Vec<(Vec<u8>, Vec<st::Rgb>)> = match p.kind {
            games::CinemaKind::Anim => flicker::decode(&p.data)
                .with_context(|| format!("cinema {}", p.id))?
                .into_iter()
                .take(p.frames.unwrap_or(usize::MAX))
                .map(|f| (f.pixels, f.palette))
                .collect(),
            games::CinemaKind::IffAnim => ll_formats::iff_anim::decode(&p.data, p.frames)
                .with_context(|| format!("cinema {}", p.id))?
                .into_iter()
                .map(|f| (f.pixels, f.palette))
                .collect(),
            games::CinemaKind::Picture => {
                let pal = st::palette(&p.data[4..36], 16);
                let screen = &p.data[128..128 + flicker::W * flicker::H / 2];
                vec![(st::interleaved(screen, flicker::W, flicker::H, 4), pal)]
            }
        };
        for (k, (px, pal)) in frames.iter().enumerate() {
            let rgba: Vec<u8> = px
                .iter()
                .flat_map(|&i| {
                    let c = pal[i as usize];
                    [c[0], c[1], c[2], 255]
                })
                .collect();
            write_png(
                &dir.join(format!("{k:02}.png")),
                flicker::W as u32,
                flicker::H as u32,
                &rgba,
            )?;
        }
        let kind = match p.kind {
            games::CinemaKind::Anim | games::CinemaKind::IffAnim => "anim",
            games::CinemaKind::Picture => "picture",
        };
        let mut scrolls = Vec::new();
        for (n, spec) in p.scrolls.iter().enumerate() {
            let (strip, h, offsets) = scroll_strip(&frames, spec)
                .with_context(|| format!("cinema {}: scroll {n}", p.id))?;
            let name = format!("scroll_{n}.png");
            write_png(&dir.join(&name), spec.window.2 as u32, h as u32, &strip)?;
            let (x, y, w, wh) = spec.window;
            // under the strip: the last frame, its window as the background frame's
            let back = format!("scroll_{n}_back.png");
            {
                let fw = flicker::W;
                let (last, pal) = &frames[spec.last];
                let (bg, bpal) = &frames[spec.background];
                let mut rgba = Vec::with_capacity(fw * flicker::H * 4);
                for py in 0..flicker::H {
                    for px in 0..fw {
                        let inside = (x..x + w).contains(&px) && (y..y + wh).contains(&py);
                        let c = if inside {
                            bpal[bg[py * fw + px] as usize]
                        } else {
                            pal[last[py * fw + px] as usize]
                        };
                        rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                write_png(&dir.join(&back), fw as u32, flicker::H as u32, &rgba)?;
            }
            scrolls.push(serde_json::json!({
                "first": spec.first,
                "last": spec.last,
                "background": spec.background,
                "window": [x, y, w, wh],
                "offsets": offsets,
                "strip": name,
                "back": back,
            }));
        }
        listed.insert(
            p.id.to_string(),
            serde_json::json!({"kind": kind, "frames": frames.len(), "scrolls": scrolls}),
        );
    }
    // a sequence whose pieces are all here
    let usable: Vec<&games::Sequence> = sequences
        .iter()
        .filter(|q| {
            q.steps.iter().all(|s| match s {
                games::Step::Play { piece, .. } | games::Step::Show { piece, .. } => {
                    listed.contains_key(*piece)
                }
                _ => true,
            })
        })
        .collect();
    let j = serde_json::json!({"pieces": listed, "sequences": usable});
    fs::write(out.join("cinema.json"), serde_json::to_string_pretty(&j)?)?;
    Ok(())
}

/// A scroll stretch's strip (`games::ScrollSpec`): the text the frames scroll through the
/// window, as one image (RGBA, the window's width, transparent where no text), its height,
/// and each frame's offset into it (rows), for `first`..=`last` and one more: the frame after
/// (its own offset where it still shows the text; else the last step carried on when the text
/// is scrolling out at the window's top, or held when it stands and is then cleared).
///
/// A frame's text is every window pixel that differs from the background frame's; each
/// frame's offset is the shift (0–14 rows past the previous) under which its text agrees best
/// with the strip so far (an odd step flips the backdrop's dither under the text, so the text's
/// black pixels show on alternate frames only: the strip takes them from wherever they show;
/// the first frame to show a pixel gives its colour).
fn scroll_strip(
    frames: &[(Vec<u8>, Vec<st::Rgb>)],
    spec: &games::ScrollSpec,
) -> Result<(Vec<u8>, usize, Vec<i32>)> {
    use std::collections::HashMap;
    const W: usize = ll_formats::flicker::W;
    let (wx, wy, ww, wh) = spec.window;
    anyhow::ensure!(
        spec.first > 0 && spec.first <= spec.last && spec.last < frames.len(),
        "frames {}..={} of {}",
        spec.first,
        spec.last,
        frames.len()
    );
    let rgb = |k: usize, x: usize, y: usize| {
        let (px, pal) = &frames[k];
        pal[px[(wy + y) * W + wx + x] as usize]
    };
    let text = |k: usize| -> Vec<((usize, usize), st::Rgb)> {
        let mut t = Vec::new();
        for y in 0..wh {
            for x in 0..ww {
                let c = rgb(k, x, y);
                if c != rgb(spec.background, x, y) {
                    t.push(((x, y), c));
                }
            }
        }
        t
    };
    let mut strip: HashMap<(usize, usize), st::Rgb> = HashMap::new();
    let mut offsets: Vec<i32> = Vec::new();
    let mut o = 0usize;
    let end = (spec.last + 1).min(frames.len() - 1);
    // the last frame's text reaches the window's top: it is scrolling out, so the frame
    // after (with no text) carries the step on; else the text stands and then goes
    let leaving = text(spec.last).iter().any(|&((_, y), _)| y < 3);
    for k in spec.first..=end {
        let t = text(k);
        if k > spec.first {
            let step = if t.is_empty() && k > spec.last && !leaving {
                0
            } else if t.is_empty() && offsets.len() >= 2 {
                (offsets[offsets.len() - 1] - offsets[offsets.len() - 2]) as usize
            } else {
                // the shift under which this frame's text agrees best with the strip
                (0..=14)
                    .max_by_key(|&s| {
                        let (mut agree, mut differ) = (0i64, 0i64);
                        for &((x, y), c) in &t {
                            match strip.get(&(x, o + s + y)) {
                                Some(&d) if d == c => agree += 1,
                                Some(_) => differ += 1,
                                None => {}
                            }
                        }
                        // ties: the smallest shift
                        (agree - 3 * differ, -(s as i64))
                    })
                    .unwrap_or(0)
            };
            o += step;
        }
        offsets.push(o as i32);
        if k <= spec.last {
            for ((x, y), c) in t {
                strip.entry((x, o + y)).or_insert(c);
            }
        }
    }
    if offsets.len() == spec.last - spec.first + 1 {
        // no frame after it: the last step carried on if the text is leaving, else held
        let n = offsets.len();
        let step = if n >= 2 && leaving {
            offsets[n - 1] - offsets[n - 2]
        } else {
            0
        };
        offsets.push(offsets[n - 1] + step);
    }
    let h = strip.keys().map(|&(_, r)| r + 1).max().unwrap_or(0).max(wh) + wh;
    let mut img = vec![0u8; ww * h * 4];
    for (&(x, r), c) in &strip {
        let i = (r * ww + x) * 4;
        img[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    Ok((img, h, offsets))
}

/// The title picture (`Pieces::title`) as `ui/title.png`: opaque RGB at its native 320×200,
/// in the palette its own header carries (16 ST words at +4); the screen follows the 128-byte
/// header as ST word-interleaved planes (the Amiga loader copies them to the screen's planes).
fn bake_title(t: &[u8], out: &Path) -> Result<()> {
    const W: usize = 320;
    const H: usize = 200;
    let pal = st::palette(t.get(4..36).context("title picture: no palette")?, 16);
    let screen = t
        .get(128..128 + W * H / 2)
        .context("title picture: truncated")?;
    let rgba: Vec<u8> = st::interleaved(screen, W, H, 4)
        .iter()
        .flat_map(|&i| {
            let c = pal[i as usize];
            [c[0], c[1], c[2], 255]
        })
        .collect();
    fs::create_dir_all(out.join("ui"))?;
    write_png(&out.join("ui/title.png"), W as u32, H as u32, &rgba)
}

/// The inventory screen's art (`games::InventoryPieces`, docs/ui.md): every piece in the
/// inventory palette under `ui/inventory/`, and `ui/inventory.json`: the game's description
/// plus each image's file and size, the named colours as RGB and the whole palette.
fn bake_inventory(
    inv: &games::InventoryPieces,
    palette: usize,
    pal: &[st::Rgb],
    out: &Path,
) -> Result<()> {
    let dir = out.join("ui/inventory");
    fs::create_dir_all(&dir)?;
    let (w, h, bg) = &inv.background;
    let rgba: Vec<u8> = bg
        .iter()
        .flat_map(|&i| {
            let c = pal[i as usize & 15];
            [c[0], c[1], c[2], 255]
        })
        .collect();
    write_png(&dir.join("background.png"), *w as u32, *h as u32, &rgba)?;
    let mut images = serde_json::Map::new();
    images.insert(
        "background".into(),
        serde_json::json!({"file": "ui/inventory/background.png", "w": w, "h": h}),
    );
    for (name, sw, px) in &inv.sprites {
        let rgba: Vec<u8> = px
            .iter()
            .flat_map(|i| match i {
                Some(i) => {
                    let c = pal[*i as usize & 15];
                    [c[0], c[1], c[2], 255]
                }
                None => [0, 0, 0, 0],
            })
            .collect();
        let sh = px.len() / sw;
        write_png(
            &dir.join(format!("{name}.png")),
            *sw as u32,
            sh as u32,
            &rgba,
        )?;
        images.insert(
            (*name).into(),
            serde_json::json!({"file": format!("ui/inventory/{name}.png"), "w": sw, "h": sh}),
        );
    }
    let colours: serde_json::Map<String, serde_json::Value> = inv
        .colours
        .iter()
        .map(|(n, idx)| {
            let rgb: Vec<serde_json::Value> = idx
                .iter()
                .map(|&i| serde_json::json!(pal[i as usize & 15]))
                .collect();
            ((*n).to_string(), serde_json::Value::Array(rgb))
        })
        .collect();
    let mut j = inv.layout.clone();
    let o = j
        .as_object_mut()
        .context("inventory layout is not an object")?;
    o.insert("palette".into(), serde_json::json!(palette));
    o.insert("palette_rgb".into(), serde_json::json!(pal));
    o.insert("images".into(), images.into());
    o.insert("colours".into(), colours.into());
    fs::write(
        out.join("ui/inventory.json"),
        serde_json::to_string_pretty(&j)?,
    )?;
    Ok(())
}

/// One screen's art in one palette (`games::UiSheet`): its pieces under `ui/<name>/`, those in
/// the screen's palette as `NAME.png`, those in the palette of the screen under them
/// (`level_images`) as `NAME.pP.png` per level palette the levels use, and `ui/<name>.json`:
/// the game's description plus `palette` (the `PALETTES.DAT` entry, or "own"),
/// `palette_rgb`, `images` (name → file, w, h), `level_images` (name → file template with
/// `{p}`, w, h), `level_palettes` and the named colours as RGB.
fn bake_sheet(
    sheet: &games::UiSheet,
    palettes: &[Vec<st::Rgb>],
    used: &std::collections::BTreeSet<usize>,
    out: &Path,
) -> Result<()> {
    let name = sheet.name;
    let dir = out.join("ui").join(name);
    fs::create_dir_all(&dir)?;
    let (pal, which) = match &sheet.palette {
        games::UiPalette::Own(words) => (st::palette(words, 16), serde_json::json!("own")),
        games::UiPalette::Entry(e) => (
            palettes
                .get(*e)
                .with_context(|| format!("{name}: palette {e} out of range"))?
                .clone(),
            serde_json::json!(e),
        ),
    };
    let rgba = |px: &[Option<u8>], pal: &[st::Rgb]| -> Vec<u8> {
        px.iter()
            .flat_map(|i| match i {
                Some(i) => {
                    let c = pal[*i as usize & 15];
                    [c[0], c[1], c[2], 255]
                }
                None => [0, 0, 0, 0],
            })
            .collect()
    };
    let mut images = serde_json::Map::new();
    for (img, w, px) in &sheet.images {
        let h = px.len() / w;
        write_png(
            &dir.join(format!("{img}.png")),
            *w as u32,
            h as u32,
            &rgba(px, &pal),
        )?;
        images.insert(
            img.clone(),
            serde_json::json!({"file": format!("ui/{name}/{img}.png"), "w": w, "h": h}),
        );
    }
    let mut level_images = serde_json::Map::new();
    for (img, w, px) in &sheet.level_images {
        let h = px.len() / w;
        for &p in used {
            let lp = palettes
                .get(p)
                .with_context(|| format!("level palette {p} out of range"))?;
            write_png(
                &dir.join(format!("{img}.p{p}.png")),
                *w as u32,
                h as u32,
                &rgba(px, lp),
            )?;
        }
        level_images.insert(
            img.clone(),
            serde_json::json!({"file": format!("ui/{name}/{img}.p{{p}}.png"), "w": w, "h": h}),
        );
    }
    let colours: serde_json::Map<String, serde_json::Value> = sheet
        .colours
        .iter()
        .map(|(n, idx)| {
            let rgb: Vec<serde_json::Value> = idx
                .iter()
                .map(|&i| serde_json::json!(pal[i as usize & 15]))
                .collect();
            ((*n).to_string(), serde_json::Value::Array(rgb))
        })
        .collect();
    let mut j = sheet.layout.clone();
    let o = j
        .as_object_mut()
        .with_context(|| format!("{name} layout is not an object"))?;
    o.insert("palette".into(), which);
    o.insert("palette_rgb".into(), serde_json::json!(pal));
    o.insert("images".into(), images.into());
    if !level_images.is_empty() {
        o.insert("level_images".into(), level_images.into());
        o.insert("level_palettes".into(), serde_json::json!(used));
    }
    o.insert("colours".into(), colours.into());
    fs::write(
        out.join(format!("ui/{name}.json")),
        serde_json::to_string_pretty(&j)?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::cut_backdrop;

    #[test]
    fn backdrop_cut_keeps_the_silhouette() {
        // 6×5: backdrop 4 around a stone of 5 with an outline 8; a 4 inside the stone and a
        // lone speck of 5 in the backdrop
        #[rustfmt::skip]
        let mut px = vec![
            0, 4, 4, 4, 4, 4,
            4, 8, 8, 8, 4, 5,
            4, 8, 4, 8, 4, 4,
            4, 8, 5, 8, 4, 4,
            4, 4, 4, 4, 4, 4,
        ];
        cut_backdrop(&mut px, 6, &[4]);
        #[rustfmt::skip]
        let want = vec![
            0, 0, 0, 0, 0, 0,
            0, 8, 8, 8, 0, 0,
            0, 8, 4, 8, 0, 0,
            0, 8, 5, 8, 0, 0,
            0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(px, want);
    }
}
