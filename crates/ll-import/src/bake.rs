//! Stage 2: turn one stage-1 source directory into engine-ready assets.
//!
//! Conventions (docs/importer.md): no palettes past this point, all images are RGBA8.
//!
//! Output:
//!   tiles/floor/NN.pP.lL.png  32×16 isometric floor diamond, RGBA
//!   tiles/wall/NN.pP.lL.png   wall face, unsheared to a 16-wide rectangle, RGBA
//!       P = palette (only those a level actually pairs with the tile)
//!       L = 0: source colours; 1..3: the game's three colour-remap tables (light levels)
//!   levels/NN.json          dimensions, tile-slot tables, per-cell floor / north / west walls
//!   sprites/<type>/F_NN.pP.png  object sprite frames (facing F, frame NN), RGBA, per level palette
//!   sprites.json            frame anchors (x_off, y_off) and sizes per type and facing
//!   objects/NN.json         per-level objects: decoded fields + raw 48-byte record
//!   logic/NN.json           per-level puzzle gates (inputs → target action), by object index
//!   text.json               in-game messages by id
//!   ui/font.png             the 8×8 UI font, glyphs '!'..'z' in a row, white on transparent
//!   bake.json               what was baked, from which source

use anyhow::{Context, Result, bail};
use ll_formats::{huf::HufArchive, iso, level, logic, module, st, text};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Types drawn onto walls (wall decals): their frames also get a straightened copy.
const WALL_TYPES: [&str; 14] = [
    "ttorch", "tdoor", "tlever", "tbrick", "tlock", "tsign", "tlswitch", "tslot", "tsdoor",
    "tsdoor1", "tnsdoor", "fountain", "altar", "destroy",
];

/// Number of real palettes in palettes.dat (the remaining slots are zero).
const PALETTES: usize = 5;

/// The three 16-entry colour-index remap tables the game applies to every resident floor and
/// wall tile (Amiga main $3AF0/$3B00/$3B10, routine $3D3A). They are not in any data file, so
/// they are reproduced here. Entry 0 is identity: transparency survives.
const LIGHT_LUTS: [[u8; 16]; 3] = [
    [0, 7, 7, 1, 7, 7, 1, 1, 7, 7, 15, 15, 7, 15, 15, 1],
    [0, 7, 1, 3, 1, 14, 2, 2, 7, 15, 10, 5, 7, 5, 5, 2],
    [0, 1, 3, 8, 2, 8, 3, 12, 7, 5, 6, 14, 15, 4, 10, 9],
];

/// Find a file in a stage-1 source dir by case-insensitive base name, searching subdirectories.
/// `stem_only` matches regardless of extension (maps are .pak on Amiga, .CRU on DOS).
fn find(dir: &Path, name: &str, stem_only: bool) -> Result<PathBuf> {
    let want = name.to_ascii_lowercase();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let f = p
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_lowercase();
            let key = if stem_only {
                f.split('.').next().unwrap_or("").to_string()
            } else {
                f
            };
            if key == want {
                return Ok(p);
            }
        }
    }
    bail!("{}: no {name} in this source", dir.display())
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let p = find(dir, name, false)?;
    fs::read(&p).with_context(|| p.display().to_string())
}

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

#[derive(Serialize)]
struct LevelJson<'a> {
    /// Palette used to bake this level's tiles (the `P` in tile file names).
    palette: u16,
    width: u16,
    height: u16,
    floor_ids: &'a [u8; 16],
    wall_ids: &'a [u8; 16],
    extra: &'a [u16; 2],
    /// Row-major, `width*height` entries each: local floor slot.
    floor: Vec<u8>,
    /// Local wall slot on the north edge, or -1.
    north: Vec<i8>,
    /// Local wall slot on the west edge, or -1.
    west: Vec<i8>,
}

#[derive(Serialize)]
struct BakeJson {
    format: u32,
    source: String,
    palettes: usize,
    tile_images: usize,
    levels: usize,
    object_lists: usize,
}

