//! The intro and the ending (docs/assets.md, Ending; importer.md, `cinema.json`): the bake's
//! full-screen pieces played as its sequences say, over the whole window at the largest whole
//! scale that fits, black around.
//!
//! A sequence is a list of steps timed in 50 Hz vblanks (retail's Amiga frame counter):
//! black, an animation played (forward, or forward and back), a picture shown, and at the end
//! possibly `stay` (the last picture holds until the player goes on: retail hangs there).
//! What shows is a pure function of the time since the start (`Sequence::at`), so a shot can
//! show any moment.

use anyhow::{Context, Result};
use ll_render::Gpu;
use ll_render::ui::{Backdrop, Canvas, Overlay};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Vblanks per second: the times in `cinema.json` count retail's 50 Hz frames.
pub const VBLANK_HZ: f32 = 50.0;

/// The frames' width (pixels): the screen the animations are drawn on.
pub const FRAME_W: f32 = 320.0;

/// How long the main menu takes to come in through a sequence's last picture (seconds).
pub const HANDOVER: f32 = 1.0;

/// One step of a sequence (as the bake writes it: `games::Step`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Black {
        vblanks: u32,
    },
    Play {
        piece: String,
        per_frame: u32,
        back: bool,
        hold: u32,
    },
    Show {
        piece: String,
        vblanks: u32,
        #[serde(default)]
        fade: u32,
    },
    Stay,
}

/// A piece's description in `cinema.json`.
#[derive(Clone, Debug, Deserialize)]
struct Piece {
    frames: usize,
    #[serde(default)]
    scrolls: Vec<Scroll>,
}

/// A stretch of an animation whose frames only scroll text through a window (the bake's
/// `scrolls`): played as the background frame with the text strip moving smoothly over it,
/// from each frame's offset to the next's.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Scroll {
    first: usize,
    last: usize,
    background: usize,
    /// x, y, width, height (screen pixels).
    window: [usize; 4],
    /// Each frame's offset into the strip, `first`..=`last` and the frame after.
    offsets: Vec<i32>,
    /// The strip's PNG, in the piece's directory.
    strip: String,
    /// The picture under it (the last frame, its window empty), in the piece's directory.
    #[serde(default)]
    back: String,
}

/// Where a scroll's strip stands at a moment (`Moment::scroll`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollAt {
    pub piece: String,
    pub scroll: Scroll,
    /// Rows into the strip at the window's top (fractional: it moves smoothly).
    pub offset: f32,
}

#[derive(Deserialize)]
struct SequenceJson {
    id: String,
    steps: Vec<Step>,
    #[serde(default)]
    music: Option<String>,
}

#[derive(Deserialize)]
struct CinemaJson {
    pieces: HashMap<String, Piece>,
    sequences: Vec<SequenceJson>,
}

/// A moment of a sequence (`Sequence::at`).
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub shown: Shown,
    /// How much of it shows over black (a picture fading in or out).
    pub alpha: f32,
    /// Past the last step (a sequence ending in `stay` is never over by itself).
    pub over: bool,
    /// Text scrolling over the shown frame (its background), if any.
    pub scroll: Option<ScrollAt>,
}

/// What shows at a moment of a sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Black,
    /// Frame `k` of piece `piece`.
    Frame(String, usize),
    /// A picture file of piece `piece` (a scroll's background).
    File(String, String),
}

/// A sequence ready to play: its steps and its pieces' frame counts, read from a bake.
#[derive(Clone, Debug)]
pub struct Sequence {
    steps: Vec<Step>,
    /// The music track playing from its start (and on after it); None: silent.
    pub music: Option<String>,
    frames: HashMap<String, usize>,
    scrolls: HashMap<String, Vec<Scroll>>,
    dir: PathBuf,
}

impl Sequence {
    /// Sequence `id` of the bake in `data` (`cinema.json`); None when the bake has no such
    /// sequence (or no cinema at all).
    pub fn load(data: &Path, id: &str) -> Option<Sequence> {
        let text = std::fs::read_to_string(data.join("cinema.json")).ok()?;
        let j: CinemaJson = serde_json::from_str(&text)
            .map_err(|e| eprintln!("cinema.json: {e}"))
            .ok()?;
        let s = j.sequences.into_iter().find(|s| s.id == id)?;
        Some(Sequence {
            steps: s.steps,
            music: s.music,
            frames: j
                .pieces
                .iter()
                .map(|(k, p)| (k.clone(), p.frames))
                .collect(),
            scrolls: j.pieces.into_iter().map(|(k, p)| (k, p.scrolls)).collect(),
            dir: data.join("cinema"),
        })
    }

