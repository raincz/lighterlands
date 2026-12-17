//! Shadoworlds' main-screen strip (docs/shadoworlds-ui.md, The strip, What a face panel
//! shows, The shared figure, Clicks), built from the bake's `ui/strip.json`: four 64×54
//! face panels (members 0–3 at x 0, 64, 192, 256 of retail's 320-pixel screen) and the one
//! shared body figure at x 128, which always acts for the leader. Retail's single layout, as
//! one strip centred at the window's bottom, at the player panel scale (the settings' Auto
//! or a choice: screen pixels per retail pixel), with the player panels' soft backdrop
//! fading into the view above it (Shadowlands' corner panels, `player_panel.rs`, are the
//! other game's).
//!
//! A face panel shows, in retail's drawing order (`$1411C`, `$14536`): the face (the skull
//! when dead; none when away), the microphone boom (down at the mouth for the leader,
//! swinging there and back a step at a time, `$14AEE`), the helmet (the closed-visor one
//! when away), the shoulder in the member's colour, the name; then, unless dead or away, the
//! two item boxes (the hand and slot 1; their frames only for the leader and members in its
//! sight), the ring arrows (lit while held), the damage taken and dealt; and the HP bar of
//! every member not dead. The figure is drawn in the leader's colours (the skull head for a
//! dead leader), its part for the leader's cursor mode lit, and the context cursor's
//! implied part pulsing as on Shadowlands' panels (D-C11).
//!
//! Item icons are baked in the inventory palette (entry 4); retail draws their palette
//! indices, which show in the strip's own palette under its copper split, so they are
//! recoloured index for index (`Strip::icon`).
//!
//! Not drawn: the head lamp's lens and lit face (the sim has no head lamp yet).

use crate::cursor::Held;
use crate::damage::{self, Badge, Badges};
use crate::player_panel::{MARGIN, PULSE_LOW, PULSE_STEPS, Rect4, backdrop};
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

// ----------------------------------------------------------------------------------------
// The layout (`ui/strip.json`; importer.md)

#[derive(Deserialize)]
struct Spec {
    panel_size: Pt,
    faces_at: Vec<Pt>,
    figure_at: Pt,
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
    name: NameSpec,
    boxes: Vec<BoxSpec>,
    silhouette_colour: usize,
    ring: Vec<RingSpec>,
    damage_taken: DamageSpec,
    damage_dealt: DamageSpec,
    hp_bar: BarSpec,
}

#[derive(Deserialize)]
struct FaceSpec {
    at: Pt,
    image: String,
    dead: String,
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

#[derive(Deserialize)]
struct RingSpec {
    at: Pt,
    image: String,
    lit: String,
    zone: Zone,
    action: String,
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
    /// Member `m`'s face panel, and the box or (on the leader's panel) ring arrow there; a
    /// click anywhere else on it is a plain face click.
    Face(usize, Option<FaceZone>),
    /// The shared figure and its part's button (none while the leader's HP is 0, `$C21E`).
    Figure(Option<Button>),
    /// The strip, where no member's panel is (a party of fewer than four).
    Empty,
}

/// A face panel's button (`panel_box_zones` `$152BE`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FaceZone {
    /// The hand box (slot 0) or the slot-1 box.
    Box(usize),
    /// A ring arrow (the leader's panel only).
    Ring(Button),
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
    pub ring: Option<Button>,
    pub implied: Option<(Mode, u8)>,
    pub held: Held,
    pub damage: Vec<Badges>,
}

