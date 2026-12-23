//! The in-game outros (design.md, Intro and ending: the user's plans of 2026-12-19; D-C35):
//! the winning lock no longer cuts straight to the ending animation. The screen goes to black;
//! behind it the final room is staged as a scene of its own (every creature gone, the party
//! replaced by four stand-ins in the four members' looks, the view turned to the default and
//! framed), so it plays the same whatever the real party is (dead members, wizard mode); the
//! view comes back on the scene; at its end black again, and the ending animation (`cinema`).
//!
//! - **Shadowlands** (`Vashnar`): the four walk in and gather close behind Vashnar's bones,
//!   hold a cast while a light grows among them, and Vashnar stands where his bones lay (the
//!   blue member's figure: his blue cloak); the ending's first words: "now you have made me
//!   whole".
//! - **Shadoworlds** (`Pods`): the four walk to the four stasis pods behind the last door,
//!   kneel and plant a charge at each, run to the antechamber's far side and turn; the charges
//!   go off one after another, the pods left empty in the smoke; the ending: "MISSION END".
//!
//! The director owns the scene's clock and its world's ticks (`Outro::advance`), so the game
//! and a headless shot play it alike. Times are seconds; positions cells.

use ll_sim::light::Glow;
use ll_sim::magic::SpellLight;
use ll_sim::party::Member;
use ll_sim::sound::Sound;
use ll_sim::world::Object;
use ll_sim::{CELL, Game, World};

/// The cutscene's framing at a window `ZOOM_HEIGHT` pixels tall (the caller scales it by its
/// own height).
pub const ZOOM_HEIGHT: f32 = 720.0;
/// The fade to black and back.
const FADE: f32 = 0.6;
/// After the view is back, when the four set off (once a way is open).
const SET_OFF: f32 = 0.5;
/// The longest the four wait for the doors to let them through.
const DOORS_MAX: f32 = 8.0;
/// The longest a walk may take; whoever isn't there by then acts where they stand.
const WALK_MAX: f32 = 10.0;

/// Where a scene is, for the parts all scenes share.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The game's last picture going to black.
    Out,
    /// Staged, the view coming back; then the scene's own steps (`step`).
    Act,
    /// The last black.
    End,
}

/// An outro under way (`App::outro`).
pub struct Outro {
    scene: Scene,
    phase: Phase,
    /// Seconds since the phase began, and since the scene's own step began.
    t: f32,
    step_t: f32,
    /// The scene's own step.
    step: u8,
    /// Leftover time towards the next world tick.
    acc: f32,
}

/// What the outro shows now (`Outro::advance`).
pub struct Shown {
    /// Black over the view (0 none, 1 all), and a white flash over it.
    pub black: f32,
    pub flash: f32,
    /// The view's focus (cells), its turn and zoom once staged (the player's own before).
    pub focus: (f32, f32),
    pub yaw: Option<f32>,
    pub zoom: Option<f32>,
    /// The ticks' interpolation between the last two (smooth movement).
    pub tick_alpha: f32,
    /// Over: the ending follows.
    pub done: bool,
}

enum Scene {
    Vashnar(Vashnar),
    Pods(Box<Pods>),
}

impl Outro {
    /// The outro for `world`'s game, if it has one and its final room is where the game was
    /// won.
    pub fn for_world(world: &World) -> Option<Outro> {
        let scene = match world.data.game {
            Game::Shadowlands => Scene::Vashnar(Vashnar::here(world)?),
            Game::Shadoworlds => Scene::Pods(Box::new(Pods::here(world)?)),
        };
        Some(Outro {
            scene,
            phase: Phase::Out,
            t: 0.0,
            step_t: 0.0,
            step: 0,
            acc: 0.0,
        })
    }

