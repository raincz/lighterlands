//! The player panels: retail's per-member panel of the main screen, built from the bake's
//! art (`ui/panel.json` and `ui/panel/*.png`; ui.md has the retail rules this follows).
//!
//! The split:
//! - `Art` is the bake's description of one panel: its pictures, lit parts, button zones,
//!   overlays, colours, font, pointer images and layouts. Nothing here is Shadowlands' own;
//!   a game without `ui/panel.json` (Shadoworlds so far) has no `Art`, and no player
//!   panels (its member shows on its inventory sheet alone, `sheets.rs`).
//! - `Shown` is what one member's panel shows, read from the world (`Shown::of`).
//! - `PlayerPanel` composes one member's panel from `Art` and a `Shown`, and says which
//!   button a window pixel is on. It knows nothing of where it stands.
//! - `Art::origin` places panel slots on the window: retail's corners layout, the only one
//!   (retail's bottom row and its Esc toggle are gone, D-C12: each member's inventory sheet
//!   unfolds from its corner, `sheets.rs`), each origin anchored to the window edge it is
//!   nearest to.
//! - `Control` is one member's input state: the cursor mode its buttons turned on, and the
//!   hold of a button (the ring's repeat, the torch).
//! - `Panels` holds them for the members shown: one `Seat` each (the party's four; in wizard
//!   mode the wizard alone, or with `--companions` the four).
//!
//! Panel pixels are the retail screen's, one per `Canvas` pixel, shown at the player panel
//! scale (`Panels::scale`: screen pixels per retail pixel, the settings' Auto or a choice,
//! `settings.rs`), whatever the zoom.
//!
//! Retail's panel stands on the black of its screen; ours stands on the view. A cosmetic
//! touch of ours, not retail's: the panel's outer fill (`outer_fill`) lets the view show
//! through a little, and a soft backdrop of the same black fades out from the panel's sides
//! that face the view (`backdrop`). The composed colours stay retail's.

use crate::damage::{self, Badge, Badges};
use anyhow::Result;
use ll_render::Gpu;
use ll_render::assets::{Image, load_png};
use ll_render::ui::{Anchor, Backdrop, Canvas, Overlay, Sprites};
use ll_sim::World;
use ll_sim::items::HAND;
use ll_sim::panel::{Button, Mode, Portrait};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Window pixels between a panel and the window's edge, as the other panels keep: room for
/// the backdrop's fade to show into the map on the edge's side too (was 8 until 2026-12-15).
pub const MARGIN: i32 = 10;

/// The outer fill's alpha: the black around the picture, through which the view shows a
/// little (`outer_fill`).
pub const OUTER_ALPHA: u8 = 204;

/// The backdrop's fade beyond the panel's sides that face the view, in retail pixels (drawn
/// at screen resolution, this many times the panel scale wide).
pub const FADE: f32 = 4.0;

/// The implied part's pulse (`Control::implied`): its lit picture drawn whole over the
/// outline, as a selected part's, its brightness between `PULSE_LOW` and 1 by step /
/// `PULSE_STEPS`, once every `PULSE_PERIOD` seconds.
pub const PULSE_STEPS: u8 = 8;
pub const PULSE_LOW: f32 = 0.35;
pub const PULSE_PERIOD: f32 = 1.2;

/// The pulse's step at time `t` (seconds): a soft rise and fall.
pub fn pulse_step(t: f32) -> u8 {
    let phase = (t / PULSE_PERIOD).fract();
    let wave = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
    (wave * PULSE_STEPS as f32).round() as u8
}

/// The leader's ground (D-V18): the black of the panel's outer fill and its backdrop, and
/// of the inventory sheet's ground, turns this grey for the leader, fading in and out over
/// `GLOW_TIME` seconds (`Control::glow`). The alpha stays `OUTER_ALPHA`.
pub const LEADER_GROUND: [u8; 3] = [72, 72, 80];
pub const GLOW_TIME: f32 = 0.3;
/// The steps a panel recomposes at while its ground fades.
pub const GLOW_STEPS: u8 = 8;

/// The ground colour at fade `t` (0 retail's black `clear`, 1 the leader's grey).
pub fn ground(clear: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    [
        mix(clear[0], LEADER_GROUND[0]),
        mix(clear[1], LEADER_GROUND[1]),
        mix(clear[2], LEADER_GROUND[2]),
    ]
}

/// The part under the pointer: its lit picture in grey, drawn whole over the outline at
/// this brightness (`compose`).
pub const HOVER_MIX: f32 = 0.8;

/// How long a button is held before the hold acts: the torch toggles once, the ring turns
/// again (retail: 30 calls of the 50 Hz interrupt, `$A95A`, `$A81C`; party.md, Torches).
pub const HOLD: f32 = 0.6;

// ----------------------------------------------------------------------------------------
// The bake's description (`ui/panel.json`; importer.md)

#[derive(Deserialize)]
struct Spec {
    size: [i32; 2],
    palettes: Vec<u16>,
    images: HashMap<String, String>,
    parts: Vec<PartSpec>,
    buttons: Vec<ButtonSpec>,
    name: Strip,
    hand_icon: Rect,
    light_icon: Pt,
    hp_bar: Strip,
    damage_taken: Number,
    damage_dealt: Number,
    pointer: PointerSpec,
    colours: HashMap<String, HashMap<String, Vec<[u8; 3]>>>,
    font: FontSpec,
    layouts: Vec<LayoutSpec>,
}

#[derive(Deserialize)]
struct PartSpec {
    name: String,
    file: String,
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
struct ButtonSpec {
    zone: [i32; 4],
    part: String,
    highlight_bit: u8,
    action: String,
    after_attack_with_hand_item: Option<After>,
}

#[derive(Deserialize)]
struct After {
    #[serde(default)]
    highlight_bits: Vec<u8>,
}

#[derive(Deserialize, Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[derive(Deserialize, Clone, Copy)]
struct Pt {
    x: i32,
    y: i32,
}

/// A strip drawn in a colour of the palette's table (`name`, `hp_bar`).
#[derive(Deserialize)]
struct Strip {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    colour: String,
}

#[derive(Deserialize)]
struct Number {
    badge: Pt,
    text: NumberText,
    max: u32,
    zero_skip: i32,
}

#[derive(Deserialize)]
struct NumberText {
    x: i32,
    y: i32,
    colour: String,
}

#[derive(Deserialize)]
struct PointerSpec {
    hotspot: [u16; 2],
    idle: String,
    target: String,
}

#[derive(Deserialize)]
struct FontSpec {
    file: String,
    first: u32,
    count: u32,
    cell: [i32; 2],
    advance: i32,
}

#[derive(Deserialize)]
struct LayoutSpec {
    #[serde(default)]
    name: String,
    origins: Vec<[i32; 2]>,
}

/// The name of the bake's layout used: retail's corners (ui.md, Layouts).
const CORNERS: &str = "corners";

/// The bake's panel art and description, with its images read on first use.
pub struct Art {
    spec: Spec,
    dir: PathBuf,
    images: HashMap<String, Option<Image>>,
    /// The button of each zone (`spec.buttons`), None for an action this engine doesn't know.
    buttons: Vec<Option<Button>>,
    /// Each zone's part as a mask of panel pixels (its lit picture's opaque pixels): a click
    /// hits a part only on it (`button_at`).
    masks: Vec<Mask>,
    /// The outer fill's pixels per picture (`outer_mask`), found once: every member's
    /// figure has the same outline.
    outer: HashMap<Portrait, Vec<bool>>,
}

/// A part's shape on the panel: opaque pixels of its lit picture, placed.
#[derive(Default)]
struct Mask {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    on: Vec<bool>,
}

impl Mask {
    fn at(&self, x: i32, y: i32) -> bool {
        let (u, v) = (x - self.x, y - self.y);
        u >= 0 && v >= 0 && u < self.w && v < self.h && self.on[(v * self.w + u) as usize]
    }

