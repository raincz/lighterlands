//! The inventory sheets (design.md, Front ends: the plan decided 2026-12-09): each member's
//! inventory is a sheet that takes the place of that member's corner panel (the corner
//! flips from the panel to the sheet and back), anchored at the window's corner and
//! reaching toward its centre, inside the main view, while the game runs on. Retail's inventory screen is a
//! separate full screen without the 3D view (party.md, The inventory screen; ui.md,
//! Inventory screen); its parts are re-homed here, one sheet per member, all four open at
//! once if wanted (deviations.md D-C11, D-C12):
//! - the pack's 15 slots in retail's snake, the hand box, the ring's rotation arrows (held:
//!   again every `HOLD`), the worn shield's box;
//! - the FORCE scales (held: one `World::force_button` step per retail frame, 50 Hz), the
//!   eye (sleep / wake) and the mouth (drop food or a flask there to eat or drink it);
//! - the name strip, which stands for the member's panel while the sheet replaces it: a
//!   click makes the member the leader, an item dropped there is eaten or drunk, else goes
//!   into the hand (`cursor::portrait_drop`, as on the panel);
//! - the six boxes of a chest or book in the hand, the item line (what the item under the
//!   pointer is, else the one on the cursor, else the hand's: name, numbers, weight), the
//!   total weight and its limit, the stats strip (combat and magic level and XP, strength,
//!   health, armour; food, water and FORCE as bars with their numbers) and the member's name
//!   and state;
//! - the damage numbers (`crate::damage`, D-V21): the damage the member dealt over its hand
//!   box, the damage it took right before its HEALTH bar.
//!
//! The look: retail's inventory art from the bake (`ui/inventory.json`, `ui/inventory/*.png`:
//! the rope frames cut from its background, the slot frames, arrows, scales, eye and mouth),
//! in the inventory palette, on the player panel's translucent black with its soft
//! backdrop (`player_panel::backdrop`). A bake without the art (Shadoworlds) gets the same
//! sheet drawn with plain lines and labelled boxes. Our own layout, in retail pixels (`W` ×
//! `H`), at the player panel scale (one scale for both: `fit` caps the Auto scale so that a
//! sheet fits its quarter of the window, `settings::Scales::of`), placed by `place`.
//!
//! Items move by the cursor (D-C11): a click (or a press) picks an item up, a click on
//! another slot (or the release of a drag over it) puts it there, swapping. The boxes of a
//! chest or book in the hand act as slots (`World::move_item`), taking only what their
//! container holds. Another member's sheet takes it too (`World::give`, D-C17) while that
//! member is in giving reach of the item's owner (`World::can_give`, D-C16); a sheet out of
//! reach of the member whose item is on the cursor (with none, of the leader) is dimmed,
//! live, and refuses drops.

use crate::damage::{self, Badges};
use crate::player_panel::{self, MARGIN, OUTER_ALPHA, Rect4};
use ll_render::Gpu;
use ll_render::assets::{Image, load_png};
use ll_render::ui::{Anchor, Canvas, Font, Overlay, Sprites};
use ll_sim::World;
use ll_sim::behaviour::ItemKind;
use ll_sim::items::{ARMOUR_SLOT, HAND, Place};
use ll_sim::sheet::Life;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A sheet's size in retail pixels.
pub const W: i32 = 234;
pub const H: i32 = 140;
/// The compact layout's height: a row of icon tabs over its storage (design.md, Playtest
/// round two: STORAGE, SPELLS, PURSE, KEYRING as pictures).
pub const H_COMPACT: i32 = 150;

/// Half the gap kept between the window's quarters, in window pixels.
/// The member number watermarked across a sheet (`Draw::watermark`): its height in per cent
/// of the sheet's, and how much of the member's colour is mixed into the ground under it.
pub(crate) const WATERMARK_HEIGHT: i32 = 70;
pub(crate) const WATERMARK_MIX: f32 = 0.28;

const HALF_GAP: i32 = MARGIN / 2;

/// The opening's length in seconds: the sheet fades in and grows out of its corner.
const OPEN_TIME: f32 = 0.15;
/// The sheet's size when it starts to open (and ends closing), as a share of its full
/// size: about the corner panel's width.
const GROW_FROM: f32 = 0.25;
/// A dimmed sheet's opacity (out of giving reach).
const DIM_OPACITY: f32 = 0.6;

// Where things are, in sheet pixels. The left column (x 0–110) holds the pack, the totals
// and the buttons; the right one (x 109–234) the hand's pane and the stats. Positions keep
// retail's spacing (ui.md, Inventory screen): the pack's snake and the hand pane's boxes
// are retail's moved by (−9, −22) and (−7, −22).
const PACK: [(i32, i32); 15] = [
    (50, 8),
    (31, 8),
    (12, 8),
    (12, 25),
    (31, 25),
    (50, 25),
    (69, 25),
    (69, 42),
    (50, 42),
    (31, 42),
    (12, 42),
    (12, 59),
    (31, 59),
    (50, 59),
    (69, 59),
];
const HAND_AT: (i32, i32) = (133, 26);
const SHIELD_AT: (i32, i32) = (113, 6);
/// The ring's arrows, 16×6: the upper turns the ring forward (slot 1 into the hand), the
/// lower back (retail's portrait, `$253`/`$12`, `$23` beside the hand box).
const RING_AT: [(i32, i32); 2] = [(113, 26), (113, 36)];
const FORCE_AT: (i32, i32) = (130, 9);
const CONTAINER: [(i32, i32); 6] = [
    (161, 9),
    (180, 9),
    (199, 9),
    (161, 26),
    (180, 26),
    (199, 26),
];
/// The item line: name, numbers, weight.
const ITEM_AT: (i32, i32) = (114, 46);
const RIGHT_RULE: i32 = 65;
const STATS_AT: (i32, i32) = (114, 69);
const BAR_X: i32 = 146;
/// The health bar's colour.
const HEALTH_BAR: [u8; 3] = [200, 48, 40];
/// The carried weight near the limit (`WEIGHT_WARN` of it and up), and overloaded (blinking
/// with the value colour, `BLINK` seconds a phase).
const WEIGHT_RED: [u8; 3] = [230, 56, 40];
const WEIGHT_WARN: f32 = 0.8;
const BLINK: f32 = 0.4;
/// The drop shadow under the numbers on the bars.
const SHADOW: [u8; 3] = [16, 10, 6];
const TOTAL_AT: (i32, i32) = (5, 79);
const LEFT_RULE: i32 = 93;
const SLEEP_AT: (i32, i32) = (8, 99);
const MOUTH_AT: (i32, i32) = (30, 99);
const NAME_AT: (i32, i32) = (5, 121);
/// The name strip's zone (`Target::Member`): the left column below the eye and the mouth.
const MEMBER_ZONE: Rect4 = (2, 117, COLUMN - 2, H - 2 - 117);
const COLUMN: i32 = 109;

// The compact layout (`Draw::sheet_compact`), in sheet pixels, the same `W` × `H`.
/// The top strip's lower rope, the columns' rope, the rope under the pack (left), the rope
/// under the item line (right).
const C_STRIP: i32 = 20;
const C_COLUMN: i32 = 126;
const C_MID: i32 = 76;
const C_RIGHT: i32 = 64;
const C_SLEEP: (i32, i32) = (4, 3);
const C_MOUTH: (i32, i32) = (23, 3);
const C_NAME: (i32, i32) = (45, 8);
/// The name strip's zone width (`Target::Member`), from the name on.
const C_MEMBER_W: i32 = 110;
/// The grid shared by the pack and the storage: the first box's left edge, the pitch.
const C_GRID: (i32, i32) = (6, 0);
const C_PITCH: (i32, i32) = (19, 17);
const C_PACK_Y: i32 = 24;
const C_RING: [(i32, i32); 2] = [(101, 32), (101, 49)];
const C_TABS: (i32, i32) = (6, 78);
/// The compact layout's tab boxes: size and gap (retail pixels).
const TAB_W: i32 = 26;
const TAB_H: i32 = 19;
const TAB_GAP: i32 = 3;
const C_STORE_Y: i32 = 98;
/// The storage rows shown.
const C_ROWS: usize = 3;
const C_SCROLL: (i32, i32) = (119, 97);
const C_SHIELD: (i32, i32) = (132, 25);
const C_HAND: (i32, i32) = (155, 25);
const C_FORCE: (i32, i32) = (180, 25);
const C_ITEM: (i32, i32) = (130, 45);
const C_STATS: (i32, i32) = (130, 69);
/// The link between a container and its storage row (the pointer on either): their frames'
/// colour.
pub(crate) const LINK: [u8; 3] = [64, 208, 224];
const ROW: i32 = 6;
/// The damage-dealt badge stands this far above the hand's box: the player panel's badge
/// (0, 19) over its hand icon (0, 21) (ui.md, Overlays).
pub(crate) const DEALT_ABOVE: i32 = 2;

/// A sheet's zones: rects in sheet pixels and what each is.
type Zones = Vec<(Rect4, Target)>;

/// What a point of a sheet is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// One of the member's 17 slots (0 the hand, 16 the worn shield).
    Slot(usize),
    /// Box `k` of the chest or book in the hand.
    Content(usize),
    /// The ring's arrows: turn it by this many steps (`World::rotate_ring`).
    Ring(i32),
    /// The FORCE scales.
    Force,
    /// The eye: sleep or wake.
    Sleep,
    /// The mouth: eat or drink.
    Mouth,
    /// The name strip, standing for the member's panel: leader, or the panel's drop.
    Member,
    /// The compact layout's tab.
    Tab(Tab),
    /// A row of the purse or keyring (the compact layout's PURSE and KEYRING tabs): the
    /// pocket index of the kind's newest item; None the list's empty part (a drop there puts
    /// the item away).
    Pocket(Option<usize>),
    /// A box of the compact layout's storage section: the container (a chest or book the
    /// member carries) and the box (`Place::In`).
    Store(usize, usize),
    /// The storage's scrollbar: a row up (−1) or down (1).
    Scroll(i32),
}

/// What the compact layout's lower left shows (its tabs, pictures with their names as hints):
/// the chests' boxes, the books' pages (Shadoworlds: the medi kits), or the member's purse
/// or keyring (`Member::pocket`, the CHEST STORAGE Enhancement's purse and keyring).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Storage,
    Spells,
    Purse,
    Keyring,
}

impl Tab {
    /// The tabs in their order, the purse and keyring last.
    pub const ALL: [Tab; 4] = [Tab::Storage, Tab::Spells, Tab::Purse, Tab::Keyring];

    /// Its name: the hint over its picture.
    pub fn name(self) -> &'static str {
        match self {
            Tab::Storage => "STORAGE",
            Tab::Spells => "SPELLS",
            Tab::Purse => "PURSE",
            Tab::Keyring => "KEYRING",
        }
    }

    /// Its name in Shadoworlds: its books are medi kits, its pocket's one tab CARDS.
    pub fn sw_name(self) -> &'static str {
        match self {
            Tab::Spells => "MEDI KITS",
            Tab::Purse | Tab::Keyring => "CARDS",
            t => t.name(),
        }
    }

    /// The purse or the keyring (a view of the member's pocket).
    pub fn pocket(self) -> bool {
        matches!(self, Tab::Purse | Tab::Keyring)
    }

    /// The item kinds a pocket tab lists (`sw`: Shadoworlds, whose coins and keys are both
    /// cards: its one pocket tab, CARDS, lists both; it has no keyring tab). None for the
    /// other tabs.
    pub fn kinds(self, sw: bool) -> Option<&'static [ItemKind]> {
        match (self, sw) {
            (Tab::Purse, false) => Some(&[ItemKind::Coin]),
            (Tab::Keyring, false) => Some(&[ItemKind::Key]),
            (Tab::Purse, true) => Some(&[ItemKind::Coin, ItemKind::Key]),
            _ => None,
        }
    }

    /// Is it offered (`sw`: Shadoworlds has no keyring tab; `pockets`: CHEST STORAGE's purse
    /// and keyring)?
    pub fn offered(self, sw: bool, pockets: bool) -> bool {
        match self {
            Tab::Purse => pockets,
            Tab::Keyring => pockets && !sw,
            _ => true,
        }
    }

    /// Its picture: item icons laid over each other (type, icon, offset); `sw`: Shadoworlds'
    /// (crates, medi kits, a card and a keycard).
    pub fn picture(self, sw: bool) -> &'static [(&'static str, usize, (i32, i32))] {
        if sw {
            return match self {
                Tab::Storage => &[("tchest", 0, (0, -2)), ("tchest", 0, (8, 3))],
                Tab::Spells => &[("tbook", 0, (0, -1)), ("tbook", 0, (8, 2))],
                _ => &[("tcoin", 0, (0, -1)), ("tkey", 3, (8, 2))],
            };
        }
        match self {
            Tab::Storage => &[("tchest", 0, (0, 0)), ("tchest", 0, (8, 2))],
            // the second book a little higher: in line, the two read as one long book
            Tab::Spells => &[("tbook", 0, (0, 1)), ("tbook", 0, (8, -2))],
            Tab::Purse => &[
                ("tcoin", 0, (1, 3)),
                ("tcoin", 1, (7, 3)),
                ("tcoin", 2, (4, -1)),
            ],
            // a gold and a silver key side by side, across their diagonal (along it they read
            // as one key slotted into the other)
            Tab::Keyring => &[("tkey", 0, (0, 2)), ("tkey", 5, (6, -1))],
        }
    }
}