    /// Move the outro on by `dt` seconds, ticking `world` at `hz` ticks a second once staged.
    pub fn advance(&mut self, world: &mut World, dt: f32, hz: f32) -> Shown {
        self.t += dt;
        self.step_t += dt;
        // the world runs from the staging on (before it, the won game's last picture holds)
        if self.phase != Phase::Out {
            self.acc += dt;
            let step = 1.0 / hz.max(1.0);
            while self.acc >= step {
                world.step();
                self.acc -= step;
                self.direct(world);
            }
        }
        match self.phase {
            Phase::Out if self.t >= FADE => {
                match &mut self.scene {
                    Scene::Vashnar(s) => s.stage(world),
                    Scene::Pods(s) => s.stage(world),
                }
                self.phase = Phase::Act;
                self.t = 0.0;
                self.step = 0;
                self.step_t = 0.0;
            }
            Phase::Act => {
                let next = match &mut self.scene {
                    Scene::Vashnar(s) => s.step(world, self.step, self.step_t),
                    Scene::Pods(s) => s.step(world, self.step, self.step_t),
                };
                match next {
                    Next::Stay => {}
                    Next::Step => {
                        self.step += 1;
                        self.step_t = 0.0;
                    }
                    Next::End => {
                        self.phase = Phase::End;
                        self.t = 0.0;
                    }
                }
            }
            _ => {}
        }
        self.direct(world);
        let black = match self.phase {
            Phase::Out => (self.t / FADE).min(1.0),
            Phase::Act => (1.0 - self.t / FADE).max(0.0),
            Phase::End => (self.t / FADE).min(1.0),
        };
        let (focus, zoom, flash) = match &self.scene {
            Scene::Vashnar(_) => (vashnar::FOCUS, vashnar::ZOOM, 0.0),
            Scene::Pods(s) => (pods::FOCUS, pods::ZOOM, s.flash(self.step, self.step_t)),
        };
        let staged = self.phase != Phase::Out;
        Shown {
            black,
            flash: if self.phase == Phase::Act { flash } else { 0.0 },
            focus,
            yaw: staged.then_some(ll_render::DEFAULT_YAW),
            zoom: staged.then_some(zoom),
            tick_alpha: (self.acc * hz).clamp(0.0, 1.0),
            done: self.phase == Phase::End && self.t >= FADE,
        }
    }

    /// What the scene holds each tick and frame (poses, lights, props).
    fn direct(&self, world: &mut World) {
        if self.phase == Phase::Out {
            return;
        }
        let (step, t, end) = (self.step, self.step_t, self.phase == Phase::End);
        match &self.scene {
            Scene::Vashnar(s) => s.direct(world, step, t, end),
            Scene::Pods(s) => s.direct(world, step, t, end),
        }
    }
}

/// A scene's answer to `step`: stay in this step, go to the next, or end.
enum Next {
    Stay,
    Step,
    End,
}

// ----------------------------------------------------------------------------------------
// Shared pieces

/// The party replaced by four stand-ins (the templates' members, whatever became of the real
/// party) at `at`, facing `facing`; the follow off. Every creature, missile and spell object
/// hidden.
fn stage_party(world: &mut World, at: &[(f32, f32); 4], facing: u8) {
    for o in world.level.objects.iter_mut() {
        if o.beh.monster || o.flight.is_some() || o.spell.is_some() {
            o.hidden = true;
        }
    }
    let r = world.rules.rules().clone();
    let level = world.level.index;
    let party: Vec<Member> = r
        .party
        .template
        .iter()
        .take(4)
        .zip(at)
        .map(|(t, &(x, y))| {
            let mut m = world.new_member(t, level, cells(x), cells(y));
            m.body.facing = facing;
            m.body.prev = (m.body.x, m.body.y);
            m
        })
        .collect();
    world.party = party;
    world.leader = 0;
    world.stop_follow();
}

/// Send stand-in `m` to spot `m` of `to`.
fn walk_to(world: &mut World, to: &[(f32, f32); 4]) {
    for (m, &(x, y)) in to.iter().enumerate() {
        if m < world.party.len() {
            world.order_walk(m, cells(x), cells(y));
        }
    }
}

/// Have the four stand-ins got where they were sent (or stopped)?
fn arrived(world: &World) -> bool {
    (0..world.party.len().min(4)).all(|m| {
        let mb = &world.party[m];
        mb.order.is_none() && mb.target.is_none() && mb.heading.is_none()
    })
}

/// Is there a way from the first stand-in to `to` yet (the doors open)?
fn way_to(world: &World, to: (f32, f32)) -> bool {
    world.preview_route(0, cells(to.0), cells(to.1)).is_some()
}