    /// On the shape, or within `r` pixels of it.
    fn near(&self, x: i32, y: i32, r: i32) -> bool {
        (-r..=r).any(|dy| (-r..=r).any(|dx| self.at(x + dx, y + dy)))
    }
}

impl Art {
    /// The bake's panel, if it has one (Shadoworlds' isn't baked: ui.md, Shadoworlds).
    pub fn load(dir: &Path) -> Option<Art> {
        let text = std::fs::read_to_string(dir.join("ui/panel.json")).ok()?;
        let spec: Spec = match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ui/panel.json: {e}; the player panel is off");
                return None;
            }
        };
        let buttons = spec
            .buttons
            .iter()
            .map(|b| Button::from_action(&b.action))
            .collect();
        // the parts' shapes, from the first palette's lit pictures (every palette's are the
        // same shape)
        let p = spec.palettes.first().copied().unwrap_or(0);
        let masks = spec
            .buttons
            .iter()
            .map(|b| {
                let Some(q) = spec.parts.iter().find(|q| q.name == b.part) else {
                    return Mask::default();
                };
                let rel = q.file.replace("{m}", "0").replace("{p}", &p.to_string());
                let Ok(img) = load_png(&dir.join(rel)) else {
                    return Mask::default();
                };
                Mask {
                    x: q.x,
                    y: q.y,
                    w: img.w as i32,
                    h: img.h as i32,
                    on: img.rgba.chunks(4).map(|px| px[3] >= 128).collect(),
                }
            })
            .collect();
        Some(Art {
            spec,
            dir: dir.to_path_buf(),
            images: HashMap::new(),
            buttons,
            masks,
            outer: HashMap::new(),
        })
    }

    /// A panel's size in retail pixels.
    pub fn size(&self) -> (i32, i32) {
        (self.spec.size[0], self.spec.size[1])
    }

    /// The baked palette for the level's: itself if baked, else the first.
    fn palette(&self, level: u16) -> u16 {
        if self.spec.palettes.contains(&level) {
            level
        } else {
            self.spec.palettes.first().copied().unwrap_or(0)
        }
    }

    /// An image by path template (`{m}` member, `{p}` palette), read once.
    fn image(&mut self, template: &str, m: usize, p: u16) -> Option<&Image> {
        let rel = template
            .replace("{m}", &m.to_string())
            .replace("{p}", &p.to_string());
        let dir = &self.dir;
        self.images
            .entry(rel)
            .or_insert_with_key(|rel| load_png(&dir.join(rel)).ok())
            .as_ref()
    }

    /// A named image of `spec.images` (`body`, `face`, `light`, …).
    fn named(&mut self, name: &str, m: usize, p: u16) -> Option<&Image> {
        let t = self.spec.images.get(name)?.clone();
        self.image(&t, m, p)
    }

    /// Colour `name` of palette `p` (`member` takes art member `m`'s).
    fn colour(&self, name: &str, m: usize, p: u16) -> [u8; 3] {
        let list = self
            .spec
            .colours
            .get(&p.to_string())
            .and_then(|c| c.get(name));
        let k = if name == "member" { m } else { 0 };
        list.and_then(|l| l.get(k).or(l.first()))
            .copied()
            .unwrap_or([255, 255, 255])
    }

    /// The button whose part is under panel pixel (x, y): on the part's own pixels, or
    /// within a pixel of them inside its zone; None between the parts (a click there only
    /// makes the member the leader). Retail's zones are rectangles covering the whole
    /// panel, so any click on it pressed something (ui.md, Buttons; D-C23).
    pub fn button_at(&self, x: i32, y: i32) -> Option<Button> {
        let in_zone = |b: &ButtonSpec| {
            let [zx, zy, zw, zh] = b.zone;
            x >= zx && y >= zy && x < zx + zw && y < zy + zh
        };
        let k = (self.masks.iter().position(|m| m.at(x, y))).or_else(|| {
            (self.spec.buttons.iter().zip(&self.masks))
                .position(|(b, m)| in_zone(b) && m.near(x, y, 1))
        })?;
        self.buttons[k]
    }

    /// The highlight bits that light for cursor mode `mode` and the ring button held:
    /// the bit of the mode's button (put/throw: the take button's `after_attack` bits, both
    /// arms).
    fn lit_bits(&self, mode: Option<Mode>, ring: Option<Button>) -> u8 {
        let mut bits = 0u8;
        for (b, spec) in self.buttons.iter().zip(&self.spec.buttons) {
            let Some(b) = *b else { continue };
            if ring == Some(b) || mode.is_some_and(|m| m != Mode::PutThrow && m.button() == b) {
                bits |= 1 << spec.highlight_bit;
            }
            if mode == Some(Mode::PutThrow) && b == Button::Take {
                let after = spec.after_attack_with_hand_item.as_ref();
                for &k in after.map_or(&[][..], |a| &a.highlight_bits[..]) {
                    bits |= 1 << k;
                }
            }
        }
        bits
    }

    /// The pointer image (`target`: the gauntlet, a click here would act; else the sword) in
    /// palette `p`, and its hotspot in its pixels.
    pub fn pointer(&mut self, target: bool, level_palette: u16) -> Option<(&Image, (u16, u16))> {
        let p = self.palette(level_palette);
        let name = if target {
            self.spec.pointer.target.clone()
        } else {
            self.spec.pointer.idle.clone()
        };
        let [hx, hy] = self.spec.pointer.hotspot;
        self.named(&name, 0, p).map(|i| (i, (hx, hy)))
    }

    /// The layout used: the bake's corners (by name; else its last layout).
    fn layout(&self) -> Option<&LayoutSpec> {
        let l = &self.spec.layouts;
        l.iter().find(|l| l.name == CORNERS).or(l.last())
    }

    /// How many panel slots the layout has.
    pub fn slots(&self) -> usize {
        self.layout().map_or(0, |l| l.origins.len())
    }

    /// The panels' bounding box in the layout, in retail pixels (left, top, right, bottom).
    fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let (pw, ph) = self.size();
        let all = self.layout()?.origins.iter();
        let x0 = all.clone().map(|o| o[0]).min()?;
        let y0 = all.clone().map(|o| o[1]).min()?;
        let x1 = all.clone().map(|o| o[0] + pw).max()?;
        let y1 = all.map(|o| o[1] + ph).max()?;
        Some((x0, y0, x1, y1))
    }

    /// The bounding box's width and height in retail pixels (the Auto scale keeps it inside
    /// the window: `settings::auto_panel_scale`).
    pub fn span(&self) -> (u32, u32) {
        self.bounds().map_or((0, 0), |(x0, y0, x1, y1)| {
            ((x1 - x0) as u32, (y1 - y0) as u32)
        })
    }
}

// ----------------------------------------------------------------------------------------
// What a panel shows

/// Does panel picture `p` stand on an outer fill of black (the figures and the skull), made
/// translucent by `outer_fill`? The face and the away emblem are whole pictures: their black
/// is shading and the emblem's cape (drawn on a dithered ground), and stays.
/// Does picture `p` show the figure, whose parts are buttons? The face, the away emblem and
/// the skull hide it: a click there only makes the member the leader (D-C23).
pub(crate) fn shows_body(p: Portrait) -> bool {
    matches!(p, Portrait::Leader | Portrait::Figure)
}

fn has_outer_fill(p: Portrait) -> bool {
    matches!(p, Portrait::Skull | Portrait::Leader | Portrait::Figure)
}

/// What one member's panel shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    /// The art member: colour and face (0–3).
    pub art: usize,
    /// The name, 8 characters, centred and padded (ctrl `+$7C`).
    pub name: String,
    /// The picture (ui.md, What the panel shows: `World::portraits`).
    pub picture: Portrait,
    /// The cursor mode on (the leader's parts light for it) and the ring button held.
    pub mode: Option<Mode>,
    pub ring: Option<Button>,
    /// The implied mode and its pulse step (`Control::implied`): the leader's part pulses.
    pub implied: Option<(Mode, u8)>,
    /// The part under the pointer (`Control::hover`), on a living member's figure.
    pub hover: Option<Button>,
    /// The leader's ground, in steps of `GLOW_STEPS` (`Control::glow`).
    pub glow: u8,
    /// The member's number (1–4: its place in the party; keys 1–4 choose it), in a corner.
    pub number: u8,
    /// The flame: the member gives light, or its LIGHT spell is paused.
    pub light: bool,
    /// Its LIGHT spell is paused (D-C40): a pause sign over the flame.
    pub light_paused: bool,
    /// The hand item: the object (of the current level), and what its look depends on
    /// (its icon by the bake's rule, its frame), so a torch lit in the hand redraws.
    pub hand: Option<(usize, Option<usize>, u16)>,
    /// The damage numbers, taken and dealt, at their fade: the front end's flashes
    /// (`crate::damage`; `Panels::update` sets them, `of` leaves them out).
    pub taken: Option<Badge>,
    pub dealt: Option<Badge>,
    /// HP and max; the bar shows above 0.
    pub hp: (i32, i32),
    /// Out of the leader's sight or away: only the damage taken and the HP bar overlay.
    pub unavailable: bool,
}

