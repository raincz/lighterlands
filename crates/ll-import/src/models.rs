//! Objects rebuilt as solid shapes with the `impure` library: a model per frame (a shape, the
//! frame as its picture, the original's projection), remapped into one texture per face.
//! These replaced the bake's own one-off fits (bake format 61) (docs/engine.md,
//! Objects as models).
//!
//! The models are ours and committed (`models/<game>/`; two ways to build: `source_dir`); the pictures are the player's
//! frames, handed to the library in memory, in colour.
//!
//! Colourings: a frame shows in every palette a level uses, and those differ most in the dark
//! colours a drawn shadow is made of (a dark palette makes a leg's shaded side as dark as the
//! shadow's edge). So every decision is made once, on the frame in the reference palette (the
//! first level palette): the model is resolved in it, and the other palettes' textures are the
//! same texels recoloured (`recolour`). A model says nothing that holds for one palette only;
//! its drawn shadow goes by darkness (`flood` from black with a `near` reach) in the reference
//! colours, which are also what the art copy shows. Recolouring needs every texel to be one of
//! the frame's pixels: no colour mixing (`straighten` with `mix`) until the library can carry
//! colourings itself.
//!
//! Frame pixel (c, r) is the screen point (x_off + c, y_off − h + r) from the object, and a
//! point (x, y, z) in cells (y up, in cells as the renderer's world: `iso::PX_PER_UNIT` px a
//! cell) is drawn at screen (16(x + z), 8(z − x) − PX_PER_UNIT·y). So a model's picture is the
//! frame with the projection `linear`, x = [16, -8], y = [0, -19.596], z = [16, 8], origin =
//! [−x_off, h − y_off]. Model space is the object's: x, z the map's, origin the object's point
//! on the floor.

use anyhow::{Context, Result, anyhow};
use impure::image::Image;
use std::path::{Path, PathBuf};

/// A committed model: which frames of which type it rebuilds (`first..=last`, in the order of
/// its pictures' `frames` when several: an animation), its file name and text. Found by file
/// name: `models/<game>/<type>_<frames>.toml` (frames `N` or `N-M`), or
/// `<type>_f<facing>_<frames>.toml`.
pub struct Model {
    pub game: String,
    pub type_name: String,
    pub facing: usize,
    pub first: usize,
    pub last: usize,
    pub file: String,
    pub text: String,
}

// `EMBEDDED`: the models as they were at build time (build.rs)
include!(concat!(env!("OUT_DIR"), "/models.rs"));

/// Two ways to build (the user's, 2026-12-26). A debug build run from the source tree works on
/// the models where they are: it reads them from `models/` at every bake, so an edit shows at
/// the next start without a rebuild, and extracts each model's pictures (the retail frames, raw)
/// beside it (`models/<game>/<type>/F_NN.png`, git-ignored, never committed), so the models open
/// as they are in the library's editor and tools (`impurer models/shadowlands/ttable_0.toml`).
/// Any other build uses the models embedded at build time and writes no art: the bake keeps
/// only faces and geometry. This is the source tree's models folder in the first case.
pub fn source_dir() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    (cfg!(debug_assertions) && dir.is_dir()).then_some(dir)
}

fn parse(game: &str, file: &str, text: String) -> Option<Model> {
    let stem = file.strip_suffix(".toml")?;
    let (rest, frames) = stem.rsplit_once('_')?;
    let (type_name, facing) = match rest.rsplit_once("_f") {
        Some((t, n)) if n.parse::<usize>().is_ok() => (t, n.parse().ok()?),
        _ => (rest, 0),
    };
    let (a, b) = frames.split_once('-').unwrap_or((frames, frames));
    Some(Model {
        game: game.into(),
        type_name: type_name.into(),
        facing,
        first: a.parse().ok()?,
        last: b.parse().ok()?,
        file: file.into(),
        text,
    })
}