/// Member `m`'s purse (`kinds` coins) or keyring (keys; Shadoworlds' CARDS: both): one entry
/// per kind of item, in the order first put away, with how many and the pocket index of the
/// newest (the one a click takes out). Coins go by their picture (gold, silver, copper),
/// keys by picture and code.
pub(crate) fn pocket_rows(world: &World, m: usize, kinds: &[ItemKind]) -> Vec<(usize, usize)> {
    let Some(mb) = world
        .party
        .get(m)
        .filter(|mb| mb.level == world.level.index)
    else {
        return Vec::new();
    };
    let mut rows: Vec<((String, u16, i32), usize, usize)> = Vec::new();
    for (k, &i) in mb.pocket.iter().enumerate() {
        let Some(o) = world
            .level
            .objects
            .get(i)
            .filter(|o| o.item_kind().is_some_and(|k| kinds.contains(&k)))
        else {
            continue;
        };
        let key = (o.type_name.clone(), o.frame, o.code);
        match rows.iter_mut().find(|r| r.0 == key) {
            Some(r) => {
                r.1 += 1;
                r.2 = k;
            }
            None => rows.push((key, 1, k)),
        }
    }
    rows.into_iter().map(|(_, n, k)| (k, n)).collect()
}

// ----------------------------------------------------------------------------------------
// The bake's art (`ui/inventory.json`; importer.md)

#[derive(Deserialize)]
struct Spec {
    images: HashMap<String, ImageSpec>,
    #[serde(default)]
    colours: HashMap<String, Vec<[u8; 3]>>,
    #[serde(default)]
    regions: HashMap<String, [i32; 4]>,
}

#[derive(Deserialize)]
struct ImageSpec {
    file: String,
}

/// The bake's inventory art: its pieces, the background (rope tiles are cut from it), the
/// named colours.
pub struct Art {
    images: HashMap<String, Image>,
    colours: HashMap<String, Vec<[u8; 3]>>,
    regions: HashMap<String, [i32; 4]>,
}

impl Art {
    /// The bake's inventory art, if it has some (Shadoworlds' isn't traced: ui.md).
    pub fn load(dir: &Path) -> Option<Art> {
        let text = std::fs::read_to_string(dir.join("ui/inventory.json")).ok()?;
        let spec: Spec = match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ui/inventory.json: {e}; the sheets are drawn plain");
                return None;
            }
        };
        let images = spec
            .images
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), load_png(&dir.join(&v.file)).ok()?)))
            .collect();
        Some(Art {
            images,
            colours: spec.colours,
            regions: spec.regions,
        })
    }

    fn image(&self, name: &str) -> Option<&Image> {
        self.images.get(name)
    }

    /// Colour `name` (its `k`th for a list such as `member`).
    fn colour(&self, name: &str, k: usize) -> Option<[u8; 3]> {
        let l = self.colours.get(name)?;
        l.get(k).or(l.first()).copied()
    }
}

/// The colours a sheet is drawn in: the bake's, else ours (close to retail's).
#[derive(Clone, Copy)]
struct Ink {
    clear: [u8; 3],
    label: [u8; 3],
    value: [u8; 3],
    low: [u8; 3],
    high: [u8; 3],
    item: [u8; 3],
    food: [u8; 3],
    water: [u8; 3],
    force: [u8; 3],
    bar_low: [u8; 3],
    member: [u8; 3],
    /// The plain frames, without art.
    rope: [u8; 3],
}

impl Ink {
    fn of(art: Option<&Art>, member: usize) -> Ink {
        let c = |name: &str, k: usize, d: [u8; 3]| art.and_then(|a| a.colour(name, k)).unwrap_or(d);
        Ink {
            clear: c("clear", 0, [0, 0, 0]),
            label: c("label", 0, [218, 255, 255]),
            value: c("value", 0, [182, 182, 145]),
            low: c("value_low", 0, [218, 182, 109]),
            high: c("value_high", 0, [182, 72, 0]),
            item: c("item_name", 0, [182, 145, 72]),
            food: c("bar_food", 0, [72, 109, 36]),
            water: c("bar_water", 0, [36, 72, 145]),
            force: c("bar_force", 0, [182, 145, 72]),
            bar_low: c("bar_low", 0, [182, 72, 0]),
            member: c("member", member, [182, 182, 145]),
            rope: [145, 109, 36],
        }
    }
}

// ----------------------------------------------------------------------------------------
// Placement

/// A sheet's size in retail pixels for `font`: `W` × `H` with retail's small font (6 pixels
/// a character); a wider font (the 8×8 one, Shadoworlds) stretches the whole layout by its
/// advance, so its text keeps to its places.
pub fn size(font: Option<&Font>, compact: bool) -> (i32, i32) {
    let u = unit(font);
    let h = if compact { H_COMPACT } else { H };
    (W * u / 6, h * u / 6)
}

/// The layout's unit: the font's advance, at least the small font's 6.
fn unit(font: Option<&Font>) -> i32 {
    font.map_or(6, |f| f.advance().max(f.height())).max(6)
}

/// The room a sheet has, in window pixels, on a `window`-sized window: its quarter less the
/// margin at the window's edge and half the gap between the quarters; `corners`: one per
/// corner (the player panels' corners layout), else one sheet alone in the top-left corner
/// (no panel art: Shadoworlds), which may reach down the window's left half.
pub fn room((ww, wh): (u32, u32), corners: bool) -> (i32, i32) {
    let (ww, wh) = (ww as i32, wh as i32);
    let w = ww / 2 - HALF_GAP - MARGIN;
    let h = if corners {
        wh / 2 - HALF_GAP - MARGIN
    } else {
        wh - 2 * MARGIN
    };
    (w, h)
}

/// The largest whole scale (at least 1) at which a sheet of `(sw, sh)` retail pixels
/// (`size`) fits its `room`: the cap on the Auto player panel scale (`settings::Scales`).
pub fn fit(window: (u32, u32), (sw, sh): (i32, i32), corners: bool) -> u32 {
    let (w, h) = room(window, corners);
    (w / sw.max(1)).min(h / sh.max(1)).max(1) as u32
}

/// Where a member's sheet of `(sw, sh)` retail pixels (`size`) stands in place of its corner
/// panel `panel` (a window rect; without panel art a zero-size rect at the top-left margin):
/// its top-left window pixel and scale (screen pixels per retail pixel). Its outer edges are
/// the panel's (the window's corner, at the margin); it reaches toward the window's centre.
/// The scale is the player panel scale `scale`, kept small enough for the whole window (a
/// large chosen scale; at Auto, `fit` keeps it inside its quarter).
pub fn place(
    panel: Rect4,
    (ww, wh): (u32, u32),
    scale: u32,
    (sw, sh): (i32, i32),
) -> (i32, i32, u32) {
    let (ww, wh) = (ww as i32, wh as i32);
    let (px, py, pw, ph) = panel;
    let left = 2 * px + pw < ww;
    let top = 2 * py + ph < wh;
    let whole = ((ww - 2 * MARGIN) / sw.max(1))
        .min((wh - 2 * MARGIN) / sh.max(1))
        .max(1) as u32;
    let scale = scale.clamp(1, whole);
    let (sw, sh) = (sw * scale as i32, sh * scale as i32);
    let x = if left { px } else { px + pw - sw };
    let y = if top { py } else { py + ph - sh };
    (x, y, scale)
}

// ----------------------------------------------------------------------------------------
// The sheets on the window

/// What the sheets show besides the world: the front end's state.
pub struct Input {
    /// The item on the cursor: its owner and place.
    pub held: Option<(usize, Place)>,
    pub cursor: Option<(f32, f32)>,
    /// The member whose giving reach decides which sheets are dimmed: the owner of the item
    /// on the cursor, else the leader.
    pub reach_of: usize,
    /// The FORCE scales held: the member, and whether its last step changed anything.
    pub force: Option<(usize, bool)>,
    /// A ring arrow held: the member and the direction.
    pub ring: Option<(usize, i32)>,
    /// Each member's leader ground, 0–1 (`player_panel::ground`, `Control::glow`): its
    /// sheet's ground and backdrop, as its panel's (D-V18).
    pub glow: Vec<f32>,
    /// Each member's damage numbers (`crate::damage`): the damage it dealt over its hand,
    /// the damage it took by its health bar.
    pub damage: Vec<Badges>,
}

/// One open (or closing) sheet.
struct Open {
    member: usize,
    /// Made on the first `update` (it needs the GPU).
    overlay: Option<Overlay>,
    zones: Vec<(Rect4, Target)>,
    /// How far open, 0–1, and whether it is opening (else closing).
    t: f32,
    opening: bool,
    dimmed: bool,
}

pub struct Sheets {
    art: Option<Art>,
    /// Shadoworlds' sheet (`sw_sheet`): its art and layout, in place of Shadowlands'.
    sw: Option<crate::sw_sheet::SwSheet>,
    /// The damage badges' art (the player panel's, `crate::damage`).
    badges: Option<damage::Art>,
    font: Option<Font>,
    sprites: Sprites,
    open: Vec<Open>,
    dir: PathBuf,
    format: ll_render::wgpu::TextureFormat,
    /// Show the XP lines (wizard mode, for debugging): retail shows only the levels.
    pub show_xp: bool,
    /// The compact layout (the DEBUG setting SHEET LAYOUT while it is tried out; design.md,
    /// Inventory: takes, storage and spells).
    pub compact: bool,
    /// The CHEST STORAGE Enhancement's purse and keyring: the compact sheet offers its PURSE and KEYRING tabs.
    pub pockets: bool,
    /// Each member's compact sheet's tab (STORAGE when not listed).
    tabs: Vec<(usize, Tab)>,
    /// Each member's first storage row shown (the compact layout).
    scroll: Vec<(usize, usize)>,
    /// Wheel movement not yet a whole row.
    wheel: f32,
    /// Seconds the sheets have been updated, for blinking.
    clock: f32,
}

impl Sheets {
    pub fn new(dir: &Path, format: ll_render::wgpu::TextureFormat) -> Sheets {
        Sheets {
            art: Art::load(dir),
            sw: crate::sw_sheet::SwSheet::load(dir),
            badges: damage::Art::load(dir),
            font: Font::load(dir),
            sprites: Sprites::new(dir),
            open: Vec::new(),
            dir: dir.to_path_buf(),
            format,
            show_xp: false,
            compact: false,
            pockets: true,
            tabs: Vec::new(),
            scroll: Vec::new(),
            wheel: 0.0,
            clock: 0.0,
        }
    }

    /// Member `m`'s first storage row shown.
    fn scrolled(&self, m: usize) -> usize {
        self.scroll
            .iter()
            .find(|&&(k, _)| k == m)
            .map_or(0, |&(_, r)| r)
    }

    fn set_scroll(&mut self, m: usize, first: usize) {
        self.scroll.retain(|&(k, _)| k != m);
        self.scroll.push((m, first));
    }

    /// Scroll member `m`'s storage by `n` rows (kept to its rows when next drawn).
    pub fn scroll_by(&mut self, m: usize, n: i32) {
        let first = (self.scrolled(m) as i32 + n).max(0) as usize;
        self.set_scroll(m, first);
    }