impl Shown {
    /// Member `m`'s panel, drawn as art member `art`, showing `picture` (the world's
    /// `portraits`, retail's first match). The leader's parts light for `control`'s mode. A
    /// member out of the leader's sight or away gets only the unavailable overlays (the
    /// damage taken and the HP bar); so does a leader on another level (the wizard's view
    /// follows it; ui.md: an away leader keeps its figure).
    pub fn of(world: &World, m: usize, art: usize, picture: Portrait, control: &Control) -> Shown {
        let mb = &world.party[m];
        let away = mb.level != world.level.index;
        let leader = picture == Portrait::Leader;
        let unavailable = away || matches!(picture, Portrait::Away | Portrait::Face);
        let name: String = mb.sheet.name.to_uppercase().chars().take(8).collect();
        Shown {
            art,
            name: format!("{name:^8}"),
            picture,
            mode: control.mode.filter(|_| leader),
            ring: control.ring_held().filter(|_| leader),
            implied: control.implied.filter(|_| leader),
            hover: control
                .hover
                .filter(|_| matches!(picture, Portrait::Leader | Portrait::Figure)),
            glow: (control.glow.clamp(0.0, 1.0) * GLOW_STEPS as f32).round() as u8,
            number: (m + 1) as u8,
            light: world.gives_light(m) || world.light_paused(m),
            light_paused: world.light_paused(m),
            hand: (!away)
                .then(|| world.slot(m, HAND))
                .flatten()
                .map(|i| (i, world.item_icon(i, None), world.level.objects[i].frame)),
            taken: None,
            dealt: None,
            hp: (mb.sheet.hp, mb.sheet.max_hp),
            unavailable,
        }
    }
}

// ----------------------------------------------------------------------------------------
// One member's panel

/// One member's panel on the window: composed from the art, placed by the layout.
pub struct PlayerPanel {
    overlay: Overlay,
    /// What it shows now (composed only when it changes).
    shown: Option<Shown>,
    palette: u16,
    /// Where the flame is drawn (panel pixels: x, y, w, h), when it shows (its hover hint).
    light_rect: Option<[i32; 4]>,
}

impl PlayerPanel {
    pub fn new(gpu: &Gpu, dir: &Path, format: ll_render::wgpu::TextureFormat) -> Result<Self> {
        Ok(PlayerPanel {
            overlay: Overlay::new(gpu, dir, format)?,
            shown: None,
            palette: u16::MAX,
            light_rect: None,
        })
    }

    /// Show `s` with its top-left at window pixel `at`, `scale` screen pixels per retail
    /// pixel.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        art: &mut Art,
        sprites: &mut Sprites,
        world: &World,
        s: &Shown,
        at: (i32, i32),
        scale: u32,
        window: (u32, u32),
    ) {
        self.overlay.anchor = Anchor::At(at.0, at.1);
        self.overlay.scale = Some(scale as f32);
        let p = art.palette(world.data.levels[world.level.index].palette);
        let clear = art.colour("clear", s.art, p);
        let fill = ground(clear, s.glow as f32 / GLOW_STEPS as f32);
        if self.shown.as_ref() != Some(s) || self.palette != p {
            let mut c = compose(art, sprites, world, s, p);
            if has_outer_fill(s.picture) {
                let mut mask = outer_mask(art, sprites, world, s, p);
                keep_hand_item(&mut mask, art, sprites, world, s, (c.w, c.h));
                outer_fill(&mut c, &mask, clear, OUTER_ALPHA, fill);
            }
            self.overlay.set_canvas(gpu, Some(&c));
            self.shown = Some(s.clone());
            self.palette = p;
            // the flame, as `compose` draws it
            let at = art.spec.light_icon;
            let flame = s.light && !s.unavailable && s.picture != Portrait::Skull;
            self.light_rect = flame
                .then(|| art.named("light", s.art, p))
                .flatten()
                .map(|img| [at.x, at.y, img.w as i32, img.h as i32]);
        }
        let (ww, wh) = window;
        self.overlay.backdrop = self
            .overlay
            .rect(ww, wh, 1.0)
            .map(|r| backdrop(r, scale, window, fill));
    }

    pub fn hide(&mut self, gpu: &Gpu) {
        self.overlay.set_canvas(gpu, None);
        self.shown = None;
        self.light_rect = None;
    }

    /// Is window pixel `p` on the flame (the member gives light)?
    pub fn on_light(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        let (Some([x, y, lw, lh]), Some((px, py))) =
            (self.light_rect, self.overlay.point_at(p, w, h, 1.0))
        else {
            return false;
        };
        px >= x && py >= y && px < x + lw && py < y + lh
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.overlay.draw(gpu, view, w, h, 1.0);
    }

    /// Is window pixel `p` on the panel?
    pub fn contains(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.overlay.contains(p, w, h, 1.0)
    }

    /// The button under window pixel `p`, if it is on the panel and the panel shows the
    /// figure: on the face, the away emblem or the skull a click presses nothing (it only
    /// makes the member the leader: D-C23).
    pub fn button_at(&self, art: &Art, p: (f32, f32), (w, h): (u32, u32)) -> Option<Button> {
        let body = self.shown.as_ref().is_some_and(|s| shows_body(s.picture));
        let (x, y) = self.overlay.point_at(p, w, h, 1.0)?;
        art.button_at(x, y).filter(|_| body)
    }
}

/// Member `s`'s panel in palette `p`, in retail's drawing order (`$11FE8`: the picture, its
/// member colour baked in; the name strip; the overlays by state; the HP bar). The order
/// and every position mirror `tools/retail_cases/PANEL_compare.py`'s `compose`, which
/// matched the emulator pixel for pixel.
fn compose(art: &mut Art, sprites: &mut Sprites, world: &World, s: &Shown, p: u16) -> Canvas {
    let (w, h) = art.size();
    let mut c = Canvas::new(w as u32, h as u32);
    let m = s.art;
    let picture = match s.picture {
        Portrait::Skull => "dead",
        Portrait::Leader | Portrait::Figure => "body",
        Portrait::Away => "away",
        Portrait::Face => "face",
    };
    if let Some(img) = art.named(picture, m, p) {
        c.image(img, 0, 0);
    }
    if s.picture == Portrait::Leader {
        let bits = art.lit_bits(s.mode, s.ring);
        let lit: Vec<(String, i32, i32)> = art
            .spec
            .buttons
            .iter()
            .filter(|b| bits & (1 << b.highlight_bit) != 0)
            .filter_map(|b| art.spec.parts.iter().find(|q| q.name == b.part))
            .map(|q| (q.file.clone(), q.x, q.y))
            .collect();
        for (file, x, y) in lit {
            if let Some(img) = art.image(&file, m, p) {
                c.image(img, x, y);
            }
        }
        // the implied part (the context cursor's action): its lit picture whole over the
        // outline, as a selected part's, pulsing in brightness; not over a lit one
        if let Some((mode, step)) = s.implied {
            let k = PULSE_LOW + (1.0 - PULSE_LOW) * step as f32 / PULSE_STEPS as f32;
            let implied = art.lit_bits(Some(mode), None) & !bits;
            let parts: Vec<(String, i32, i32)> = art
                .spec
                .buttons
                .iter()
                .filter(|b| implied & (1 << b.highlight_bit) != 0)
                .filter_map(|b| art.spec.parts.iter().find(|q| q.name == b.part))
                .map(|q| (q.file.clone(), q.x, q.y))
                .collect();
            for (file, x, y) in parts {
                if let Some(img) = art.image(&file, m, p) {
                    c.image_dim(img, x, y, k);
                }
            }
        }
    }
    // the part under the pointer, in grey (not over one lit for the selected mode)
    if let Some(b) = s.hover
        && matches!(s.picture, Portrait::Leader | Portrait::Figure)
    {
        let lit = if s.picture == Portrait::Leader {
            art.lit_bits(s.mode, s.ring)
        } else {
            0
        };
        let part = (art.buttons.iter().zip(&art.spec.buttons))
            .find(|(k, spec)| **k == Some(b) && lit & (1 << spec.highlight_bit) == 0)
            .and_then(|(_, spec)| art.spec.parts.iter().find(|q| q.name == spec.part))
            .map(|q| (q.file.clone(), q.x, q.y));
        if let Some((file, x, y)) = part
            && let Some(img) = art.image(&file, m, p)
        {
            c.image_grey(img, x, y, HOVER_MIX);
        }
    }
    // the name strip: cleared, then the name in the member's colour
    let n = &art.spec.name;
    let clear = art.colour("clear", m, p);
    c.fill(n.x, n.y, n.w, n.h, clear);
    let ink = art.colour(&n.colour.clone(), m, p);
    let (nx, ny, nh) = (n.x, n.y, n.h);
    text(art, &mut c, &s.name, nx, ny, ink);
    // the member's number under the name's left end (keys 1–4; design.md, Playtest round
    // two)
    if s.number > 0 {
        text(art, &mut c, &s.number.to_string(), nx + 1, ny + nh + 1, ink);
    }
    if s.picture == Portrait::Skull {
        return c;
    }
    if !s.unavailable {
        if s.light {
            let at = art.spec.light_icon;
            if let Some(img) = art.named("light", m, p) {
                c.image(img, at.x, at.y);
                if s.light_paused {
                    pause_sign(&mut c, img, at.x, at.y);
                }
            }
        }
        if let Some((i, ..)) = s.hand {
            let r = art.spec.hand_icon;
            hand_icon(&mut c, sprites, world, i, r);
        }
    }
    if let Some(b) = s.taken {
        number(art, &mut c, true, b, p);
    }
    if let Some(b) = s.dealt.filter(|_| !s.unavailable) {
        number(art, &mut c, false, b, p);
    }
    let (hp, max) = s.hp;
    if hp > 0 {
        let b = &art.spec.hp_bar;
        let len = (b.w * hp.min(max) / max.max(1)).max(1);
        let ink = art.colour(&b.colour.clone(), m, p);
        c.fill(b.x, b.y, len, b.h, ink);
    }
    c
}

