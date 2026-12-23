//! Screen-space UI overlay: panels composed in retail pixels ("panel pixels" below), shown at
//! a whole number of screen pixels each, with text in the bake's UI font (`Font`): retail's
//! small font (`ui/font_small.png`, 5×5 glyphs advancing 6, ' '..'^', all caps, as every
//! writing in the game) when the bake has it, else the 8×8 menu font (`ui/font.png`).
//!
//! A sign's message shows as retail draws it (`Style::Sign`, docs/ui.md, Messages): a box in
//! the level palette's colours (`Signs`, `ui/message.json`), fitted to the text by retail's
//! rules. Our own plaques (menus, the stand-in panels) use the orange or stone looks; a
//! parchment scroll style is kept for readable scroll items.
//!
//! Besides text panels, an overlay can show a `Canvas`: a panel the caller composes itself
//! on the plaque (boxes, bars, text, item sprites from the bake via `Sprites`), as the game's
//! character and inventory panels do. `Overlay::point_at` maps a window pixel back to the
//! panel's pixels, for the caller's own click zones.

use crate::assets::{Image, load_png};
use crate::render::Gpu;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wgpu::util::DeviceExt;

pub struct Overlay {
    /// Where the panel goes on screen.
    pub anchor: Anchor,
    /// Screen pixels per panel pixel; None: `ui_scale` of the window's height. A panel that
    /// doesn't fit the window at its scale is drawn at the largest whole scale that fits
    /// (at least 1, or the given scale if below 1).
    pub scale: Option<f32>,
    /// A soft backdrop around the panel (None: the panel alone).
    pub backdrop: Option<Backdrop>,
    /// The whole panel's opacity, backdrop included (1: as composed; a fade, a dimmed
    /// panel).
    pub opacity: f32,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    rect: wgpu::Buffer,
    font: Option<Font>,
    /// The current panel: its lines (to notice changes), size in panel pixels, bind group.
    panel: Option<Panel>,
}

/// The panel being shown: its message or canvas pixels (to notice changes), size in panel
/// pixels, texture.
struct Panel {
    lines: Vec<String>,
    style: Option<Style>,
    pixels: Vec<u8>,
    size: (u32, u32),
    group: wgpu::BindGroup,
}

/// How a message is presented.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// A sign's message as retail shows it (`show_message_id` `$1C20`, docs/ui.md, Messages):
    /// a box in the level palette's colours, the lines centred.
    Sign(SignLook),
    /// Our orange plaque with bevels, fitted to the text: messages where the bake has no
    /// retail message colours.
    Plaque,
    /// Shadoworlds' terminal: the sign box (`SignLook`, laid out for all the lines) with only
    /// the first `typed` characters written, the block cursor after them while it types
    /// (`text_box_print` `$2B72` with `dat_2b68` set, shadoworlds.md Message box).
    Terminal { look: SignLook, typed: usize },
    /// A readable scroll: parchment between two rolls. Kept for scroll items (with the party).
    #[allow(dead_code)]
    Scroll,
    /// A menu on a plaque: lines left-aligned, the selected one inverted (dark band, light
    /// text), a thin rule under each line whose bit is set in `rules` (to set a header apart
    /// from the entries), the lines whose bit is set in `dim` greyed (drawn in the bevel's
    /// dark colour: inert entries, notes; a greyed line selected is drawn in the face colour on
    /// the dark band). Lines past 63 take no rule or dimming. With `title`, the first line is
    /// a heading: drawn on a slightly darker band (`PLAQUE_TITLE`) so it doesn't read as an
    /// entry. `look` picks the plaque's colours and frame. `split`: a line of two buttons
    /// side by side (`Split`).
    Menu {
        selected: Option<usize>,
        rules: u64,
        dim: u64,
        title: bool,
        look: Look,
        split: Option<Split>,
    },
}

/// A menu line drawn as two buttons: a divider (the rules' colour) down the middle of text
/// column `col`, and, with `lit`, only that half on the selection band (false the left, true
/// the right); the line's `selected` is then ignored. A half whose `dim` is set (left,
/// right) is greyed, as a greyed line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Split {
    pub row: usize,
    pub col: usize,
    pub lit: Option<bool>,
    pub dim: [bool; 2],
}

/// The least width (characters) a line of two buttons labelled `left` and `right` takes:
/// each label and a space between it and the divider's column (the plaque's margins are the
/// space outside).
pub fn buttons_width(left: &str, right: &str) -> usize {
    left.chars().count() + right.chars().count() + 3
}

/// A line of two buttons `width` characters wide (at least `buttons_width`): each label
/// centred in its half, the divider's column (returned with it, for `Split::col`) between.
/// The halves are equal when the width allows it, else each as wide as its label needs (the
/// divider off the middle).
pub fn buttons_line(left: &str, right: &str, width: usize) -> (String, usize) {
    let (l, r) = (left.chars().count(), right.chars().count());
    let width = width.max(buttons_width(left, right));
    let equal = 2 * (l.max(r) + 1) + 1;
    let div = if width >= equal {
        width / 2
    } else {
        // the room past the least shared out, the labels staying centred in their halves
        let extra = width - buttons_width(left, right);
        l + 1 + extra / 2
    };
    // an odd space left over goes on the divider's side, so each label keeps a space to it
    let centre = |t: &str, w: usize, toward_left: bool| {
        let n = t.chars().count();
        let spare = w.saturating_sub(n);
        let l = if toward_left {
            spare.div_ceil(2)
        } else {
            spare / 2
        };
        format!("{:l$}{t}{:r$}", "", "", r = spare - l)
    };
    let line = format!(
        "{} {}",
        centre(left, div, false),
        centre(right, width - div - 1, true)
    );
    (line, div)
}

/// A menu plaque's look.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    /// The wall sign's orange plaque, one-pixel bevels.
    #[default]
    Orange,
    /// Retail's beige stone plaque of its title and pause menus (Amiga captures
    /// `assets/analysis/skr/checks/P12_P13/boot-menu.png`, `paused.png`): two-pixel bevels
    /// (light top and left; two darks bottom and right, the darker outside), a one-pixel
    /// sunken groove inside one pixel of face, black text, a near-black drop shadow down and
    /// right.
    Stone,
}

