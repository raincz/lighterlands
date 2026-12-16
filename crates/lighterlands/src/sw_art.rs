//! A Shadoworlds UI manifest of the bake (`ui/strip.json`, `ui/party_inventory.json`;
//! importer.md): its pieces (read on first use), named colours, palette and the UI font
//! (docs/shadoworlds-ui.md, The UI font). The strip (`strip.rs`) and the inventory screen
//! (`party_screen.rs`) read their layouts from the same file.

use ll_render::assets::{Image, load_png};
use ll_render::ui::Canvas;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A piece's file and size.
#[derive(Deserialize)]
struct ImageSpec {
    file: String,
}

/// The UI font: glyph cells side by side in one mask image, each glyph's own advance.
#[derive(Deserialize)]
struct FontSpec {
    image: String,
    first: u32,
    count: u32,
    cell: [i32; 2],
    advances: Vec<i32>,
}

/// The manifest's common keys.
#[derive(Deserialize)]
struct Common {
    images: HashMap<String, ImageSpec>,
    #[serde(default)]
    level_images: HashMap<String, ImageSpec>,
    #[serde(default)]
    level_palettes: Vec<u16>,
    palette_rgb: Vec<[u8; 3]>,
    colours: HashMap<String, Vec<[u8; 3]>>,
    font: Option<FontSpec>,
}

/// One manifest: its pieces, colours and font.
pub struct Sheet {
    dir: PathBuf,
    common: Common,
    cache: HashMap<String, Option<Image>>,
}

impl Sheet {
    /// Manifest `ui/<name>.json` of the bake at `dir`, with its layout as `L`; None if the
    /// bake has none (Shadowlands) or it doesn't read.
    pub fn load<L: DeserializeOwned>(dir: &Path, name: &str) -> Option<(Sheet, L)> {
        let text = std::fs::read_to_string(dir.join(format!("ui/{name}.json"))).ok()?;
        let parse = || -> serde_json::Result<(Common, L)> {
            let v: serde_json::Value = serde_json::from_str(&text)?;
            Ok((
                serde_json::from_value(v.clone())?,
                serde_json::from_value(v)?,
            ))
        };
        match parse() {
            Ok((common, layout)) => Some((
                Sheet {
                    dir: dir.to_path_buf(),
                    common,
                    cache: HashMap::new(),
                },
                layout,
            )),
            Err(e) => {
                eprintln!("ui/{name}.json: {e}");
                None
            }
        }
    }

    fn read(&mut self, file: String) -> Option<&Image> {
        let dir = &self.dir;
        self.cache
            .entry(file)
            .or_insert_with_key(|f| load_png(&dir.join(f)).ok())
            .as_ref()
    }

    /// Piece `name` (`{m}` replaced by `m`), if baked.
    pub fn image(&mut self, name: &str, m: usize) -> Option<&Image> {
        let name = name.replace("{m}", &m.to_string());
        let file = self.common.images.get(&name)?.file.clone();
        self.read(file)
    }

    /// A piece baked per level palette (the pointers): in level palette `p` if baked in it,
    /// else in the first.
    pub fn level_image(&mut self, name: &str, p: u16) -> Option<&Image> {
        let pals = &self.common.level_palettes;
        let p = if pals.contains(&p) { p } else { *pals.first()? };
        let file = self
            .common
            .level_images
            .get(name)?
            .file
            .replace("{p}", &p.to_string());
        self.read(file)
    }

    /// Named colour `name`, its `k`-th entry (the member colours: one per member), else its
    /// first; white if the manifest has none.
    pub fn colour(&self, name: &str, k: usize) -> [u8; 3] {
        self.common
            .colours
            .get(name)
            .and_then(|l| l.get(k).or(l.first()))
            .copied()
            .unwrap_or([255, 255, 255])
    }

    /// Palette entry `i` as RGB.
    pub fn rgb(&self, i: usize) -> [u8; 3] {
        self.common.palette_rgb.get(i).copied().unwrap_or([255; 3])
    }