/// A member's held LIGHT at `v` (none at 0).
fn set_light(mb: &mut Member, v: f32) {
    let v = v.round() as i32;
    mb.light = (v > 0).then_some(SpellLight {
        intensity: v,
        full: v,
        hold: u32::MAX / 2,
        fading: false,
        carry: 0,
        paused: false,
    });
}

/// A prop: an object of type `ty` that only shows (no behaviour: it neither acts nor
/// blocks), at (x, y) cells; its index.
fn prop(world: &mut World, ty: &str, x: f32, y: f32) -> usize {
    let mut o = Object::blank();
    o.type_name = ty.to_string();
    o.x = cells(x);
    o.y = cells(y);
    o.prev = (o.x, o.y);
    if let Some(Some(st)) = world.data.sprites.get(ty)
        && let Some([ex, ey]) = st.extent
    {
        o.extent = (ex as i32, ey as i32);
    }
    world.level.objects.push(o);
    world.level.objects.len() - 1
}

/// Cells to position units, on the lattice.
fn cells(c: f32) -> i32 {
    ((c * CELL as f32) as i32) & !0x1f
}

/// The 8-way facing from (x, y) toward (tx, ty): 0 north, clockwise.
fn facing_toward(x: i32, y: i32, tx: i32, ty: i32) -> u8 {
    let (dx, dy) = ((tx - x) as f32, (ty - y) as f32);
    if dx == 0.0 && dy == 0.0 {
        return 4;
    }
    let a = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
    (((a + 22.5) / 45.0) as u8) & 7
}

// ----------------------------------------------------------------------------------------
// Shadowlands: Vashnar raised

use vashnar::Vashnar;

mod vashnar {
    use super::*;

    /// Level 13 (0-based 12); its final room x 41–47, y 28–33, the doors 12143/12144 in the
    /// west wall at x 41, the bones 12158 at (44.875, 30.125).
    const LEVEL: usize = 12;
    pub const BONES: u16 = 12158;
    /// The four's spots before the doors, facing east.
    const BEFORE: [(f32, f32); 4] = [(40.25, 30.5), (40.25, 31.5), (39.25, 30.5), (39.25, 31.5)];
    /// Their spots round the bones: a cell out at bearings −22.5°, 22.5°, 67.5° and 112.5°
    /// (north 0°, clockwise), an arc away from the default view, so Vashnar stands in front.
    pub const ROUND: [(f32, f32); 4] =
        [(44.5, 29.25), (45.25, 29.25), (45.75, 29.75), (45.75, 30.5)];
    pub const FOCUS: (f32, f32) = (43.25, 30.5);
    pub const ZOOM: f32 = 3.0;
    /// Vashnar: the ORC's look (blue), facing the view (south-west).
    const LOOK: &str = "ORC";
    pub const FACING: u8 = 5;
    /// The cast: arms raised (frame 55), then the orb between the hands (63–66).
    const RAISE: f32 = 0.8;
    const ORB_STEP: f32 = 0.15;
    const ARMS_UP: u16 = 55;
    const ORB: [u16; 4] = [63, 64, 65, 66];
    /// The light growing among them while they cast, to its peak when Vashnar stands; his
    /// own light after; how long theirs takes to settle; how long he stands.
    const RISE: f32 = 3.5;
    const LIGHT_PEAK: f32 = 96.0;
    const OWN_LIGHT: f32 = 40.0;
    const SETTLE: f32 = 1.5;
    const STAND: f32 = 4.0;
    /// Vashnar gets up from his bones as a member revived at an altar does (the party's
    /// revival script 5: frames 32 down to 28 at facing 0), staged slower than retail's
    /// 8 ticks for the moment.
    const GET_UP_STEP: f32 = 0.15;
    const REVIVAL_SCRIPT: u8 = 5;

    // steps
    const WAIT: u8 = 0;
    const WALK: u8 = 1;
    const CAST: u8 = 2;
    const RISEN: u8 = 3;

    pub struct Vashnar {
        /// The member index Vashnar got.
        risen: Option<usize>,
        /// His getting up: the revival script's (frame, facing) per step.
        getting_up: Vec<(u16, u8)>,
    }