/// The models: from the source tree in a debug build there (read once per run), else embedded.
fn table() -> &'static [Model] {
    static TABLE: std::sync::OnceLock<Vec<Model>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let Some(dir) = source_dir() else {
            return (EMBEDDED.iter())
                .filter_map(|&(g, f, t)| parse(g, f, t.to_owned()))
                .collect();
        };
        let mut out = Vec::new();
        let mut games: Vec<_> = (std::fs::read_dir(&dir).into_iter().flatten().flatten())
            .filter(|g| g.path().is_dir())
            .collect();
        games.sort_by_key(|e| e.file_name());
        for g in games {
            let game = g.file_name().to_string_lossy().into_owned();
            let mut files: Vec<_> = std::fs::read_dir(g.path())
                .into_iter()
                .flatten()
                .flatten()
                .collect();
            files.sort_by_key(|e| e.file_name());
            for f in files {
                let file = f.file_name().to_string_lossy().into_owned();
                if !file.ends_with(".toml") {
                    continue;
                }
                match std::fs::read_to_string(f.path())
                    .ok()
                    .and_then(|t| parse(&game, &file, t))
                {
                    Some(m) => out.push(m),
                    None => eprintln!(
                        "warning: model {}: unreadable or misnamed",
                        f.path().display()
                    ),
                }
            }
        }
        out
    })
}

/// The floor tile's model (`models/floor.toml`): read from the source tree in a debug build
/// there (`source_dir`), else embedded. Its picture is `floor.png`, which a debug bake writes
/// beside it (an example tile, never committed).
pub fn floor() -> &'static Model {
    static FLOOR: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    FLOOR.get_or_init(|| {
        let text = source_dir()
            .and_then(|d| std::fs::read_to_string(d.join("floor.toml")).ok())
            .unwrap_or_else(|| include_str!("../models/floor.toml").to_owned());
        Model {
            game: String::new(),
            type_name: "floor".into(),
            facing: 0,
            first: 0,
            last: 0,
            file: "floor.toml".into(),
            text,
        }
    })
}

/// A floor tile (RGBA, `w` × `h`, 2:1 isometric, its middle at pixel [w/2, h/2]) for the views a
/// quarter turned from the original's: the floor model's from-aside texture, a tile with teeth
/// in the same layout, which fits its neighbours as the original tiles do.
pub fn turned_tile(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let r = rebuild(floor(), |_| Ok((rgba.to_vec(), w, h)))?;
    let k = (r.faces.iter())
        .position(|f| f.model == "from-aside")
        .ok_or_else(|| anyhow!("floor model: no face of a model `from-aside`"))?;
    let f = &r.faces[k];
    if (f.w, f.h) != (w, h) {
        return Err(anyhow!(
            "floor model: from-aside texture {} x {}, not {w} x {h}",
            f.w,
            f.h
        ));
    }
    Ok(r.textures[0][k].clone())
}

/// The model that rebuilds a frame, if any.
pub fn model(game: &str, type_name: &str, facing: usize, frame: usize) -> Option<&'static Model> {
    table().iter().find(|m| {
        m.game == game
            && m.type_name == type_name
            && m.facing == facing
            && (m.first..=m.last).contains(&frame)
    })
}

/// Where a debug build extracts `game`'s model pictures (see `source_dir`); None otherwise.
pub fn art_dir(game: &str) -> Option<PathBuf> {
    source_dir().map(|d| d.join(game))
}

/// Whether every model of `game` has its pictures beside it, where a debug build wants them
/// (`source_dir`); always so in other builds. A bake without them is stale.
pub fn art_present(game: &str) -> bool {
    let Some(dir) = art_dir(game) else {
        return true;
    };
    (table().iter())
        .filter(|m| m.game == game)
        .all(|m| dir.join(&m.type_name).is_dir())
}

/// What `game`'s models say, for the bake's fingerprint (a model edited on disk rebakes).
pub fn digest(game: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for m in table().iter().filter(|m| m.game == game) {
        out.extend_from_slice(m.file.as_bytes());
        out.extend_from_slice(m.text.as_bytes());
    }
    out
}

/// The file name a frame has as a model's picture: `TYPE/F_NN.png`, beside the model (any frame
/// of the model's type may be a picture of it, the frames it rebuilds or others, such as a
/// mirrored one).
pub fn picture_name(type_name: &str, facing: usize, frame: usize) -> String {
    format!("{type_name}/{facing}_{frame:02}.png")
}

/// Which frame a picture name means: (facing, frame), if it is of `type_name`.
pub fn picture_frame(type_name: &str, file: &str) -> Option<(usize, usize)> {
    let rest = file
        .strip_prefix(type_name)?
        .strip_prefix('/')?
        .strip_suffix(".png")?;
    let (f, i) = rest.split_once('_')?;
    Some((f.parse().ok()?, i.parse().ok()?))
}