/// A pause sign beside the flame `img` drawn at (x, y) (a paused LIGHT, D-C40): two light
/// one-pixel bars just left of its bright pixels, as tall as they are less one; the flame
/// itself is too small to draw over.
fn pause_sign(c: &mut Canvas, img: &Image, x: i32, y: i32) {
    let (w, h) = (img.w as i32, img.h as i32);
    // the flame's own pixels: opaque and not dark (the image keeps dark ones round it)
    let drawn = |px: i32, py: i32| {
        let i = ((py * w + px) * 4) as usize;
        let p = &img.rgba[i..i + 4];
        p[3] >= 128 && p[..3].iter().map(|&v| v as u32).sum::<u32>() > 3 * 64
    };
    let cols: Vec<i32> = (0..w)
        .filter(|&px| (0..h).any(|py| drawn(px, py)))
        .collect();
    let rows: Vec<i32> = (0..h)
        .filter(|&py| (0..w).any(|px| drawn(px, py)))
        .collect();
    let (Some(&left), Some(&top), Some(&bottom)) = (cols.first(), rows.first(), rows.last()) else {
        return;
    };
    let bh = (bottom - top).max(3);
    for bx in [left - 4, left - 2] {
        c.fill(x + bx, y + top + 1, 1, bh, [238, 238, 238]);
    }
}

/// The outer fill of a composed panel takes `alpha`: the pixels of the background colour
/// `bg` joined to the panel's border through pixels of that colour, sideways (4-connected, so
/// a figure's outline, drawn with diagonal steps, keeps its inside apart). Everything else
/// (the figure's inside, outlines, ornaments, the name's letters, badges, the bar) stays
/// opaque, and the colours stay retail's.
/// The outer fill's pixels for `s`'s picture: the flood of the ground (`outer_flood`) on the
/// bare picture (no name, hand item, numbers or bar), joined with its flood on the picture
/// with every part lit (a lit part has the ground's black where the outline runs), so
/// nothing drawn over the ground walls a pocket off (the sword icon against the arm, a
/// closed letter of the name), and a lit part's black gets the fill. Found once per picture (the figure, the
/// skull: every member's has the same outline), and kept.
fn outer_mask(art: &mut Art, sprites: &mut Sprites, world: &World, s: &Shown, p: u16) -> Vec<bool> {
    // the leader's figure is the same picture as the others'
    let key = match s.picture {
        Portrait::Leader => Portrait::Figure,
        p => p,
    };
    if let Some(m) = art.outer.get(&key) {
        return m.clone();
    }
    let bare = Shown {
        art: s.art,
        name: String::new(),
        picture: s.picture,
        mode: None,
        ring: None,
        implied: None,
        hover: None,
        glow: 0,
        number: 0,
        light: false,
        light_paused: false,
        hand: None,
        taken: None,
        dealt: None,
        hp: (0, 0),
        unavailable: false,
    };
    let bg = art.colour("clear", s.art, p);
    let mut c = compose(art, sprites, world, &bare, p);
    let mut mask = outer_flood(&c, bg);
    // and with every part lit: a lit part's picture has the ground's black where the
    // outline runs, which a lit part shows and the fill must reach
    if matches!(s.picture, Portrait::Leader | Portrait::Figure) {
        let parts: Vec<(String, i32, i32)> = art
            .spec
            .parts
            .iter()
            .map(|q| (q.file.clone(), q.x, q.y))
            .collect();
        for (file, x, y) in parts {
            if let Some(img) = art.image(&file, s.art, p) {
                c.image(img, x, y);
            }
        }
        for (m, lit) in mask.iter_mut().zip(outer_flood(&c, bg)) {
            *m |= lit;
        }
    }
    art.outer.insert(key, mask.clone());
    mask
}

/// The pixels of `bg` joined to the canvas's border.
pub(crate) fn outer_flood(c: &Canvas, bg: [u8; 3]) -> Vec<bool> {
    let (w, h) = (c.w, c.h);
    let is_bg = |c: &Canvas, x: i32, y: i32| c.pixel(x, y) == [bg[0], bg[1], bg[2], 255];
    let mut seen = vec![false; (w * h) as usize];
    let mut stack: Vec<(i32, i32)> = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]))
        .collect();
    while let Some((x, y)) = stack.pop() {
        if x < 0 || y < 0 || x >= w || y >= h || seen[(y * w + x) as usize] || !is_bg(c, x, y) {
            continue;
        }
        seen[(y * w + x) as usize] = true;
        stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    seen
}

/// The outer fill (`mask`, `outer_mask`): of its pixels, those still showing the ground
/// `bg` get `fill` at `alpha`; whatever was drawn over them (the hand item, the name's
/// letters, the numbers, the bar) stays opaque.
pub(crate) fn outer_fill(c: &mut Canvas, mask: &[bool], bg: [u8; 3], alpha: u8, fill: [u8; 3]) {
    let w = c.w;
    for (k, _) in mask.iter().enumerate().filter(|(_, on)| **on) {
        let (x, y) = (k as i32 % w, k as i32 / w);
        if c.pixel(x, y) == [bg[0], bg[1], bg[2], 255] {
            c.put(x, y, fill);
            c.set_alpha(x, y, alpha);
        }
    }
}

/// The backdrop of a panel shown at window rect `(x, y, w, h)`, `scale` screen pixels per
/// retail pixel, in a window of `window` pixels: the outer fill's colour and alpha, fading
/// out
/// over `FADE` retail pixels from the sides facing the view, and over the `MARGIN` gap on the
/// sides by the window's edge, ending there: the fade shows into the map on every side (the
/// user, 2026-12-15; before, those sides reached the edge unfaded).
pub(crate) fn backdrop(
    (x, y, w, h): (f32, f32, f32, f32),
    scale: u32,
    (ww, wh): (u32, u32),
    colour: [u8; 3],
) -> Backdrop {
    let gaps = [x, y, ww as f32 - x - w, wh as f32 - y - h];
    let fade = FADE * scale as f32;
    let mut b = Backdrop {
        colour,
        alpha: OUTER_ALPHA as f32 / 255.0,
        solid: [0.0; 4],
        fade: [0.0; 4],
    };
    // a side by the window's edge fades over the margin, ending at the edge
    for (k, &g) in gaps.iter().enumerate() {
        b.fade[k] = if g <= MARGIN as f32 + 0.5 {
            g.max(0.0).min(fade)
        } else {
            fade
        };
    }
    b
}

/// `text` in the bake's small font at retail pixel (x, y), one colour, glyphs advancing
/// `advance` (drawn by OR: no background).
fn text(art: &mut Art, c: &mut Canvas, s: &str, x: i32, y: i32, ink: [u8; 3]) {
    let f = &art.spec.font;
    let (first, count, [cw, ch], adv) = (f.first, f.count, f.cell, f.advance);
    let file = f.file.clone();
    let Some(sheet) = art.image(&file, 0, 0) else {
        return;
    };
    for (k, ch_) in s.chars().enumerate() {
        let g = (ch_ as u32).wrapping_sub(first);
        if g >= count {
            continue;
        }
        let gx0 = g as i32 * cw;
        for gy in 0..ch {
            for gx in 0..cw {
                let (sx, sy) = (gx0 + gx, gy);
                if sx >= sheet.w as i32 || sy >= sheet.h as i32 {
                    continue;
                }
                let a = sheet.rgba[((sy * sheet.w as i32 + sx) * 4 + 3) as usize];
                if a > 127 {
                    let px = x + k as i32 * adv + gx;
                    c.put(px, y + gy, ink);
                }
            }
        }
    }
}

impl Art {
    /// A damage number on its badge, as a canvas the badge's size: the badge (`taken`: the
    /// damage-taken one, else the damage-dealt one) in level palette `level_palette`'s
    /// colours, the number capped, three digits, each leading zero dropped and the text
    /// moved right by `zero_skip` (`$F98A`), where the panel puts it relative to the badge.
    /// The player panel, the sheets and the view draw the same (`crate::damage`).
    pub fn badge(&mut self, taken: bool, v: u32, level_palette: u16) -> Option<Canvas> {
        let p = self.palette(level_palette);
        let spec = if taken {
            &self.spec.damage_taken
        } else {
            &self.spec.damage_dealt
        };
        let (bx, by) = (spec.badge.x, spec.badge.y);
        let (mut x, y, skip) = (spec.text.x - bx, spec.text.y - by, spec.zero_skip);
        let digits = format!("{:03}", v.min(spec.max));
        let colour = spec.text.colour.clone();
        let img = self.named(if taken { "badge_taken" } else { "badge_dealt" }, 0, p)?;
        let mut c = Canvas::new(img.w, img.h);
        c.image(img, 0, 0);
        let s = digits.trim_start_matches('0');
        x += skip * (digits.len() - s.len()) as i32;
        let ink = self.colour(&colour, 0, p);
        text(self, &mut c, s, x, y, ink);
        Some(c)
    }