    /// The party's revival script as (frame, facing) per step, up to its end (event 1),
    /// from facing 0 as a revived member starts (`tbones+$8E`, combat.md Resurrection).
    fn revival_steps(world: &World) -> Vec<(u16, u8)> {
        let Some(s) = world.scripts("tplayer") else {
            return Vec::new();
        };
        let mut a = ll_sim::anim::AnimState {
            script: REVIVAL_SCRIPT,
            ..Default::default()
        };
        let mut rng = ll_sim::Rng(1);
        let (mut frame, mut facing) = (0u16, 0u8);
        let mut steps = Vec::new();
        for _ in 0..64 {
            let out = a.step(s, &mut rng);
            if let Some(f) = out.facing {
                facing = f & 7;
            }
            facing = (facing as i8 + out.turn).rem_euclid(8) as u8;
            if let Some(f) = out.frame {
                frame = f as u16;
            }
            steps.push((frame, facing));
            if a.events & 2 != 0 {
                break;
            }
        }
        steps
    }

    impl Vashnar {
        pub fn here(world: &World) -> Option<Vashnar> {
            (world.level.index == LEVEL && world.level.objects.iter().any(|o| o.id == BONES)).then(
                || Vashnar {
                    risen: None,
                    getting_up: revival_steps(world),
                },
            )
        }

        pub fn stage(&mut self, world: &mut World) {
            stage_party(world, &BEFORE, 2);
        }

        pub fn step(&mut self, world: &mut World, step: u8, t: f32) -> Next {
            match step {
                WAIT if t >= FADE + SET_OFF
                    && (t >= FADE + SET_OFF + DOORS_MAX || way_to(world, ROUND[0])) =>
                {
                    walk_to(world, &ROUND);
                    Next::Step
                }
                WALK if arrived(world) || t >= WALK_MAX => {
                    for m in 0..world.party.len().min(4) {
                        world.order_stop(m);
                    }
                    Next::Step
                }
                CAST if t >= RISE => {
                    self.rise(world);
                    Next::Step
                }
                RISEN if t >= STAND => Next::End,
                _ => Next::Stay,
            }
        }

        pub fn direct(&self, world: &mut World, step: u8, t: f32, end: bool) {
            let casters = world.party.len().min(4);
            match step {
                CAST if !end => {
                    // held at facing 0 (the cast frames are drawn there)
                    let frame = if t < RAISE {
                        ARMS_UP
                    } else {
                        ORB[((t - RAISE) / ORB_STEP) as usize % ORB.len()]
                    };
                    let k = (t / RISE).clamp(0.0, 1.0);
                    for mb in world.party.iter_mut().take(casters) {
                        mb.body.facing = 0;
                        mb.body.frame = frame;
                        mb.body.anim.start(0);
                        set_light(mb, LIGHT_PEAK * k * k);
                    }
                }
                RISEN => {
                    let k = 1.0 - (t / SETTLE).clamp(0.0, 1.0);
                    for mb in world.party.iter_mut().take(casters) {
                        set_light(mb, LIGHT_PEAK * k);
                    }
                    if let Some(v) = self.risen.and_then(|v| world.party.get_mut(v)) {
                        set_light(v, OWN_LIGHT + (LIGHT_PEAK - OWN_LIGHT) * k);
                        let step = (t / GET_UP_STEP) as usize;
                        let (frame, facing) =
                            self.getting_up.get(step).copied().unwrap_or((0, FACING));
                        v.body.facing = facing;
                        v.body.frame = frame;
                        v.body.anim.start(0);
                    }
                }
                _ => {}
            }
        }

        /// The peak: the bones gone, Vashnar standing in their place, the four turned to him.
        fn rise(&mut self, world: &mut World) {
            let Some(b) = world.level.objects.iter().position(|o| o.id == BONES) else {
                return;
            };
            let (x, y) = (world.level.objects[b].x, world.level.objects[b].y);
            world.level.objects[b].hidden = true;
            let level = world.level.index;
            let r = world.rules.rules().clone();
            let Some(t) = r.party.template.iter().find(|t| t.name == LOOK) else {
                return;
            };
            let mut v = world.new_member(t, level, x, y);
            // named as the template, so it is drawn in that member's look
            v.sheet.name = t.name.clone();
            // lying where the bones were: the revival's first pose
            let (frame, facing) = self.getting_up.first().copied().unwrap_or((0, FACING));
            v.body.frame = frame;
            v.body.facing = facing;
            world.party.push(v);
            self.risen = Some(world.party.len() - 1);
            for m in 0..world.party.len().min(4) {
                let mb = &mut world.party[m];
                mb.body.frame = 0;
                mb.body.facing = facing_toward(mb.body.x, mb.body.y, x, y);
            }
            world.play_sound(Sound::LevelUp, (x, y));
        }
    }
}