    /// The width of `s` in the UI font (each glyph's advance).
    pub fn text_width(&self, s: &str) -> i32 {
        let Some(f) = &self.common.font else {
            return 0;
        };
        s.chars().map(|c| advance(f, c)).sum()
    }

    /// `s` in the UI font with its top-left at (x, y), in `ink`, drawn by its mask (no
    /// background), each glyph advancing its own width (`text_box_print` `$2B72`). The x
    /// after the text.
    pub fn text(&mut self, c: &mut Canvas, s: &str, x: i32, y: i32, ink: [u8; 3]) -> i32 {
        let Some(f) = &self.common.font else {
            return x;
        };
        let (first, count, [cw, ch]) = (f.first, f.count, f.cell);
        let advances: Vec<i32> = s.chars().map(|c| advance(f, c)).collect();
        let file = f.image.clone();
        let Some(sheet) = self.image(&file, 0) else {
            return x;
        };
        let mut at = x;
        for (ch_, adv) in s.chars().zip(advances) {
            let g = (ch_.to_ascii_uppercase() as u32).wrapping_sub(first);
            if g < count {
                for gy in 0..ch {
                    for gx in 0..cw {
                        let (sx, sy) = (g as i32 * cw + gx, gy);
                        if sx >= sheet.w as i32 || sy >= sheet.h as i32 {
                            continue;
                        }
                        if sheet.rgba[((sy * sheet.w as i32 + sx) * 4 + 3) as usize] > 127 {
                            c.put(at + gx, y + gy, ink);
                        }
                    }
                }
            }
            at += adv;
        }
        at
    }
}

/// Glyph `c`'s advance (4 for one the font lacks).
fn advance(f: &FontSpec, c: char) -> i32 {
    let g = (c.to_ascii_uppercase() as u32).wrapping_sub(f.first);
    f.advances.get(g as usize).copied().unwrap_or(4)
}

/// A point of a layout.
pub type Pt = [i32; 2];
/// A zone of a layout: x, y, w, h.
pub type Zone = [i32; 4];

/// Is (x, y) in zone `z` moved by `(dx, dy)`?
pub fn in_zone(z: Zone, (dx, dy): (i32, i32), (x, y): (i32, i32)) -> bool {
    let [zx, zy, zw, zh] = z;
    x >= zx + dx && y >= zy + dy && x < zx + dx + zw && y < zy + dy + zh
}

/// Draw `img` with every opaque pixel in `colour` (a picked box's flat silhouette,
/// `icon_blit16_silhouette` `$9C60`).
pub fn silhouette(c: &mut Canvas, img: &Image, x: i32, y: i32, colour: [u8; 3]) {
    for py in 0..img.h as i32 {
        for px in 0..img.w as i32 {
            if img.rgba[((py * img.w as i32 + px) * 4 + 3) as usize] >= 128 {
                c.put(x + px, y + py, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    /// The strip's manifest has the UI font: "HACKER" is 6 glyphs of 4 pixels, the full
    /// stop 2 (docs/shadoworlds-ui.md, The UI font).
    #[test]
    fn the_ui_font() {
        let Some(dir) = common::bake("shadoworlds") else {
            return;
        };
        let (mut s, _): (Sheet, serde_json::Value) = Sheet::load(&dir, "strip").unwrap();
        assert_eq!(s.text_width("HACKER"), 24);
        assert_eq!(s.text_width("7.50"), 14);
        let mut c = Canvas::new(32, 8);
        let end = s.text(&mut c, "H", 0, 0, [1, 2, 3]);
        assert_eq!(end, 4);
        // H: columns 0 and 2 on every row, the bar on row 3
        assert_eq!(c.pixel(0, 0), [1, 2, 3, 255]);
        assert_eq!(c.pixel(1, 0), [0, 0, 0, 0]);
        assert_eq!(c.pixel(1, 3), [1, 2, 3, 255]);
    }
}