/// A look's colours and frame (see `Look`).
struct Palette {
    face: [u8; 3],
    light: [u8; 3],
    /// The bevel's dark: inner and outer pixel (the same in the one-pixel orange bevel).
    dark: [u8; 3],
    darker: [u8; 3],
    /// Bevel width; with `groove`, a face pixel and a sunken one-pixel line follow inside.
    bevel: i32,
    groove: bool,
    /// The drop shadow's offset (0: none) and colour.
    shadow: i32,
    shadow_c: [u8; 3],
    title: [u8; 3],
    ink: [u8; 3],
    /// A greyed line's ink; on the selection band: `band` behind, `band_ink` (live) or
    /// `band_dim` (greyed).
    dim: [u8; 3],
    band: [u8; 3],
    band_ink: [u8; 3],
    band_dim: [u8; 3],
    rule: [u8; 3],
}

impl Look {
    fn palette(self) -> Palette {
        match self {
            Look::Orange => Palette {
                face: PLAQUE,
                light: PLAQUE_LIGHT,
                dark: PLAQUE_DARK,
                darker: PLAQUE_DARK,
                bevel: BX,
                groove: false,
                shadow: 0,
                shadow_c: [0; 3],
                title: PLAQUE_TITLE,
                ink: PLAQUE_INK,
                dim: PLAQUE_DARK,
                band: PLAQUE_DARK,
                band_ink: PLAQUE_LIGHT,
                band_dim: PLAQUE,
                rule: PLAQUE_DARK,
            },
            // retail's colours, sampled from the captures; title, dim and the band's inks
            // are ours (retail's menus select nothing)
            Look::Stone => Palette {
                face: [170, 170, 136],
                light: [204, 238, 238],
                dark: [102, 68, 0],
                darker: [68, 34, 0],
                bevel: 2,
                groove: true,
                shadow: 3,
                shadow_c: [10, 8, 4],
                title: [150, 150, 116],
                ink: [0, 0, 0],
                dim: [118, 108, 70],
                band: [102, 68, 0],
                band_ink: [204, 238, 238],
                band_dim: [170, 170, 136],
                rule: [102, 68, 0],
            },
        }
    }

    /// Pixels from the plaque's edge to its inside: bevel, and groove with its face pixel.
    fn border(self) -> i32 {
        let p = self.palette();
        p.bevel + if p.groove { 2 } else { 0 }
    }
}

/// A backdrop drawn around a panel at screen resolution (not in panel pixels): a colour at
/// `alpha` reaching `solid` screen pixels beyond each side of the panel (left, top, right,
/// bottom), then fading smoothly to nothing over `fade` more; at a corner the two sides' fades
/// round off. It only shades the view: the panel's rect alone stays the panel's (`contains`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Backdrop {
    pub colour: [u8; 3],
    pub alpha: f32,
    pub solid: [f32; 4],
    pub fade: [f32; 4],
}

/// Where a panel is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Anchor {
    #[default]
    Center,
    /// In the window's top-right corner.
    TopRight,
    /// In the window's top-left corner.
    TopLeft,
    /// Its top-left corner at this window pixel (kept inside the window).
    At(i32, i32),
}

/// Panel margins in panel (retail) pixels: bevel and text margin, x and y (plaques and
/// menus).
const BX: i32 = 1;
const BY: i32 = 1;
const MX: i32 = 3;
const MY: i32 = 2;
/// Leading between text lines in panel pixels: a line's pitch is the font's cell height plus
/// this (the small font: 6 + 2; the 8×8 font: 8 + 2).
const LEADING: i32 = 2;

// plaque colours (picked from memory of the original; to be matched against a capture)
pub const PLAQUE: [u8; 3] = [214, 112, 34];
pub const PLAQUE_LIGHT: [u8; 3] = [250, 176, 96];
pub const PLAQUE_DARK: [u8; 3] = [130, 58, 14];
/// A menu heading's band: a shade darker than the face.
pub const PLAQUE_TITLE: [u8; 3] = [192, 98, 28];
pub const PLAQUE_INK: [u8; 3] = [32, 16, 8];

const PARCHMENT: [u8; 3] = [226, 206, 158];
const SHADE: [u8; 3] = [196, 170, 116];
const ROLL: [u8; 3] = [176, 132, 80];
const ROLL_LIGHT: [u8; 3] = [214, 176, 120];
const EDGE: [u8; 3] = [64, 40, 20];
const INK: [u8; 3] = [48, 28, 14];

/// A bitmap font from the bake: glyph cells side by side in one image, one font bit per
/// panel pixel (alpha), a fixed advance.
pub struct Font {
    img: Image,
    first: u32,
    count: u32,
    cell: (i32, i32),
    advance: i32,
}

/// The `font` entry of `ui/message.json`: the small font's sheet and metrics.
#[derive(serde::Deserialize)]
struct FontSpec {
    file: String,
    first: u32,
    count: u32,
    cell: (i32, i32),
    advance: i32,
}

impl Font {
    /// The UI font: retail's small font when the bake has it (`ui/message.json` names it),
    /// else the 8×8 menu font (`Font::load_large`).
    pub fn load(data_dir: &Path) -> Option<Font> {
        Font::load_small(data_dir).or_else(|| Font::load_large(data_dir))
    }

    /// Retail's small font (`font_small` `$1F08`: ' '..'^', 5×5 glyphs in 8×6 cells,
    /// advance 6), as `ui/message.json` describes it.
    pub fn load_small(data_dir: &Path) -> Option<Font> {
        let j = std::fs::read(data_dir.join("ui/message.json")).ok()?;
        #[derive(serde::Deserialize)]
        struct M {
            font: Option<FontSpec>,
        }
        let f = serde_json::from_slice::<M>(&j).ok()?.font?;
        let img = load_png(&data_dir.join(&f.file)).ok()?;
        Some(Font {
            img,
            first: f.first,
            count: f.count,
            cell: f.cell,
            advance: f.advance,
        })
    }

    /// The 8×8 font of retail's title menu and pause box (`ui/font.png`, '!'..'z').
    pub fn load_large(data_dir: &Path) -> Option<Font> {
        let img = load_png(&data_dir.join("ui/font.png")).ok()?;
        Some(Font {
            count: img.w / 8,
            img,
            first: 0x21,
            cell: (8, 8),
            advance: 8,
        })
    }

    /// Panel pixels from one glyph to the next.
    pub fn advance(&self) -> i32 {
        self.advance
    }

    /// A glyph cell's height (the small font: 6, its last row the gap under the letters).
    pub fn height(&self) -> i32 {
        self.cell.1
    }

    /// Line pitch: the cell and `LEADING`.
    pub fn line(&self) -> i32 {
        self.cell.1 + LEADING
    }

