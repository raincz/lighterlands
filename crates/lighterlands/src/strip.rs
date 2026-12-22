//! Shadoworlds' member panels, in Shadowlands' corners (design.md, Shadoworlds needs more
//! than faithfulness: The corners replace the strip; decided with the user 2026-12-19),
//! built from the art of retail's main-screen strip (`ui/strip.json`; docs/shadoworlds-ui.md,
//! The strip, What a face panel shows, The shared figure, Clicks). Retail shows the four
//! members as a strip of 64×54 face panels along the screen's bottom with the one shared body
//! figure in the middle, acting for the leader. Ours puts one member in each corner, as
//! Shadowlands' panels (`player_panel.rs`: member 0 top left, 1 top right, 2 bottom left, 3
//! bottom right), with their translucent black and soft backdrop, at the player panel scale:
//!
//! - **the leader** shows the figure in its colours (its parts the cursor-mode buttons, the
//!   leader's mode's part lit, the implied part pulsing), centred (retail's art sits 5 px
//!   right of its box's centre) and faded at the bottom (the art ends at the shins), its two
//!   item boxes beside the hands (the hand, slot 0, by the attack/use arm on the screen's
//!   left; slot 1, the barrel, by the other), its damage and its HP bar;
//! - **every other member** shows its face panel exactly as retail's strip: in retail's
//!   drawing order (`$1411C`, `$14536`) the face (the skull when dead; none when away), the
//!   microphone boom (swinging up a step at a time, `$14AEE`), the helmet (the closed-visor
//!   one when away), the shoulder in the member's colour, the name; then, unless dead or
//!   away, the two item boxes (their frames only for members in the leader's sight), the
//!   damage taken and dealt; and the HP bar of every member not dead. Retail's ring arrows
//!   aren't drawn (the user: not needed for now).
//!
//! Item icons are baked in the inventory palette (entry 4); retail draws their palette
//! indices, which show in the strip's own palette under its copper split, so they are
//! recoloured index for index (`Strip::icon`).
//!
//! While a member's head lamp is on (`Member::lamp`) its face is the lamp face and the lens
//! sits on its helmet (`panel_face_draw` `$143E2`; the strip, What a face panel shows).

use crate::cursor::Held;
use crate::damage::{self, Badge, Badges};
use crate::player_panel::{
    MARGIN, OUTER_ALPHA, PULSE_LOW, PULSE_STEPS, Rect4, backdrop, outer_fill, outer_flood,
};
use crate::sw_art::{Pt, Sheet, Zone, in_zone, silhouette};
use anyhow::Result;
use ll_render::Gpu;
use ll_render::assets::Image;
use ll_render::ui::{Anchor, Canvas, Overlay, Sprites};
use ll_sim::World;
use ll_sim::items::Place;
use ll_sim::panel::{Button, Mode, Portrait};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

/// Seconds per step of the microphone's swing (retail: a step per redraw of the panel).
const MIC_STEP: f32 = 0.08;

/// The leader's corner (ours: design.md, The corners replace the strip), in retail pixels: its
/// size; where the figure's 64×54 picture goes (its art spans x 19–55: centred between the
/// boxes, 2 px from each); the hand box (slot 0) left of the figure at the hands' height, the
/// slot-1 box right of it; the HP bar centred at the bottom; the damage taken by the head,
/// dealt over the hand box (as retail's face panel puts it over its boxes).
const LEAD_SIZE: Pt = [73, 54];
const LEAD_FIGURE: Pt = [-1, 0];
const LEAD_BOXES: [(usize, Pt); 2] = [(0, [0, 26]), (1, [57, 26])];
const LEAD_HP: (Pt, i32) = ([25, 51], 22);
const LEAD_TAKEN: Pt = [0, 4];
const LEAD_DEALT: Pt = [0, 27];
/// The figure's picture fades out over its bottom rows from this one (the art stops at the
/// shins), to this much of itself at the last row.
const FADE_FROM: i32 = 42;
const FADE_TO: f32 = 0.2;

/// The panels' span in the corners for the player panel scale (as Shadowlands' 304×184:
/// `Scales::of`).
const SPAN: (i32, i32) = (320, 184);