// ----------------------------------------------------------------------------------------
// Shadoworlds: the pods blown up

use pods::Pods;

mod pods {
    use super::*;

    /// File 11 (0-based 10): the pod room x 16–22, y 0–3, behind the door 11157 at
    /// (19.5, 4.0); the antechamber x 16–22, y 4–10. Its twelve pods (ten in the room, two in
    /// the antechamber) are in the scene as props: solid, wobbling, never hatching. The four
    /// the stand-ins blow up, one each, are the room's front row (clear floor in front of
    /// them to kneel on); every other pod goes with the blast nearest it.
    const LEVEL: usize = 10;
    const PODS: [u16; 4] = [11174, 11182, 11177, 11178];
    /// A pod's wobble (`teggs+$14C`), a frame every 2nd game tick.
    const WOBBLE: [u16; 4] = [0, 1, 2, 1];
    /// The four's spots before the door, facing north.
    const BEFORE: [(f32, f32); 4] = [(19.0, 5.5), (20.0, 5.5), (19.0, 6.5), (20.0, 6.5)];
    /// How far south of its pod each kneels, and where its charge lies.
    const KNEEL_OFF: f32 = 0.625;
    const CHARGE_OFF: f32 = 0.3;
    /// Where they run to: the antechamber's far side, facing the door.
    pub const FAR: [(f32, f32); 4] = [(18.75, 10.0), (20.25, 10.0), (17.5, 9.75), (21.5, 9.75)];
    pub const FOCUS: (f32, f32) = (19.75, 5.25);
    pub const ZOOM: f32 = 2.5;
    /// Kneeling: the floor take/put once, as script 9 plays it (frames 5, 6, 7 at facing 0
    /// going down, 7 held while working, 6 coming back up); each plants its charge this far
    /// in (one after another); how long.
    const DOWN: [u16; 3] = [5, 6, 7];
    const CROUCH: u16 = 7;
    const UP: u16 = 6;
    const KNEEL_STEP: f32 = 0.3;
    const PLANT: f32 = 1.4;
    const PLANT_STAGGER: f32 = 0.3;
    const WORKING: f32 = 3.2;
    /// The charge: `mine`'s device frames 0–3 (blinking), then its smoke (4–13).
    const CHARGE: [u16; 4] = [0, 1, 2, 3];
    const BLINK: f32 = 0.2;
    const SMOKE_FIRST: u16 = 4;
    const SMOKE_LAST: u16 = 13;
    const SMOKE_STEP: f32 = 0.18;
    /// The blasts: after the four turned, one after another; `tlightin`'s fireball frames
    /// 0–5, its light, and a white flash.
    const FUSE: f32 = 0.8;
    const BLAST_STAGGER: f32 = 0.4;
    const FIRE_STEP: f32 = 0.1;
    const FIRE_FRAMES: u16 = 6;
    const FIRE_LIGHT: f32 = 160.0;
    const FLASH: f32 = 0.45;
    const FLASH_TIME: f32 = 0.25;
    /// The empty pod (`teggs`' last frame); the quiet after the last blast.
    pub const EMPTY: u16 = 5;
    const LINGER: f32 = 3.0;
    /// The squad's lamps (standing in for retail's head lamps): a soft light each.
    const LAMP: f32 = 24.0;
    /// Running out: a longer step than walking (0x20 a tick).
    const RUN_STEP: i32 = 0x30;

    // steps
    const WAIT: u8 = 0;
    const WALK: u8 = 1;
    const WORKING_STEP: u8 = 2;
    const RUN: u8 = 3;
    const BLAST: u8 = 4;

    pub struct Pods {
        /// Each pod's prop and position, its charge's prop (once planted) and its fire.
        pod: [Option<usize>; 4],
        /// The level's other pods as props, each with the blast that empties it.
        others: Vec<(usize, usize)>,
        at: [(f32, f32); 4],
        charge: [Option<usize>; 4],
        fire: [Option<usize>; 4],
    }