    /// The blank rows above and below the capitals and digits in a glyph cell (what messages
    /// are written in; punctuation reaches further): the small font 0 and 1, Shadoworlds'
    /// 8×8 font 2 and 1.
    pub fn blank_rows(&self) -> (i32, i32) {
        let (cw, ch) = self.cell;
        let glyphs: Vec<u32> = ('A'..='Z')
            .chain('0'..='9')
            .filter_map(|c| self.glyph(c))
            .collect();
        let inked = |gy: i32| {
            glyphs.iter().any(|&g| {
                (0..cw).any(|gx| {
                    let i = ((gy * self.img.w as i32 + g as i32 * cw + gx) * 4 + 3) as usize;
                    self.img.rgba.get(i).is_some_and(|&a| a > 127)
                })
            })
        };
        let top = (0..ch).find(|&y| inked(y)).unwrap_or(0);
        let bottom = (0..ch).rev().find(|&y| inked(y)).map_or(0, |y| ch - 1 - y);
        (top, bottom)
    }

    /// The width of `text` in panel pixels.
    pub fn width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * self.advance
    }

    /// The glyph index of `c`: a letter the font lacks in lower case is drawn in upper case
    /// (the small font has no '`'..'z'); None for a character it has no glyph for.
    fn glyph(&self, c: char) -> Option<u32> {
        let mut c = c as u32;
        if (0x61..=0x7A).contains(&c) && self.first + self.count <= 0x61 {
            c -= 0x20;
        }
        c.checked_sub(self.first).filter(|&g| g < self.count)
    }

    /// Draw one line of `text` with its top-left at (x, y) into `put`.
    fn draw(&self, text: &str, (x, y): (i32, i32), put: &mut dyn FnMut(i32, i32)) {
        let (cw, ch) = self.cell;
        for (k, c) in text.chars().enumerate() {
            let Some(g) = self.glyph(c) else { continue };
            for gy in 0..ch {
                for gx in 0..cw {
                    let i = ((gy * self.img.w as i32 + g as i32 * cw + gx) * 4 + 3) as usize;
                    if self.img.rgba.get(i).is_some_and(|&a| a > 127) {
                        put(x + k as i32 * self.advance + gx, y + gy);
                    }
                }
            }
        }
    }
}

/// A sign message box's colours (retail's palette indices 10, 7, 6, 5, 4 of the level's
/// palette, docs/ui.md, Messages), from the bake's `ui/message.json`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SignLook {
    pub face: [u8; 3],
    pub ink: [u8; 3],
    /// The top and left lines.
    pub light: [u8; 3],
    pub bottom: [u8; 3],
    pub right: [u8; 3],
}

impl SignLook {
    /// Shadoworlds' message box (shadoworlds.md, Message box; R1_shadoworlds_1): black, a blue
    /// bevelled frame (light `$68E` over `$024` / `$026`), green text (`$262`), the Amiga's
    /// 12-bit colours.
    pub const TERMINAL: SignLook = SignLook {
        face: [0, 0, 0],
        ink: [0x22, 0x66, 0x22],
        light: [0x66, 0x88, 0xEE],
        bottom: [0x00, 0x22, 0x44],
        right: [0x00, 0x22, 0x66],
    };

    /// Retail's box for a sign in a dark cell (`msg_dark` `$1C1E`): everything in one colour
    /// (index 7, black), so nothing can be read.
    pub fn dark(c: [u8; 3]) -> SignLook {
        SignLook {
            face: c,
            ink: c,
            light: c,
            bottom: c,
            right: c,
        }
    }
}

/// The sign message colours of every level palette the bake uses (`ui/message.json`).
pub struct Signs {
    looks: HashMap<u16, (SignLook, [u8; 3])>,
}

impl Signs {
    /// The bake's message colours; None if it has none (Shadoworlds: our orange plaque).
    pub fn load(data_dir: &Path) -> Option<Signs> {
        #[derive(serde::Deserialize)]
        struct C {
            face: [u8; 3],
            ink: [u8; 3],
            light: [u8; 3],
            bottom: [u8; 3],
            right: [u8; 3],
            dark: [u8; 3],
        }
        #[derive(serde::Deserialize)]
        struct M {
            colours: HashMap<u16, C>,
        }
        let j = std::fs::read(data_dir.join("ui/message.json")).ok()?;
        let m: M = serde_json::from_slice(&j).ok()?;
        let looks = m
            .colours
            .into_iter()
            .map(|(p, c)| {
                let l = SignLook {
                    face: c.face,
                    ink: c.ink,
                    light: c.light,
                    bottom: c.bottom,
                    right: c.right,
                };
                (p, (l, c.dark))
            })
            .collect();
        Some(Signs { looks })
    }

    /// The message style for a sign on a level in `palette`; `dark`: the sign's cell is dark
    /// (retail's unreadable box). Our orange plaque if the bake has no colours for it.
    pub fn style(signs: Option<&Signs>, palette: u16, dark: bool) -> Style {
        match signs.and_then(|s| s.looks.get(&palette)) {
            Some(&(l, d)) => Style::Sign(if dark { SignLook::dark(d) } else { l }),
            None => Style::Plaque,
        }
    }
}

/// Compose a sign's message as retail does (`message_box_draw` `$1CD0`, docs/ui.md, Messages).
/// Retail measures a line at 6 pixels a character (the font's advance); the box is the
/// widest line + 3 wide and 6 per line + 3 tall, filled with the face colour; the first line
/// starts at (W − its width) / 2, every other line at 2 + max(0, (W − its width) / 2 − 1)
/// (`$25CE`: one pixel further right than the first line's rule), all at row 2 + 6 per line;
/// then a one-pixel frame around it: top and left in the light colour, bottom and right in
/// their own (drawn top, bottom, left, right, so the top-right corner is the right line's and
/// the bottom-left the bottom's).
/// The margin a sign's or terminal's box keeps round its text, each side (x, y), in retail
/// pixels (D-V23: retail's Shadowlands box fits the text, its frame almost touching it).
const SIGN_MARGIN: (i32, i32) = (5, 3);

fn compose_sign(font: Option<&Font>, lines: &[String], look: &SignLook) -> (u32, u32, Vec<u8>) {
    compose_box(font, lines, look, None)
}