/// One face of a rebuilt frame, in cells from the object (y up): the texture's upper left
/// corner, and the ways to its upper right and lower left corners (a parallelogram); its
/// texture's size (`Rebuilt::textures`).
pub struct Face {
    /// The model it is of (several in one impure: the floor's).
    pub model: String,
    /// As the model names it (`part.face`).
    pub name: String,
    pub origin: [f32; 3],
    pub right: [f32; 3],
    pub down: [f32; 3],
    pub w: usize,
    pub h: usize,
}

/// A model rebuilt: its faces (the same for every frame), and each face's texture per frame
/// (`textures[frame][face]`, RGBA, `w` × `h` of the face), frames `first..=last`.
pub struct Rebuilt {
    pub faces: Vec<Face>,
    pub textures: Vec<Vec<Vec<u8>>>,
    pub notes: Vec<String>,
}

/// Rebuild by a model: `picture` gives each picture the model names (`TYPE/F_NN.png`) as RGBA
/// and its size. Notes leave out the faces left out as nothing is on them (the sides no picture
/// shows, which the game never needed) and what was filled.
pub fn rebuild(
    m: &Model,
    mut picture: impl FnMut(&str) -> Result<(Vec<u8>, usize, usize)>,
) -> Result<Rebuilt> {
    let file = m.file.as_str();
    let o = impure::object::Impure::parse(&m.text, Path::new(file), |p| {
        let (rgba, w, h) = picture(&p.to_string_lossy()).map_err(|e| e.to_string())?;
        Ok(Image::from_fn(w, h, |x, y| {
            let k = (y * w + x) * 4;
            [rgba[k], rgba[k + 1], rgba[k + 2], rgba[k + 3]]
        }))
    })
    .map_err(|e| anyhow!("{e}"))
    .with_context(|| format!("model {file}"))?;
    let done = impure::export::resolve(&o).map_err(|e| anyhow!("{file}: {e}"))?;
    let frames = m.last - m.first + 1;
    let mut faces = Vec::new();
    let mut textures = vec![Vec::new(); frames];
    for md in &done.impure.models {
        for (n, f) in md.faces.iter().enumerate() {
            let Some(p) = md.picture_of(n) else { continue };
            let [o0, r, d] = f.frame().ok_or_else(|| {
                anyhow!("{file}: face {} is bent; only flat faces are drawn", f.name)
            })?;
            faces.push(Face {
                model: md.name.clone(),
                name: f.name.clone(),
                origin: o0.into(),
                right: r.into(),
                down: d.into(),
                w: p.image.w,
                h: p.image.h,
            });
            for (k, t) in textures.iter_mut().enumerate() {
                // a face that moves has a picture per frame; one that stands still, one
                let img = p.frames.get(k).map_or(&p.image, |fr| &fr.image);
                if (img.w, img.h) != (p.image.w, p.image.h) {
                    return Err(anyhow!(
                        "{file}: face {}: frame {k} has another size",
                        f.name
                    ));
                }
                t.push(img.px.iter().flatten().copied().collect());
            }
        }
    }
    let notes = (done.notes.iter())
        .filter(|n| {
            !matches!(
                n.what,
                impure::export::Remark::LeftOut | impure::export::Remark::Filled(_)
            )
        })
        .map(|n| n.to_string())
        .collect();
    Ok(Rebuilt {
        faces,
        textures,
        notes,
    })
}

/// A texture resolved in `from`'s colours, in `to`'s: each opaque texel is one of `from`'s
/// colours (opaque ones are unique in a palette), so it takes `to`'s colour of the same number.
/// Fails on a colour `from` doesn't have: the library mixed it.
pub fn recolour(rgba: &[u8], from: &[[u8; 3]], to: &[[u8; 3]]) -> Result<Vec<u8>> {
    let mut out = rgba.to_vec();
    for t in out.as_chunks_mut::<4>().0.iter_mut().filter(|t| t[3] != 0) {
        let k = (1..from.len())
            .find(|&k| from[k] == [t[0], t[1], t[2]])
            .ok_or_else(|| {
                anyhow!(
                    "colour {:?} is not the frame's: mixed, so it can't be recoloured",
                    &t[..3]
                )
            })?;
        *t = [to[k][0], to[k][1], to[k][2], 255];
    }
    Ok(out)
}