    impl Pods {
        pub fn here(world: &World) -> Option<Pods> {
            if world.level.index != LEVEL {
                return None;
            }
            let mut at = [(0.0, 0.0); 4];
            for (k, id) in PODS.iter().enumerate() {
                let o = world.level.objects.iter().find(|o| o.id == *id)?;
                at[k] = (o.x as f32 / CELL as f32, o.y as f32 / CELL as f32);
            }
            Some(Pods {
                pod: [None; 4],
                others: Vec::new(),
                at,
                charge: [None; 4],
                fire: [None; 4],
            })
        }

        fn kneel_at(&self, k: usize) -> (f32, f32) {
            (self.at[k].0, self.at[k].1 + KNEEL_OFF)
        }

        pub fn stage(&mut self, world: &mut World) {
            stage_party(world, &BEFORE, 0);
            // every real pod (a lamp-lit one would hatch) replaced by a solid prop in its
            // place: the scene's four, and the others, each going with the nearest blast
            let real: Vec<(u16, f32, f32)> = (world.level.objects.iter_mut())
                .filter(|o| o.beh.pod && !o.hidden)
                .map(|o| {
                    o.hidden = true;
                    (o.id, o.x as f32 / CELL as f32, o.y as f32 / CELL as f32)
                })
                .collect();
            let solid = |world: &mut World, i: usize| {
                world.level.objects[i].beh.solid = true;
                i
            };
            for k in 0..PODS.len() {
                let (x, y) = self.at[k];
                let i = prop(world, "teggs", x, y);
                self.pod[k] = Some(solid(world, i));
            }
            for (_, x, y) in real.into_iter().filter(|(id, ..)| !PODS.contains(id)) {
                let d = |k: usize| (self.at[k].0 - x).powi(2) + (self.at[k].1 - y).powi(2);
                let near = (0..4).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap_or(0);
                let i = prop(world, "teggs", x, y);
                self.others.push((solid(world, i), near));
            }
        }

        pub fn step(&mut self, world: &mut World, step: u8, t: f32) -> Next {
            let spots: [(f32, f32); 4] = std::array::from_fn(|k| self.kneel_at(k));
            match step {
                WAIT if t >= FADE + SET_OFF
                    && (t >= FADE + SET_OFF + DOORS_MAX || way_to(world, spots[0])) =>
                {
                    walk_to(world, &spots);
                    Next::Step
                }
                WALK if arrived(world) || t >= WALK_MAX => {
                    for m in 0..world.party.len().min(4) {
                        world.order_stop(m);
                    }
                    Next::Step
                }
                WORKING_STEP => {
                    // each plants its charge in turn
                    for k in 0..4 {
                        if self.charge[k].is_none() && t >= PLANT + PLANT_STAGGER * k as f32 {
                            let (x, y) = self.at[k];
                            self.charge[k] = Some(prop(world, "mine", x, y + CHARGE_OFF));
                        }
                    }
                    if t >= WORKING {
                        for mb in world.party.iter_mut().take(4) {
                            mb.body.frame = 0;
                            mb.body.anim.start(0);
                            mb.step = RUN_STEP;
                        }
                        walk_to(world, &FAR);
                        Next::Step
                    } else {
                        Next::Stay
                    }
                }
                RUN if arrived(world) || t >= WALK_MAX => {
                    for m in 0..world.party.len().min(4) {
                        world.order_stop(m);
                        world.party[m].body.facing = 0;
                        world.party[m].step = 0x20;
                    }
                    Next::Step
                }
                BLAST => {
                    for k in 0..4 {
                        if self.fire[k].is_none() && t >= FUSE + BLAST_STAGGER * k as f32 {
                            let (x, y) = self.at[k];
                            self.fire[k] = Some(prop(world, "tlightin", x, y));
                            world.play_sound(Sound::ShotBurst, (cells(x), cells(y)));
                        }
                    }
                    if t >= FUSE + BLAST_STAGGER * 3.0 + LINGER {
                        Next::End
                    } else {
                        Next::Stay
                    }
                }
                _ => Next::Stay,
            }
        }

        /// The white flash on each blast.
        pub fn flash(&self, step: u8, t: f32) -> f32 {
            if step != BLAST {
                return 0.0;
            }
            (0..4)
                .map(|k| {
                    let since = t - (FUSE + BLAST_STAGGER * k as f32);
                    if (0.0..FLASH_TIME).contains(&since) {
                        FLASH * (1.0 - since / FLASH_TIME)
                    } else {
                        0.0
                    }
                })
                .fold(0.0, f32::max)
        }