// ----------------------------------------------------------------------------------------
// The layout (`ui/strip.json`; importer.md)

#[derive(Deserialize)]
struct Spec {
    panel_size: Pt,
    panel: PanelSpec,
    figure: FigureSpec,
    pointer: PointerSpec,
}

#[derive(Deserialize)]
struct PanelSpec {
    face: FaceSpec,
    mic: MicSpec,
    helmet: HelmetSpec,
    shoulder: ShoulderSpec,
    /// The head lamp's lens on the helmet.
    #[serde(default)]
    lens: Option<LensSpec>,
    name: NameSpec,
    boxes: Vec<BoxSpec>,
    silhouette_colour: usize,
    damage_taken: DamageSpec,
    damage_dealt: DamageSpec,
    hp_bar: BarSpec,
}

#[derive(Deserialize)]
struct FaceSpec {
    at: Pt,
    image: String,
    dead: String,
    /// The face while the head lamp is on.
    #[serde(default)]
    lamp: Option<String>,
}

#[derive(Deserialize)]
struct LensSpec {
    at: Pt,
    image: String,
}

#[derive(Deserialize)]
struct MicSpec {
    x: i32,
    y: i32,
    frames: Vec<String>,
    step_frame: Vec<usize>,
    step_dx: Vec<i32>,
    leader_step: u8,
}

#[derive(Deserialize)]
struct HelmetSpec {
    at: Pt,
    image: String,
    away: String,
}

#[derive(Deserialize)]
struct ShoulderSpec {
    at: Pt,
    image: String,
    members: Vec<usize>,
}

#[derive(Deserialize)]
struct NameSpec {
    at: Pt,
    colour: String,
}

#[derive(Deserialize)]
struct BoxSpec {
    slot: usize,
    at: Pt,
    frame: String,
    zone: Zone,
}

/// A damage display: its mask (in its colours), where it goes, its number (`damage_badge`).
#[derive(Deserialize)]
pub(crate) struct DamageSpec {
    mask: String,
    at: Pt,
    text: Pt,
    colour: String,
    max: u32,
    zero_skip: i32,
}

#[derive(Deserialize)]
struct BarSpec {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    colour: String,
}

#[derive(Deserialize)]
struct FigureSpec {
    image: String,
    dead_head: Piece,
    parts: Vec<PartSpec>,
    buttons: Vec<FigureButton>,
}

#[derive(Deserialize)]
struct Piece {
    at: Pt,
    image: String,
}

#[derive(Deserialize)]
struct PartSpec {
    name: String,
    at: Pt,
    image: String,
}

#[derive(Deserialize)]
struct FigureButton {
    part: String,
    zone: Zone,
    action: String,
}

#[derive(Deserialize)]
struct PointerSpec {
    arrow: String,
    arrow_hotspot: [u16; 2],
    reticle_closed: String,
    reticle_open: String,
    reticle_hotspot: [u16; 2],
}

/// The inventory palette's colours (`ui/party_inventory.json`), the item icons' (to recolour
/// them into the strip's).
#[derive(Deserialize)]
struct IconPalette {
    palette_rgb: Vec<[u8; 3]>,
}

// ----------------------------------------------------------------------------------------
// What a click hits

/// Where a window pixel is on the strip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// Member `m`'s panel, and the box there; a click anywhere else on it is a plain face
    /// click (on the leader's corner: off the figure's parts).
    Face(usize, Option<FaceZone>),
    /// The leader's figure and its part's button (none while the leader's HP is 0, `$C21E`).
    Figure(Option<Button>),
}

/// A panel's button (`panel_box_zones` `$152BE`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FaceZone {
    /// The hand box (slot 0) or the slot-1 box.
    Box(usize),
}

/// The pointer's look over the main screen (docs/shadoworlds-ui.md, Cursor modes and the
/// pointer).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pointer {
    Arrow,
    /// The examine and attack/use modes' reticle: open over what a click would act on,
    /// else closed.
    Reticle(bool),
}