    /// The wheel moved by `d` (notches, up positive) with the pointer at window pixel `p`:
    /// over a compact sheet's storage section it scrolls the rows (a notch a row) instead of
    /// zooming the view; whether it did.
    pub fn wheel(&mut self, p: (f32, f32), (w, h): (u32, u32), d: f32) -> bool {
        if !self.compact {
            return false;
        }
        let u = unit(self.font.as_ref());
        let k = |v: i32| v * u / 6;
        let over = self.open.iter().find_map(|o| {
            let ov = o.overlay.as_ref().filter(|_| o.opening)?;
            let (x, y) = ov.point_at(p, w, h, 1.0)?;
            let over = match self.sw {
                Some(_) => crate::sw_sheet::over_storage(x, y),
                None => x < k(C_COLUMN) && y > k(C_MID),
            };
            over.then_some(o.member)
        });
        let Some(m) = over else { return false };
        self.wheel += d;
        while self.wheel.abs() >= 1.0 {
            let step = self.wheel.signum();
            self.wheel -= step;
            self.scroll_by(m, -step as i32);
        }
        true
    }

    /// Show member `m`'s tab `tab` (a pocket tab only with CHEST STORAGE); its list
    /// starts at the top.
    pub fn set_tab(&mut self, m: usize, tab: Tab) {
        if !tab.offered(self.sw.is_some(), self.pockets) {
            return;
        }
        if self.tab(m) != tab {
            self.set_scroll(m, 0);
        }
        self.tabs.retain(|&(k, _)| k != m);
        self.tabs.push((m, tab));
    }

    /// Member `m`'s compact sheet's tab (a pocket tab falls back to STORAGE without CHEST
    /// STORAGE).
    pub fn tab(&self, m: usize) -> Tab {
        let t = (self.tabs.iter().find(|&&(k, _)| k == m)).map_or(Tab::Storage, |&(_, t)| t);
        if t.offered(self.sw.is_some(), self.pockets) {
            t
        } else {
            Tab::Storage
        }
    }

    /// Does member `m`'s corner show its sheet (open or opening), in place of its panel?
    pub fn is_open(&self, m: usize) -> bool {
        self.open.iter().any(|o| o.member == m && o.opening)
    }

    /// A sheet's size in retail pixels (`size`).
    pub fn size(&self) -> (i32, i32) {
        match &self.sw {
            Some(_) => crate::sw_sheet::SIZE,
            None => size(self.font.as_ref(), self.compact),
        }
    }

    /// Is any sheet open?
    pub fn any_open(&self) -> bool {
        self.open.iter().any(|o| o.opening)
    }

    /// Flip member `m`'s corner: to its sheet, or back to its panel; whether it now shows
    /// the sheet.
    pub fn toggle(&mut self, m: usize) -> bool {
        let open = !self.is_open(m);
        self.set(m, open, false);
        open
    }

    /// Open or close member `m`'s sheet; `at_once`: no animation (a shot).
    pub fn set(&mut self, m: usize, open: bool, at_once: bool) {
        match self.open.iter_mut().find(|o| o.member == m) {
            Some(o) => {
                o.opening = open;
                if at_once {
                    o.t = if open { 1.0 } else { 0.0 };
                }
            }
            None if open => {
                self.open.push(Open {
                    member: m,
                    overlay: None,
                    zones: Vec::new(),
                    t: if at_once { 1.0 } else { 0.0 },
                    opening: true,
                    dimmed: false,
                });
            }
            None => {}
        }
    }

    /// Close every sheet; whether one was open.
    pub fn close_all(&mut self) -> bool {
        let any = self.any_open();
        for o in &mut self.open {
            o.opening = false;
        }
        any
    }

    /// Compose and place the open sheets for this frame, `dt` seconds after the last.
    /// `panel_of(m)`: member `m`'s corner panel's window rect (None: no panel, the sheet
    /// stands in the top-left corner); `max_scale`: the player panel scale.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: &Gpu,
        world: &World,
        input: &Input,
        size: (u32, u32),
        panel_of: &dyn Fn(usize) -> Option<Rect4>,
        max_scale: u32,
        dt: f32,
    ) {
        self.open.retain(|o| o.opening || o.t > 0.0);
        self.open.retain(|o| o.member < world.party.len());
        self.clock = (self.clock + dt) % (2.0 * BLINK);
        let dims = self.size();
        for k in 0..self.open.len() {
            let (m, opening) = (self.open[k].member, self.open[k].opening);
            let step = dt / OPEN_TIME;
            let o = &mut self.open[k];
            o.t = if opening {
                (o.t + step).min(1.0)
            } else {
                (o.t - step).max(0.0)
            };
            let panel = panel_of(m).unwrap_or((MARGIN, MARGIN, 0, 0));
            let (x, y, scale) = place(panel, size, max_scale, dims);
            let ease = 1.0 - (1.0 - o.t) * (1.0 - o.t);
            // it grows out of its corner: the outer edges stay, the inner ones move out
            let grow = GROW_FROM + (1.0 - GROW_FROM) * ease;
            let s = scale as f32 * grow;
            let (fw, fh) = (dims.0 * scale as i32, dims.1 * scale as i32);
            let (gw, gh) = (dims.0 as f32 * s, dims.1 as f32 * s);
            let left = 2 * panel.0 + panel.2 < size.0 as i32;
            let top = 2 * panel.1 + panel.3 < size.1 as i32;
            let gx = if left { x } else { x + fw - gw.round() as i32 };
            let gy = if top { y } else { y + fh - gh.round() as i32 };
            if o.overlay.is_none() {
                match Overlay::new(gpu, &self.dir, self.format) {
                    Ok(ov) => o.overlay = Some(ov),
                    Err(e) => {
                        eprintln!("sheet: {e:#}");
                        continue;
                    }
                }
            }
            let ov = o.overlay.as_mut().unwrap();
            ov.anchor = Anchor::At(gx, gy);
            ov.scale = Some(s);
            let dimmed = m != input.reach_of && !world.can_give(input.reach_of, m);
            o.dimmed = dimmed;
            ov.opacity = ease * if dimmed { DIM_OPACITY } else { 1.0 };
            let hovered = input.cursor.and_then(|c| {
                let ov = self.open[k].overlay.as_ref()?;
                let (sx, sy) = ov.point_at(c, size.0, size.1, 1.0)?;
                zone_at(&self.open[k].zones, sx, sy)
            });
            let (mut c, zones) = self.compose(world, m, input, hovered, dimmed);
            if dimmed {
                grey(&mut c);
            }
            let o = &mut self.open[k];
            o.zones = zones;
            let Some(ov) = o.overlay.as_mut() else {
                continue;
            };
            ov.set_canvas(gpu, Some(&c));
            let clear = match &self.sw {
                Some(sw) => sw.clear(),
                None => Ink::of(self.art.as_ref(), 0).clear,
            };
            let fill = player_panel::ground(clear, input.glow.get(m).copied().unwrap_or(0.0));
            ov.backdrop = ov
                .rect(size.0, size.1, 1.0)
                .map(|r| player_panel::backdrop(r, scale, size, fill));
        }
    }

    /// Draw the sheets (under the corner panels and the cursor item).
    pub fn draw(&self, gpu: &Gpu, view: &ll_render::wgpu::TextureView, w: u32, h: u32) {
        for ov in self.open.iter().filter_map(|o| o.overlay.as_ref()) {
            ov.draw(gpu, view, w, h, 1.0);
        }
    }

    /// The window rects (x, y, w, h) of the sheets open or opening.
    pub fn open_rects(&self, (w, h): (u32, u32)) -> Vec<(f32, f32, f32, f32)> {
        (self.open.iter())
            .filter(|o| o.opening)
            .filter_map(|o| o.overlay.as_ref()?.rect(w, h, 1.0))
            .collect()
    }

    /// Is window pixel `p` on an open sheet (so a click there isn't a click on the world)?
    pub fn covers(&self, p: (f32, f32), (w, h): (u32, u32)) -> bool {
        self.open
            .iter()
            .any(|o| o.opening && o.overlay.as_ref().is_some_and(|v| v.contains(p, w, h, 1.0)))
    }

    /// The member whose open sheet window pixel `p` is on, whether it is dimmed, and what
    /// is there.
    pub fn hit(&self, p: (f32, f32), (w, h): (u32, u32)) -> Option<(usize, bool, Option<Target>)> {
        let o = self
            .open
            .iter()
            .find(|o| o.opening && o.overlay.as_ref().is_some_and(|v| v.contains(p, w, h, 1.0)))?;
        let (x, y) = o.overlay.as_ref()?.point_at(p, w, h, 1.0)?;
        Some((o.member, o.dimmed, zone_at(&o.zones, x, y)))
    }

    /// Member `m`'s sheet in retail pixels, and its zones.
    fn compose(
        &mut self,
        world: &World,
        m: usize,
        input: &Input,
        hovered: Option<Target>,
        dimmed: bool,
    ) -> (Canvas, Zones) {
        // Shadoworlds: its own sheet (`sw_sheet`), its storage scrolled as the compact
        // layout's
        if self.sw.is_some() {
            let tab = self.tab(m);
            let rows = match tab.kinds(true) {
                Some(kinds) => pocket_rows(world, m, kinds).len(),
                None => storage_rows(world, m, tab == Tab::Spells).len(),
            };
            let n = rows.saturating_sub(crate::sw_sheet::STORE_ROWS);
            let first = self.scrolled(m).min(n);
            self.set_scroll(m, first);
            let sw = self.sw.as_mut().unwrap();
            let (mut c, zones, marks) = sw.compose(
                world,
                m,
                input,
                hovered,
                first,
                (tab, self.pockets),
                dimmed,
                &mut self.sprites,
            );
            // the damage numbers, as Shadowlands' sheet's: dealt over the hand, taken by the
            // bars
            let pal = world.data.levels[world.level.index].palette;
            let shown = input.damage.get(m).copied().unwrap_or_default();
            if let Some(art) = self.badges.as_mut() {
                if let Some(b) = shown.dealt
                    && let Some(img) = art.badge(false, b.amount, pal)
                {
                    let (x, y) = marks.hand;
                    damage::blend(&mut c, &img, x, y - img.h - DEALT_ABOVE, b.opacity());
                }
                if let Some(b) = shown.taken
                    && let Some(img) = art.badge(true, b.amount, pal)
                {
                    // left-aligned on its opaque columns (the art has margins)
                    let (x, y) = marks.taken;
                    let left = damage::opaque_columns(&img).map_or(0, |(l, _)| l);
                    damage::blend(&mut c, &img, x - left, y - img.h / 2, b.opacity());
                }
            }
            return (c, zones);
        }
        // the compact layout's tab and scroll, kept to the rows there are
        let tab = self.tab(m);
        let first = match self.compact {
            true => {
                let rows = match tab.kinds(false) {
                    Some(kinds) => pocket_rows(world, m, kinds).len(),
                    None => storage_rows(world, m, tab == Tab::Spells).len(),
                };
                let n = rows.saturating_sub(C_ROWS);
                // the rows stay where the player scrolled them: a container hovered lights
                // its rows only where they are in sight (scrolling them in moved the rows
                // under an item being carried to a box)
                let first = self.scrolled(m).min(n);
                self.set_scroll(m, first);
                first
            }
            false => 0,
        };
        let font = self.font.take();
        let f = font.as_ref();
        let art = self.art.take();
        let a = art.as_ref();
        let mut d = Draw {
            c: {
                let (w, h) = self::size(f, self.compact);
                Canvas::new(w as u32, h as u32)
            },
            u: unit(f),
            zones: Vec::new(),
            art: a,
            font: f,
            sprites: &mut self.sprites,
            ink: Ink::of(a, art_member(world, m)),
            show_xp: self.show_xp,
            scroll: first,
            blink: self.clock >= BLINK,
            hand: (0, 0),
            health: None,
        };
        if self.compact {
            d.sheet_compact(world, m, input, hovered, dimmed, (tab, self.pockets));
        } else {
            d.sheet(world, m, input, hovered, dimmed);
        }
        // the damage numbers: dealt over the hand (where the player panel puts its badge
        // by its hand icon), taken just before the health bar (its picture's right edge
        // at the bar's start), over the label, so the HP figure on the bar stays readable
        let pal = world.data.levels[world.level.index].palette;
        let shown = input.damage.get(m).copied().unwrap_or_default();
        if let Some(art) = self.badges.as_mut() {
            if let Some(b) = shown.dealt
                && let Some(c) = art.badge(false, b.amount, pal)
            {
                let (x, y) = d.hand;
                damage::blend(&mut d.c, &c, x, y - DEALT_ABOVE, b.opacity());
            }
            if let Some(b) = shown.taken
                && let Some((x, y, _, h)) = d.health
                && let Some(c) = art.badge(true, b.amount, pal)
            {
                let right = damage::opaque_columns(&c).map_or(c.w, |(_, r)| r + 1);
                damage::blend(&mut d.c, &c, x - right, y + (h - c.h) / 2, b.opacity());
            }
        }
        let Draw { c, zones, .. } = d;
        self.art = art;
        self.font = font;
        (c, zones)
    }
}