/// A sign's box (`compose_sign`), or with `typed` a terminal's: laid out for all of `lines`,
/// only their first `typed` characters written (line by line), and while some are left a
/// block cursor in the frame's light colour where the next one goes.
fn compose_box(
    font: Option<&Font>,
    lines: &[String],
    look: &SignLook,
    typed: Option<usize>,
) -> (u32, u32, Vec<u8>) {
    let adv = font.map_or(6, Font::advance);
    let pitch = font.map_or(6, Font::height);
    let lw = |l: &String| l.chars().count() as i32 * adv;
    let maxw = lines.iter().map(lw).max().unwrap_or(0);
    let n = lines.len().max(1) as i32;
    // the face: bw × (bh + 1), at (1, 1) inside the frame; retail's fits the text (widest
    // line + 3 by a line's pitch each + 2), ours keeps a margin round it (D-V23)
    let (bw, bh) = (
        maxw + 3 + 2 * SIGN_MARGIN.0,
        pitch * n + 2 + 2 * SIGN_MARGIN.1,
    );
    let (w, h) = (bw + 2, bh + 3);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    for y in 1..=bh + 1 {
        for x in 1..=bw {
            put(x, y, look.face);
        }
    }
    // the letters centred between the face's top and bottom, whatever blank rows the font's
    // cells hold (the small font's give retail's placement, 3 rows down)
    let (blank_top, blank_bottom) = font.map_or((0, 1), Font::blank_rows);
    let ink = pitch * (n - 1) + (pitch - blank_top - blank_bottom);
    let text_y = 1 + (bh + 1 - ink) / 2 - blank_top;
    if let Some(f) = font {
        let mut left = typed.unwrap_or(usize::MAX);
        let mut cursor = None;
        for (k, l) in lines.iter().enumerate() {
            let x = if k == 0 {
                (bw - lw(l)) / 2
            } else {
                2 + ((bw - lw(l)) / 2 - 1).max(0)
            };
            let n = l.chars().count();
            let shown: String = l.chars().take(left).collect();
            let at = (1 + x, text_y + pitch * k as i32);
            f.draw(&shown, at, &mut |x, y| put(x, y, look.ink));
            if left < n && cursor.is_none() {
                cursor = Some((at.0 + left as i32 * adv, at.1));
            }
            left = left.saturating_sub(n);
        }
        if let (Some((cx, cy)), Some(_)) = (cursor, typed) {
            for y in cy..cy + pitch - 1 {
                for x in cx..cx + adv - 1 {
                    put(x, y, look.light);
                }
            }
        }
    }
    for x in 0..w {
        put(x, 0, look.light);
        put(x, h - 1, look.bottom);
    }
    for y in 0..h - 1 {
        put(0, y, look.light);
        put(w - 1, y, look.right);
    }
    (w as u32, h as u32, px)
}

/// A font's advance, cell height and line pitch (the small font's when there is none).
fn metrics(font: Option<&Font>) -> (i32, i32, i32) {
    font.map_or((6, 6, 6 + LEADING), |f| (f.advance(), f.height(), f.line()))
}

/// Compose a scroll with the message, centred line by line.
fn compose_scroll(font: Option<&Font>, lines: &[String]) -> (u32, u32, Vec<u8>) {
    let (adv, gh, line) = metrics(font);
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0)
        .max(8) as i32;
    let rows = lines.len().max(1) as i32;
    let (tw, th) = (cols * adv, rows * line - (line - gh));
    // parchment sheet inside two rolled ends
    let (mx, my, roll) = (8, 7, 5);
    let w = tw + 2 * mx;
    let h = th + 2 * my + 2 * roll;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    // sheet, inset 1 px from the rolls' ends, darkening towards its sides
    for y in roll..h - roll {
        for x in 1..w - 1 {
            let edge = x == 1 || x == w - 2;
            let shade = x < 3 || x >= w - 3;
            put(
                x,
                y,
                if edge {
                    EDGE
                } else if shade {
                    SHADE
                } else {
                    PARCHMENT
                },
            );
        }
    }
    // rolls: rounded bars across the full width, with a highlight
    for (y0, flip) in [(0, false), (h - roll, true)] {
        for dy in 0..roll {
            let y = y0 + dy;
            let ry = if flip { roll - 1 - dy } else { dy };
            for x in 0..w {
                let round = (x == 0 || x == w - 1) && (dy == 0 || dy == roll - 1);
                if round {
                    continue;
                }
                let c = if dy == 0 || dy == roll - 1 || x == 0 || x == w - 1 {
                    EDGE
                } else if ry == 1 {
                    ROLL_LIGHT
                } else {
                    ROLL
                };
                put(x, y, c);
            }
        }
    }
    // text
    if let Some(f) = font {
        draw_text(f, lines, (mx, roll + my), tw, &mut |x, y| put(x, y, INK));
    }
    (w as u32, h as u32, px)
}

/// Draw `lines` in the font into `put`, each line centred in `tw`, starting at (x, y), one
/// font bit per panel pixel, lines the font's pitch apart.
fn draw_text(
    font: &Font,
    lines: &[String],
    (x, y): (i32, i32),
    tw: i32,
    put: &mut dyn FnMut(i32, i32),
) {
    for (r, line) in lines.iter().enumerate() {
        let x0 = x + (tw - font.width(line)) / 2;
        font.draw(line, (x0, y + r as i32 * font.line()), put);
    }
}

/// A wall plaque: an orange rectangle, light bevel along the top and left, dark along the
/// bottom and right, fitted around the monospace text with a small margin (bevels one pixel).
fn compose_plaque(font: Option<&Font>, lines: &[String]) -> (u32, u32, Vec<u8>) {
    let (adv, gh, line) = metrics(font);
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as i32;
    let rows = lines.len().max(1) as i32;
    let (tw, th) = (cols * adv, rows * line - (line - gh));
    let (bx, by, mx, my) = (BX, BY, MX, MY);
    let (w, h) = (tw + 2 * (bx + mx), th + 2 * (by + my));
    let mut px = vec![0u8; (w * h * 4) as usize];
    fill_plaque(&mut px, w, &Look::Orange.palette(), (0, 0, w, h));
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    if let Some(f) = font {
        draw_text(f, lines, (bx + mx, by + my), tw, &mut |x, y| {
            put(x, y, PLAQUE_INK)
        });
    }
    (w as u32, h as u32, px)
}