/// What the strip shows besides the world: the leader's cursor mode and held ring arrow, the
/// implied part's pulse (`Control::implied`), the item on the cursor, each member's damage
/// numbers (`crate::damage`).
pub struct Input {
    pub mode: Option<Mode>,
    pub implied: Option<(Mode, u8)>,
    pub held: Held,
    pub damage: Vec<Badges>,
}

/// The strip on the window.
pub struct Strip {
    sheet: Sheet,
    spec: Spec,
    /// One per corner (member 0–3).
    overlays: Vec<Overlay>,
    sprites: Sprites,
    /// The inventory palette (the icons'), to map an icon's colours to the strip's.
    icon_palette: Vec<[u8; 3]>,
    /// Icons recoloured into the strip's palette, by type and icon.
    icons: HashMap<(String, usize), Option<Image>>,
    /// Each member's microphone swing step (0–3), and the time toward the next step; None
    /// until the first update (which puts every boom where it rests).
    mic: Option<Vec<u8>>,
    mic_time: f32,
}

impl Strip {
    /// The strip, if the bake has one (Shadoworlds).
    pub fn new(
        gpu: &Gpu,
        dir: &Path,
        format: ll_render::wgpu::TextureFormat,
    ) -> Result<Option<Strip>> {
        let Some((sheet, spec)) = Sheet::load::<Spec>(dir, "strip") else {
            return Ok(None);
        };
        let icon_palette = Sheet::load::<IconPalette>(dir, "party_inventory")
            .map(|(_, p)| p.palette_rgb)
            .unwrap_or_default();
        Ok(Some(Strip {
            sheet,
            spec,
            overlays: (0..4)
                .map(|_| Overlay::new(gpu, dir, format))
                .collect::<Result<_>>()?,
            sprites: Sprites::new(dir),
            icon_palette,
            icons: HashMap::new(),
            mic: None,
            mic_time: 0.0,
        }))
    }

    /// The corners' span in retail pixels, for the player panel scale (`SPAN`).
    pub fn size(&self) -> (i32, i32) {
        SPAN
    }

    /// Member `m`'s panel size in retail pixels: the leader's corner, else a face panel.
    fn panel_size(&self, world: &World, m: usize) -> Pt {
        if m == world.leader {
            LEAD_SIZE
        } else {
            self.spec.panel_size
        }
    }

    /// Where member `m`'s panel of `ps` retail pixels stands on a window of `size` at
    /// `scale`: its corner (member 0 top left, 1 top right, 2 bottom left, 3 bottom right),
    /// `MARGIN` from the window's edges.
    fn corner(m: usize, ps: Pt, (w, h): (u32, u32), scale: u32) -> Rect4 {
        let s = scale as i32;
        let (dw, dh) = (ps[0] * s, ps[1] * s);
        let x = if m.is_multiple_of(2) {
            MARGIN
        } else {
            w as i32 - MARGIN - dw
        };
        let y = if m < 2 {
            MARGIN
        } else {
            h as i32 - MARGIN - dh
        };
        (x, y, dw, dh)
    }

    /// The microphones swing a step every `MIC_STEP` seconds toward their rest: the
    /// leader's down at the mouth (step 2, 0 → 1 → 2), the others' up (2 → 3 → 0). The
    /// first call puts them there at once.
    fn swing(&mut self, world: &World, dt: f32) {
        let rest = |m: usize| {
            if m == world.leader {
                self.spec.panel.mic.leader_step
            } else {
                0
            }
        };
        let n = world.party.len();
        let mic = self.mic.get_or_insert_with(|| (0..n).map(rest).collect());
        mic.resize(n, 0);
        self.mic_time += dt;
        if self.mic_time < MIC_STEP {
            return;
        }
        self.mic_time = 0.0;
        for (m, s) in mic.iter_mut().enumerate() {
            if *s != rest(m) {
                *s = (*s + 1) % 4;
            }
        }
    }

    /// Member `m`'s corner on a window of `size` at `scale` (a window rect), for its sheet
    /// to stand in place of (`sheets::place`).
    pub fn rect_of(&self, world: &World, m: usize, size: (u32, u32), scale: u32) -> Rect4 {
        Self::corner(m, self.panel_size(world, m), size, scale)
    }