/// The art member (colour) of member `m`: the quick-start template its sheet was made from
/// (`player_panel::Seat::for_party`'s rule).
fn art_member(world: &World, m: usize) -> usize {
    player_panel::Seat::for_party(world, m + 1)
        .get(m)
        .map_or(0, |s| s.art)
}

fn zone_at(zones: &[(Rect4, Target)], x: i32, y: i32) -> Option<Target> {
    zones
        .iter()
        .find(|((zx, zy, zw, zh), _)| x >= *zx && y >= *zy && x < zx + zw && y < zy + zh)
        .map(|&(_, t)| t)
}

/// A dimmed sheet: every colour greyed and darkened (the opacity drops too, `DIM_OPACITY`).
fn grey(c: &mut Canvas) {
    for y in 0..c.h {
        for x in 0..c.w {
            let [r, g, b, a] = c.pixel(x, y);
            if a == 0 {
                continue;
            }
            let l = (r as u32 * 3 + g as u32 * 6 + b as u32) / 10;
            let v = (l * 3 / 5) as u8;
            c.put(x, y, [v, v, v]);
            c.set_alpha(x, y, a);
        }
    }
}

/// One sheet being drawn.
struct Draw<'a> {
    c: Canvas,
    zones: Vec<(Rect4, Target)>,
    art: Option<&'a Art>,
    font: Option<&'a Font>,
    sprites: &'a mut Sprites,
    ink: Ink,
    /// The layout's unit (`unit`): positions are in sixths of it.
    u: i32,
    show_xp: bool,
    /// The first storage row shown (the compact layout).
    scroll: usize,
    /// The blinking's off phase.
    blink: bool,
    /// Where the hand's box and the health bar were drawn (canvas pixels: the box's
    /// top-left; the bar's x, y, w, h), for the damage numbers.
    hand: (i32, i32),
    health: Option<Rect4>,
}