/// Fill the rectangle `rect` (x, y, w, h) of a `w`-wide RGBA image with a plaque in palette
/// `p`: light bevel along the top and left, dark along the bottom and right, the corners
/// split diagonally like a raised panel (a corner pixel between the two is light); with a
/// groove, one face pixel inside the bevel and a sunken line (dark top and left, light
/// bottom and right).
fn fill_plaque(px: &mut [u8], w: i32, p: &Palette, (x0, y0, rw, rh): (i32, i32, i32, i32)) {
    let n = p.bevel;
    for y in y0..y0 + rh {
        for x in x0..x0 + rw {
            let (l, t, r, b) = (x - x0, y - y0, x0 + rw - 1 - x, y0 + rh - 1 - y);
            let (lt, rb) = (l.min(t), r.min(b));
            let c = if lt.min(rb) < n {
                if lt <= rb {
                    p.light
                } else if rb == 0 {
                    p.darker
                } else {
                    p.dark
                }
            } else if p.groove && lt.min(rb) == n + 1 {
                if lt <= rb { p.dark } else { p.light }
            } else {
                p.face
            };
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

/// A panel composed by the caller, in panel pixels: retail pixels like the text panels, so a
/// font bit and a sprite's pixel are one each. Transparent where nothing is drawn.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    px: Vec<u8>,
}

impl Canvas {
    /// A transparent canvas.
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas {
            w: w as i32,
            h: h as i32,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    /// A canvas filled with a plaque (the wall sign's look).
    pub fn plaque(w: u32, h: u32) -> Canvas {
        let mut c = Canvas::new(w, h);
        fill_plaque(&mut c.px, c.w, &Look::Orange.palette(), (0, 0, c.w, c.h));
        c
    }

    /// Set pixel (x, y)'s alpha, keeping its colour (a panel's translucent parts).
    pub fn set_alpha(&mut self, x: i32, y: i32, a: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[((y * self.w + x) * 4 + 3) as usize] = a;
        }
    }

    /// The RGBA pixel at (x, y) (transparent outside).
    pub fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0; 4];
        }
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    pub fn put(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = ((y * self.w + x) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    /// A filled rectangle.
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }

    /// A box sunk into the plaque: dark edge top and left, light bottom and right, `inside`
    /// filled with `fill`.
    pub fn sunken(&mut self, x: i32, y: i32, w: i32, h: i32, fill: [u8; 3]) {
        self.fill(x, y, w, h, PLAQUE_LIGHT);
        self.fill(x, y, w - BX, h - BY, PLAQUE_DARK);
        self.fill(x + BX, y + BY, w - 2 * BX, h - 2 * BY, fill);
    }

    /// A raised button: the plaque's bevel on a small rectangle.
    pub fn raised(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.fill(x, y, w, h, PLAQUE_DARK);
        self.fill(x, y, w - BX, h - BY, PLAQUE_LIGHT);
        self.fill(x + BX, y + BY, w - 2 * BX, h - 2 * BY, PLAQUE);
    }

    /// A horizontal bar: `frac` (0–1) of its width filled with `c` over a dark trough.
    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f32, c: [u8; 3]) {
        self.sunken(x, y, w, h, PLAQUE_INK);
        let inner = w - 2 * BX;
        let n = (frac.clamp(0.0, 1.0) * inner as f32).round() as i32;
        self.fill(x + BX, y + BY, n, h - 2 * BY, c);
    }

    /// `text` blown up, each font pixel `scale` canvas pixels square, its ink mixed `k`
    /// (0–1) into the colour already there, the alpha kept: a faint watermark.
    pub fn text_mixed(
        &mut self,
        font: Option<&Font>,
        at: (i32, i32),
        text: &str,
        ink: [u8; 3],
        (scale, k): (i32, f32),
    ) {
        let Some(f) = font else { return };
        let mut mask = Canvas::new(f.width(text).max(1) as u32, f.height().max(1) as u32);
        mask.text(font, 0, 0, text, [255; 3]);
        self.mix_mask(&mask, at, ink, (scale, k));
    }

    /// Every drawn pixel of `mask` blown up to `scale` canvas pixels square at `at`, `ink`
    /// mixed `k` (0–1) into the colour already there, the alpha kept (`text_mixed`; a font
    /// drawn elsewhere into a mask the same way).
    pub fn mix_mask(
        &mut self,
        mask: &Canvas,
        (x, y): (i32, i32),
        ink: [u8; 3],
        (scale, k): (i32, f32),
    ) {
        let s = scale.max(1);
        for my in 0..mask.h {
            for mx in 0..mask.w {
                if mask.pixel(mx, my)[3] < 128 {
                    continue;
                }
                for dy in 0..s {
                    for dx in 0..s {
                        let (cx, cy) = (x + mx * s + dx, y + my * s + dy);
                        let was = self.pixel(cx, cy);
                        let mix =
                            |c: usize| (was[c] as f32 + (ink[c] as f32 - was[c] as f32) * k) as u8;
                        self.put(cx, cy, [mix(0), mix(1), mix(2)]);
                        self.set_alpha(cx, cy, was[3]);
                    }
                }
            }
        }
    }

    /// `text` in the font with its top-left at (x, y), left-aligned, one line.
    pub fn text(&mut self, font: Option<&Font>, x: i32, y: i32, text: &str, ink: [u8; 3]) {
        if let Some(f) = font {
            f.draw(text, (x, y), &mut |px, py| self.put(px, py, ink));
        }
    }

    /// An image (a retail-resolution sprite) with its top-left at (x, y), each of its pixels
    /// `scale` panel pixels square when `scale` > 0, or shrunk by keeping every `−scale`-th
    /// pixel when < 0. Alpha below half is left out.
    fn blit(&mut self, img: &Image, x: i32, y: i32, scale: i32) {
        let (s, step) = if scale > 0 { (scale, 1) } else { (1, -scale) };
        let (iw, ih) = (img.w as i32, img.h as i32);
        for py in 0..ih / step {
            for px in 0..iw / step {
                let i = (((py * step) * iw + px * step) * 4) as usize;
                if img.rgba[i + 3] < 128 {
                    continue;
                }
                let c = [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]];
                self.fill(x + px * s, y + py * s, s, s, c);
            }
        }
    }

    /// A retail-resolution image with its top-left at (x, y), one panel pixel per image
    /// pixel; alpha below half is left out.
    pub fn image(&mut self, img: &Image, x: i32, y: i32) {
        self.blit(img, x, y, 1);
    }

    /// `image` at `k` of its brightness (0 black, 1 as it is): every opaque pixel drawn,
    /// so the shape is the image's own whatever `k`.
    pub fn image_dim(&mut self, img: &Image, x: i32, y: i32, k: f32) {
        self.overlay(img, x, y, k, false);
    }

    /// `image_dim` with the image in grey (its luma).
    pub fn image_grey(&mut self, img: &Image, x: i32, y: i32, k: f32) {
        self.overlay(img, x, y, k, true);
    }

    fn overlay(&mut self, img: &Image, x: i32, y: i32, k: f32, grey: bool) {
        let k = k.clamp(0.0, 1.0);
        let (iw, ih) = (img.w as i32, img.h as i32);
        for py in 0..ih {
            for px in 0..iw {
                let i = ((py * iw + px) * 4) as usize;
                if img.rgba[i + 3] < 128 {
                    continue;
                }
                let mut c = [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]];
                if grey {
                    let l = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
                    c = [l.round() as u8; 3];
                }
                let d = |v: u8| (v as f32 * k).round() as u8;
                self.put(x + px, y + py, [d(c[0]), d(c[1]), d(c[2])]);
            }
        }
    }

    /// A retail-resolution image centred in the box (x, y, w, h): one panel pixel per image
    /// pixel if it fits, else shrunk to fit.
    pub fn image_in(&mut self, img: &Image, x: i32, y: i32, w: i32, h: i32) {
        let (iw, ih) = (img.w as i32, img.h as i32);
        let scale = if iw <= w && ih <= h {
            1
        } else {
            -((iw + w - 1) / w.max(1))
                .max((ih + h - 1) / h.max(1))
                .max(2)
        };
        let (dw, dh) = if scale > 0 {
            (iw, ih)
        } else {
            (iw / -scale, ih / -scale)
        };
        self.blit(img, x + (w - dw) / 2, y + (h - dh) / 2, scale);
    }
}