    fn count(&self, piece: &str) -> usize {
        self.frames.get(piece).copied().unwrap_or(0)
    }

    /// A step's length in vblanks (None: it lasts until the player goes on).
    fn length(&self, s: &Step) -> Option<u32> {
        Some(match s {
            Step::Black { vblanks } => *vblanks,
            Step::Show { vblanks, fade, .. } => vblanks + 2 * fade,
            Step::Play {
                piece,
                per_frame,
                back,
                hold,
            } => {
                let n = self.count(piece) as u32;
                let shown = if *back { n + n.saturating_sub(1) } else { n };
                shown * per_frame + hold
            }
            Step::Stay => return None,
        })
    }

    /// What shows `t` seconds in.
    pub fn at(&self, t: f32) -> Moment {
        let mut v = (t.max(0.0) * VBLANK_HZ) as u32;
        let mut last: (Shown, f32, Option<ScrollAt>) = (Shown::Black, 1.0, None);
        for s in &self.steps {
            let len = self.length(s);
            let shown = |v: u32| -> (Shown, f32, Option<ScrollAt>) {
                match s {
                    Step::Black { .. } => (Shown::Black, 1.0, None),
                    Step::Show {
                        piece,
                        vblanks,
                        fade,
                    } => {
                        let alpha = if *fade == 0 {
                            1.0
                        } else if v < *fade {
                            v as f32 / *fade as f32
                        } else if v >= fade + vblanks {
                            (2 * fade + vblanks - v) as f32 / *fade as f32
                        } else {
                            1.0
                        };
                        (Shown::Frame(piece.clone(), 0), alpha.clamp(0.0, 1.0), None)
                    }
                    Step::Play {
                        piece,
                        per_frame,
                        back,
                        ..
                    } => {
                        let n = self.count(piece);
                        let per = (*per_frame).max(1);
                        let k = (v / per) as usize;
                        // a scrolling stretch: its background, the strip between this
                        // frame's offset and the next's
                        if k < n
                            && let Some(sc) = self
                                .scrolls
                                .get(piece)
                                .and_then(|v| v.iter().find(|sc| (sc.first..=sc.last).contains(&k)))
                        {
                            let i = k - sc.first;
                            let (a, b) = (sc.offsets[i], sc.offsets.get(i + 1).copied());
                            let f = (v % per) as f32 / per as f32;
                            let offset = a as f32 + (b.unwrap_or(a) - a) as f32 * f;
                            return (
                                Shown::File(piece.clone(), sc.back.clone()),
                                1.0,
                                Some(ScrollAt {
                                    piece: piece.clone(),
                                    scroll: sc.clone(),
                                    offset,
                                }),
                            );
                        }
                        // forward 0..n−1, then (with `back`) n−2 down to 0, then the last held
                        let k = if k < n {
                            k
                        } else if *back && k < 2 * n - 1 {
                            2 * n - 2 - k
                        } else if *back {
                            0
                        } else {
                            n.saturating_sub(1)
                        };
                        (Shown::Frame(piece.clone(), k), 1.0, None)
                    }
                    Step::Stay => last.clone(),
                }
            };
            match len {
                Some(l) if v >= l => {
                    last = shown(l.saturating_sub(1));
                    v -= l;
                }
                _ => {
                    let (shown, alpha, scroll) = shown(v);
                    return Moment {
                        shown,
                        alpha,
                        over: false,
                        scroll,
                    };
                }
            }
        }
        Moment {
            shown: last.0,
            alpha: last.1,
            over: true,
            scroll: last.2,
        }
    }

    /// How long the sequence's opening black lasts (seconds): a scene that ends on black
    /// (the outro) starts it after that.
    pub fn lead_in(&self) -> f32 {
        match self.steps.first() {
            Some(Step::Black { vblanks }) => *vblanks as f32 / VBLANK_HZ,
            _ => 0.0,
        }
    }