    /// Compose and place the members' panels for this frame; a member whose sheet stands in
    /// its corner (`flipped`) shows none.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        input: &Input,
        size: (u32, u32),
        scale: u32,
        dt: f32,
        flipped: &dyn Fn(usize) -> bool,
    ) {
        self.swing(world, dt);
        let clear = self.sheet.colour("clear", 0);
        let portraits = world.portraits();
        for m in 0..self.overlays.len() {
            if m >= world.party.len() || flipped(m) {
                self.overlays[m].set_canvas(gpu, None);
                continue;
            }
            let ps = self.panel_size(world, m);
            let mut c = Canvas::new(ps[0] as u32, ps[1] as u32);
            c.fill(0, 0, ps[0], ps[1], clear);
            if m == world.leader {
                self.lead_panel(&mut c, world, input);
            } else {
                self.face_panel(&mut c, world, m, (0, 0), portraits[m], input);
            }
            // the black round the pictures lets the view show through a little, as
            // Shadowlands' panels' (`player_panel::outer_fill`)
            let mask = outer_flood(&c, clear);
            outer_fill(&mut c, &mask, clear, OUTER_ALPHA, clear);
            let (x, y, ..) = Self::corner(m, ps, size, scale);
            let o = &mut self.overlays[m];
            o.anchor = Anchor::At(x, y);
            o.scale = Some(scale as f32);
            o.set_canvas(gpu, Some(&c));
            o.backdrop = o
                .rect(size.0, size.1, 1.0)
                .map(|r| backdrop(r, scale, size, clear));
        }
    }

    pub fn hide(&mut self, gpu: &Gpu) {
        for o in &mut self.overlays {
            o.set_canvas(gpu, None);
        }
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        for o in &self.overlays {
            o.draw(gpu, view, w, h, 1.0);
        }
    }

    /// Is window pixel `p` on a member's panel (as shown)?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.overlays.iter().any(|o| o.contains(p, w, h, 1.0))
    }

    /// What window pixel `p` is on: the leader's figure (`figure_button_zones` `$1504C`,
    /// first match wins) or its boxes; another member's panel and its boxes
    /// (`panel_box_zones` `$152BE`).
    pub fn hit(&self, world: &World, p: (f32, f32), (w, h): (u32, u32)) -> Option<Hit> {
        let (m, (x, y)) = (self.overlays.iter().enumerate())
            .filter(|&(m, _)| m < world.party.len())
            .find_map(|(m, o)| o.point_at(p, w, h, 1.0).map(|xy| (m, xy)))?;
        if m == world.leader {
            for (slot, at) in LEAD_BOXES {
                if in_zone([at[0], at[1], 16, 16], (0, 0), (x, y)) {
                    return Some(Hit::Face(m, Some(FaceZone::Box(slot))));
                }
            }
            let alive = world.party.get(m).is_some_and(|mb| mb.alive());
            let b = (self.spec.figure.buttons.iter())
                .find(|b| in_zone(b.zone, (LEAD_FIGURE[0], LEAD_FIGURE[1]), (x, y)))
                .and_then(|b| Button::from_action(&b.action))
                .filter(|_| alive);
            return Some(match b {
                Some(b) => Hit::Figure(Some(b)),
                None => Hit::Face(m, None),
            });
        }
        let panel = &self.spec.panel;
        if let Some(b) = panel.boxes.iter().find(|b| in_zone(b.zone, (0, 0), (x, y))) {
            return Some(Hit::Face(m, Some(FaceZone::Box(b.slot))));
        }
        Some(Hit::Face(m, None))
    }

    /// The pointer image `p` in level palette `pal` and its hotspot.
    pub fn pointer(&mut self, p: Pointer, pal: u16) -> Option<(&Image, (u16, u16))> {
        let ps = &self.spec.pointer;
        let (name, [hx, hy]) = match p {
            Pointer::Arrow => (ps.arrow.clone(), ps.arrow_hotspot),
            Pointer::Reticle(true) => (ps.reticle_open.clone(), ps.reticle_hotspot),
            Pointer::Reticle(false) => (ps.reticle_closed.clone(), ps.reticle_hotspot),
        };
        self.sheet.level_image(&name, pal).map(|i| (i, (hx, hy)))
    }

    /// Inventory icon `k` of type `t` in the strip's palette: each pixel's colour in the
    /// inventory palette taken to the same index of the strip's.
    fn icon(&mut self, t: &str, k: usize) -> Option<&Image> {
        let (pal, sheet, sprites) = (&self.icon_palette, &self.sheet, &mut self.sprites);
        self.icons
            .entry((t.to_string(), k))
            .or_insert_with(|| {
                let src = sprites.icon(t, k)?;
                let mut img = Image {
                    w: src.w,
                    h: src.h,
                    rgba: src.rgba.clone(),
                };
                for px in img.rgba.chunks_mut(4) {
                    let c = [px[0], px[1], px[2]];
                    if let Some(i) = pal.iter().position(|&q| q == c) {
                        px[..3].copy_from_slice(&sheet.rgb(i));
                    }
                }
                Some(img)
            })
            .as_ref()
    }

    /// The whole strip in retail pixels: the face panels, then the figure.
    /// A piece at panel-relative `at` from `origin`.
    fn put(&mut self, c: &mut Canvas, name: &str, m: usize, origin: (i32, i32), at: Pt) {
        if let Some(img) = self.sheet.image(name, m) {
            c.image(img, origin.0 + at[0], origin.1 + at[1]);
        }
    }

    /// Member `m`'s face panel at `o` (`panel_member_draw` `$1411C`).
    fn face_panel(
        &mut self,
        c: &mut Canvas,
        world: &World,
        m: usize,
        o: (i32, i32),
        picture: Portrait,
        input: &Input,
    ) {
        let mb = &world.party[m];
        let art = world.member_look(m).min(3);
        let away = mb.level != world.level.index;
        let dead = picture == Portrait::Skull;
        let [pw, ph] = self.spec.panel_size;
        let clear = self.sheet.colour("clear", 0);
        c.fill(o.0, o.1, pw, ph, clear);
        let p = &self.spec.panel;
        if !away {
            let face = match &p.face.lamp {
                _ if dead => p.face.dead.clone(),
                Some(lamp) if mb.lamp => lamp.clone(),
                _ => p.face.image.clone(),
            };
            let at = p.face.at;
            self.put(c, &face, art, o, at);
            let step = self
                .mic
                .as_ref()
                .and_then(|v| v.get(m))
                .copied()
                .unwrap_or(0) as usize;
            let mic = &self.spec.panel.mic;
            let frame = mic
                .step_frame
                .get(step)
                .and_then(|&f| mic.frames.get(f))
                .cloned();
            let at = [mic.x + mic.step_dx.get(step).copied().unwrap_or(0), mic.y];
            if let Some(f) = frame {
                self.put(c, &f, art, o, at);
            }
        }
        let p = &self.spec.panel;
        let (helmet, at) = (
            if away {
                &p.helmet.away
            } else {
                &p.helmet.image
            },
            p.helmet.at,
        );
        let helmet = helmet.clone();
        self.put(c, &helmet, art, o, at);
        let p = &self.spec.panel;
        if !away && p.shoulder.members.contains(&art) {
            let (img, at) = (p.shoulder.image.clone(), p.shoulder.at);
            self.put(c, &img, art, o, at);
        }
        // the head lamp's lens, after the shoulder (`$14536`)
        if let Some(l) = &self.spec.panel.lens
            && !away
            && !dead
            && mb.lamp
        {
            let (img, at) = (l.image.clone(), l.at);
            self.put(c, &img, art, o, at);
        }
        let p = &self.spec.panel;
        let name: String = mb.sheet.name.to_uppercase().chars().take(8).collect();
        let ink = self.sheet.colour(&p.name.colour, art);
        let at = p.name.at;
        self.sheet.text(c, &name, o.0 + at[0], o.1 + at[1], ink);
        // the member's number after the name (keys 1–4; design.md, Playtest round two)
        let nx = o.0 + at[0] + self.sheet.text_width(&name) + 4;
        self.sheet
            .text(c, &(m + 1).to_string(), nx, o.1 + at[1], ink);
        if dead {
            return;
        }
        let Badges { taken, dealt } = input.damage.get(m).copied().unwrap_or_default();
        if !away {
            // the box frames: for the leader and the members in its sight
            let framed = m == world.leader || picture != Portrait::Face;
            for k in 0..self.spec.panel.boxes.len() {
                let b = &self.spec.panel.boxes[k];
                let (slot, at, frame) = (b.slot, b.at, b.frame.clone());
                self.item_box(
                    c,
                    world,
                    m,
                    slot,
                    &frame,
                    (o.0 + at[0], o.1 + at[1]),
                    framed,
                    input,
                );
            }
        }
        if let Some(v) = taken {
            let at = self.spec.panel.damage_taken.at;
            self.damage(c, true, v, (o.0 + at[0], o.1 + at[1]));
        }
        if let Some(v) = dealt.filter(|_| !away) {
            let at = self.spec.panel.damage_dealt.at;
            self.damage(c, false, v, (o.0 + at[0], o.1 + at[1]));
        }
        // the HP bar (`party_hp_bars` `$139F2`): every member not dead with HP left
        let b = &self.spec.panel.hp_bar;
        let (hp, max) = (mb.sheet.hp, mb.sheet.max_hp.max(1));
        if hp > 0 {
            let len = (b.w * hp.min(max) / max).max(1);
            let ink = self.sheet.colour(&b.colour, art);
            c.fill(o.0 + b.x, o.1 + b.y, len, b.h, ink);
            c.fill(o.0 + b.x + len, o.1 + b.y, b.w - len, b.h, clear);
        }
    }

    /// A damage display (`damage_badge`) at canvas pixel `at`, at its fade.
    fn damage(&mut self, c: &mut Canvas, taken: bool, b: Badge, at: (i32, i32)) {
        let p = &self.spec.panel;
        let d = if taken {
            &p.damage_taken
        } else {
            &p.damage_dealt
        };
        if let Some(badge) = damage_badge(&mut self.sheet, d, b.amount) {
            damage::blend(c, &badge, at.0, at.1, b.opacity());
        }
    }

    /// Member `m`'s item box for `slot` at canvas pixel `at`: its frame `frame` (in the
    /// member's colour) when `framed`, the item's icon in it (a flat silhouette while it is
    /// on the cursor).
    #[allow(clippy::too_many_arguments)]
    fn item_box(
        &mut self,
        c: &mut Canvas,
        world: &World,
        m: usize,
        slot: usize,
        frame: &str,
        at: (i32, i32),
        framed: bool,
        input: &Input,
    ) {
        let art = world.member_look(m).min(3);
        if framed && let Some(img) = self.sheet.image(frame, art) {
            c.image(img, at.0, at.1);
        }
        let Some(i) = world.slot(m, slot) else {
            return;
        };
        let Some(k) = world.item_icon(i, None) else {
            return;
        };
        let t = world.level.objects[i].type_name.clone();
        let picked = input.held == Some((m, Place::Slot(slot)));
        let sil = self.sheet.rgb(self.spec.panel.silhouette_colour);
        if let Some(img) = self.icon(&t, k) {
            if picked {
                silhouette(c, img, at.0, at.1, sil);
            } else {
                c.image(img, at.0, at.1);
            }
        }
    }

    /// The leader's corner (`LEAD_SIZE`): the figure centred (`figure`), its bottom rows
    /// fading into the black (`FADE_FROM`), the hand box by the attack/use arm and the
    /// slot-1 box by the other (`LEAD_BOXES`, framed in the leader's colour), the damage
    /// taken and dealt, the HP bar.
    fn lead_panel(&mut self, c: &mut Canvas, world: &World, input: &Input) {
        let m = world.leader;
        let Some(mb) = world.party.get(m) else {
            return;
        };
        let clear = self.sheet.colour("clear", 0);
        self.figure(c, world, (LEAD_FIGURE[0], LEAD_FIGURE[1]), input);
        // the leader's number in the top-left corner (its figure has no name; keys 1–4)
        let art = world.member_look(m).min(3);
        let ink = self.sheet.colour(&self.spec.panel.name.colour.clone(), art);
        self.sheet.text(c, &(m + 1).to_string(), 2, 2, ink);
        let h = c.h;
        for y in FADE_FROM..h {
            let k = 1.0 - (1.0 - FADE_TO) * (y - FADE_FROM + 1) as f32 / (h - FADE_FROM) as f32;
            for x in 0..c.w {
                let p = c.pixel(x, y);
                if p[3] == 0 {
                    continue;
                }
                let mix = |a: u8, b: u8| (a as f32 * k + b as f32 * (1.0 - k)).round() as u8;
                c.put(
                    x,
                    y,
                    [
                        mix(p[0], clear[0]),
                        mix(p[1], clear[1]),
                        mix(p[2], clear[2]),
                    ],
                );
            }
        }
        if !mb.alive() {
            return;
        }
        for (slot, at) in LEAD_BOXES {
            let Some(frame) = self.spec.panel.boxes.iter().find(|b| b.slot == slot) else {
                continue;
            };
            let frame = frame.frame.clone();
            self.item_box(c, world, m, slot, &frame, (at[0], at[1]), true, input);
        }
        let Badges { taken, dealt } = input.damage.get(m).copied().unwrap_or_default();
        if let Some(v) = taken {
            self.damage(c, true, v, (LEAD_TAKEN[0], LEAD_TAKEN[1]));
        }
        if let Some(v) = dealt {
            self.damage(c, false, v, (LEAD_DEALT[0], LEAD_DEALT[1]));
        }
        let art = world.member_look(m).min(3);
        let ([bx, by], bw) = LEAD_HP;
        let bh = self.spec.panel.hp_bar.h;
        let (hp, max) = (mb.sheet.hp, mb.sheet.max_hp.max(1));
        if hp > 0 {
            let len = (bw * hp.min(max) / max).max(1);
            let ink = self
                .sheet
                .colour(&self.spec.panel.hp_bar.colour.clone(), art);
            c.fill(bx, by, len, bh, ink);
            c.fill(bx + len, by, bw - len, bh, clear);
        }
    }

    /// The shared figure at `o` (`panel_figure_draw` `$13FD2`): in the leader's colours,
    /// the skull head for a dead leader, the leader's mode's part lit, the implied part
    /// pulsing.
    fn figure(&mut self, c: &mut Canvas, world: &World, o: (i32, i32), input: &Input) {
        let lead = world.leader;
        let Some(mb) = world.party.get(lead) else {
            return;
        };
        let art = world.member_look(lead).min(3);
        let img = self.spec.figure.image.clone();
        self.put(c, &img, art, o, [0, 0]);
        if !mb.alive() {
            let d = &self.spec.figure.dead_head;
            let (img, at) = (d.image.clone(), d.at);
            self.put(c, &img, art, o, at);
            return;
        }
        let lit = input.mode.map(Mode::button);
        if let Some((name, at)) = lit.and_then(|b| self.part_of(b)) {
            self.put(c, &name, art, o, at);
        }
        if let Some((mode, step)) = input.implied.filter(|&(md, _)| Some(md.button()) != lit) {
            let k = PULSE_LOW + (1.0 - PULSE_LOW) * step as f32 / PULSE_STEPS as f32;
            if let Some((name, at)) = self.part_of(mode.button())
                && let Some(img) = self.sheet.image(&name, art)
            {
                c.image_dim(img, o.0 + at[0], o.1 + at[1], k);
            }
        }
    }

    /// The lit picture of button `b`'s part, and where it goes on the figure.
    fn part_of(&self, b: Button) -> Option<(String, Pt)> {
        let f = &self.spec.figure;
        let button = f
            .buttons
            .iter()
            .find(|x| Button::from_action(&x.action) == Some(b))?;
        let part = f.parts.iter().find(|p| p.name == button.part)?;
        Some((part.image.clone(), part.at))
    }
}