    /// Where a badge goes on the panel (`badge`).
    fn badge_at(&self, taken: bool) -> (i32, i32) {
        let b = if taken {
            self.spec.damage_taken.badge
        } else {
            self.spec.damage_dealt.badge
        };
        (b.x, b.y)
    }
}

/// A damage badge (`Art::badge`) at its place on the panel, at its fade.
fn number(art: &mut Art, c: &mut Canvas, taken: bool, b: Badge, p: u16) {
    if let Some(badge) = art.badge(taken, b.amount, p) {
        let (x, y) = art.badge_at(taken);
        damage::blend(c, &badge, x, y, b.opacity());
    }
}

/// The hand item in its box: its inventory icon (in the inventory palette, D-V10), or, for
/// a type without icons, its world sprite fitted in.
/// Take the hand item's own pixels out of the outer fill's `mask` (the canvas `w` × `h`): the
/// mask is the bare picture's, and the hand box sits on its ground, so an item's black
/// pixels (the buckler is mostly black) would turn translucent with the ground's. The item
/// is drawn alone, as `compose` draws it, and every pixel it covers is kept.
fn keep_hand_item(
    mask: &mut [bool],
    art: &Art,
    sprites: &mut Sprites,
    world: &World,
    s: &Shown,
    (w, h): (i32, i32),
) {
    let Some((i, ..)) = s
        .hand
        .filter(|_| !s.unavailable && s.picture != Portrait::Skull)
    else {
        return;
    };
    let mut alone = Canvas::new(w as u32, h as u32);
    hand_icon(&mut alone, sprites, world, i, art.spec.hand_icon);
    for (k, on) in mask.iter_mut().enumerate() {
        if alone.pixel(k as i32 % w, k as i32 / w)[3] != 0 {
            *on = false;
        }
    }
}

fn hand_icon(c: &mut Canvas, sprites: &mut Sprites, world: &World, i: usize, r: Rect) {
    let Some(o) = world.level.objects.get(i) else {
        return;
    };
    if let Some(k) = world.item_icon(i, None)
        && let Some(img) = sprites.icon(&o.type_name, k)
    {
        c.image(img, r.x, r.y);
        return;
    }
    let Some(Some(st)) = world.data.sprites.get(&o.type_name) else {
        return;
    };
    // the palette its frames are baked in for this level (D-V24)
    let pal = st.palette(world.data.levels[world.level.index].palette as usize) as u16;
    let f = st.facing(o.facing as usize);
    let frame = if sprites
        .get(&o.type_name, f, o.frame as usize, pal)
        .is_some()
    {
        o.frame as usize
    } else {
        0
    };
    if let Some(img) = sprites.get(&o.type_name, f, frame, pal) {
        c.image_in(img, r.x, r.y, r.w, r.h);
    }
}

// ----------------------------------------------------------------------------------------
// Layout

impl Art {
    /// The top-left window pixel of panel slot `slot` (retail's corners: 0 top left, 1 top
    /// right, 2 bottom left, 3 bottom right), for a window of `size`. The retail screen is
    /// wider than the panels use; each origin keeps its distance to the edge of the panels'
    /// bounding box it is nearer to, horizontally and vertically, in retail pixels at `scale`
    /// screen pixels each, plus `MARGIN`: so the corners layout fills the window's corners
    /// (deviations.md D-V11).
    pub fn origin(&self, slot: usize, (w, h): (u32, u32), scale: u32) -> Option<(i32, i32)> {
        let [ox, oy] = *self.layout()?.origins.get(slot)?;
        let (pw, ph) = self.size();
        let (x0, y0, x1, y1) = self.bounds()?;
        let s = scale as i32;
        let x = if 2 * ox + pw < x0 + x1 {
            MARGIN + (ox - x0) * s
        } else {
            w as i32 - MARGIN - (x1 - ox) * s
        };
        let y = if 2 * oy + ph < y0 + y1 {
            MARGIN + (oy - y0) * s
        } else {
            h as i32 - MARGIN - (y1 - oy) * s
        };
        Some((x, y))
    }

    /// Panel slot `slot`'s rect on the window: left, top, width, height in window pixels.
    pub fn slot_rect(&self, slot: usize, size: (u32, u32), scale: u32) -> Option<Rect4> {
        let (x, y) = self.origin(slot, size, scale)?;
        let (pw, ph) = self.size();
        let s = scale as i32;
        Some((x, y, pw * s, ph * s))
    }
}

/// A rect on the window: left, top, width, height in window pixels.
pub type Rect4 = (i32, i32, i32, i32);

// ----------------------------------------------------------------------------------------
// Input

/// A button held down: since when, when it last acted, whether its hold has acted.
#[derive(Clone, Copy, Debug)]
struct Hold {
    button: Button,
    member: usize,
    since: f32,
    last: f32,
    fired: bool,
    /// A press of the lit part: its release deselects (`Control::press`).
    deselect: bool,
}

/// Does mode `mode` light button `b`'s part (put/throw: both arms)?
fn lights(mode: Mode, b: Button) -> bool {
    mode.button() == b || (mode == Mode::PutThrow && b == Button::AttackUse)
}

/// One member's panel input: the cursor mode its buttons turned on (party.md, cursor modes),
/// and the button held.
#[derive(Clone, Debug, Default)]
pub struct Control {
    pub mode: Option<Mode>,
    hold: Option<Hold>,
    /// The mode a plain click would act in now (ACTION CONTEXT AWARENESS: the context
    /// cursor's action for what is under the pointer), and the pulse's step
    /// (0..=`PULSE_STEPS`): its part pulses on the leader's figure. Set every frame by the
    /// game (`App::implied_mode`).
    pub implied: Option<(Mode, u8)>,
    /// The part under the pointer (`App::update`): drawn in grey, steady, so the click's
    /// target shows (D-C23).
    pub hover: Option<Button>,
    /// The leader's ground, 0–1 (`ground`): the App eases it toward 1 for the leader and
    /// 0 for the others every frame (D-V18).
    pub glow: f32,
}

impl Control {
    /// Member `m`'s button `b` goes down at time `now` (seconds): the sim's press
    /// (`World::panel_press`), which wakes the member, cancels its pending action and acts.
    /// A press of the part already lit for the mode (put/throw: either arm) instead
    /// deselects it, when the button comes up without its hold having acted (the left arm's
    /// held torch): back to no mode, nothing cancelled (ours: retail presses again, D-C23).
    pub fn press(&mut self, world: &mut World, m: usize, b: Button, now: f32) {
        self.press_as(world, m, b, now, false);
    }

    /// `press` for Shadoworlds' figure (`strip.rs`), which has no alternatives in the
    /// attack/use mode: its take button never turns put/throw on and its head never eats or
    /// drinks (both branches dead behind a `bra`, `$C010`, `$C098`), so the sim's press acts
    /// as with no mode on.
    pub fn press_plain(&mut self, world: &mut World, m: usize, b: Button, now: f32) {
        self.press_as(world, m, b, now, true);
    }

    fn press_as(&mut self, world: &mut World, m: usize, b: Button, now: f32, plain: bool) {
        let again = self.mode.is_some_and(|md| lights(md, b));
        if !again {
            let mode = if plain { None } else { self.mode };
            self.mode = world.panel_press(m, b, mode);
        }
        self.hold = Some(Hold {
            button: b,
            member: m,
            since: now,
            last: now,
            fired: false,
            deselect: again,
        });
    }

    /// The mouse button is up: a second press of the lit part deselects it.
    pub fn release(&mut self) {
        if let Some(h) = self.hold.take()
            && h.deselect
            && !h.fired
        {
            self.mode = None;
        }
    }

    /// Every frame: a held ring button turns the ring again each `HOLD` (`$A81C`); the
    /// attack/use button held `HOLD` with a torch in hand lights it or puts it out, once a
    /// hold (`$A88E`, latch `$A958`); with none there it may douse the member's own lights
    /// (`World::light_button`, D-C40). Shadoworlds' head held `HOLD` switches the member's
    /// head lamp, once a hold (`sw_lamp_hold_button` `$C0CC`: 30 interrupt calls, the
    /// torch's hold; `World::lamp_button`).
    pub fn tick(&mut self, world: &mut World, now: f32) {
        let Some(h) = self.hold.as_mut() else {
            return;
        };
        if h.button.is_ring() && now - h.last >= HOLD {
            h.last = now;
            let (b, m) = (h.button, h.member);
            self.mode = world.panel_press(m, b, self.mode);
        } else if h.button == Button::AttackUse && !h.fired && now - h.since >= HOLD {
            h.fired = true;
            world.light_button(h.member);
        } else if h.button == Button::Head && !h.fired && now - h.since >= HOLD {
            h.fired = true;
            world.lamp_button(h.member);
        }
    }