impl Draw<'_> {
    /// The carried weight's colour: the value colour, red from `WEIGHT_WARN` of the limit,
    /// overloaded blinking between the two.
    fn weight_ink(&self, world: &World, m: usize) -> [u8; 3] {
        let mb = &world.party[m];
        let cap = world.rules.rules().party.capacity(mb.sheet.strength).max(1);
        let near = world.carried_weight(m) as f32 >= WEIGHT_WARN * cap as f32;
        if (mb.overloaded && self.blink) || !(near || mb.overloaded) {
            self.ink.value
        } else {
            WEIGHT_RED
        }
    }

    /// A layout length in canvas pixels.
    fn k(&self, v: i32) -> i32 {
        v * self.u / 6
    }

    /// A layout point in canvas pixels.
    fn p(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (self.k(x), self.k(y))
    }

    fn sheet(
        &mut self,
        world: &World,
        m: usize,
        input: &Input,
        hovered: Option<Target>,
        dimmed: bool,
    ) {
        // the translucent ground, as the player panel's outer fill (the leader's grey)
        let clear = player_panel::ground(self.ink.clear, input.glow.get(m).copied().unwrap_or(0.0));
        let (cw, ch) = (self.c.w, self.c.h);
        self.c.fill(0, 0, cw, ch, clear);
        for y in 0..ch {
            for x in 0..cw {
                self.c.set_alpha(x, y, OUTER_ALPHA);
            }
        }
        self.watermark(m);
        self.frames();
        let mb = &world.party[m];
        let here = mb.level == world.level.index;
        let held = input.held.filter(|&(hm, _)| hm == m).map(|(_, p)| p);
        // a drop target lights while an item is on the cursor, unless the sheet refuses it
        let lit = |t: Target| input.held.is_some() && !dimmed && hovered == Some(t);
        // the pack, the hand, the worn shield
        for (k, &p) in PACK.iter().enumerate() {
            let p = self.p(p);
            self.slot(
                world,
                m,
                k + 1,
                p,
                "slot_frame",
                held,
                lit(Target::Slot(k + 1)),
                here,
            );
        }
        let hand = self.p(HAND_AT);
        self.hand = hand;
        self.slot(
            world,
            m,
            HAND,
            hand,
            "slot_frame",
            held,
            lit(Target::Slot(HAND)),
            here,
        );
        let shield_lit = lit(Target::Slot(ARMOUR_SLOT));
        let shield = self.p(SHIELD_AT);
        self.slot(
            world,
            m,
            ARMOUR_SLOT,
            shield,
            "slot_frame_portrait",
            held,
            shield_lit,
            here,
        );
        // the ring's arrows
        for (k, (name, n)) in [("ring_forward", 1), ("ring_back", -1)]
            .into_iter()
            .enumerate()
        {
            let (x, y) = self.p(RING_AT[k]);
            let on = input.ring == Some((m, n));
            let img = if on {
                format!("{name}_lit")
            } else {
                name.to_string()
            };
            if !self.piece(&img, x, y) {
                let label = if n > 0 { "^" } else { "V" };
                self.text(
                    x + 5,
                    y,
                    label,
                    if on { self.ink.label } else { self.ink.value },
                );
            }
            let (w, h) = (self.k(16), self.k(6));
            self.zones.push(((x, y, w, h), Target::Ring(n)));
        }
        // the FORCE scales: level, or filling or draining the hand item while held and acting
        let force = match input.force {
            Some((fm, true)) if fm == m => {
                let into = world
                    .slot_object(m, HAND)
                    .and_then(|o| o.item_kind())
                    .is_some_and(|k| matches!(k, ItemKind::Book | ItemKind::Scroll));
                if into { "force_fill" } else { "force_drain" }
            }
            _ => "force",
        };
        let (fx, fy) = self.p(FORCE_AT);
        let (fw, fh) = (self.k(32), self.k(16));
        if !self.piece(force, fx, fy) {
            self.button(
                fx,
                fy,
                fw,
                fh,
                "FORCE",
                input.force.is_some_and(|(fm, _)| fm == m),
            );
        }
        self.zones.push(((fx, fy, fw, fh), Target::Force));
        self.containers(world, m, held, &lit, here);
        self.item_line(world, m, held, hovered, here, ITEM_AT, None);
        self.stats(world, m, STATS_AT, false);
        self.totals(world, m);
        // the eye and the mouth
        let (sx, sy) = self.p(SLEEP_AT);
        let eye = if mb.asleep { "sleep_asleep" } else { "sleep" };
        let b = self.k(16);
        if !self.piece(eye, sx, sy) {
            self.button(sx, sy, b, b, "Z", mb.asleep);
        }
        self.zones.push(((sx, sy, b, b), Target::Sleep));
        let (mx, my) = self.p(MOUTH_AT);
        let eating = input
            .held
            .is_some_and(|(hm, p)| crate::cursor::edible(world, hm, p))
            && hovered == Some(Target::Mouth);
        let mouth = if eating { "mouth_eating" } else { "mouth" };
        let mw = if self.piece(mouth, mx, my) {
            b
        } else {
            self.button(mx, my, self.k(24), b, "EAT", eating);
            self.k(24)
        };
        self.zones.push(((mx, my, mw, b), Target::Mouth));
        // the name and state
        let (nx, ny) = self.p(NAME_AT);
        let name = mb.sheet.name.to_uppercase();
        let member = self.ink.member;
        self.text(nx, ny, &name, member);
        let state = match mb.life {
            Life::Dying(_) => "DYING",
            Life::Dead => "DEAD",
            Life::Reviving(_) => "REVIVING",
            Life::Alive if !here => "AWAY",
            Life::Alive if mb.asleep => "ASLEEP",
            Life::Alive if mb.attack.is_some() => "ATTACKING",
            Life::Alive => "",
        };
        let high = self.ink.high;
        self.text(nx, ny + self.k(ROW) + 1, state, high);
        // the name strip stands for the member's panel: lit as a drop target (the panel's
        // drop: eat or drink, else into the hand)
        let (zx, zy, zw, zh) = MEMBER_ZONE;
        let zone = (self.k(zx), self.k(zy), self.k(zw), self.k(zh));
        if lit(Target::Member) {
            let label = self.ink.label;
            self.outline(zone.0, zone.1, zone.2, zone.3, label);
        }
        self.zones.push((zone, Target::Member));
    }

    /// The compact layout (design.md, Inventory: takes, storage and spells; tried out behind
    /// the DEBUG setting SHEET LAYOUT): the same footprint as retail's, rearranged. A strip
    /// across the top with the eye, the mouth, the name and state and the weight; on the
    /// left the pack in a 5×3 grid in reading order (the ring runs along it from the hand)
    /// with the ring's arrows beside it, and under it the STORAGE | SPELLS section: a row
    /// of six boxes per chest (or per book: its pages) the member carries, in ring order,
    /// three rows shown, a scrollbar beside them when there are more; on the right the
    /// shield, the hand and the FORCE scales, the item line, the stats folded to four lines
    /// and the bars. Only the row of a chest or book in the hand takes items yet (its boxes
    /// are retail's container boxes); the others show what is in them.
    fn sheet_compact(
        &mut self,
        world: &World,
        m: usize,
        input: &Input,
        hovered: Option<Target>,
        dimmed: bool,
        (tab, pockets): (Tab, bool),
    ) {
        let spells = tab == Tab::Spells;
        let clear = player_panel::ground(self.ink.clear, input.glow.get(m).copied().unwrap_or(0.0));
        let (cw, ch) = (self.c.w, self.c.h);
        self.c.fill(0, 0, cw, ch, clear);
        for y in 0..ch {
            for x in 0..cw {
                self.c.set_alpha(x, y, OUTER_ALPHA);
            }
        }
        self.watermark(m);
        // the frames: around, under the top strip, between the columns, under the pack,
        // under the item line
        let (strip, col, mid, right) = (
            self.k(C_STRIP),
            self.k(C_COLUMN),
            self.k(C_MID),
            self.k(C_RIGHT),
        );
        for (x, y, len, across) in [
            (0, 0, cw, true),
            (0, ch - 2, cw, true),
            (0, 0, ch, false),
            (cw - 2, 0, ch, false),
            (0, strip, cw, true),
            (col, strip, ch - strip, false),
            (0, mid, col, true),
            (col, right, cw - col, true),
        ] {
            self.rope(x, y, len, across);
        }
        let mb = &world.party[m];
        let here = mb.level == world.level.index;
        let held = input.held.filter(|&(hm, _)| hm == m).map(|(_, p)| p);
        let lit = |t: Target| input.held.is_some() && !dimmed && hovered == Some(t);
        // the top strip: the eye, the mouth, the name and state, the weight
        let b = self.k(16);
        let (sx, sy) = self.p(C_SLEEP);
        let eye = if mb.asleep { "sleep_asleep" } else { "sleep" };
        if !self.piece(eye, sx, sy) {
            self.button(sx, sy, b, b, "Z", mb.asleep);
        }
        self.zones.push(((sx, sy, b, b), Target::Sleep));
        let (mx, my) = self.p(C_MOUTH);
        let eating = input
            .held
            .is_some_and(|(hm, p)| crate::cursor::edible(world, hm, p))
            && hovered == Some(Target::Mouth);
        let mouth = if eating { "mouth_eating" } else { "mouth" };
        // without art a labelled box, as wide as the retail layout's
        let mw = if self.piece(mouth, mx, my) {
            b
        } else {
            self.button(mx, my, self.k(24), b, "EAT", eating);
            self.k(24)
        };
        self.zones.push(((mx, my, mw, b), Target::Mouth));
        let (nx, ny) = self.p(C_NAME);
        let nx = nx.max(mx + mw + self.k(3));
        let name = mb.sheet.name.to_uppercase();
        let member = self.ink.member;
        self.text(nx, ny, &name, member);
        let state = match mb.life {
            Life::Dying(_) => "DYING",
            Life::Dead => "DEAD",
            Life::Reviving(_) => "REVIVING",
            Life::Alive if !here => "AWAY",
            Life::Alive if mb.asleep => "ASLEEP",
            Life::Alive if mb.attack.is_some() => "ATTACKING",
            Life::Alive => "",
        };
        let high = self.ink.high;
        let gap = self.font.map_or(0, |f| f.width(&name) + f.width("  "));
        self.text(nx + gap, ny, state, high);
        let p = &world.rules.rules().party;
        let kg = |u: i32| u as f32 / p.weight_units_per_kg as f32;
        let weight = format!(
            "{:.1}/{:.1} KG",
            kg(world.carried_weight(m)),
            kg(p.capacity(mb.sheet.strength))
        );
        let ink = self.weight_ink(world, m);
        self.text_right(cw - self.k(4), ny, &weight, ink);
        let zone = (nx - 2, self.k(2), self.k(C_MEMBER_W), strip - self.k(2));
        if lit(Target::Member) {
            let label = self.ink.label;
            self.outline(zone.0, zone.1, zone.2, zone.3, label);
        }
        self.zones.push((zone, Target::Member));
        // the storage's rows (the chests or the books carried, in ring order, and the slot
        // each is in, directly or in a chest), and the link the pointer makes, one way: a
        // container hovered lights its rows, a box hovered its container's slot
        let rows = if tab.pocket() {
            Vec::new()
        } else {
            storage_rows(world, m, spells)
        };
        let linked_rows = match hovered {
            Some(Target::Slot(s)) => Some(s),
            _ => None,
        };
        let linked_slot = match hovered {
            Some(Target::Store(c, _)) => rows.iter().find(|&&(r, _)| r == c).map(|&(_, s)| s),
            _ => None,
        };
        // the pack, in reading order, and the ring's arrows beside it
        for k in 0..15 {
            let at = (
                C_GRID.0 + C_PITCH.0 * (k % 5) as i32,
                C_PACK_Y + C_PITCH.1 * (k / 5) as i32,
            );
            let at = self.p(at);
            let (on, link) = (lit(Target::Slot(k + 1)), linked_slot == Some(k + 1));
            self.slot_linked(world, m, k + 1, at, "slot_frame", held, on, link, here);
        }
        for (k, (name, n)) in [("ring_forward", 1), ("ring_back", -1)]
            .into_iter()
            .enumerate()
        {
            let (x, y) = self.p(C_RING[k]);
            let on = input.ring == Some((m, n));
            let img = if on {
                format!("{name}_lit")
            } else {
                name.to_string()
            };
            if !self.piece(&img, x, y) {
                let label = if n > 0 { "^" } else { "V" };
                self.text(
                    x + 5,
                    y,
                    label,
                    if on { self.ink.label } else { self.ink.value },
                );
            }
            let (w, h) = (self.k(16), self.k(6));
            self.zones.push(((x, y, w, h), Target::Ring(n)));
        }
        // the shield, the hand, the FORCE scales
        let shield = self.p(C_SHIELD);
        let shield_lit = lit(Target::Slot(ARMOUR_SLOT));
        self.slot(
            world,
            m,
            ARMOUR_SLOT,
            shield,
            "slot_frame_portrait",
            held,
            shield_lit,
            here,
        );
        let hand = self.p(C_HAND);
        self.hand = hand;
        let (on, link) = (lit(Target::Slot(HAND)), linked_slot == Some(HAND));
        self.slot_linked(world, m, HAND, hand, "slot_frame", held, on, link, here);
        let force = match input.force {
            Some((fm, true)) if fm == m => {
                let into = world
                    .slot_object(m, HAND)
                    .and_then(|o| o.item_kind())
                    .is_some_and(|k| matches!(k, ItemKind::Book | ItemKind::Scroll));
                if into { "force_fill" } else { "force_drain" }
            }
            _ => "force",
        };
        let (fx, fy) = self.p(C_FORCE);
        let (fw, fh) = (self.k(32), self.k(16));
        if !self.piece(force, fx, fy) {
            self.button(
                fx,
                fy,
                fw,
                fh,
                "FORCE",
                input.force.is_some_and(|(fm, _)| fm == m),
            );
        }
        self.zones.push(((fx, fy, fw, fh), Target::Force));
        // the tabs and their section: STORAGE, SPELLS, PURSE, KEYRING
        self.tabs(tab, pockets, &lit, input.held.is_some());
        match tab.kinds(false) {
            Some(kinds) => self.pocket(world, m, held, &lit, here, kinds),
            None => self.storage(world, m, held, &lit, here, spells, &rows, linked_rows),
        }
        // a storage box or a pocket's row: the item in it; a tab: its name
        let stored = match hovered {
            Some(Target::Store(c, k)) => world.content(c, k),
            Some(Target::Pocket(Some(k))) => world.item_at(m, Place::Pocket(k)),
            _ => None,
        };
        if let Some(Target::Tab(t)) = hovered {
            let (x, y) = self.p(C_ITEM);
            let ink = self.ink.item;
            self.text(x, y, t.name(), ink);
        } else {
            self.item_line(world, m, held, hovered, here, C_ITEM, stored);
        }
        self.stats(world, m, C_STATS, true);
    }

    /// The storage's scrollbar, when its `n_rows` rows don't all show (`first` the first
    /// shown): an arrow at each end (a row up, a row down; dim where the rows end), between
    /// them a track with a thumb for the rows shown.
    fn scrollbar(&mut self, n_rows: usize, first: usize) {
        // the scrollbar: an arrow at each end (a row up, a row down; dim where the rows
        // end), between them a track with a thumb for the rows shown
        if n_rows > C_ROWS {
            let (bx, by) = self.p(C_SCROLL);
            let (bw, bh) = (self.k(5), self.k(C_PITCH.1 * C_ROWS as i32 - 1));
            let ah = (bw + 1) / 2;
            let n = n_rows as i32;
            let last = (n - C_ROWS as i32).max(1);
            let (rope, label) = (self.ink.rope, self.ink.label);
            let up = if first > 0 { label } else { rope };
            let down = if (first as i32) < last { label } else { rope };
            for r in 0..ah {
                let w = 2 * r + 1 + (1 - bw % 2);
                let x = bx + (bw - w) / 2;
                self.c.fill(x, by + r, w, 1, up);
                self.c.fill(x, by + bh - 1 - r, w, 1, down);
            }
            let (ty0, th0) = (by + ah + 2, bh - 2 * (ah + 2));
            self.outline(bx, ty0, bw, th0, rope);
            let th = (th0 * C_ROWS as i32 / n).max(3);
            let ty = (th0 - th) * first as i32 / last;
            self.c.fill(bx + 1, ty0 + 1 + ty, bw - 2, th - 2, label);
            // the arrows and the track's upper half scroll up a row, its lower half down
            let half = bh / 2;
            self.zones
                .push(((bx - 1, by - 1, bw + 2, half + 1), Target::Scroll(-1)));
            self.zones.push((
                (bx - 1, by + half, bw + 2, bh - half + 1),
                Target::Scroll(1),
            ));
        }
    }

    /// The compact layout's tabs (design.md, Playtest round two): pictures made of item icons
    /// (two chests, two books, three coins, two keys), each in a box framed in the rope's
    /// colour, the shown one's in the label colour; the purse and keyring only with CHEST
    /// STORAGE (`pockets`). With an item on the cursor (`carrying`) the purse and keyring
    /// are drop targets, lit under the pointer.
    fn tabs(&mut self, shown: Tab, pockets: bool, lit: &dyn Fn(Target) -> bool, carrying: bool) {
        let (tx, ty) = self.p(C_TABS);
        let (bw, bh) = (self.k(TAB_W), self.k(TAB_H));
        let mut x = tx;
        for t in Tab::ALL.into_iter().filter(|t| t.offered(false, pockets)) {
            let ink = if t == shown || (carrying && t.pocket() && lit(Target::Tab(t))) {
                self.ink.label
            } else {
                self.ink.rope
            };
            self.outline(x, ty, bw, bh, ink);
            for &(name, k, (dx, dy)) in t.picture(false) {
                // the icons at their own size, laid over each other
                let (ix, iy) = (x + 1 + self.k(dx), ty + 1 + self.k(dy));
                if let Some(img) = self.sprites.icon(name, k) {
                    self.c.image(img, ix, iy);
                }
            }
            self.zones.push(((x, ty, bw, bh), Target::Tab(t)));
            x += bw + self.k(TAB_GAP);
        }
    }

    /// The compact layout's PURSE or KEYRING (`kind`: coins or keys in member `m`'s pocket):
    /// a row per kind of item, its newest's icon in a box and "3X GOLD COIN" beside it,
    /// three rows shown, the storage's scrollbar beside them when there are more. A click on a
    /// row takes the newest out onto the cursor (`Target::Pocket`); an item put away anywhere
    /// on the list goes in at the end.
    fn pocket(
        &mut self,
        world: &World,
        m: usize,
        held: Option<Place>,
        lit: &dyn Fn(Target) -> bool,
        here: bool,
        kinds: &[ItemKind],
    ) {
        if !here {
            return;
        }
        let rows = pocket_rows(world, m, kinds);
        let first = self.scroll.min(rows.len().saturating_sub(C_ROWS));
        let held_item = held.and_then(|p| world.item_at(m, p));
        let (gx, gy) = self.p((C_GRID.0, C_STORE_Y));
        let (lw, lh) = (
            self.k(C_SCROLL.0 - C_GRID.0 - 2),
            self.k(C_PITCH.1 * C_ROWS as i32),
        );
        if lit(Target::Pocket(None)) {
            let ink = self.ink.label;
            self.outline(gx - 1, gy - 1, lw + 2, lh + 1, ink);
        }
        if rows.is_empty() {
            let ink = self.ink.rope;
            let note = if kinds == [ItemKind::Coin] {
                "NO COINS PUT AWAY"
            } else {
                "NO KEYS PUT AWAY"
            };
            self.text(gx, gy + self.k(6), note, ink);
        }
        for (v, &(k, n)) in rows.iter().enumerate().skip(first).take(C_ROWS) {
            let r = (v - first) as i32;
            let (x, y) = self.p((C_GRID.0, C_STORE_Y + C_PITCH.1 * r));
            if !self.piece("slot_frame", x, y) {
                let rope = self.ink.rope;
                corners(&mut self.c, x - 1, y - 1, 18, 18, rope);
            }
            let Some(i) = world.item_at(m, Place::Pocket(k)) else {
                continue;
            };
            self.item(world, m, i, (x, y), held_item == Some(i));
            let name = world.name_of(i).unwrap_or_default().to_uppercase();
            let ink = self.ink.item;
            let ty = y + (self.k(16) - self.k(ROW)) / 2;
            self.text(x + self.k(20), ty, &format!("{n}X {name}"), ink);
            self.zones
                .push(((x, y, lw, self.k(16)), Target::Pocket(Some(k))));
        }
        // the list's whole area takes a drop: pushed after the rows, as the first zone
        // under the pointer wins (`zone_at`), so a row is still a row
        self.zones.push(((gx, gy, lw, lh), Target::Pocket(None)));
        self.scrollbar(rows.len(), first);
    }

    /// The compact layout's lower left: the tabs, then a row of six boxes for each chest
    /// (STORAGE) or book (SPELLS) member `m` carries, in ring order (the hand first), three
    /// rows shown, a scrollbar beside them when there are more. The row of the chest or book
    /// in the hand is live (retail's container boxes, `Target::Content`), with a book's
    /// current page marked; the others show their items.
    #[allow(clippy::too_many_arguments)]
    fn storage(
        &mut self,
        world: &World,
        m: usize,
        held: Option<Place>,
        lit: &dyn Fn(Target) -> bool,
        here: bool,
        spells: bool,
        rows: &[(usize, usize)],
        linked: Option<usize>,
    ) {
        if !here {
            return;
        }
        let hand = world.slot(m, HAND);
        let n = world.rules.rules().items.container_slots.min(6);
        let first = self.scroll.min(rows.len().saturating_sub(C_ROWS));
        let held_item = held.and_then(|p| world.item_at(m, p));
        for (v, &(c, slot)) in rows.iter().enumerate().skip(first).take(C_ROWS) {
            let r = v - first;
            let live = Some(c) == hand;
            let page = (live && spells)
                .then(|| {
                    world
                        .book_page(c)
                        .map(|_| world.level.objects[c].page as usize)
                })
                .flatten();
            for k in 0..n {
                let at = (
                    C_GRID.0 + C_PITCH.0 * k as i32,
                    C_STORE_Y + C_PITCH.1 * r as i32,
                );
                let (x, y) = self.p(at);
                // a drop target lit, else a book's current page, else the link
                let ink = if lit(Target::Store(c, k)) {
                    Some(self.ink.label)
                } else if page == Some(k) {
                    Some(self.ink.high)
                } else if linked == Some(slot) {
                    Some(LINK)
                } else {
                    None
                };
                let drawn = match ink {
                    Some(ink) => self.tinted("slot_frame", x, y, ink),
                    None => self.piece("slot_frame", x, y),
                };
                if !drawn {
                    let rope = self.ink.rope;
                    corners(&mut self.c, x - 1, y - 1, 18, 18, ink.unwrap_or(rope));
                }
                if let Some(i) = world.content(c, k) {
                    self.item(world, m, i, (x, y), held_item == Some(i));
                }
                self.zones.push(((x, y, 16, 16), Target::Store(c, k)));
            }
        }
        self.scrollbar(rows.len(), first);
    }

    /// The rope frames: around the sheet, between its columns and their panes (tiles cut
    /// from the background's ropes; plain lines without art).
    fn frames(&mut self) {
        let (w, h) = (self.c.w, self.c.h);
        let (col, left, right) = (self.k(COLUMN), self.k(LEFT_RULE), self.k(RIGHT_RULE));
        let edges = [
            (0, 0, w, true),
            (0, h - 2, w, true),
            (0, left, col, true),
            (col, right, w - col, true),
            (0, 0, h, false),
            (w - 2, 0, h, false),
            (col, 0, h, false),
        ];
        for (x, y, len, across) in edges {
            self.rope(x, y, len, across);
        }
    }

    /// A rope `len` long from (x, y), across or down, 2 pixels thick.
    fn rope(&mut self, x: i32, y: i32, len: i32, across: bool) {
        let tile = self.art.and_then(|a| {
            let key = if across { "rope_h" } else { "rope_v" };
            Some((a.image("background")?, *a.regions.get(key)?))
        });
        let Some((bg, [tx, ty, tw, th])) = tile else {
            let rope = self.ink.rope;
            if across {
                self.c.fill(x, y, len, 2, rope);
            } else {
                self.c.fill(x, y, 2, len, rope);
            }
            return;
        };
        for k in 0..len {
            let (ox, oy) = if across { (k % tw, 0) } else { (0, k % th) };
            for j in 0..if across { th } else { tw } {
                let (sx, sy) = if across {
                    (tx + ox, ty + j)
                } else {
                    (tx + j, ty + oy)
                };
                let i = ((sy * bg.w as i32 + sx) * 4) as usize;
                let px = &bg.rgba[i..i + 4];
                if px[3] < 128 || px[..3] == [0, 0, 0] {
                    continue;
                }
                let (dx, dy) = if across {
                    (x + k, y + j)
                } else {
                    (x + j, y + k)
                };
                self.c.put(dx, dy, [px[0], px[1], px[2]]);
            }
        }
    }

    /// Piece `name` of the art at (x, y); false if the bake has none.
    fn piece(&mut self, name: &str, x: i32, y: i32) -> bool {
        match self.art.and_then(|a| a.image(name)) {
            Some(img) => {
                self.c.image(img, x, y);
                true
            }
            None => false,
        }
    }

    /// The worn shield's frame's lighter beige (its piece's brightest pixel), for the
    /// hand's marker between the pack slots.
    fn light_ink(&self) -> [u8; 3] {
        self.art
            .and_then(|a| a.image("slot_frame_portrait"))
            .and_then(|img| {
                img.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] > 127)
                    .max_by_key(|p| p[0] as u32 + p[1] as u32 + p[2] as u32)
                    .map(|p| [p[0], p[1], p[2]])
            })
            .unwrap_or(self.ink.label)
    }

    /// Piece `name` in one colour (a lit frame).
    fn tinted(&mut self, name: &str, x: i32, y: i32, ink: [u8; 3]) -> bool {
        let Some(img) = self.art.and_then(|a| a.image(name)) else {
            return false;
        };
        for yy in 0..img.h as i32 {
            for xx in 0..img.w as i32 {
                if img.rgba[((yy * img.w as i32 + xx) * 4 + 3) as usize] >= 128 {
                    self.c.put(x + xx, y + yy, ink);
                }
            }
        }
        true
    }

    /// A plain box with a label (no art): its outline, lit or not.
    fn button(&mut self, x: i32, y: i32, w: i32, h: i32, label: &str, on: bool) {
        let ink = if on { self.ink.label } else { self.ink.rope };
        self.outline(x, y, w, h, ink);
        let tw = self.font.map_or(0, |f| f.width(label));
        let th = self.font.map_or(0, |f| f.height());
        self.text(x + (w - tw) / 2 + 1, y + (h - th) / 2 + 1, label, ink);
    }

    fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3]) {
        self.c.fill(x, y, w, 1, ink);
        self.c.fill(x, y + h - 1, w, 1, ink);
        self.c.fill(x, y, 1, h, ink);
        self.c.fill(x + w - 1, y, 1, h, ink);
    }

    fn text(&mut self, x: i32, y: i32, s: &str, ink: [u8; 3]) {
        self.c.text(self.font, x, y, s, ink);
    }

    /// Member `m`'s number (1–4), large and faint in its colour across the sheet's ground,
    /// under everything else (design.md, Playtest round two: members by number, keys 1–4).
    fn watermark(&mut self, m: usize) {
        let Some(f) = self.font else { return };
        let digit = (m + 1).to_string();
        // the glyph's rows less the gap under it
        let rows = (f.height() - 1).max(1);
        let scale = (self.c.h * WATERMARK_HEIGHT / 100 / rows).max(1);
        let (w, h) = (f.width(&digit) * scale, rows * scale);
        let at = ((self.c.w - w) / 2, (self.c.h - h) / 2);
        let ink = self.ink.member;
        self.c
            .text_mixed(self.font, at, &digit, ink, (scale, WATERMARK_MIX));
    }

    /// `s` ending at x (right-aligned).
    fn text_right(&mut self, x: i32, y: i32, s: &str, ink: [u8; 3]) {
        let w = self.font.map_or(0, |f| f.width(s));
        self.text(x - w, y, s, ink);
    }

    /// Member `m`'s slot `s` at `p`: its frame (lit as a drop target), its item (faded while
    /// on the cursor), and its zone.
    #[allow(clippy::too_many_arguments)]
    fn slot(
        &mut self,
        world: &World,
        m: usize,
        s: usize,
        (x, y): (i32, i32),
        frame: &str,
        held: Option<Place>,
        lit: bool,
        here: bool,
    ) {
        self.slot_linked(world, m, s, (x, y), frame, held, lit, false, here);
    }

    /// `slot`, its frame in `LINK` when `link` (a container linked to its storage row).
    #[allow(clippy::too_many_arguments)]
    fn slot_linked(
        &mut self,
        world: &World,
        m: usize,
        s: usize,
        (x, y): (i32, i32),
        frame: &str,
        held: Option<Place>,
        lit: bool,
        link: bool,
        here: bool,
    ) {
        let drawn = if lit || link {
            let ink = if lit { self.ink.label } else { LINK };
            self.tinted(frame, x, y, ink)
        } else {
            self.piece(frame, x, y)
        };
        if !drawn {
            let ink = match (lit, link) {
                (true, _) => self.ink.label,
                (_, true) => LINK,
                _ => self.ink.rope,
            };
            corners(&mut self.c, x - 1, y - 1, 18, 18, ink);
        }
        // FIXED INVENTORY ORDER: the hand floats between two pack slots; the corners of
        // theirs facing it wear the worn shield's lighter beige (the user, 2026-12-20)
        if let Some((before, after)) = world.ring_gap(m).filter(|_| here && s != HAND) {
            let ink = self.light_ink();
            if before == Some(s) {
                half_corners(&mut self.c, x - 1, y - 1, 18, 18, ink, true);
            }
            if after == Some(s) {
                half_corners(&mut self.c, x - 1, y - 1, 18, 18, ink, false);
            }
        }
        if let Some(i) = world.slot(m, s).filter(|_| here) {
            self.item(world, m, i, (x, y), held == Some(Place::Slot(s)));
        }
        self.zones.push(((x, y, 16, 16), Target::Slot(s)));
    }

    /// Item `i`'s icon in the 16×16 box at (x, y); `faded`: it is on the cursor, or an order
    /// of `m`'s is given with it (`World::committed_items`: it waits there to be used).
    fn item(&mut self, world: &World, m: usize, i: usize, (x, y): (i32, i32), faded: bool) {
        let faded = faded || world.committed_items(m).contains(&i);
        let before = faded.then(|| {
            (0..16 * 16)
                .map(|k| self.c.pixel(x + k % 16, y + k / 16))
                .collect::<Vec<_>>()
        });
        crate::hud::draw_item(
            self.sprites,
            &mut self.c,
            world,
            i,
            (x - 1, y - 1, 18, 18),
            Some(m),
        );
        if let Some(before) = before {
            for (k, b) in before.into_iter().enumerate() {
                let (px, py) = (x + k as i32 % 16, y + k as i32 / 16);
                if self.c.pixel(px, py) != b {
                    self.c.set_alpha(px, py, 96);
                }
            }
        }
    }

    /// The six boxes of a chest or book in the hand (only those open, interaction.md), which
    /// act as slots (`cursor::place_click`): each box's item (faded while on the cursor); a
    /// book's current page's frame in the high colour (a drop target's lit frame over it).
    fn containers(
        &mut self,
        world: &World,
        m: usize,
        held: Option<Place>,
        lit: &dyn Fn(Target) -> bool,
        here: bool,
    ) {
        let Some(c) = world.open_container(m).filter(|_| here) else {
            return;
        };
        // an empty book has no current page
        let page = world
            .book_page(c)
            .and_then(|_| world.level.objects.get(c))
            .filter(|o| o.item_kind() == Some(ItemKind::Book))
            .map(|o| o.page as usize);
        let n = world
            .rules
            .rules()
            .items
            .container_slots
            .min(CONTAINER.len());
        for (k, &at) in CONTAINER.iter().enumerate().take(n) {
            let (x, y) = self.p(at);
            let on = lit(Target::Content(k)) || page == Some(k);
            let drawn = if on {
                let ink = if page == Some(k) && !lit(Target::Content(k)) {
                    self.ink.high
                } else {
                    self.ink.label
                };
                self.tinted("slot_frame", x, y, ink)
            } else {
                self.piece("slot_frame", x, y)
            };
            if !drawn {
                let ink = if on { self.ink.label } else { self.ink.rope };
                corners(&mut self.c, x - 1, y - 1, 18, 18, ink);
            }
            if let Some(i) = world.content(c, k) {
                self.item(world, m, i, (x, y), held == Some(Place::Content(k)));
            }
            self.zones.push(((x, y, 16, 16), Target::Content(k)));
        }
    }

    /// The item line: the item under the pointer (`stored`: in a storage box not wired yet),
    /// else the one on the cursor (this member's), else the hand's: its name, its numbers,
    /// its weight.
    #[allow(clippy::too_many_arguments)]
    fn item_line(
        &mut self,
        world: &World,
        m: usize,
        held: Option<Place>,
        hovered: Option<Target>,
        here: bool,
        at: (i32, i32),
        stored: Option<usize>,
    ) {
        if !here {
            return;
        }
        let shown = match hovered {
            Some(Target::Slot(s)) => world.slot(m, s),
            Some(Target::Content(k)) => world.item_at(m, Place::Content(k)),
            Some(Target::Store(..) | Target::Pocket(_)) => stored,
            _ => world.item_at(m, held.unwrap_or(Place::Slot(HAND))),
        };
        let Some(i) = shown else { return };
        let (name, detail) = describe_parts(world, m, i);
        let (x, y) = self.p(at);
        let row = self.k(ROW);
        let (item, label, value) = (self.ink.item, self.ink.label, self.ink.value);
        self.text(x, y, &name, item);
        self.text(x, y + row, &detail, value);
        let kg = world.item_weight(i) as f32 / world.rules.rules().party.weight_units_per_kg as f32;
        self.text(x, y + 2 * row, &format!("WEIGHT: {kg:.2} KG."), label);
    }

    /// The stats strip: labels left, values right; a current value at its maximum in the
    /// value colour, below it in the low colour, above it in the high one (retail's 14, 6,
    /// 11). The XP lines only in wizard mode (retail shows the levels alone). Then food,
    /// water, FORCE and health as bars a full row high, touching, out to the sheet's right
    /// edge, each number centred on its bar (food and water low below 30, as retail; health
    /// as a red bar, ours: retail shows it as a number among the stats).
    fn stats(&mut self, world: &World, m: usize, at: (i32, i32), compact: bool) {
        let mb = &world.party[m];
        let sh = &mb.sheet;
        let r = world.rules.rules();
        let xp = &r.experience;
        let (label, value) = (self.ink.label, self.ink.value);
        let vs = |v: i32, max: i32, ink: &Ink| {
            if v == max {
                ink.value
            } else if v < max {
                ink.low
            } else {
                ink.high
            }
        };
        // a level per line, its XP under it in wizard mode (compact: shorter labels, the
        // XP line just "XP", as the stats column is narrower)
        let (combat, magik, xp_label) = match compact {
            true => ("COMBAT", "MAGIK", "XP"),
            false => ("COMBAT LVL:", "MAGIK LVL:", ""),
        };
        let mut rows = vec![(combat, format!("{:02}", sh.combat_level), value)];
        if self.show_xp {
            rows.push((
                if compact { xp_label } else { "COMBAT XP:" },
                format!("{}/{}", sh.combat_xp, xp.combat_to_next(sh.combat_level)),
                value,
            ));
        }
        rows.push((magik, format!("{:02}", sh.magic_level), value));
        if self.show_xp {
            rows.push((
                if compact { xp_label } else { "MAGIK XP:" },
                format!("{}/{}", sh.magic_xp, xp.magic_to_next(sh.magic_level)),
                value,
            ));
        }
        rows.push((
            if compact { "STRENGTH" } else { "STRENGTH:" },
            format!("{}/{}", sh.strength, sh.max_strength),
            vs(sh.strength, sh.max_strength, &self.ink),
        ));
        rows.push((
            if compact { "ARMOUR" } else { "ARMOUR:" },
            format!("{:02}", world.armour(m)),
            value,
        ));
        let (x, y) = self.p(at);
        let (row, right) = (self.k(ROW), self.c.w - 4);
        for (k, (l, v, ink)) in rows.iter().enumerate() {
            let yy = y + k as i32 * row;
            self.text(x, yy, l, label);
            self.text_right(right, yy, v, *ink);
        }
        let p = &r.party;
        let bars = [
            (
                "FOOD",
                sh.food,
                p.max_food,
                self.ink.food,
                true,
                sh.food.to_string(),
            ),
            (
                "WATER",
                sh.water,
                p.max_water,
                self.ink.water,
                true,
                sh.water.to_string(),
            ),
            (
                "FORCE",
                sh.force,
                p.max_force,
                self.ink.force,
                false,
                sh.force.to_string(),
            ),
            (
                "HEALTH",
                sh.hp,
                sh.max_hp,
                HEALTH_BAR,
                false,
                format!("{}/{}", sh.hp, sh.max_hp),
            ),
        ];
        // the bars sit at the bottom of the strip, below the stats, inside the rope frame
        // (the same 4-pixel inset as the values); they start after the longest label
        let inset = 4;
        let top = (y + rows.len() as i32 * row).max(self.c.h - inset - 4 * row + 1);
        let gap = self.font.map_or(0, |f| f.width(" "));
        let bx = (x + self.font.map_or(0, |f| f.width("HEALTH")) + gap).max(self.k(BAR_X));
        let bw = self.c.w - inset - bx;
        for (k, (l, v, max, ink, low, n)) in bars.into_iter().enumerate() {
            let yy = top + k as i32 * row;
            self.text(x, yy, l, label);
            let ink = if low && v < 30 { self.ink.bar_low } else { ink };
            let len = (bw * v.clamp(0, max) / max.max(1)).max(i32::from(v > 0));
            // a full row high: the glyphs' 5 rows plus the gap, so the bars touch
            self.c.fill(bx, yy - 1, len, row, ink);
            if l == "HEALTH" {
                self.health = Some((bx, yy - 1, bw, row));
            }
            // the number centred on the bar, with a dark drop shadow so it reads on any bar
            // colour and on the empty part
            let w = self.font.map_or(0, |f| f.width(&n));
            let nx = bx + (bw - w) / 2;
            self.text(nx + 1, yy + 1, &n, SHADOW);
            self.text(nx, yy, &n, value);
        }
    }

    /// The total weight (red near the limit, blinking overloaded: `Draw::weight_ink`) and the
    /// limit.
    fn totals(&mut self, world: &World, m: usize) {
        let p = &world.rules.rules().party;
        let mb = &world.party[m];
        let kg = |u: i32| u as f32 / p.weight_units_per_kg as f32;
        let total = kg(world.carried_weight(m));
        let cap = kg(p.capacity(mb.sheet.strength));
        let (x, y) = self.p(TOTAL_AT);
        let ink = self.weight_ink(world, m);
        let label = self.ink.label;
        // the label as retail's, the number and unit coloured
        let (head, value) = ("WEIGHT:", self.ink.value);
        self.text(x, y, head, value);
        let w = self.font.map_or(0, |f| f.width(head));
        self.text(x + w, y, &format!("{total:06.2} KG."), ink);
        self.text(x, y + self.k(ROW), &format!("LIMIT: {cap:06.2} KG."), label);
    }
}