pub fn bake(src: &Path, out: &Path) -> Result<()> {
    let pal_raw = read(src, "palettes.dat")?;
    let palettes: Vec<Vec<st::Rgb>> = (0..PALETTES)
        .map(|p| st::palette(&pal_raw[32 * p..], 16))
        .collect();

    let levels = level::level_table(&read(src, "llist.obj")?)?;

    // Tiles: only the (tile, palette) pairs some level uses.
    let mut tiles_written = 0;
    for (kind, file, w) in [
        ("floor", "floorsc.huf", 32usize),
        ("wall", "wallsc.huf", 16),
    ] {
        let data = read(src, file)?;
        let arc = HufArchive::parse(&data)?;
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
                unshear_wall(&px, w)
            } else {
                (px.clone(), px.len() / w)
            };
            let pal = palettes
                .get(p)
                .with_context(|| format!("level palette {p} out of range"))?;
            for l in 0..=LIGHT_LUTS.len() {
                let lit: Vec<u8> = if l == 0 {
                    px.clone()
                } else {
                    px.iter().map(|&c| LIGHT_LUTS[l - 1][c as usize]).collect()
                };
                let rgba = to_rgba(&lit, pal);
                write_png(
                    &dir.join(format!("{i:02}.p{p}.l{l}.png")),
                    w as u32,
                    h as u32,
                    &rgba,
                )?;
                tiles_written += 1;
            }
        }
    }

    // Levels
    let ldir = out.join("levels");
    fs::create_dir_all(&ldir)?;
    for (i, l) in levels.iter().enumerate() {
        let mp = find(src, &format!("mmap{:03}", i + 1), true)?;
        let m = level::Map::parse(&fs::read(&mp)?, l.width as usize, l.height as usize)?;
        let slot = |o: Option<u8>| o.map_or(-1, |v| v as i8);
        let j = LevelJson {
            palette: l.extra[0],
            width: l.width,
            height: l.height,
            floor_ids: &l.floor_ids,
            wall_ids: &l.wall_ids,
            extra: &l.extra,
            floor: m.cells.iter().map(|c| c.floor).collect(),
            north: m.cells.iter().map(|c| slot(c.north)).collect(),
            west: m.cells.iter().map(|c| slot(c.west)).collect(),
        };
        fs::write(
            ldir.join(format!("{:02}.json", i + 1)),
            serde_json::to_string(&j)?,
        )?;
    }

    // Sprites (type modules)
    let sdir = out.join("sprites");
    let mut sprite_index = serde_json::Map::new();
    let level_palettes: std::collections::BTreeSet<usize> =
        levels.iter().map(|l| l.extra[0] as usize).collect();
    for name in module::TYPE_NAMES {
        let path = find(src, name, true).or_else(|_| find(src, &module::dos_stem(name), true));
        let Ok(path) = path else {
            sprite_index.insert(name.into(), serde_json::Value::Null);
            continue;
        };
        let m = module::parse(&fs::read(&path)?).with_context(|| format!("module {name}"))?;
        let dir = sdir.join(name);
        fs::create_dir_all(&dir)?;
        let mut facings = Vec::new();
        for (f, frames) in m.facings.iter().enumerate() {
            let mut fj = Vec::new();
            for (i, fr) in frames.iter().enumerate() {
                let Some(fr) = fr else {
                    fj.push(serde_json::Value::Null);
                    continue;
                };
                for &p in &level_palettes {
                    write_png(
                        &dir.join(format!("{f}_{i:02}.p{p}.png")),
                        fr.width as u32,
                        fr.height as u32,
                        &to_rgba(&fr.pixels, &palettes[p]),
                    )?;
                }
                let mut info = serde_json::json!({"x_off": fr.x_off, "y_off": fr.y_off, "w": fr.width, "h": fr.height});
                // Fountains reach out over the floor: the basin in front of the wall becomes a
                // floor part, the rest stays on the wall (its slant follows the frame: 0–3 on
                // x-edges, 4–7 on y-edges). See iso::split_floor.
                let mut wall_px = fr.pixels.clone();
                let mut forced = None;
                // The portcullis's bars defeat slant detection; its orientation is known from
                // the pixel bank (facing 0: x-edge '/', facing 1: y-edge '\\'). The renderer
                // animates doors from their straightened closed frame.
                if name == "tnsdoor" {
                    forced = Some(if f == 0 {
                        iso::Slant::Up
                    } else {
                        iso::Slant::Down
                    });
                }
                if name == "fountain" {
                    let slant = if i & 4 == 0 {
                        iso::Slant::Up
                    } else {
                        iso::Slant::Down
                    };
                    let (wall, floor) = iso::split_floor(
                        &fr.pixels, fr.width, fr.height, fr.x_off, fr.y_off, slant,
                    );
                    for &p in &level_palettes {
                        write_png(
                            &dir.join(format!("{f}_{i:02}.floor.p{p}.png")),
                            fr.width as u32,
                            fr.height as u32,
                            &to_rgba(&floor, &palettes[p]),
                        )?;
                    }
                    info["floor_part"] = serde_json::json!(true);
                    wall_px = wall;
                    forced = Some(slant);
                }
                // The altar is a fire bowl floating in front of its wall, with its shadow on the
                // floor: an upright part above the floor point under the shadow, and the shadow
                // as a floor part. See iso::split_float.
                if name == "altar"
                    && let Some(sp) =
                        iso::split_float(&fr.pixels, fr.width, fr.height, fr.x_off, fr.y_off)
                {
                    for (tag, img) in [("float", &sp.top), ("floor", &sp.shadow)] {
                        for &p in &level_palettes {
                            write_png(
                                &dir.join(format!("{f}_{i:02}.{tag}.p{p}.png")),
                                fr.width as u32,
                                fr.height as u32,
                                &to_rgba(img, &palettes[p]),
                            )?;
                        }
                    }
                    info["floor_part"] = serde_json::json!(true);
                    info["float"] = serde_json::json!({"dx": sp.dx, "dz": sp.dz});
                    fj.push(info);
                    continue;
                }
                // Things drawn onto a wall: also bake a straightened ("flat") copy.
                if WALL_TYPES.contains(&name)
                    && let Some(slant) =
                        forced.or_else(|| iso::detect_slant(&fr.pixels, fr.width, fr.height))
                {
                    let (flat, rows) = iso::straighten(&wall_px, fr.width, fr.height, slant);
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
                // Tall stairs: split into a ramp (drawn through the inverse projection onto its
                // plane), the doorway above it and the triangle under its open side (both
                // straightened onto their walls); see iso::stairs_wedge.
                if name == "tstairs"
                    && let Some(wd) =
                        iso::stairs_wedge(&fr.pixels, fr.width, fr.height, fr.x_off, fr.y_off)
                {
                    let pieces: [(&str, usize, usize, &[u8]); 3] = [
                        ("ramp", fr.width, fr.height, &wd.ramp),
                        ("entry", wd.entry.w, wd.entry.h, &wd.entry.pixels),
                        ("side", wd.side.w, wd.side.h, &wd.side.pixels),
                    ];
                    for (tag, pw, ph, pix) in pieces {
                        for &p in &level_palettes {
                            write_png(
                                &dir.join(format!("{f}_{i:02}.{tag}.p{p}.png")),
                                pw as u32,
                                ph as u32,
                                &to_rgba(pix, &palettes[p]),
                            )?;
                        }
                    }
                    let face = |fc: &iso::Face| serde_json::json!({"w": fc.w, "h": fc.h, "top_px": fc.top_px});
                    info["wedge"] = serde_json::json!({
                        "mirror": wd.mirror,
                        "rise_px": wd.rise_px,
                        "entry": face(&wd.entry),
                        "side": face(&wd.side),
                        "door_cols": [wd.door_cols.0, wd.door_cols.1],
                        "door_top_px": wd.door_top_px,
                    });
                }
                fj.push(info);
            }
            facings.push(fj);
        }
        let mut entry = serde_json::json!({ "facings": facings, "facing_map": m.facing_map, "extent": [m.extent.0, m.extent.1], "class": m.class });
        if let Some((offs, block)) = module::anim_scripts(&fs::read(&path)?) {
            entry["scripts"] = serde_json::json!({ "offsets": offs, "code": block });
        }
        sprite_index.insert(name.into(), entry);
    }
    fs::write(
        out.join("sprites.json"),
        serde_json::to_string_pretty(&sprite_index)?,
    )?;

    // Objects and logic
    let lists = level::object_lists(&read(src, "sprites.pak")?)?;
    let gate_tables = logic::gate_tables(&read(src, "express.pak")?)?;
    let odir = out.join("objects");
    let gdir = out.join("logic");
    fs::create_dir_all(&odir)?;
    fs::create_dir_all(&gdir)?;
    for (i, recs) in lists.iter().enumerate() {
        let decoded: Vec<level::ObjectRecord> = recs.iter().map(level::object_record).collect();
        let index_of = |id: u16| decoded.iter().position(|o| o.id == id);
        let gates = &gate_tables[i];
        let gate_of = |off: u16| gates.iter().position(|g| g.offset == off);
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
                    level::Params::Altar { uses } => serde_json::json!({"uses": uses}),
                    level::Params::Monster(m) => serde_json::json!({
                        "hp": m.hp, "attack": m.attack, "defence": m.defence,
                        "damage": level::MELEE_DAMAGE[m.damage_class as usize],
                        "speed": m.speed, "aggression": m.aggression,
                        "home": [m.home.0, m.home.1], "range": [m.range.0, m.range.1],
                        "carries": m.carries.and_then(index_of), "carries_id": m.carries,
                        "ai_state": m.state,
                    }),
                };
                serde_json::json!({
                    "type": module::TYPE_NAMES.get(o.kind as usize).copied().unwrap_or("?"),
                    "kind": o.kind,
                    "inactive": o.inactive,
                    "x": o.x as f32 / 256.0,
                    "y": o.y as f32 / 256.0,
                    "frame": o.frame,
                    "rotated": o.rotated,
                    "on": o.state[0] & 0x10 != 0,
                    "lit": o.state[1] & 0x40 != 0,
                    // state +0x14 bit 3: not drawn (see docs/objects.md, never-drawn objects)
                    "no_draw": o.state[0] & 0x08 != 0,
                    "facing": r[8] & 7,
                    "weight": o.weight,
                    "flags": o.flags,
                    "id": o.id,
                    "contents": o.contents,
                    "outputs": o.outputs.iter().filter_map(|&g| gate_of(g)).collect::<Vec<_>>(),
                    "params": params,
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
    match font_source(src) {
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
        None => eprintln!("warning: no main program found, so no UI font (ui/font.png)"),
    }
    let msgs = text::messages(&read(src, "text.dat")?)?;
    let tj: serde_json::Map<String, serde_json::Value> = msgs
        .iter()
        .map(|m| (m.id.to_string(), serde_json::json!(m.lines)))
        .collect();
    fs::write(out.join("text.json"), serde_json::to_string_pretty(&tj)?)?;

    let b = BakeJson {
        format: ll_formats::BAKE_FORMAT,
        source: src.display().to_string(),
        palettes: PALETTES,
        tile_images: tiles_written,
        levels: levels.len(),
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

/// The UI font's glyph bytes from the source's main program (see the bake's font step).
fn font_source(src: &Path) -> Option<Vec<u8>> {
    const GLYPHS: usize = 0x7a - 0x21 + 1;
    let cut = |d: Vec<u8>, off: usize| d.get(off..off + GLYPHS * 8).map(<[u8]>::to_vec);
    if let Ok(d) = read(src, "main.exe") {
        return cut(d, 0x11108);
    }
    if let Ok(d) = read(src, "main.bin") {
        return cut(d, 0x2018);
    }
    // Amiga: the program is extracted into a sibling amiga-prog-* directory
    let parent = src.parent()?;
    for e in fs::read_dir(parent).ok()?.flatten() {
        let p = e.path();
        if p.file_name()?.to_string_lossy().starts_with("amiga-prog-")
            && let Ok(d) = fs::read(p.join("main.bin"))
        {
            return cut(d, 0x2018);
        }
    }
    None
}