    /// The ring button held (lit while held).
    pub fn ring_held(&self) -> Option<Button> {
        self.hold.map(|h| h.button).filter(|b| b.is_ring())
    }

    /// After a world click that gave an order in the mode: put/throw and examine drop back
    /// to no mode (`Mode::stays`).
    pub fn acted(&mut self) {
        if self.mode.is_some_and(|m| !m.stays()) {
            self.mode = None;
        }
    }
}

// ----------------------------------------------------------------------------------------
// The panels on the window

/// A member with a panel: who, drawn as which art member, in which corner slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub member: usize,
    pub art: usize,
    pub slot: usize,
}

impl Seat {
    /// The seats for the world's party: member k in corner slot k (up to `slots`), drawn as
    /// the art member of its look (`World::member_look`: the quick-start template its sheet
    /// was made from; the wizard's is the WARRIOR's, green), as its sprite is.
    pub fn for_party(world: &World, slots: usize) -> Vec<Seat> {
        (0..world.party.len().min(slots))
            .map(|m| Seat {
                member: m,
                art: world.member_look(m),
                slot: m,
            })
            .collect()
    }
}

/// The player panels: the art, the scale and one panel per seat.
pub struct Panels {
    pub art: Art,
    /// Screen pixels per retail pixel (the settings' player panel scale, `settings.rs`).
    pub scale: u32,
    sprites: Sprites,
    panels: Vec<(Seat, PlayerPanel)>,
    dir: PathBuf,
    format: ll_render::wgpu::TextureFormat,
}

impl Panels {
    /// The panels for `seats`, if the bake has the art (else None: no player panels).
    pub fn new(
        gpu: &Gpu,
        dir: &Path,
        format: ll_render::wgpu::TextureFormat,
        seats: &[Seat],
    ) -> Result<Option<Panels>> {
        let Some(art) = Art::load(dir) else {
            return Ok(None);
        };
        let mut p = Panels {
            art,
            scale: 2,
            sprites: Sprites::new(dir),
            panels: Vec::new(),
            dir: dir.to_path_buf(),
            format,
        };
        let n = p.art.slots();
        let seats: Vec<Seat> = seats.iter().copied().filter(|s| s.slot < n).collect();
        p.set_seats(gpu, &seats)?;
        Ok(Some(p))
    }

    /// Seat these members (a member who joined gets a panel).
    pub fn set_seats(&mut self, gpu: &Gpu, seats: &[Seat]) -> Result<()> {
        if self
            .panels
            .iter()
            .map(|(s, _)| *s)
            .eq(seats.iter().copied())
        {
            return Ok(());
        }
        self.panels.clear();
        for &s in seats {
            let panel = PlayerPanel::new(gpu, &self.dir, self.format)?;
            self.panels.push((s, panel));
        }
        Ok(())
    }