/// The compact layout's storage rows: the chests (`spells`: the books, those inside a chest
/// where the chest is) member `m` carries, in ring order (the hand first), each with the
/// ring slot it is in, directly or in its chest. None for a member away on another level:
/// its slots index that level's objects, not the current one's (its sheet shows AWAY).
pub(crate) fn storage_rows(world: &World, m: usize, spells: bool) -> Vec<(usize, usize)> {
    if world
        .party
        .get(m)
        .is_none_or(|mb| mb.level != world.level.index)
    {
        return Vec::new();
    }
    let want = if spells {
        ItemKind::Book
    } else {
        ItemKind::Chest
    };
    let kind = |i: usize| world.level.objects[i].item_kind();
    let mut rows = Vec::new();
    for s in 0..ll_sim::items::RING {
        let Some(i) = world.slot(m, s) else { continue };
        if kind(i) == Some(want) {
            rows.push((i, s));
        } else if spells && kind(i) == Some(ItemKind::Chest) {
            // the books in a chest, where the chest is
            rows.extend(
                world
                    .contents(i)
                    .into_iter()
                    .filter(|&b| kind(b) == Some(ItemKind::Book))
                    .map(|b| (b, s)),
            );
        }
    }
    rows
}

/// Retail's slot frame drawn plainly: the four corners of the box (x, y, w, h).
/// The two corners of the box at (x, y) of size w×h on one side (`right`, else left), as
/// `corners` draws them: the hand's marker between two pack slots.
fn half_corners(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3], right: bool) {
    let (cx, dx) = if right { (x + w - 1, -1) } else { (x, 1) };
    for (cy, dy) in [(y, 1), (y + h - 1, -1)] {
        for k in 0..3 {
            c.put(cx + dx * k, cy, ink);
            c.put(cx, cy + dy * k, ink);
        }
    }
}