    /// The PNG of frame `k` of `piece`.
    fn frame_path(&self, piece: &str, k: usize) -> PathBuf {
        self.dir.join(piece).join(format!("{k:02}.png"))
    }
}

/// A sequence under way (`App::cinema`): since when, and what follows it.
pub struct Playing<A> {
    pub seq: Sequence,
    pub t: f32,
    pub then: A,
}

/// Draws what a sequence shows over the whole window.
pub struct Layer {
    /// Black over the whole window.
    black: Overlay,
    /// White over the whole window (the outro's flashes).
    white: Overlay,
    /// The frame, at the moment's opacity over the black.
    overlay: Overlay,
    shown: Option<Shown>,
    /// A scroll's text over the frame, placed to the screen pixel (`Moment::scroll`).
    strip: Overlay,
    strip_on: bool,
    /// The strips loaded, by path.
    strips: HashMap<PathBuf, ll_render::assets::Image>,
}

/// How many rows at the scroll window's top and bottom fade the text in and out (retail
/// cuts it hard there).
const SCROLL_FADE: f32 = 4.0;

impl Layer {
    pub fn new(gpu: &Gpu, data: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Layer> {
        let mut black = Overlay::new(gpu, data, format)?;
        black.anchor = ll_render::ui::Anchor::Center;
        black.backdrop = Some(Backdrop {
            colour: [0, 0, 0],
            alpha: 1.0,
            solid: [1e5; 4],
            fade: [0.0; 4],
        });
        let mut dot = Canvas::new(1, 1);
        dot.put(0, 0, [0, 0, 0]);
        black.set_canvas(gpu, Some(&dot));
        let mut white = Overlay::new(gpu, data, format)?;
        white.anchor = ll_render::ui::Anchor::Center;
        white.backdrop = Some(Backdrop {
            colour: [255, 255, 255],
            alpha: 1.0,
            solid: [1e5; 4],
            fade: [0.0; 4],
        });
        let mut wdot = Canvas::new(1, 1);
        wdot.put(0, 0, [255, 255, 255]);
        white.set_canvas(gpu, Some(&wdot));
        let mut overlay = Overlay::new(gpu, data, format)?;
        // the largest whole scale that fits (`Overlay` shrinks a scale that doesn't)
        overlay.scale = Some(1000.0);
        overlay.anchor = ll_render::ui::Anchor::Center;
        let mut strip = Overlay::new(gpu, data, format)?;
        strip.anchor = ll_render::ui::Anchor::At(0, 0);
        Ok(Layer {
            black,
            white,
            overlay,
            shown: None,
            strip,
            strip_on: false,
            strips: HashMap::new(),
        })
    }

    /// Show moment `m` of `seq` on a window of `size`, loading its frame when it changed.
    pub fn update(&mut self, gpu: &Gpu, seq: &Sequence, m: &Moment, size: (u32, u32)) {
        self.update_frame(gpu, seq, m);
        self.update_strip(gpu, seq, m, size);
    }

    /// A scroll's strip at its offset: the window's rows of it (one more for the part row),
    /// faded at the window's edges, placed over the frame to the screen pixel.
    fn update_strip(&mut self, gpu: &Gpu, seq: &Sequence, m: &Moment, (w, h): (u32, u32)) {
        let (Some(at), Some((ox, oy, ow, _))) = (&m.scroll, self.overlay.rect(w, h, 1.0)) else {
            self.strip_on = false;
            return;
        };
        let path = seq.dir.join(&at.piece).join(&at.scroll.strip);
        if !self.strips.contains_key(&path) {
            match ll_render::assets::load_png(&path) {
                Ok(img) => {
                    self.strips.insert(path.clone(), img);
                }
                Err(e) => {
                    eprintln!("cinema: {e:#}");
                    self.strip_on = false;
                    return;
                }
            }
        }
        let img = &self.strips[&path];
        let [wx, wy, ww, wh] = at.scroll.window;
        let r0 = at.offset.floor();
        let frac = at.offset - r0;
        let rows = wh + 1;
        let mut c = Canvas::new(ww as u32, rows as u32);
        for i in 0..rows {
            let r = r0 as i64 + i as i64;
            if r < 0 || r >= img.h as i64 {
                continue;
            }
            // the row's middle in the window: faded near the edges, gone outside
            let mid = i as f32 - frac + 0.5;
            let k = (mid / SCROLL_FADE)
                .min((wh as f32 - mid) / SCROLL_FADE)
                .clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            for x in 0..ww {
                let p = ((r as usize * img.w as usize) + x) * 4;
                let px = &img.rgba[p..p + 4];
                if px[3] >= 128 {
                    c.put(x as i32, i as i32, [px[0], px[1], px[2]]);
                    c.set_alpha(x as i32, i as i32, (255.0 * k) as u8);
                }
            }
        }
        // the frame's scale (it fills its rect); the strip's rows from the window's top less
        // the part row
        let s = ow / crate::cinema::FRAME_W;
        self.strip.scale = Some(s);
        self.strip.anchor = ll_render::ui::Anchor::At(
            (ox + wx as f32 * s).round() as i32,
            (oy + (wy as f32 - frac) * s).round() as i32,
        );
        self.strip.set_canvas(gpu, Some(&c));
        self.strip_on = true;
    }

    /// The frame shown (or black), loading it when it changed.
    fn update_frame(&mut self, gpu: &Gpu, seq: &Sequence, m: &Moment) {
        self.overlay.opacity = m.alpha;
        let shown = &m.shown;
        if self.shown.as_ref() == Some(shown) {
            return;
        }
        let canvas = match shown {
            Shown::Black => None,
            Shown::Frame(..) | Shown::File(..) => {
                let path = match shown {
                    Shown::Frame(piece, k) => seq.frame_path(piece, *k),
                    Shown::File(piece, name) => seq.dir.join(piece).join(name),
                    Shown::Black => unreachable!(),
                };
                match frame_canvas(&path) {
                    Ok(c) => Some(c),
                    Err(e) => {
                        eprintln!("cinema: {e:#}");
                        None
                    }
                }
            }
        };
        let canvas = canvas.unwrap_or_else(|| {
            // black: one black pixel (the backdrop is black all round)
            let mut c = Canvas::new(1, 1);
            c.put(0, 0, [0, 0, 0]);
            c
        });
        self.overlay.set_canvas(gpu, Some(&canvas));
        self.shown = Some(shown.clone());
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.black.draw(gpu, view, w, h, 1.0);
        self.overlay.draw(gpu, view, w, h, 1.0);
        if self.strip_on {
            self.strip.draw(gpu, view, w, h, 1.0);
        }
    }

    /// White over the whole window at opacity `k` (the outro's flashes).
    pub fn draw_white(
        &mut self,
        gpu: &Gpu,
        view: &ll_render::wgpu::TextureView,
        w: u32,
        h: u32,
        k: f32,
    ) {
        self.white.opacity = k;
        self.white.draw(gpu, view, w, h, 1.0);
    }

    /// Black over the whole window at opacity `k` (the outro's fades).
    pub fn draw_black(
        &mut self,
        gpu: &Gpu,
        view: &ll_render::wgpu::TextureView,
        w: u32,
        h: u32,
        k: f32,
    ) {
        let o = self.black.opacity;
        self.black.opacity = k;
        self.black.draw(gpu, view, w, h, 1.0);
        self.black.opacity = o;
    }

    /// The last picture shown, at `k` of its opacity over what the frame already holds (the
    /// main menu coming in through it: `HANDOVER`).
    pub fn draw_fading(
        &mut self,
        gpu: &Gpu,
        view: &ll_render::wgpu::TextureView,
        w: u32,
        h: u32,
        k: f32,
    ) {
        let (black, picture) = (self.black.opacity, self.overlay.opacity);
        self.black.opacity = k;
        self.overlay.opacity = picture * k;
        self.black.draw(gpu, view, w, h, 1.0);
        self.overlay.draw(gpu, view, w, h, 1.0);
        if self.strip_on {
            self.strip.opacity = k;
            self.strip.draw(gpu, view, w, h, 1.0);
            self.strip.opacity = 1.0;
        }
        self.black.opacity = black;
        self.overlay.opacity = picture;
    }
}

/// A frame's PNG as an opaque canvas.
fn frame_canvas(path: &Path) -> Result<Canvas> {
    let img =
        ll_render::assets::load_png(path).with_context(|| format!("reading {}", path.display()))?;
    let mut c = Canvas::new(img.w, img.h);
    c.image(&img, 0, 0);
    for y in 0..c.h {
        for x in 0..c.w {
            c.set_alpha(x, y, 255);
        }
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(steps: Vec<Step>) -> Sequence {
        Sequence {
            steps,
            music: None,
            frames: [("a".to_string(), 4)].into_iter().collect(),
            scrolls: HashMap::new(),
            dir: PathBuf::new(),
        }
    }

    fn frame(k: usize) -> Shown {
        Shown::Frame("a".into(), k)
    }

    /// Black, then the animation forward at 50 vblanks a frame (1 s), then it stays on its
    /// last frame for good.
    #[test]
    fn forward_then_stay() {
        let s = seq(vec![
            Step::Black { vblanks: 150 },
            Step::Play {
                piece: "a".into(),
                per_frame: 50,
                back: false,
                hold: 0,
            },
            Step::Stay,
        ]);
        let at = |t: f32| {
            let m = s.at(t);
            (m.shown, m.over)
        };
        assert_eq!(at(0.0), (Shown::Black, false));
        assert_eq!(at(2.99), (Shown::Black, false));
        assert_eq!(at(3.0), (frame(0), false));
        assert_eq!(at(4.5), (frame(1), false));
        assert_eq!(at(6.99), (frame(3), false));
        assert_eq!(at(7.0), (frame(3), false), "stays");
        assert_eq!(at(1000.0), (frame(3), false));
    }

    /// Forward and back (Shadoworlds' `a`): 0 1 2 3 2 1 0, then held, then the next step;
    /// past the end the sequence is over on what showed last.
    #[test]
    fn there_and_back() {
        let s = seq(vec![
            Step::Play {
                piece: "a".into(),
                per_frame: 10,
                back: true,
                hold: 20,
            },
            Step::Show {
                piece: "a".into(),
                vblanks: 50,
                fade: 10,
            },
        ]);
        let at = |v: u32| s.at(v as f32 / VBLANK_HZ + 0.001).shown;
        let alpha = |v: u32| s.at(v as f32 / VBLANK_HZ + 0.001).alpha;
        let seen: Vec<Shown> = (0..7).map(|k| at(k * 10)).collect();
        assert_eq!(
            seen,
            [0, 1, 2, 3, 2, 1, 0].map(frame).to_vec(),
            "there and back"
        );
        assert_eq!(at(75), frame(0), "held");
        assert_eq!(at(90), frame(0), "the picture");
        assert!((alpha(95) - 0.5).abs() < 0.01, "fading in");
        assert_eq!(alpha(120), 1.0);
        assert!((alpha(155) - 0.5).abs() < 0.01, "fading out");
        let end = s.at(10.0);
        assert_eq!((end.shown, end.over), (frame(0), true), "over");
    }

    /// A scrolling stretch: its frames show the background, with the strip at each frame's
    /// offset at the frame's start and moving smoothly to the next frame's; past it, the
    /// frames again.
    #[test]
    fn a_scroll_moves_smoothly() {
        let mut s = seq(vec![Step::Play {
            piece: "a".into(),
            per_frame: 50,
            back: false,
            hold: 0,
        }]);
        s.scrolls.insert(
            "a".into(),
            vec![Scroll {
                first: 1,
                last: 2,
                background: 0,
                window: [0, 0, 8, 8],
                offsets: vec![0, 7, 14],
                strip: "s.png".into(),
                back: "b.png".into(),
            }],
        );
        let at = |t: f32| s.at(t);
        assert_eq!(at(0.5).shown, frame(0));
        assert!(at(0.5).scroll.is_none());
        let m = at(1.0);
        assert_eq!(
            m.shown,
            Shown::File("a".into(), "b.png".into()),
            "the background"
        );
        assert_eq!(m.scroll.as_ref().map(|a| a.offset), Some(0.0));
        assert_eq!(at(1.5).scroll.map(|a| a.offset), Some(3.5), "half way");
        assert_eq!(at(2.5).scroll.map(|a| a.offset), Some(10.5));
        let m = at(3.2);
        assert_eq!(m.shown, frame(3), "the frames again");
        assert!(m.scroll.is_none());
    }
}