/// A damage display as a canvas the mask's size: the mask, then up to three digits, each
/// leading zero dropped and the text moved right by `zero_skip` (`$147B2`, `$1472E`), where
/// the face panel puts them relative to the mask. The strip, the inventory screen and the
/// view draw the same (`crate::damage`).
pub(crate) fn damage_badge(sheet: &mut Sheet, d: &DamageSpec, v: u32) -> Option<Canvas> {
    let digits = format!("{:03}", v.min(d.max));
    let s = digits.trim_start_matches('0').to_string();
    let x = d.text[0] - d.at[0] + d.zero_skip * (digits.len() - s.len()) as i32;
    let y = d.text[1] - d.at[1];
    let img = sheet.image(&d.mask, 0)?;
    let mut c = Canvas::new(img.w, img.h);
    c.image(img, 0, 0);
    let ink = sheet.colour(&d.colour, 0);
    sheet.text(&mut c, &s, x, y, ink);
    Some(c)
}

/// What the figure's part for button `b` does, for its hover hint (the head's examine, held
/// its head lamp).
pub fn button_hint(world: &World, b: Button) -> &'static str {
    match b {
        Button::RingForward => world.ring_arrow_hint(true),
        Button::RingBack => world.ring_arrow_hint(false),
        Button::Walk => "WALK",
        Button::Formation => "LEAD THE PARTY",
        Button::AttackUse => "ATTACK OR USE",
        Button::Take => "TAKE OR OPERATE",
        Button::Head => "EXAMINE\nHOLD: HEAD LAMP",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    fn spec() -> Option<(Sheet, Spec)> {
        Sheet::load(&common::bake("shadoworlds")?, "strip")
    }

    /// The art reads: 64×54 face panels, every figure button an action the engine knows with
    /// a lit part; the attack/use arm on the figure's screen-left, where the leader's hand box
    /// stands (`LEAD_BOXES`: slot 0 left of the figure, slot 1 right of it), both boxes clear
    /// of the figure's art (x 19–55, moved by `LEAD_FIGURE`) and inside the corner.
    #[test]
    fn the_layout() {
        let Some((_, s)) = spec() else { return };
        assert_eq!(s.panel_size, [64, 54]);
        for b in &s.figure.buttons {
            assert!(Button::from_action(&b.action).is_some(), "{}", b.action);
            assert!(
                s.figure.parts.iter().any(|p| p.name == b.part),
                "{}",
                b.part
            );
        }
        let zone = |a: &str| {
            s.figure
                .buttons
                .iter()
                .find(|b| b.action == a)
                .unwrap()
                .zone
        };
        assert!(
            zone("attack_use")[0] < zone("take")[0],
            "attack/use on the left"
        );
        let (art_l, art_r) = (19 + LEAD_FIGURE[0], 55 + LEAD_FIGURE[0]);
        let [(s0, b0), (s1, b1)] = LEAD_BOXES;
        assert_eq!((s0, s1), (0, 1));
        assert!(b0[0] + 16 < art_l, "the hand box left of the figure");
        assert!(b1[0] > art_r, "the slot-1 box right of it");
        assert!(b1[0] + 16 <= LEAD_SIZE[0] && b0[1] + 16 <= LEAD_SIZE[1]);
    }

    /// The corners, as Shadowlands' panels: member 0 top left, 1 top right, 2 bottom left, 3
    /// bottom right, `MARGIN` from the window's edges at any panel size.
    #[test]
    fn the_corners() {
        let size = (1280, 720);
        assert_eq!(
            Strip::corner(0, [73, 54], size, 3),
            (MARGIN, MARGIN, 219, 162)
        );
        assert_eq!(
            Strip::corner(1, [64, 54], size, 3),
            (1280 - MARGIN - 192, MARGIN, 192, 162)
        );
        assert_eq!(
            Strip::corner(2, [64, 54], size, 3),
            (MARGIN, 720 - MARGIN - 162, 192, 162)
        );
        assert_eq!(
            Strip::corner(3, [73, 54], size, 2),
            (1280 - MARGIN - 146, 720 - MARGIN - 108, 146, 108)
        );
    }
}