fn corners(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3]) {
    for (cx, cy, dx, dy) in [
        (x, y, 1, 1),
        (x + w - 1, y, -1, 1),
        (x, y + h - 1, 1, -1),
        (x + w - 1, y + h - 1, -1, -1),
    ] {
        for k in 0..3 {
            c.put(cx + dx * k, cy, ink);
            c.put(cx, cy + dy * k, ink);
        }
    }
}

// ----------------------------------------------------------------------------------------
// The item line

/// A scroll's spell and power for member `m`: the spell's name if `m` has the magic level
/// for it, else "SCROLL" (as retail names it, `$1902`), then its power, or SPENT.
fn describe_scroll(world: &World, m: usize, i: usize) -> (String, String) {
    let Some(o) = world.level.objects.get(i) else {
        return (String::new(), String::new());
    };
    let magic = &world.rules.rules().magic;
    let level = world.party.get(m).map_or(0, |mb| mb.sheet.magic_level);
    let name = o
        .spell()
        .and_then(|s| magic.spells.get(s))
        .filter(|sp| sp.min_level <= level)
        .map_or("SCROLL", |sp| sp.name.as_str());
    let power = if o.spent() {
        "SPENT".to_string()
    } else {
        format!("{}/{}", o.charges, o.max_charges)
    };
    (name.to_string(), power)
}

/// What an item (member `m`'s, shown on its sheet) is: its name and what its numbers mean
/// for its kind. A scroll: its spell and power; a book: its current page (which of its six
/// slots) and that page's scroll, or EMPTY for a book without pages (in a game without magic,
/// Shadoworlds, the type is the medi kit: its name and HOLDS, as a chest).
pub fn describe_parts(world: &World, m: usize, i: usize) -> (String, String) {
    let Some(o) = world.level.objects.get(i) else {
        return (String::new(), String::new());
    };
    match o.item_kind() {
        Some(ItemKind::Scroll) => return describe_scroll(world, m, i),
        // a spellbook (a game with magic); Shadoworlds' medi kit, the same type, is a
        // container like a chest: its own name, what it holds
        Some(ItemKind::Book) if world.rules.rules().magic.available => {
            return match world.book_page(i) {
                Some(s) => {
                    let (n, p) = describe_scroll(world, m, s);
                    (format!("BOOK P{}", o.page + 1), format!("{n} {p}"))
                }
                None => ("BOOK".to_string(), "EMPTY".to_string()),
            };
        }
        _ => {}
    }
    // its name from the game's names table (`World::name_of`), as its hint shows it
    let name = world
        .name_of(i)
        .unwrap_or_else(|| o.type_name.to_uppercase());
    let it = o.beh.item;
    let detail = match it.map(|it| it.kind) {
        Some(ItemKind::Torch) => format!("FUEL {}{}", o.charges, if o.lit { " LIT" } else { "" }),
        Some(ItemKind::Food) => format!("FOOD +{}", o.charges),
        // the name says which potion (or water, or empty)
        Some(ItemKind::Flask) => format!("POWER {}", o.charges),
        Some(ItemKind::Key) => format!("CODE {}", o.code),
        // the name says which metal
        Some(ItemKind::Coin) => String::new(),
        Some(ItemKind::Shield) => format!(
            "ARMOUR {}",
            world.rules.rules().armour.shields.at(o.frame as i32)
        ),
        Some(ItemKind::Bow) => format!("CHARGES {}", o.charges),
        Some(ItemKind::Chest | ItemKind::Book) => format!("HOLDS {}", world.contents(i).len()),
        _ if it.and_then(|it| it.melee).is_some() => format!("CONDITION {}", o.charges),
        _ => String::new(),
    };
    (name, detail)
}