/// The strip on the window.
pub struct Strip {
    sheet: Sheet,
    spec: Spec,
    overlay: Overlay,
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
            overlay: Overlay::new(gpu, dir, format)?,
            sprites: Sprites::new(dir),
            icon_palette,
            icons: HashMap::new(),
            mic: None,
            mic_time: 0.0,
        }))
    }

    /// The strip's size in retail pixels: the screen's width, the panels' height.
    pub fn size(&self) -> (i32, i32) {
        let right = (self.spec.faces_at.iter().chain([&self.spec.figure_at]))
            .map(|a| a[0] + self.spec.panel_size[0])
            .max()
            .unwrap_or(0);
        (right, self.spec.panel_size[1])
    }

    /// Where the strip stands on a window of `size` at `scale`: centred, its bottom
    /// `MARGIN` above the window's.
    pub fn rect(&self, (w, h): (u32, u32), scale: u32) -> Rect4 {
        let (sw, sh) = self.size();
        let s = scale as i32;
        let (dw, dh) = (sw * s, sh * s);
        ((w as i32 - dw) / 2, h as i32 - MARGIN - dh, dw, dh)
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

    /// Compose and place the strip for this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        input: &Input,
        size: (u32, u32),
        scale: u32,
        dt: f32,
    ) {
        self.swing(world, dt);
        let (x, y, ..) = self.rect(size, scale);
        self.overlay.anchor = Anchor::At(x, y);
        self.overlay.scale = Some(scale as f32);
        let c = self.compose(world, input);
        self.overlay.set_canvas(gpu, Some(&c));
        let clear = self.sheet.colour("clear", 0);
        self.overlay.backdrop = self
            .overlay
            .rect(size.0, size.1, 1.0)
            .map(|r| backdrop(r, scale, size, clear));
    }

    pub fn hide(&mut self, gpu: &Gpu) {
        self.overlay.set_canvas(gpu, None);
    }

    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        self.overlay.draw(gpu, view, w, h, 1.0);
    }

    /// Is window pixel `p` on the strip (as shown)?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.overlay.contains(p, w, h, 1.0)
    }

    /// What window pixel `p` is on (`portrait_hit_test` `$C1E2`; `figure_button_zones`
    /// `$1504C`, first match wins; `panel_box_zones` `$152BE`, the ring arrows only on the
    /// leader's panel).
    pub fn hit(&self, world: &World, p: (f32, f32), (w, h): (u32, u32)) -> Option<Hit> {
        let (x, y) = self.overlay.point_at(p, w, h, 1.0)?;
        let [pw, ph] = self.spec.panel_size;
        let base = self.spec.figure_at[1];
        let [fx, fy] = self.spec.figure_at;
        if in_zone([fx, fy - base, pw, ph], (0, 0), (x, y)) {
            let alive = world.party.get(world.leader).is_some_and(|mb| mb.alive());
            let b = (self.spec.figure.buttons.iter())
                .find(|b| in_zone(b.zone, (fx, fy - base), (x, y)))
                .and_then(|b| Button::from_action(&b.action))
                .filter(|_| alive);
            return Some(Hit::Figure(b));
        }
        let Some(m) = (self.spec.faces_at.iter())
            .position(|a| in_zone([a[0], a[1] - base, pw, ph], (0, 0), (x, y)))
            .filter(|&m| m < world.party.len())
        else {
            return Some(Hit::Empty);
        };
        let [ox, oy] = self.spec.faces_at[m];
        let at = (ox, oy - base);
        let panel = &self.spec.panel;
        if let Some(b) = panel.boxes.iter().find(|b| in_zone(b.zone, at, (x, y))) {
            return Some(Hit::Face(m, Some(FaceZone::Box(b.slot))));
        }
        let ring = (panel.ring.iter())
            .find(|r| in_zone(r.zone, at, (x, y)))
            .and_then(|r| Button::from_action(&r.action))
            .filter(|_| m == world.leader);
        Some(Hit::Face(m, ring.map(FaceZone::Ring)))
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
    fn compose(&mut self, world: &World, input: &Input) -> Canvas {
        let (w, h) = self.size();
        let mut c = Canvas::new(w as u32, h as u32);
        let portraits = world.portraits();
        let base = self.spec.figure_at[1];
        for m in 0..world.party.len().min(self.spec.faces_at.len()) {
            let [ox, oy] = self.spec.faces_at[m];
            self.face_panel(&mut c, world, m, (ox, oy - base), portraits[m], input);
        }
        let [fx, fy] = self.spec.figure_at;
        self.figure(&mut c, world, (fx, fy - base), input);
        c
    }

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
            let face = if dead {
                p.face.dead.clone()
            } else {
                p.face.image.clone()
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
        let p = &self.spec.panel;
        let name: String = mb.sheet.name.to_uppercase().chars().take(8).collect();
        let ink = self.sheet.colour(&p.name.colour, art);
        let at = p.name.at;
        self.sheet.text(c, &name, o.0 + at[0], o.1 + at[1], ink);
        if dead {
            return;
        }
        let Badges { taken, dealt } = input.damage.get(m).copied().unwrap_or_default();
        if !away {
            // the box frames: for the leader and the members in its sight
            let framed = m == world.leader || picture != Portrait::Face;
            let n = self.spec.panel.boxes.len();
            for k in 0..n {
                let b = &self.spec.panel.boxes[k];
                let (slot, at, frame) = (b.slot, b.at, b.frame.clone());
                if framed {
                    self.put(c, &frame, art, o, at);
                }
                let Some(i) = world.slot(m, slot) else {
                    continue;
                };
                let Some(k) = world.item_icon(i, None) else {
                    continue;
                };
                let t = world.level.objects[i].type_name.clone();
                let picked = input.held == Some((m, Place::Slot(slot)));
                let sil = self.sheet.rgb(self.spec.panel.silhouette_colour);
                if let Some(img) = self.icon(&t, k) {
                    if picked {
                        silhouette(c, img, o.0 + at[0], o.1 + at[1], sil);
                    } else {
                        c.image(img, o.0 + at[0], o.1 + at[1]);
                    }
                }
            }
            for k in 0..self.spec.panel.ring.len() {
                let r = &self.spec.panel.ring[k];
                let lit = m == world.leader
                    && Button::from_action(&r.action).is_some_and(|b| input.ring == Some(b));
                let img = if lit { r.lit.clone() } else { r.image.clone() };
                let at = r.at;
                self.put(c, &img, art, o, at);
            }
        }
        if let Some(v) = taken {
            self.damage(c, true, v, o);
        }
        if let Some(v) = dealt.filter(|_| !away) {
            self.damage(c, false, v, o);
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

    /// A damage display (`damage_badge`) at its place on the face panel at `o`, at its
    /// fade.
    fn damage(&mut self, c: &mut Canvas, taken: bool, b: Badge, o: (i32, i32)) {
        let p = &self.spec.panel;
        let d = if taken {
            &p.damage_taken
        } else {
            &p.damage_dealt
        };
        let at = d.at;
        if let Some(badge) = damage_badge(&mut self.sheet, d, b.amount) {
            damage::blend(c, &badge, o.0 + at[0], o.1 + at[1], b.opacity());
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

/// What the figure's part for button `b` does, for its hover hint (the head's examine; its
/// held head lamp isn't modelled yet).
pub fn button_hint(b: Button) -> &'static str {
    match b {
        Button::RingForward => "NEXT ITEM",
        Button::RingBack => "PREVIOUS ITEM",
        Button::Walk => "WALK",
        Button::Formation => "LEAD THE PARTY",
        Button::AttackUse => "ATTACK OR USE",
        Button::Take => "TAKE OR OPERATE",
        Button::Head => "EXAMINE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    fn spec() -> Option<(Sheet, Spec)> {
        Sheet::load(&common::bake("shadoworlds")?, "strip")
    }

    /// The layout reads: five slots across retail's 320 pixels, the figure at x 128, every
    /// figure button and ring arrow an action the engine knows, and the figure's buttons
    /// each with a lit part.
    #[test]
    fn the_layout() {
        let Some((_, s)) = spec() else { return };
        assert_eq!(s.panel_size, [64, 54]);
        assert_eq!(
            s.faces_at.iter().map(|a| a[0]).collect::<Vec<_>>(),
            [0, 64, 192, 256]
        );
        assert_eq!(s.figure_at, [128, 146]);
        for b in &s.figure.buttons {
            assert!(Button::from_action(&b.action).is_some(), "{}", b.action);
            assert!(
                s.figure.parts.iter().any(|p| p.name == b.part),
                "{}",
                b.part
            );
        }
        for r in &s.panel.ring {
            assert!(Button::from_action(&r.action).is_some_and(Button::is_ring));
        }
    }
}