/// Item and creature sprites for panels, read from the bake on first use (`sprites/<type>/
/// <facing>_<frame>.p<palette>.png`, the frames the world draws, and the inventory icons
/// `icon_NN.png`) and kept.
pub struct Sprites {
    dir: PathBuf,
    cache: HashMap<(String, usize, usize, u16), Option<Image>>,
}

impl Sprites {
    pub fn new(data_dir: &Path) -> Sprites {
        Sprites {
            dir: data_dir.to_path_buf(),
            cache: HashMap::new(),
        }
    }

    /// Frame `frame` of facing `facing` (an index into the type's facings) of type `name`, in
    /// palette `palette`; None if the bake has no such image.
    pub fn get(&mut self, name: &str, facing: usize, frame: usize, palette: u16) -> Option<&Image> {
        let key = (name.to_string(), facing, frame, palette);
        let dir = &self.dir;
        self.cache
            .entry(key)
            .or_insert_with(|| {
                load_png(&dir.join(format!("sprites/{name}/{facing}_{frame:02}.p{palette}.png")))
                    .ok()
            })
            .as_ref()
    }

    /// Inventory icon `k` of type `name` (`sprites/<type>/icon_NN.png`, 16×16 in the
    /// inventory screen's palette); None if the bake has no such icon.
    pub fn icon(&mut self, name: &str, k: usize) -> Option<&Image> {
        // facing usize::MAX keys the icons apart from the frames
        let key = (name.to_string(), usize::MAX, k, 0);
        let dir = &self.dir;
        self.cache
            .entry(key)
            .or_insert_with(|| load_png(&dir.join(format!("sprites/{name}/icon_{k:02}.png"))).ok())
            .as_ref()
    }
}