/// The item line in one: name and numbers.
#[cfg(test)]
pub fn describe_item(world: &World, m: usize, i: usize) -> String {
    let (name, detail) = describe_parts(world, m, i);
    if detail.is_empty() {
        name
    } else {
        format!("{name} {detail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;
    use crate::settings::{Id, Scales, Settings};

    /// The compact layout's storage rows run in ring order: on STORAGE the chests; on SPELLS
    /// the books, a book inside a chest where the chest is; none for a member away.
    #[test]
    fn storage_rows_follow_the_ring() {
        let Some(mut w) = common::kitted_wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let books: Vec<usize> = (13..16).map(|s| w.slot(0, s).unwrap()).collect();
        let chest = w
            .give_new_item(0, "tchest", 3, serde_json::json!({}))
            .unwrap();
        let inner = w
            .give_new_item(0, "tbook", 4, serde_json::json!({}))
            .unwrap();
        // into the chest (the chest needn't be in the hand for the rows)
        w.party[0].slots[4] = None;
        w.level.objects[chest].contents.push(Some(inner));
        assert_eq!(storage_rows(&w, 0, false), [(chest, 3)]);
        let mut want = vec![(inner, 3)];
        want.extend(books.iter().zip(13..16).map(|(&b, s)| (b, s)));
        assert_eq!(storage_rows(&w, 0, true), want);
        // away on another level, its slots index that level's objects: no rows (a crash
        // when the current level's table is shorter, the user's, 2026-12-21)
        w.party[0].level = w.level.index + 1;
        assert!(storage_rows(&w, 0, false).is_empty());
        assert!(storage_rows(&w, 0, true).is_empty());
    }

    /// The item line names a scroll by its spell (or SCROLL, beyond the member's magic
    /// level, as retail), with its power or SPENT; a book by its current page.
    /// Shadoworlds' medi kit is Shadowlands' book type, but a container of food and flasks
    /// in a game without magic: named by its own name (MEDI KIT) with what it holds, never
    /// BOOK and pages.
    #[test]
    fn a_medi_kit_is_no_book() {
        let Some(d) = common::data(ll_sim::Game::Shadoworlds) else {
            return;
        };
        let mut w = World::new(d, 0);
        w.spawn_wizard(0, 31 * ll_sim::CELL, 31 * ll_sim::CELL);
        let kit = w
            .give_new_item(0, "tbook", 15, serde_json::json!({}))
            .expect("a medi kit");
        assert_eq!(
            describe_parts(&w, 0, kit),
            ("MEDI KIT".to_string(), "HOLDS 0".to_string())
        );
    }

    #[test]
    fn scrolls_and_books_described() {
        let Some(mut w) = common::kitted_wizard_in("....\n....", 0.5, 0.5) else {
            return;
        };
        let book = w.slot(0, 13).unwrap();
        assert_eq!(describe_item(&w, 0, book), "BOOK P1 FIREBALL 50/50");
        w.level.objects[book].page = 4;
        assert_eq!(describe_item(&w, 0, book), "BOOK P5 FREEZE 50/50");
        let freeze = w.content(book, 4).unwrap();
        w.level.objects[freeze].charges = 1;
        assert_eq!(describe_item(&w, 0, freeze), "FREEZE SPENT");
        w.party[0].sheet.magic_level = 1;
        assert_eq!(describe_item(&w, 0, freeze), "SCROLL SPENT");
        // a book with a gap: the page number is the slot's
        w.party[0].sheet.magic_level = 4;
        let last = w.slot(0, 15).unwrap();
        let first = w.content(last, 0).unwrap();
        w.level.objects[last].contents.insert(0, None);
        w.level.objects[last].page = 1;
        let (n, p) = describe_scroll(&w, 0, first);
        assert_eq!(describe_item(&w, 0, last), format!("BOOK P2 {n} {p}"));
        w.level.objects[last].contents.clear();
        assert_eq!(describe_item(&w, 0, last), "BOOK EMPTY");
    }

    type R = (i32, i32, i32, i32);

    fn overlap(a: R, b: R) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    fn inside(a: R, b: R) -> bool {
        a.0 >= b.0 && a.1 >= b.1 && a.0 + a.2 <= b.0 + b.2 && a.1 + a.3 <= b.1 + b.3
    }

    /// The user's rule (2026-12-09): the player panel and the sheets share one scale; Auto
    /// is the largest whole scale at which a sheet fits its quarter of the window (with the
    /// margins), never above the player panel steps' choice.
    #[test]
    fn one_scale_for_panels_and_sheets() {
        let Some(dir) = common::bake("shadowlands") else {
            return;
        };
        let Some(art) = player_panel::Art::load(&dir) else {
            return;
        };
        let sheets = Sheets::new(&dir, ll_render::COLOR_FORMAT);
        assert_eq!(sheets.size(), (W, H), "retail's small font");
        let auto = |size| {
            let fit = fit(size, sheets.size(), true);
            Scales::of(&Settings::default(), size, art.span(), fit).panel
        };
        for (size, want) in [
            ((1280, 720), 2),
            ((1280, 800), 2),
            ((1366, 768), 2),
            ((1920, 1080), 3),
            ((2560, 1440), 5),
            ((3840, 2160), 7),
        ] {
            assert_eq!(auto(size), want, "{size:?}");
        }
        // a chosen scale holds for both (the sheets may then overlap)
        let mut s = Settings::default();
        s.set(Id::PanelScale, 4);
        let size = (1280, 720);
        let sc = Scales::of(&s, size, art.span(), fit(size, (W, H), true));
        assert_eq!((sc.panel, sc.auto_panel), (4, 2));
        let p = art.slot_rect(0, size, sc.panel).unwrap();
        assert_eq!(place(p, size, sc.panel, (W, H)).2, 4);
        // but never past the whole window
        assert_eq!(place(p, size, 8, (W, H)).2, 5);
    }

    /// Without panel art (Shadoworlds: one sheet, the 8×8 font's wider layout) the sheet
    /// stands in the top-left corner and may reach down the window's left half.
    #[test]
    fn plain_sheet_alone() {
        let dims = (W * 8 / 6, H * 8 / 6);
        assert_eq!(fit((1280, 800), dims, false), 2);
        assert_eq!(fit((1920, 1080), dims, false), 3);
        assert_eq!(fit((1920, 1080), dims, true), 2);
        assert_eq!(place((8, 8, 0, 0), (1280, 720), 2, dims), (8, 8, 2));
    }

    /// The purse's rows take clicks before the list behind them (the user, 2026-12-22: a
    /// click on a row hit the list's drop zone, so nothing came out): a row's middle is
    /// that row; the list's empty part below the rows is the list.
    #[test]
    fn purse_rows_take_clicks() {
        use ll_sim::items::Place as P;
        let (Some(dir), Some(mut w)) = (
            common::bake("shadowlands"),
            common::wizard_in("....\n....", 0.5, 0.5),
        ) else {
            return;
        };
        w.party[0].slots = Default::default();
        for s in 1..3 {
            common::give(&mut w, 0, "tcoin", s, serde_json::json!({}));
            assert!(w.move_item((0, P::Slot(s)), (0, P::Pocket(99))));
        }
        let mut sheets = Sheets::new(&dir, ll_render::COLOR_FORMAT);
        sheets.compact = true;
        sheets.set_tab(0, Tab::Purse);
        let input = Input {
            held: None,
            cursor: None,
            reach_of: 0,
            force: None,
            ring: None,
            glow: Vec::new(),
            damage: Vec::new(),
        };
        let (_, zones) = sheets.compose(&w, 0, &input, None, false);
        let row = zones
            .iter()
            .find(|(_, t)| matches!(t, Target::Pocket(Some(_))))
            .map(|&(r, t)| (r, t))
            .expect("a purse row");
        let ((x, y, rw, rh), t) = row;
        assert_eq!(zone_at(&zones, x + rw / 2, y + rh / 2), Some(t), "the row");
        let below = y + rh + rh;
        assert_eq!(
            zone_at(&zones, x + 2, below),
            Some(Target::Pocket(None)),
            "the list"
        );
    }

    /// Shadoworlds' CARDS (its one pocket tab, `Tab::kinds`): its cards and keycards in one
    /// list, a row per kind; a row's middle is that row, below the rows the list; no
    /// keyring tab.
    #[test]
    fn shadoworlds_cards_in_one_list() {
        use ll_sim::items::Place as P;
        let (Some(dir), Some(data)) = (
            common::bake("shadoworlds"),
            common::data(ll_sim::Game::Shadoworlds),
        ) else {
            return;
        };
        let mut w = World::new(data, 0);
        let (x, y) = w.free_spot_near(common::at(8.5), common::at(8.5)).unwrap();
        let wiz = w.new_wizard(0, x, y);
        w.party = vec![wiz];
        w.party[0].slots = Default::default();
        for (s, ty) in [(2, "tcoin"), (3, "tcoin"), (4, "tkey")] {
            common::give(&mut w, 0, ty, s, serde_json::json!({"key_code": 3}));
            assert!(w.move_item((0, P::Slot(s)), (0, P::Pocket(99))), "{ty}");
        }
        let mut sheets = Sheets::new(&dir, ll_render::COLOR_FORMAT);
        assert!(sheets.sw.is_some(), "Shadoworlds' sheet");
        sheets.compact = true;
        sheets.set_tab(0, Tab::Keyring);
        assert_eq!(sheets.tab(0), Tab::Storage, "no keyring tab");
        sheets.set_tab(0, Tab::Purse);
        assert_eq!(
            pocket_rows(&w, 0, Tab::Purse.kinds(true).unwrap()).len(),
            2,
            "two cards of one kind, one keycard"
        );
        let input = Input {
            held: None,
            cursor: None,
            reach_of: 0,
            force: None,
            ring: None,
            glow: Vec::new(),
            damage: Vec::new(),
        };
        let (_, zones) = sheets.compose(&w, 0, &input, None, false);
        let rows: Vec<_> = (zones.iter())
            .filter(|(_, t)| matches!(t, Target::Pocket(Some(_))))
            .collect();
        assert_eq!(rows.len(), 2);
        let &((x, y, rw, rh), t) = rows[0];
        assert_eq!(zone_at(&zones, x + rw / 2, y + rh / 2), Some(t), "the row");
        let below = y + 2 * rh + rh / 2;
        assert_eq!(
            zone_at(&zones, x + 2, below),
            Some(Target::Pocket(None)),
            "the list"
        );
    }

    /// A corner flips to its member's sheet and back, each member on its own.
    #[test]
    fn flip_per_member() {
        let mut s = Sheets::new(Path::new("/nonexistent"), ll_render::COLOR_FORMAT);
        assert!(!s.any_open());
        assert!(s.toggle(0));
        assert!(s.toggle(2));
        assert!(s.is_open(0) && s.is_open(2));
        assert!(!s.is_open(1) && !s.is_open(3));
        assert!(!s.toggle(0), "flips back");
        assert!(!s.is_open(0) && s.is_open(2));
        assert!(s.toggle(0), "and again");
        assert!(s.close_all());
        assert!(!s.any_open() && !s.is_open(2));
        assert!(!s.close_all(), "nothing left to close");
    }

    /// The plan (design.md, Front ends): four open sheets, one in each corner in place of
    /// its panel, at the Auto scale (the panels' too), each inside its quarter of the
    /// window, none overlapping another sheet or another corner's panel, the window's centre
    /// left free; the sheet's outer edges are its panel's.
    #[test]
    fn four_sheets_fit() {
        let Some(dir) = common::bake("shadowlands") else {
            return;
        };
        let Some(art) = player_panel::Art::load(&dir) else {
            return;
        };
        // both layouts: the classic sheet and the compact one with its tab row
        let sizes = [
            (1280, 720),
            (1280, 800),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ];
        for (size, sh) in sizes.into_iter().flat_map(|s| [(s, H), (s, H_COMPACT)]) {
            let fit = fit(size, (W, sh), true);
            let scale = Scales::of(&Settings::default(), size, art.span(), fit).panel;
            let (ww, wh) = (size.0 as i32, size.1 as i32);
            let panels: Vec<R> = (0..4)
                .map(|k| art.slot_rect(k, size, scale).unwrap())
                .collect();
            let sheets: Vec<R> = panels
                .iter()
                .map(|&p| {
                    let (x, y, s) = place(p, size, scale, (W, sh));
                    assert_eq!(s, scale, "{size:?}: one scale");
                    (x, y, W * s as i32, sh * s as i32)
                })
                .collect();
            let quarters: [R; 4] = [
                (0, 0, ww / 2, wh / 2),
                (ww / 2, 0, ww / 2, wh / 2),
                (0, wh / 2, ww / 2, wh / 2),
                (ww / 2, wh / 2, ww / 2, wh / 2),
            ];
            for k in 0..4 {
                assert!(
                    inside(sheets[k], quarters[k]),
                    "{size:?} sheet {k} {:?}",
                    sheets[k]
                );
                assert!(inside(panels[k], quarters[k]), "{size:?} panel {k}");
                assert!(
                    inside(panels[k], sheets[k]),
                    "{size:?} panel {k} under its sheet"
                );
                for j in 0..4 {
                    if j != k {
                        assert!(!overlap(sheets[k], sheets[j]), "{size:?} sheets {k} {j}");
                        assert!(
                            !overlap(sheets[k], panels[j]),
                            "{size:?} sheet {k} panel {j}"
                        );
                    }
                }
                // the window's centre stays free
                let c = (ww / 2 - 4, wh / 2 - 4, 8, 8);
                assert!(!overlap(sheets[k], c), "{size:?} sheet {k} on the centre");
            }
            // the outer edges are the panels': the window's corners at the margin
            assert_eq!((sheets[0].0, sheets[0].1), (MARGIN, MARGIN));
            assert_eq!(sheets[3].0 + sheets[3].2, ww - MARGIN);
            assert_eq!(sheets[3].1 + sheets[3].3, wh - MARGIN);
        }
    }
}