    /// The seats.
    pub fn seats(&self) -> impl Iterator<Item = Seat> + '_ {
        self.panels.iter().map(|(s, _)| *s)
    }

    /// Member `m`'s panel rect on a window of `size` (None: no seat).
    pub fn rect_of(&self, m: usize, size: (u32, u32)) -> Option<Rect4> {
        let seat = self.seats().find(|s| s.member == m)?;
        self.art.slot_rect(seat.slot, size, self.scale)
    }

    /// Compose the panels for this frame, each member's picture the world's
    /// (`World::portraits`; the leader's parts light for its control's mode), its damage
    /// numbers `damage[m]` (`crate::damage`); `flipped(m)`: member `m`'s corner shows its
    /// inventory sheet instead (`sheets.rs`), so its panel is neither drawn nor hit.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        controls: &[Control],
        damage: &[Badges],
        size: (u32, u32),
        flipped: &dyn Fn(usize) -> bool,
    ) {
        let pictures = world.portraits();
        for (seat, panel) in &mut self.panels {
            let at = self.art.origin(seat.slot, size, self.scale);
            let (Some(at), Some(c)) = (at, controls.get(seat.member)) else {
                panel.hide(gpu);
                continue;
            };
            if seat.member >= world.party.len() || flipped(seat.member) {
                panel.hide(gpu);
                continue;
            }
            let d = damage.get(seat.member).copied().unwrap_or_default();
            let s = Shown {
                taken: d.taken,
                dealt: d.dealt,
                ..Shown::of(world, seat.member, seat.art, pictures[seat.member], c)
            };
            let sc = self.scale;
            let art = &mut self.art;
            panel.update(gpu, art, &mut self.sprites, world, &s, at, sc, size);
        }
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        for (_, p) in &self.panels {
            p.draw(gpu, view, w, h);
        }
    }

    /// Is window pixel `p` on a panel?
    pub fn covers(&self, p: (f32, f32), size: (u32, u32)) -> bool {
        self.panels.iter().any(|(_, q)| q.contains(p, size))
    }

    /// The member whose panel window pixel `p` is on, and the button there.
    pub fn hit(&self, p: (f32, f32), size: (u32, u32)) -> Option<(usize, Option<Button>)> {
        self.panels
            .iter()
            .find(|(_, q)| q.contains(p, size))
            .map(|(s, q)| (s.member, q.button_at(&self.art, p, size)))
    }

    /// The member whose panel's flame is under window pixel `p`.
    pub fn light_at(&self, p: (f32, f32), size: (u32, u32)) -> Option<usize> {
        self.panels
            .iter()
            .find(|(_, q)| q.on_light(p, size))
            .map(|(s, _)| s.member)
    }

    /// Is corner slot `slot` taken by a seat?
    pub fn slot_taken(&self, slot: usize) -> bool {
        self.seats().any(|s| s.slot == slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;
    use serde_json::json;

    fn art() -> Option<Art> {
        Art::load(&common::bake("shadowlands")?)
    }

    /// The party game's panels: members 0–3 in the corners, drawn as their templates' art
    /// members (found by given name), their names centred to 8 characters; the dead one's
    /// picture is the skull.
    #[test]
    fn the_party_panels() {
        let Some(dir) = common::bake("shadowlands") else {
            return;
        };
        let mut w = World::new_game(ll_render::load_data(&dir).unwrap()).unwrap();
        let seats = Seat::for_party(&w, 4);
        let arts: Vec<_> = seats.iter().map(|s| (s.member, s.art, s.slot)).collect();
        assert_eq!(arts, [(0, 0, 0), (1, 1, 1), (2, 2, 2), (3, 3, 3)]);
        let shown = |w: &World, m: usize| Shown::of(w, m, m, w.portraits()[m], &Control::default());
        let names: Vec<_> = (0..4).map(|m| shown(&w, m).name).collect();
        assert_eq!(names, [" HELVER ", " NANOCK ", "KORVASH ", " RATHOR "]);
        assert_eq!(shown(&w, 0).picture, Portrait::Leader);
        assert_eq!(shown(&w, 1).picture, Portrait::Figure);
        w.damage_member(2, 10_000);
        for _ in 0..20 {
            w.step();
        }
        assert_eq!(shown(&w, 2).picture, Portrait::Skull);
    }

    /// ui.md, Layouts: the corners layout puts the panels in the window's corners;
    /// distances in retail pixels at the player panel scale (D-V11).
    #[test]
    fn corners_on_the_window() {
        let Some(a) = art() else { return };
        assert_eq!(a.span(), (304, 184));
        assert_eq!(a.slots(), 4);
        let o = |s, size| a.origin(s, size, 2).unwrap();
        let size = (1280, 800);
        let m = MARGIN;
        assert_eq!(o(0, size), (m, m));
        assert_eq!(o(1, size), (1280 - m - 96, m));
        assert_eq!(o(2, size), (m, 800 - m - 120));
        assert_eq!(o(3, size), (1280 - m - 96, 800 - m - 120));
        // scale 3 (Auto at 1280×720): 144×180 panels
        assert_eq!(
            a.slot_rect(3, (1280, 720), 3),
            Some((1280 - m - 144, 720 - m - 180, 144, 180))
        );
        assert_eq!(a.origin(4, size, 2), None, "four slots");
    }

    /// The buttons on the figure, hit by their parts' shapes (D-C23; retail's zones, ui.md,
    /// Buttons, cover the whole panel), and the parts each mode lights; put/throw lights
    /// both arms.
    #[test]
    fn buttons_and_lit_parts() {
        let Some(a) = art() else { return };
        let at = |x, y| a.button_at(x, y);
        // on each part's own pixels (D-C23: only the parts are hit, not retail's whole-panel
        // zones)
        assert_eq!(at(21, 9), Some(Button::Head));
        assert_eq!(
            at(5, 15),
            Some(Button::RingForward),
            "the arrow, not the arm"
        );
        assert_eq!(at(5, 43), Some(Button::RingBack));
        assert_eq!(at(15, 19), Some(Button::AttackUse));
        assert_eq!(at(25, 21), Some(Button::Take));
        assert_eq!(at(18, 36), Some(Button::Formation));
        assert_eq!(at(27, 40), Some(Button::Walk));
        // a pixel beside a part still hits it; farther, between the parts, nothing
        assert_eq!(at(17, 41), Some(Button::Formation), "a pixel off the leg");
        assert_eq!(at(10, 50), None, "beside the leg");
        assert_eq!(at(40, 5), None, "beside the head");
        assert_eq!(at(48, 30), None, "outside");
        assert_eq!(a.lit_bits(Some(Mode::Walk), None), 1 << 6);
        assert_eq!(a.lit_bits(Some(Mode::Examine), None), 1 << 0);
        assert_eq!(a.lit_bits(Some(Mode::PutThrow), None), (1 << 3) | (1 << 4));
        assert_eq!(a.lit_bits(None, Some(Button::RingBack)), 1 << 1);
        assert_eq!(a.lit_bits(None, None), 0);
    }

    /// ui.md, Overlays: the damage numbers on their badges, leading zeros dropped; none
    /// while out of sight for the dealt one; the HP bar's length.
    #[test]
    fn numbers_and_bar() {
        let (Some(mut a), Some(w)) = (art(), common::wizard_in("....\n....", 0.5, 0.5)) else {
            return;
        };
        let mut sprites = Sprites::new(&a.dir.clone());
        let mut s = Shown::of(&w, 0, 1, Portrait::Leader, &Control::default());
        s.taken = Some(Badge::solid(123));
        s.dealt = Some(Badge::solid(45));
        s.hp = (10, 20);
        let p = a.palette(0);
        let num = a.colour("number", 1, p);
        let c = compose(&mut a, &mut sprites, &w, &s, p);
        let inked = |x0: i32, x1: i32, y0: i32| {
            (x0..x1)
                .flat_map(|x| (y0..y0 + 6).map(move |y| (x, y)))
                .filter(|&(x, y)| c.pixel(x, y)[..3] == num)
                .count()
        };
        assert!(inked(16, 34, 5) > 0, "123 at (16, 5)");
        assert!(inked(3, 6, 23) == 0, "45 skips a zero: starts at x 6");
        assert!(inked(6, 18, 23) > 0, "45 at (6, 23)");
        let member = a.colour("member", 1, p);
        assert_eq!(c.pixel(14, 56)[..3], member);
        assert_eq!(c.pixel(14 + 15, 56)[..3], member, "16 of 32");
        assert_ne!(c.pixel(14 + 16, 56)[..3], member);
    }

    /// D-C23: pressing the lit part again deselects it on release; a press of another part
    /// switches; the left arm held long enough for its torch keeps the mode; put/throw goes
    /// with either arm.
    #[test]
    fn a_second_press_deselects() {
        let Some(mut w) = common::wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let mut c = Control::default();
        let tap = |c: &mut Control, w: &mut World, b, t: f32| {
            c.press(w, 0, b, t);
            c.release();
        };
        tap(&mut c, &mut w, Button::Take, 0.0);
        assert_eq!(c.mode, Some(Mode::Take));
        c.press(&mut w, 0, Button::Take, 1.0);
        assert_eq!(c.mode, Some(Mode::Take), "still on while down");
        c.release();
        assert_eq!(c.mode, None, "deselected");
        tap(&mut c, &mut w, Button::Walk, 2.0);
        tap(&mut c, &mut w, Button::Head, 3.0);
        assert_eq!(c.mode, Some(Mode::Examine), "another part switches");
        // the left arm held past its torch hold keeps the mode
        tap(&mut c, &mut w, Button::AttackUse, 4.0);
        c.press(&mut w, 0, Button::AttackUse, 5.0);
        c.tick(&mut w, 5.7);
        c.release();
        assert_eq!(c.mode, Some(Mode::AttackUse), "a hold, not a deselect");
        // put/throw (the right arm in the attack/use mode with a hand item): either arm
        common::give(&mut w, 0, "tsword", HAND, json!({}));
        tap(&mut c, &mut w, Button::Take, 6.0);
        assert_eq!(c.mode, Some(Mode::PutThrow));
        tap(&mut c, &mut w, Button::AttackUse, 7.0);
        assert_eq!(c.mode, None);
    }

    /// D-C23: the part under the pointer shows in grey on a living member's figure, not
    /// over a part lit for the mode.
    #[test]
    fn the_hovered_part_greys() {
        let (Some(mut a), Some(w)) = (art(), common::wizard_in("....\n....", 0.5, 0.5)) else {
            return;
        };
        let mut sprites = Sprites::new(&a.dir.clone());
        let p = a.palette(0);
        let diff = |x: &Canvas, y: &Canvas| {
            (0..x.w)
                .flat_map(|i| (0..x.h).map(move |j| (i, j)))
                .filter(|&(i, j)| x.pixel(i, j) != y.pixel(i, j))
                .count()
        };
        for pic in [Portrait::Leader, Portrait::Figure] {
            let mut ctl = Control::default();
            let plain = compose(&mut a, &mut sprites, &w, &Shown::of(&w, 0, 1, pic, &ctl), p);
            ctl.hover = Some(Button::Walk);
            let hov = compose(&mut a, &mut sprites, &w, &Shown::of(&w, 0, 1, pic, &ctl), p);
            assert!(diff(&plain, &hov) > 0, "{pic:?}: the leg greys");
        }
        let mut ctl = Control {
            mode: Some(Mode::Walk),
            ..Control::default()
        };
        let lit = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        ctl.hover = Some(Button::Walk);
        let both = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        assert_eq!(diff(&lit, &both), 0, "the lit leg stays lit");
        ctl.hover = Some(Button::Walk);
        let s = Shown::of(&w, 0, 1, Portrait::Skull, &ctl);
        assert_eq!(s.hover, None, "not on the skull");
    }

    /// D-C23, D-V18: only the figure's parts are buttons (the face, the away emblem and the
    /// skull hide them); the leader's ground runs from retail's black to its grey.
    #[test]
    fn hidden_bodies_and_the_leader_ground() {
        assert!(shows_body(Portrait::Leader) && shows_body(Portrait::Figure));
        for p in [Portrait::Face, Portrait::Away, Portrait::Skull] {
            assert!(!shows_body(p), "{p:?}");
        }
        assert_eq!(ground([0, 0, 0], 0.0), [0, 0, 0]);
        assert_eq!(ground([0, 0, 0], 1.0), LEADER_GROUND);
        assert_eq!(ground([0, 0, 0], 2.0), LEADER_GROUND, "clamped");
        let half = ground([0, 0, 0], 0.5);
        assert!(half[0] > 0 && half[0] < LEADER_GROUND[0]);
    }

    /// The implied part (ACTION CONTEXT AWARENESS): the mode's lit part drawn whole over the
    /// figure, its brightness pulsing, dim at its low and the lit picture itself at its high; only on the
    /// leader's figure, and never over a part lit by the selected mode.
    #[test]
    fn the_implied_part_pulses() {
        let (Some(mut a), Some(w)) = (art(), common::wizard_in("....\n....", 0.5, 0.5)) else {
            return;
        };
        let mut sprites = Sprites::new(&a.dir.clone());
        let p = a.palette(0);
        let mut ctl = Control::default();
        let plain = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        ctl.mode = Some(Mode::Take);
        let lit = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        ctl.mode = None;
        let differ = |x: &Canvas, y: &Canvas| {
            (0..x.w)
                .flat_map(|i| (0..x.h).map(move |j| (i, j)))
                .filter(|&(i, j)| x.pixel(i, j) != y.pixel(i, j))
                .count()
        };
        let lit_px = differ(&plain, &lit);
        assert!(lit_px > 0, "the right arm lights");
        ctl.implied = Some((Mode::Take, PULSE_STEPS));
        let high = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        assert_eq!(
            differ(&high, &lit),
            0,
            "at the pulse's top it is the lit part"
        );
        ctl.implied = Some((Mode::Take, 0));
        let low = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Leader, &ctl),
            p,
        );
        assert!(
            differ(&low, &plain) > 0 && differ(&low, &lit) > 0,
            "faint at the bottom"
        );
        // not on a member's plain figure
        let fig = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Figure, &ctl),
            p,
        );
        let fig_plain = compose(
            &mut a,
            &mut sprites,
            &w,
            &Shown::of(&w, 0, 1, Portrait::Figure, &Control::default()),
            p,
        );
        assert_eq!(differ(&fig, &fig_plain), 0);
        // the pulse goes from 0 up to the top and back within its period
        let steps: Vec<u8> = (0..12)
            .map(|k| pulse_step(k as f32 * PULSE_PERIOD / 12.0))
            .collect();
        assert_eq!(steps[0], 0);
        assert_eq!(*steps.iter().max().unwrap(), PULSE_STEPS);
    }

    /// The outer fill: the black joined to the border turns translucent, the figure's inside
    /// (closed off by its outline), the outline and the name's letters stay opaque, and every
    /// colour stays retail's; the face is a whole picture and keeps its black.
    #[test]
    fn outer_fill_only() {
        let (Some(mut a), Some(w)) = (art(), common::wizard_in("....\n....", 0.5, 0.5)) else {
            return;
        };
        let mut sprites = Sprites::new(&a.dir.clone());
        let mut s = Shown::of(&w, 0, 1, Portrait::Figure, &Control::default());
        s.hand = None;
        let p = a.palette(0);
        let bg = a.colour("clear", 1, p);
        let retail = compose(&mut a, &mut sprites, &w, &s, p);
        let mut c = compose(&mut a, &mut sprites, &w, &s, p);
        let mask = outer_mask(&mut a, &mut sprites, &w, &s, p);
        outer_fill(&mut c, &mask, bg, OUTER_ALPHA, bg);
        for (x, y) in (0..c.w).flat_map(|x| (0..c.h).map(move |y| (x, y))) {
            assert_eq!(c.pixel(x, y)[..3], retail.pixel(x, y)[..3], "colours kept");
            if c.pixel(x, y)[3] != 255 {
                assert_eq!(c.pixel(x, y)[..3], bg, "only the black");
            }
        }
        assert_eq!(c.pixel(0, 59), [0, 0, 0, OUTER_ALPHA], "the outer fill");
        assert_eq!(c.pixel(47, 30), [0, 0, 0, OUTER_ALPHA]);
        assert_eq!(c.pixel(24, 25), [0, 0, 0, 255], "inside the figure");
        let ink = a.colour("member", 1, p);
        let letter = (0..48)
            .find(|&x| c.pixel(x, 2)[..3] == ink)
            .expect("the name");
        assert_eq!(c.pixel(letter, 2)[3], 255);
        assert!(has_outer_fill(Portrait::Skull) && has_outer_fill(Portrait::Leader));
        assert!(!has_outer_fill(Portrait::Face) && !has_outer_fill(Portrait::Away));

        // the mask is the bare picture's: a sword in the hand and the name's closed letters
        // (WIZARD's A, R, D) wall off pockets a flood of the finished panel can't reach,
        // which the mask still fills; what was drawn over the ground stays opaque
        let mut w = w;
        common::give(&mut w, 0, "tsword", HAND, json!({}));
        let s = Shown::of(&w, 0, 1, Portrait::Leader, &Control::default());
        assert!(s.hand.is_some());
        let drawn = compose(&mut a, &mut sprites, &w, &s, p);
        let live = outer_flood(&drawn, bg);
        let mask = outer_mask(&mut a, &mut sprites, &w, &s, p);
        let mut c = compose(&mut a, &mut sprites, &w, &s, p);
        outer_fill(&mut c, &mask, bg, OUTER_ALPHA, [9, 9, 9]);
        let pockets = (0..c.w * c.h)
            .filter(|&k| mask[k as usize] && !live[k as usize])
            .filter(|&k| drawn.pixel(k % c.w, k / c.w) == [bg[0], bg[1], bg[2], 255])
            .count();
        assert!(pockets > 0, "pockets the live flood missed");
        for k in 0..c.w * c.h {
            let (x, y) = (k % c.w, k / c.w);
            let was = drawn.pixel(x, y);
            if mask[k as usize] && was == [bg[0], bg[1], bg[2], 255] {
                assert_eq!(c.pixel(x, y), [9, 9, 9, OUTER_ALPHA], "{x},{y} filled");
            } else {
                assert_eq!(c.pixel(x, y), was, "{x},{y} kept");
            }
        }
    }

    /// The hand item keeps its own black on the ground's translucent fill (the user,
    /// 2026-12-21: the buckler, mostly black, showed the view through): for every shield
    /// picture, each pixel the item draws stays as drawn, opaque.
    #[test]
    fn the_hand_item_keeps_its_black() {
        let (Some(mut a), Some(mut w)) = (art(), common::wizard_in("....\n....", 0.5, 0.5)) else {
            return;
        };
        let mut sprites = Sprites::new(&a.dir.clone());
        let p = a.palette(0);
        let bg = a.colour("clear", 1, p);
        let frames: Vec<u16> = (w.item_variants("shield").iter())
            .filter_map(|v| match v.variant {
                ll_sim::spawn::Variant::Frame(f) => Some(f),
                _ => None,
            })
            .collect();
        assert!(frames.len() > 1, "{frames:?}");
        let shield = common::give(&mut w, 0, "shield", HAND, json!({}));
        let mut black = 0;
        for f in frames {
            w.level.objects[shield].frame = f;
            let s = Shown::of(&w, 0, 1, Portrait::Leader, &Control::default());
            let mut alone = Canvas::new(a.size().0 as u32, a.size().1 as u32);
            hand_icon(&mut alone, &mut sprites, &w, shield, a.spec.hand_icon);
            let drawn = compose(&mut a, &mut sprites, &w, &s, p);
            let mut c = compose(&mut a, &mut sprites, &w, &s, p);
            let mut mask = outer_mask(&mut a, &mut sprites, &w, &s, p);
            keep_hand_item(&mut mask, &a, &mut sprites, &w, &s, (c.w, c.h));
            outer_fill(&mut c, &mask, bg, OUTER_ALPHA, [9, 9, 9]);
            for (x, y) in (0..c.w).flat_map(|x| (0..c.h).map(move |y| (x, y))) {
                if alone.pixel(x, y)[3] != 0 {
                    black += (drawn.pixel(x, y)[..3] == bg) as usize;
                    assert_eq!(c.pixel(x, y), drawn.pixel(x, y), "frame {f}: {x},{y}");
                }
            }
        }
        assert!(black > 0, "some shield draws black over the ground");
    }

    /// The backdrop fades out from every side (2026-12-15): over `FADE` retail pixels into
    /// the view, over the margin on the sides by the window's edge.
    #[test]
    fn backdrop_sides() {
        let win = (1280, 720);
        let m = MARGIN as f32;
        let at = |x: f32, y: f32, s: u32| backdrop((x, y, 96.0, 120.0), s, win, [0; 3]);
        // the top-left corner at 2X: right and bottom into the view, left and top the margin
        let b = at(m, m, 2);
        assert_eq!(b.solid, [0.0; 4]);
        assert_eq!(
            b.fade,
            [m.min(FADE * 2.0), m.min(FADE * 2.0), FADE * 2.0, FADE * 2.0]
        );
        // the bottom-right corner at 4X: the margin is shorter than the fade
        let b = at(1280.0 - m - 96.0, 720.0 - m - 120.0, 4);
        assert_eq!(b.fade, [FADE * 4.0, FADE * 4.0, m, m]);
    }

    /// The holds (`$A81C`, `$A88E`): a held ring button turns the ring again every 0.6 s;
    /// the attack/use button held 0.6 s with a torch lights it, once a hold.
    #[test]
    fn holds() {
        let Some(mut w) = common::wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let a = common::give(&mut w, 0, "tsword", HAND, json!({}));
        let mut c = Control::default();
        c.press(&mut w, 0, Button::RingForward, 0.0);
        assert_eq!(w.slot(0, 15), Some(a));
        assert_eq!(c.ring_held(), Some(Button::RingForward));
        c.tick(&mut w, 0.3);
        assert_eq!(w.slot(0, 15), Some(a), "not yet");
        c.tick(&mut w, 0.61);
        assert_eq!(w.slot(0, 14), Some(a), "again");
        c.release();
        c.tick(&mut w, 2.0);
        assert_eq!(w.slot(0, 14), Some(a), "released");
        assert_eq!(c.ring_held(), None);
        // the torch
        w.rotate_ring(0, -2);
        assert!(w.move_slot(0, HAND, 5));
        let t = common::give(&mut w, 0, "ttorch", HAND, json!({"charges": 30}));
        let lit = w.level.objects[t].lit;
        c.press(&mut w, 0, Button::AttackUse, 10.0);
        assert_eq!(c.mode, Some(Mode::AttackUse));
        c.tick(&mut w, 10.5);
        assert_eq!(w.level.objects[t].lit, lit, "a click doesn't light it");
        c.tick(&mut w, 10.61);
        for _ in 0..5 {
            w.step();
        }
        assert_eq!(w.level.objects[t].lit, !lit, "held: toggled");
        c.tick(&mut w, 11.3);
        for _ in 0..5 {
            w.step();
        }
        assert_eq!(w.level.objects[t].lit, !lit, "once a hold");
    }
}