/// A menu: a plaque in `look` with its lines left-aligned and the `selected` one inverted.
#[allow(clippy::too_many_arguments)]
fn compose_menu(
    font: Option<&Font>,
    lines: &[String],
    (selected, split): (Option<usize>, Option<Split>),
    rules: u64,
    dim: u64,
    title: bool,
    look: Look,
) -> (u32, u32, Vec<u8>) {
    let bit = |mask: u64, r: usize| r < 64 && mask & (1 << r) != 0;
    let p = look.palette();
    let e = look.border();
    let cols = lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as i32;
    let rows = lines.len().max(1) as i32;
    let (adv, gh, pitch) = metrics(font);
    let tw = cols * adv;
    // pad to equal length: draw_text centres each line, so equal lines align left
    let padded: Vec<String> = lines
        .iter()
        .map(|l| format!("{l:<w$}", w = cols as usize))
        .collect();
    // the plaque, and its shadow down and right
    let (pw, ph) = (
        tw + 2 * (e + MX),
        rows * pitch - (pitch - gh) + 2 * (e + MY),
    );
    let (w, h) = (pw + p.shadow, ph + p.shadow);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in p.shadow..h {
        for x in p.shadow..w {
            let i = ((y * w + x) * 4) as usize;
            let c = p.shadow_c;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    fill_plaque(&mut px, w, &p, (0, 0, pw, ph));
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    // a line's rows: its band from 1 above the glyph to 1 below, the rule under the band
    let rule = gh + (pitch - gh) / 2;
    for (r, line) in padded.iter().enumerate() {
        let y0 = e + MY + r as i32 * pitch;
        let split_here = split.filter(|s| s.row == r);
        let sel = selected == Some(r) && split_here.is_none();
        if let Some(s) = split_here {
            // the divider down the middle of its column; the lit half on the band, its text
            // light, the other's dark
            let dx = e + MX + s.col as i32 * adv + adv / 2 - 1;
            let band = (y0 - (pitch - rule), y0 + rule);
            if let Some(right) = s.lit {
                let xs = if right { dx + 1..pw - e } else { e..dx };
                for y in band.0..band.1 {
                    for x in xs.clone() {
                        put(x, y, p.band);
                    }
                }
            }
            for y in band.0..band.1 {
                put(dx, y, p.rule);
            }
            if let Some(f) = font {
                let cut = s.col.min(line.chars().count());
                let left: String = line.chars().take(cut).collect();
                let right: String =
                    format!("{:cut$}{}", "", line.chars().skip(cut).collect::<String>());
                for (half, text) in [(false, left), (true, right)] {
                    let ink = match (s.lit == Some(half), s.dim[half as usize]) {
                        (true, true) => p.band_dim,
                        (true, false) => p.band_ink,
                        (false, true) => p.dim,
                        (false, false) => p.ink,
                    };
                    let one = [format!("{text:<w$}", w = cols as usize)];
                    draw_text(f, &one, (e + MX, y0), tw, &mut |x, y| put(x, y, ink));
                }
            }
            if bit(rules, r) {
                for x in e + 1..pw - e - 1 {
                    put(x, y0 + rule, p.rule);
                }
            }
            continue;
        }
        if title && r == 0 {
            // from the frame down to the rule under the heading
            for y in e..y0 + rule {
                for x in e..pw - e {
                    put(x, y, p.title);
                }
            }
        }
        if sel {
            for y in y0 - (pitch - rule)..y0 + rule {
                for x in e..pw - e {
                    put(x, y, p.band);
                }
            }
        }
        if bit(rules, r) {
            for x in e + 1..pw - e - 1 {
                put(x, y0 + rule, p.rule);
            }
        }
        if let Some(f) = font {
            // a greyed line selected (an inert setting) keeps looking greyed
            let ink = match (sel, bit(dim, r)) {
                (true, true) => p.band_dim,
                (true, false) => p.band_ink,
                (false, true) => p.dim,
                (false, false) => p.ink,
            };
            let one = std::slice::from_ref(line);
            draw_text(f, one, (e + MX, y0), tw, &mut |x, y| put(x, y, ink));
        }
    }
    (w as u32, h as u32, px)
}

impl Overlay {
    pub fn new(gpu: &Gpu, data_dir: &Path, format: wgpu::TextureFormat) -> Result<Self> {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                // a panel's pixels are opaque or left out (alpha 0), but for translucent ones
                // and the backdrop; the target's alpha stays opaque
                targets: &[Some(wgpu::ColorTargetState {
                    format: format.remove_srgb_suffix(),
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let rect = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui rect"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let font = Font::load(data_dir);
        if font.is_none() {
            eprintln!("no UI font in the bake: messages show without text");
        }
        Ok(Overlay {
            anchor: Anchor::Center,
            scale: None,
            backdrop: None,
            opacity: 1.0,
            pipeline,
            layout,
            rect,
            font,
            panel: None,
        })
    }

    /// Show a message panel (None hides it).
    pub fn set_message(&mut self, gpu: &Gpu, msg: Option<(&[String], Style)>) {
        let Some((lines, style)) = msg else {
            self.panel = None;
            return;
        };
        if self
            .panel
            .as_ref()
            .is_some_and(|p| p.lines == lines && p.style == Some(style))
        {
            return;
        }
        let (w, h, px) = match style {
            Style::Sign(look) => compose_sign(self.font.as_ref(), lines, &look),
            Style::Terminal { look, typed } => {
                compose_box(self.font.as_ref(), lines, &look, Some(typed))
            }
            Style::Plaque => compose_plaque(self.font.as_ref(), lines),
            Style::Scroll => compose_scroll(self.font.as_ref(), lines),
            Style::Menu {
                selected,
                rules,
                dim,
                title,
                look,
                split,
            } => compose_menu(
                self.font.as_ref(),
                lines,
                (selected, split),
                rules,
                dim,
                title,
                look,
            ),
        };
        self.upload(gpu, w, h, &px, lines.to_vec(), Some(style));
    }

    /// Show a composed panel (None hides it).
    pub fn set_canvas(&mut self, gpu: &Gpu, canvas: Option<&Canvas>) {
        let Some(c) = canvas else {
            self.panel = None;
            return;
        };
        let size = (c.w as u32, c.h as u32);
        if self
            .panel
            .as_ref()
            .is_some_and(|p| p.style.is_none() && p.size == size && p.pixels == c.px)
        {
            return;
        }
        self.upload(gpu, size.0, size.1, &c.px, Vec::new(), None);
        if let Some(p) = &mut self.panel {
            p.pixels = c.px.clone();
        }
    }

    fn upload(
        &mut self,
        gpu: &Gpu,
        w: u32,
        h: u32,
        px: &[u8],
        lines: Vec<String>,
        style: Option<Style>,
    ) {
        let tex = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("ui panel"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            px,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui panel"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &tex.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.rect.as_entire_binding(),
                },
            ],
        });
        self.panel = Some(Panel {
            lines,
            style,
            pixels: Vec::new(),
            size: (w, h),
            group,
        });
    }

    /// Draw over the finished frame, at its anchor. One panel pixel is `scale` (else
    /// `ui_scale`) screen pixels, whatever the camera zoom (`zoom` is ignored): a whole number
    /// so the font stays crisp, shrunk only if the window can't fit the panel.
    pub fn draw(&self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32, zoom: f32) {
        let (Some(Panel { group, .. }), Some((x, y, s))) = (&self.panel, self.layout(w, h, zoom))
        else {
            return;
        };
        let (pw, ph) = self.panel.as_ref().unwrap().size;
        let (dw, dh) = (pw as f32 * s, ph as f32 * s);
        let (solid, fade, colour) = match self.backdrop {
            Some(b) => {
                // the target is sRGB: blend in linear light
                let lin = |c: u8| {
                    let c = c as f32 / 255.0;
                    if c <= 0.04045 {
                        c / 12.92
                    } else {
                        ((c + 0.055) / 1.055).powf(2.4)
                    }
                };
                let [r, g, b_] = b.colour.map(lin);
                (b.solid, b.fade, [r, g, b_, b.alpha])
            }
            None => ([0.0; 4], [0.0; 4], [0.0; 4]),
        };
        let mut data = [0.0f32; 20];
        data[..8].copy_from_slice(&[x, y, dw, dh, w as f32, h as f32, self.opacity, 0.0]);
        data[8..12].copy_from_slice(&solid);
        data[12..16].copy_from_slice(&fade);
        data[16..].copy_from_slice(&colour);
        gpu.queue
            .write_buffer(&self.rect, 0, bytemuck::cast_slice(&data));
        let gamma = gamma_view(target);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: gamma.as_ref().unwrap_or(target),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

/// The UI blends in gamma space, as the art is seen (2026-12-22: in linear light a
/// translucent ground let half the view's brightness through on light floors and went black
/// on dark ones): the overlays draw into a view of the target without its sRGB suffix, their
/// shaders encoding the colour themselves, so opaque pixels come out as before and a
/// translucent one covers what it says. That view of an sRGB `target` (its texture lists
/// the format among its view formats: `WindowSurface`, `capture`); None when `target` isn't
/// sRGB (drawn into as it is).
pub fn gamma_view(target: &wgpu::TextureView) -> Option<wgpu::TextureView> {
    let tex = target.texture();
    let format = tex.format();
    format.is_srgb().then(|| {
        tex.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format.remove_srgb_suffix()),
            ..Default::default()
        })
    })
}

impl Overlay {
    /// The shown panel's top-left corner and scale (screen pixels per panel pixel).
    fn layout(&self, w: u32, h: u32, _zoom: f32) -> Option<(f32, f32, f32)> {
        let (pw, ph) = self.panel.as_ref()?.size;
        let fit = (w as f32 / pw as f32).min(h as f32 / ph as f32).floor();
        let base = self.scale.unwrap_or_else(|| ui_scale(h));
        let s = base.min(fit).max(base.min(1.0));
        let (dw, dh) = (pw as f32 * s, ph as f32 * s);
        let (x, y) = match self.anchor {
            Anchor::Center => (
                ((w as f32 - dw) / 2.0).floor(),
                ((h as f32 - dh) / 2.0).floor(),
            ),
            Anchor::TopRight => ((w as f32 - dw - 8.0).max(0.0), 8.0),
            Anchor::TopLeft => (8.0, 8.0),
            Anchor::At(x, y) => (
                (x as f32).min(w as f32 - dw).max(0.0),
                (y as f32).min(h as f32 - dh).max(0.0),
            ),
        };
        Some((x, y, s))
    }

    /// The shown panel's place on screen: left, top, width, height in window pixels.
    pub fn rect(&self, w: u32, h: u32, zoom: f32) -> Option<(f32, f32, f32, f32)> {
        let (x, y, s) = self.layout(w, h, zoom)?;
        let (pw, ph) = self.panel.as_ref()?.size;
        Some((x, y, pw as f32 * s, ph as f32 * s))
    }

    /// The panel pixel under window pixel `p`, if it is on the shown panel.
    pub fn point_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<(i32, i32)> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (x, y, s) = self.layout(w, h, zoom)?;
        Some((((p.0 - x) / s) as i32, ((p.1 - y) / s) as i32))
    }

    /// Is window pixel `p` on the shown panel?
    pub fn contains(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> bool {
        let Some((x, y, s)) = self.layout(w, h, zoom) else {
            return false;
        };
        let (pw, ph) = self.panel.as_ref().unwrap().size;
        p.0 >= x && p.1 >= y && p.0 < x + pw as f32 * s && p.1 < y + ph as f32 * s
    }

    /// Pixels from the shown panel's edge to its text margin's start: its frame.
    fn border(&self) -> i32 {
        match self.panel.as_ref().and_then(|p| p.style) {
            Some(Style::Menu { look, .. }) => look.border(),
            _ => BX,
        }
    }

    /// The text column (character) under window pixel `p`, counted from the panel's left text
    /// margin (menus, whose lines are left-aligned).
    pub fn column_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<usize> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (x, _, s) = self.layout(w, h, zoom)?;
        let px = ((p.0 - x) / s) as i32 - (self.border() + MX);
        let adv = metrics(self.font.as_ref()).0;
        (px >= 0).then_some((px / adv) as usize)
    }

    /// The text line of the shown panel under window pixel `p` (menus: which entry).
    pub fn line_at(&self, p: (f32, f32), w: u32, h: u32, zoom: f32) -> Option<usize> {
        if !self.contains(p, w, h, zoom) {
            return None;
        }
        let (_, y, s) = self.layout(w, h, zoom)?;
        let py = ((p.1 - y) / s) as i32 - (self.border() + MY - 1);
        let n = self.panel.as_ref()?.lines.len();
        let line = metrics(self.font.as_ref()).2;
        (py >= 0).then_some((py / line) as usize).filter(|&r| r < n)
    }
}