        pub fn direct(&self, world: &mut World, step: u8, t: f32, end: bool) {
            // the lamps, all through
            for mb in world.party.iter_mut().take(4) {
                set_light(mb, LAMP);
            }
            if step == WORKING_STEP && !end {
                // kneeling at facing 0 (the take pose is drawn there): down, held, back up
                let frame = if t < KNEEL_STEP * DOWN.len() as f32 {
                    DOWN[(t / KNEEL_STEP) as usize]
                } else if t < WORKING - KNEEL_STEP {
                    CROUCH
                } else {
                    UP
                };
                for mb in world.party.iter_mut().take(4) {
                    mb.body.facing = 0;
                    mb.body.frame = frame;
                    mb.body.anim.start(0);
                }
            }
            for k in 0..4 {
                let since = match step.cmp(&BLAST) {
                    std::cmp::Ordering::Equal => t - (FUSE + BLAST_STAGGER * k as f32),
                    std::cmp::Ordering::Greater => f32::MAX,
                    std::cmp::Ordering::Less => -1.0,
                };
                let since = if end && since < 0.0 { f32::MAX } else { since };
                // the charge blinks until its blast, then smokes away
                if let Some(c) = self.charge[k] {
                    let o = &mut world.level.objects[c];
                    if since < 0.0 {
                        o.frame = CHARGE[(t / BLINK) as usize % CHARGE.len()];
                        o.lit = o.frame % 2 == 1;
                        o.glow = Some(Glow {
                            intensity: 8,
                            mark: 0,
                        });
                    } else {
                        let f = SMOKE_FIRST as f32 + since / SMOKE_STEP;
                        o.lit = false;
                        if f > SMOKE_LAST as f32 {
                            o.hidden = true;
                        } else {
                            o.frame = f as u16;
                        }
                    }
                }
                // the fire, its light fading as it burns
                if let Some(fi) = self.fire[k] {
                    let o = &mut world.level.objects[fi];
                    let f = (since.max(0.0) / FIRE_STEP) as u16;
                    if f >= FIRE_FRAMES {
                        o.hidden = true;
                        o.lit = false;
                    } else {
                        o.frame = f;
                        o.lit = true;
                        let k = 1.0 - f as f32 / FIRE_FRAMES as f32;
                        o.glow = Some(Glow {
                            intensity: (FIRE_LIGHT * k) as u8,
                            mark: 0,
                        });
                    }
                }
                // the pods left empty by its blast, wobbling until then (each out of step)
                let pods = self.pod[k].into_iter().map(|p| (p, k));
                let others = self.others.iter().copied().filter(|&(_, b)| b == k);
                for (n, (p, _)) in pods.chain(others).enumerate() {
                    let phase = (world.tick / 2) as usize + p + n;
                    world.level.objects[p].frame = if since >= 0.0 {
                        EMPTY
                    } else {
                        WOBBLE[phase % WOBBLE.len()]
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;

    /// The whole Shadowlands outro on level 13, after the game is won there as in play
    /// (`win_at_start`): every creature gone, four stand-ins walk in and gather round the
    /// bones, the bones give way to Vashnar in the blue member's look facing the view, and the
    /// outro ends (the ending follows).
    #[test]
    fn the_shadowlands_outro_plays_through() {
        let Some(mut w) = common::wizard_on(12, 39.5, 31.5) else {
            return;
        };
        crate::win_at_start(&mut w).expect("won");
        let mut o = Outro::for_world(&w).expect("an outro on level 13");
        // Vashnar's poses, frame by frame, once he is there
        let hz = w.rules.rules().ticks_per_second;
        let (mut t, mut poses) = (0.0, Vec::<(u16, u8)>::new());
        while !o.advance(&mut w, 1.0 / 60.0, hz).done {
            if let Some(v) = w.party.get(4) {
                let p = (v.body.frame, v.body.facing);
                if poses.last() != Some(&p) {
                    poses.push(p);
                }
            }
            t += 1.0 / 60.0;
            assert!(t < 60.0, "not over within a minute");
        }
        assert!(t > 8.0, "not cut short ({t:.1} s)");
        // he gets up from his bones as a revived member: lying (frame 32 at facing 0),
        // rising through 28, then standing facing the view
        assert_eq!(poses.first(), Some(&(32, 0)), "{poses:?}");
        assert!(poses.contains(&(28, 0)), "{poses:?}");
        assert_eq!(poses.last(), Some(&(0, vashnar::FACING)), "{poses:?}");
        assert!(
            w.level.objects.iter().all(|o| !o.beh.monster || o.hidden),
            "no creature shows"
        );
        let bones = w
            .level
            .objects
            .iter()
            .find(|o| o.id == vashnar::BONES)
            .unwrap();
        assert!(bones.hidden, "the bones gave way");
        assert_eq!(w.party.len(), 5, "four stand-ins and Vashnar");
        let v = 4;
        assert_eq!(w.member_look(v), 2, "Vashnar in the blue member's look");
        assert_eq!((w.party[v].body.x, w.party[v].body.y), (bones.x, bones.y));
        assert_eq!(w.party[v].body.facing, vashnar::FACING);
        gathered(&w, &vashnar::ROUND);
    }

    /// The whole Shadoworlds outro on file 11, after the game is won there: all twelve pods
    /// shown by props (the real ones hidden: lit, they would hatch), every creature gone, a
    /// charge and a blast at each of the four front-row pods, the four at the antechamber's
    /// far side, every pod empty and none hatched.
    #[test]
    fn the_shadoworlds_outro_plays_through() {
        let Some(d) = common::data(Game::Shadoworlds) else {
            return;
        };
        let mut w = World::new(d, 10);
        w.spawn_wizard(10, cells(19.5), cells(5.5));
        crate::win_at_start(&mut w).expect("won");
        let mut o = Outro::for_world(&w).expect("an outro on file 11");
        let t = run(&mut o, &mut w);
        assert!(t > 10.0, "not cut short ({t:.1} s)");
        assert!(
            w.level
                .objects
                .iter()
                .all(|o| !o.beh.monster || o.hidden || o.id == 0),
            "no creature shows"
        );
        let props = |ty: &str| {
            w.level
                .objects
                .iter()
                .filter(|o| o.type_name == ty && o.id == 0)
                .count()
        };
        assert_eq!(props("teggs"), 12, "every pod as a prop");
        assert!(
            (w.level.objects.iter()).all(|o| !o.beh.pod || o.hidden),
            "the real pods out of the scene"
        );
        assert_eq!(props("tfireman"), 0, "nothing hatched");
        assert_eq!(props("mine"), 4, "a charge at each");
        assert_eq!(props("tlightin"), 4, "a blast at each");
        assert!(
            w.level
                .objects
                .iter()
                .filter(|o| o.type_name == "teggs" && o.id == 0)
                .all(|o| o.frame == pods::EMPTY),
            "every pod empty"
        );
        gathered(&w, &pods::FAR);
    }

    /// Run `o` on a 60 Hz frame clock until it is over (at most a minute); the time taken.
    fn run(o: &mut Outro, w: &mut World) -> f32 {
        let hz = w.rules.rules().ticks_per_second;
        let mut t = 0.0;
        while t < 60.0 {
            if o.advance(w, 1.0 / 60.0, hz).done {
                return t;
            }
            t += 1.0 / 60.0;
        }
        panic!("not over within a minute");
    }

    /// Each stand-in within a quarter cell of its spot.
    fn gathered(w: &World, spots: &[(f32, f32); 4]) {
        for (m, &(x, y)) in spots.iter().enumerate() {
            let b = &w.party[m].body;
            let d = ((b.x - cells(x)).abs()).max((b.y - cells(y)).abs());
            assert!(d <= 0x40, "member {m} at its spot ({d:#x} off)");
        }
    }

    #[test]
    fn facings() {
        assert_eq!(facing_toward(0, 0, 0, -10), 0, "north");
        assert_eq!(facing_toward(0, 0, 10, 0), 2, "east");
        assert_eq!(facing_toward(0, 0, 0, 10), 4, "south");
        assert_eq!(facing_toward(0, 0, -10, 0), 6, "west");
        assert_eq!(facing_toward(0, 0, 10, 10), 3, "south-east");
    }
}