/// Screen pixels per panel (retail) pixel when the caller sets none: the same at every
/// camera zoom (the user's decision, 2026-12-06), growing only with the window: 2 up to 1439
/// pixels tall, 4 up to 2159, and so on. The `zoom` the panel methods still take is ignored.
pub fn ui_scale(window_h: u32) -> f32 {
    2.0 * (window_h as f32 / 720.0).floor().max(1.0)
}

#[cfg(test)]
mod tests {

    /// Two buttons: equal halves when the width allows, else each half as wide as its label
    /// needs; the labels centred in their halves either way.
    #[test]
    fn buttons_lines() {
        assert_eq!(buttons_width("QUICK START", "NEW PARTY"), 23);
        let (l, div) = buttons_line("QUICK START", "NEW PARTY", 0);
        assert_eq!((l.as_str(), div), ("QUICK START   NEW PARTY", 12));
        let (l, div) = buttons_line("NO", "YES", 21);
        assert_eq!((l.len(), div), (21, 10));
        assert_eq!((l[..div].trim(), l[div + 1..].trim()), ("NO", "YES"));
        let (l, div) = buttons_line("QUICK START", "NEW PARTY", 25);
        assert_eq!((l.len(), div), (25, 12));
        assert_eq!(
            (l[..div].trim(), l[div + 1..].trim()),
            ("QUICK START", "NEW PARTY")
        );
    }
    use super::*;

    /// Retail's message box (`$1CD0`): widest line + 3 by 6 per line + 3, framed, with our
    /// margin round the text (D-V23); the frame's
    /// top-right corner is the right line's, the bottom-left the bottom's (docs/ui.md,
    /// Messages; the sizes SIGN.py logged: 69×26 for four lines of 11, 69×14 for two).
    #[test]
    fn sign_box_layout() {
        let look = SignLook {
            face: [10; 3],
            ink: [7; 3],
            light: [6; 3],
            bottom: [5; 3],
            right: [4; 3],
        };
        let lines: Vec<String> = ["BEYOND THIS", "POINT LIES", "GREAT EVIL", "TURN BACK"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (w, h, px) = compose_sign(None, &lines, &look);
        // retail's 69 × 26, framed, and our margin round the text (D-V23)
        let (mx, my) = (2 * SIGN_MARGIN.0 as u32, 2 * SIGN_MARGIN.1 as u32);
        assert_eq!((w, h), (69 + 2 + mx, 26 + 3 + my));
        let at = |x: u32, y: u32| px[((y * w + x) * 4) as usize];
        assert_eq!(at(0, 0), 6);
        assert_eq!(at(w - 1, 0), 4, "top right: the right line");
        assert_eq!(at(0, h - 1), 5, "bottom left: the bottom line");
        assert_eq!(at(w - 1, h - 1), 5);
        assert_eq!(at(0, h - 2), 6);
        assert_eq!(at(w - 1, h - 2), 4);
        assert_eq!(at(1, 1), 10);
        assert_eq!(at(w - 2, h - 2), 10);
        let (_, h2, _) = compose_sign(None, &lines[..2], &look);
        assert_eq!(h2, 14 + 3 + my);
    }
}
