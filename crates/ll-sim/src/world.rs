//! World state and the main tick.

use crate::anim::AnimState;
use crate::behaviour::{Behaviour, Motion};
use crate::data::{GameData, ObjectFile, Scripts};
use crate::logic::{Event, Gate};
use crate::monster::MonsterAi;
use crate::{Archetype, CELL, Mount, Rng};
use std::sync::Arc;

/// One map cell.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tile {
    /// Local floor slot (→ `Level::floor_ids`); none outside the level and where the sky shows.
    pub floor: Option<u8>,
    /// Wall face on the north / west edge: local wall slot.
    pub north: Option<u8>,
    pub west: Option<u8>,
    /// Movement blocked across the north / west edge (walls, closed doors).
    pub block_north: bool,
    pub block_west: bool,
}

#[derive(Debug, Clone)]
pub struct Object {
    /// The profile's label for it: for debugging, tests and the editor. The engine branches
    /// only on `beh`.
    pub arch: Archetype,
    /// What it does (bake `types.json`).
    pub beh: Behaviour,
    pub mount: Mount,
    /// Retail type id and name: provenance for debugging only.
    pub retail_kind: u16,
    pub type_name: String,
    pub id: u16,
    /// Hidden objects (negative type in the data) are not drawn and do nothing until shown.
    pub hidden: bool,
    pub x: i32,
    pub y: i32,
    pub frame: u16,
    /// 0..7, monsters only meaningful (0 = north, clockwise in 45° steps).
    pub facing: u8,
    /// Switch/door/lever state ("on" = open for doors).
    pub on: bool,
    pub lit: bool,
    pub weight: u8,
    pub outputs: Vec<usize>,
    pub params: serde_json::Value,
    pub anim: AnimState,
    pub monster: Option<MonsterAi>,
    /// Door edge this object controls: (cell x, cell y, is_west_edge).
    pub door_edge: Option<(i32, i32, bool)>,
    pub change_requested: bool,
    /// A trigger touched by a mover's box since its last tick (`+0x07` bit 7).
    pub touched: bool,
    /// The input was on when the gates last collected their inputs: the first signal after
    /// it turns on queues its self-resets (`gate_signal_one` `$2B46`, `+0x15` bit 1).
    pub signalled: bool,
    /// Frame animation in progress (doors, levers, bricks): +1 / −1 frame per tick, 0 idle.
    pub door_step: i8,
    /// Swinging doors (tdoor): the closed frame (0: standing in the west edge, 2: in the
    /// north edge). The door swings on the hinge at its cell's corner (x, y) to the other one.
    pub door_closed: u16,
    /// Not drawn: state +0x14 bit 3, which the draw-list builder ($DE76) skips. Set at load
    /// from the saved bit (except for wall-mounted types, whose bit the engine recomputes every
    /// frame) and for types whose init sets it (destroy, texit); cleared by the "show" action,
    /// except for exits ($2C84). Examples: teleporters until a gate shows them, and the
    /// invisible pressure plates (level 1's developer shortcut).
    pub invisible: bool,
    /// Footprint half-extents (x, y) when facing north/south; swapped for east/west.
    pub extent: (i32, i32),
}

impl Object {
    fn from_file(o: &ObjectFile, beh: Behaviour) -> Self {
        let x = (o.x * CELL as f32).round() as i32;
        let y = (o.y * CELL as f32).round() as i32;
        let door_edge = beh.door().is_some().then(|| {
            let (fx, fy) = (x.rem_euclid(CELL), y.rem_euclid(CELL));
            // Doors sit on a cell edge: an integral x means the west edge, else the north edge.
            if !(32..=CELL - 32).contains(&fx) {
                ((x + 32).div_euclid(CELL), y.div_euclid(CELL), true)
            } else {
                let _ = fy;
                (x.div_euclid(CELL), (y + 32).div_euclid(CELL), false)
            }
        });
        let monster = beh
            .monster
            .then(|| MonsterAi::from_params(&o.params, o.facing));
        Object {
            arch: o.archetype,
            beh,
            mount: o.mount,
            retail_kind: o.kind,
            type_name: o.type_name.clone(),
            id: o.id,
            hidden: o.inactive,
            x,
            y,
            frame: o.frame,
            facing: o.facing,
            on: o.on,
            lit: o.lit,
            weight: o.weight,
            outputs: o.outputs.clone(),
            params: o.params.clone(),
            anim: AnimState::default(),
            monster,
            door_edge,
            change_requested: false,
            touched: false,
            signalled: false,
            door_step: 0,
            door_closed: o.frame & 3,
            invisible: o.no_draw,
            extent: (0, 0),
        }
    }

    pub fn cell(&self) -> (i32, i32) {
        (self.x.div_euclid(CELL), self.y.div_euclid(CELL))
    }

    /// Destination of stairs/exits/teleporters/pits: (level index, x, y) in position units.
    pub fn destination(&self) -> Option<(usize, i32, i32)> {
        let p = &self.params;
        let l = p.get("dest_level")?.as_u64()? as usize;
        let x = (p.get("dest_x")?.as_f64()? * CELL as f64) as i32;
        let y = (p.get("dest_y")?.as_f64()? * CELL as f64) as i32;
        Some((l.checked_sub(1)?, x, y))
    }
}

pub struct Level {
    pub index: usize,
    pub width: i32,
    pub height: i32,
    pub palette: u16,
    pub floor_ids: [u8; 16],
    pub wall_ids: [u8; 16],
    pub tiles: Vec<Tile>,
    pub objects: Vec<Object>,
    pub gates: Vec<Gate>,
    pub events: Vec<Event>,
    /// Bumped whenever a wall is removed (destroyable walls), so renderers rebuild.
    pub walls_version: u32,
}

impl Level {
    /// A bare level of `w`×`h` tiles, for tests.
    pub fn test_level(w: i32, h: i32, tiles: Vec<Tile>) -> Level {
        Level {
            index: 0,
            width: w,
            height: h,
            palette: 0,
            floor_ids: [0; 16],
            wall_ids: [0; 16],
            tiles,
            objects: Vec::new(),
            gates: Vec::new(),
            events: Vec::new(),
            walls_version: 0,
        }
    }

    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| &self.tiles[(y * self.width + x) as usize])
    }
    fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| &mut self.tiles[(y * self.width + x) as usize])
    }

    /// Can something move in a straight line from (x0,y0) to (x1,y1) (one step, < 1 cell)?
    pub fn passable(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let (c0x, c0y) = (x0.div_euclid(CELL), y0.div_euclid(CELL));
        let (c1x, c1y) = (x1.div_euclid(CELL), y1.div_euclid(CELL));
        if self.tile(c1x, c1y).is_none() {
            return false;
        }
        let xcross = |cx0: i32, cx1: i32, row: i32| -> bool {
            if cx1 > cx0 {
                !self.tile(cx1, row).is_none_or(|t| t.block_west)
            } else {
                !self.tile(cx0, row).is_none_or(|t| t.block_west)
            }
        };
        let ycross = |cy0: i32, cy1: i32, col: i32| -> bool {
            if cy1 > cy0 {
                !self.tile(col, cy1).is_none_or(|t| t.block_north)
            } else {
                !self.tile(col, cy0).is_none_or(|t| t.block_north)
            }
        };
        match (c0x != c1x, c0y != c1y) {
            (false, false) => true,
            (true, false) => xcross(c0x, c1x, c0y),
            (false, true) => ycross(c0y, c1y, c0x),
            // diagonal across a corner: both orderings must be possible
            (true, true) => {
                (xcross(c0x, c1x, c0y) && ycross(c0y, c1y, c1x))
                    && (ycross(c0y, c1y, c0x) && xcross(c0x, c1x, c1y))
            }
        }
    }

    /// Is a footprint box (centre x, y; half-extents ex, ey) inside the map and free of blocked
    /// edges? Walls are thin: only edges strictly inside the box count.
    pub fn box_free(&self, x: i32, y: i32, ex: i32, ey: i32) -> bool {
        let (x0, x1) = (
            (x - ex).div_euclid(CELL),
            (x + ex - 1).max(x - ex).div_euclid(CELL),
        );
        let (y0, y1) = (
            (y - ey).div_euclid(CELL),
            (y + ey - 1).max(y - ey).div_euclid(CELL),
        );
        if x0 < 0 || y0 < 0 || x1 >= self.width || y1 >= self.height {
            return false;
        }
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let t = self.tile(cx, cy).unwrap();
                if (cx > x0 && t.block_west) || (cy > y0 && t.block_north) {
                    return false;
                }
            }
        }
        true
    }

    fn set_door(&mut self, i: usize, open: bool) {
        self.objects[i].on = open;
        self.set_door_edge(i, open);
    }

    /// Unblock (open) or block a door's edge without changing its on/off state.
    fn set_door_edge(&mut self, i: usize, open: bool) {
        if let Some((cx, cy, west)) = self.objects[i].door_edge
            && let Some(t) = self.tile_mut(cx, cy)
        {
            if west {
                t.block_west = !open || t.west.is_some();
            } else {
                t.block_north = !open || t.north.is_some();
            }
        }
    }
}

pub struct World {
    pub data: Arc<GameData>,
    pub level: Level,
    /// Levels visited and left, as they were left: objects, walls, gates and pending events
    /// (frozen until the level is entered again; party.md, Level persistence; D-G2).
    pub stored: std::collections::HashMap<usize, Level>,
    /// The party (for now at most the wizard; design.md, Wizard mode).
    pub party: Vec<crate::party::Member>,
    pub tick: u64,
    pub rng: Rng,
}

impl World {
    pub fn new(data: Arc<GameData>, level: usize) -> Self {
        let lvl = Self::build_level(&data, level);
        World {
            data,
            level: lvl,
            stored: Default::default(),
            party: Vec::new(),
            tick: 0,
            rng: Rng(0x2b41_1d87),
        }
    }

    /// A world on a level built elsewhere (synthetic test levels).
    pub fn with_level(data: Arc<GameData>, level: Level) -> Self {
        World {
            data,
            level,
            stored: Default::default(),
            party: Vec::new(),
            tick: 0,
            rng: Rng(0x2b41_1d87),
        }
    }

    fn build_level(data: &GameData, index: usize) -> Level {
        let lf = &data.levels[index];
        let (w, h) = (lf.width as i32, lf.height as i32);
        let slot = |v: i8| (v >= 0).then_some(v as u8);
        let tiles = (0..(w * h) as usize)
            .map(|i| Tile {
                floor: u8::try_from(lf.floor[i]).ok(),
                north: slot(lf.north[i]),
                west: slot(lf.west[i]),
                block_north: lf.north[i] >= 0,
                block_west: lf.west[i] >= 0,
            })
            .collect();
        let objects: Vec<Object> = data.objects[index]
            .iter()
            .map(|f| {
                let beh = data
                    .types
                    .get(&f.type_name)
                    .map(|t| t.behaviour)
                    .unwrap_or_default();
                let mut o = Object::from_file(f, beh);
                // Retail data bug fix: level 1 (64×34) stores two "<--" signs at y 34.5 and
                // 51.5, past the map, so the original never shows them. Their x is exactly
                // the east boundary wall; wrapped by 32 rows they hang on it at 2.5 and 19.5.
                // Only these two records in the game are out of bounds.
                while o.y >= h * CELL && o.y >= 32 * CELL {
                    o.y -= 32 * CELL;
                }
                if let Some(Some(st)) = data.sprites.get(&o.type_name) {
                    if let Some([ex, ey]) = st.extent {
                        o.extent = (ex as i32, ey as i32);
                    }
                    // wall-mounted types (class bit 11) have their draw bit recomputed every
                    // frame, so their saved value means nothing
                    if st.class & 0x0800 != 0 {
                        o.invisible = false;
                    }
                }
                if o.beh.never_drawn {
                    o.invisible = true;
                }
                o
            })
            .collect();
        let gates = data.logic[index].iter().cloned().map(Gate::new).collect();
        let mut level = Level {
            index,
            width: w,
            height: h,
            palette: lf.palette,
            floor_ids: lf.floor_ids,
            wall_ids: lf.wall_ids,
            tiles,
            objects,
            gates,
            events: Vec::new(),
            walls_version: 0,
        };
        for i in 0..level.objects.len() {
            if let Some(m) = level.objects[i].beh.door() {
                let o = &mut level.objects[i];
                // frame bit 2 is the outline (cutaway) version, a view concern, not state
                o.frame = m.rest_frame(o.frame, o.on);
                if let Some(Motion::Slide { path, .. }) = o.beh.motion {
                    slide_door(o, &path);
                }
                if !level.objects[i].hidden {
                    let open = level.objects[i].on;
                    level.set_door(i, open);
                }
            }
        }
        level
    }

    /// Switch to another level (debug traversal / transports). The level left is kept as it
    /// is, with its pending events frozen; a level visited before comes back as it was left.
    pub fn enter_level(&mut self, index: usize) {
        if index == self.level.index {
            return;
        }
        let next = self
            .stored
            .remove(&index)
            .unwrap_or_else(|| Self::build_level(&self.data, index));
        let left = std::mem::replace(&mut self.level, next);
        self.stored.insert(left.index, left);
    }

    pub fn scripts(&self, type_name: &str) -> Option<&Scripts> {
        self.data.sprites.get(type_name)?.as_ref()?.scripts.as_ref()
    }

    /// Debug: toggle the input object (lever, switch…) closest to a point, within one cell.
    /// The message object `i` shows when read (signs, scrolls…): its lines of text.
    pub fn message(&self, i: usize) -> Option<&[String]> {
        let o = self.level.objects.get(i)?;
        self.data.text.get(&o.id).map(Vec::as_slice)
    }

    /// Operate object `i` (debug: no party, no reach check) if it is a lever, switch, lock,
    /// slot, brick, door or destroyable wall. Returns whether it was.
    pub fn debug_use(&mut self, i: usize) -> bool {
        let Some(o) = self.level.objects.get_mut(i) else {
            return false;
        };
        if o.hidden || !o.beh.operable() {
            return false;
        }
        o.change_requested = true;
        true
    }

    pub fn debug_use_near(&mut self, x: i32, y: i32) -> Option<usize> {
        let best = self
            .level
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.hidden && (o.beh.gate_input || o.beh.door().is_some()))
            .map(|(i, o)| (i, (o.x - x).pow(2) + (o.y - y).pow(2)))
            .filter(|&(_, d)| d < CELL * CELL)
            .min_by_key(|&(_, d)| d)?
            .0;
        self.level.objects[best].change_requested = true;
        Some(best)
    }

    /// A destroyable wall (secret passage) removes its wall when triggered, once (destroy
    /// module: init sets the sub-cell position, tick latches state +0x15 bit 1 and hands the
    /// map cell to the engine). Frames 0–3 sit on an x-edge and remove the north wall of
    /// their cell; frames 4–7 sit at x.875 and remove the west wall of the next cell.
    fn destroy_wall(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        if o.on {
            return;
        }
        o.on = true;
        let (cx, cy, west) = if o.frame & 4 == 0 {
            (
                o.x.div_euclid(CELL),
                (o.y + CELL / 2).div_euclid(CELL),
                false,
            )
        } else {
            (
                (o.x + CELL / 2).div_euclid(CELL),
                o.y.div_euclid(CELL),
                true,
            )
        };
        if let Some(t) = self.level.tile_mut(cx, cy) {
            if west {
                t.west = None;
                t.block_west = false;
            } else {
                t.north = None;
                t.block_north = false;
            }
            self.level.walls_version += 1;
        }
    }

    /// One tick of a door animation (the module tick routines of tsdoor/tsdoor1 and tnsdoor).
    /// The edge is passable whenever the frame is not 0; the on/off state flips when the
    /// animation stops.
    fn step_door(&mut self, i: usize) {
        self.step_motion(i);
        // when its animation stops, a lever or door re-arms the gate that targets it, if that
        // gate has no delay/revert trailer (interaction.md; a brick re-arms its own gate too,
        // where retail clears the next gate's: D-G6)
        if self.level.objects[i].door_step == 0
            && let Some(g) = self
                .level
                .gates
                .iter_mut()
                .find(|g| g.def.target == Some(i))
            && !g.has_trailer()
        {
            g.fired = false;
        }
    }

    fn step_motion(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        let Some(motion) = o.beh.motion else {
            o.door_step = 0;
            return;
        };
        if motion == Motion::Toggle {
            // tlever / tbrick tick: one frame per tick, stop on an even frame; on at frame 2
            o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
            if o.frame & 1 == 0 {
                o.door_step = 0;
            }
            o.on = o.frame & 3 == 2;
            return;
        }
        if motion == Motion::Swing {
            self.step_swing_door(i);
            return;
        }
        let open = if let Motion::Slide { path, .. } = motion {
            o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
            slide_door(o, &path);
            if o.frame & 1 == 0 {
                o.door_step = 0;
                o.on = o.frame & 3 == 2;
            }
            o.frame & 3 != 0
        } else {
            o.frame = (o.frame & !3) | ((o.frame as i16 + o.door_step as i16) as u16 & 3);
            if matches!(o.frame & 3, 0 | 3) {
                o.door_step = 0;
                o.on = o.frame & 3 == 3;
            }
            o.frame & 3 != 0
        };
        self.level.set_door_edge(i, open);
    }

    /// One tick of a swinging door (tdoor tick, +0xB8). It steps one frame per tick and stops
    /// on an even frame: frame 0 stands in the west edge of its cell, frame 2 in the north edge,
    /// 1 and 3 are halfway, swinging on the hinge at the cell's corner (x, y). Its position
    /// follows (table at +0xB0), and each edge blocks only while the door stands in it: the
    /// west edge at frame 0, the north edge at frame 2 (a wall there blocks regardless).
    fn step_swing_door(&mut self, i: usize) {
        let o = &mut self.level.objects[i];
        o.frame = (o.frame & !3) | ((o.frame + 1) & 3);
        let f = o.frame & 3;
        let (cx, cy) = match o.door_edge {
            Some((cx, cy, _)) => (cx, cy),
            None => return,
        };
        let (lx, ly) = if f == 2 { (0x80, 0x00) } else { (0x00, 0x80) };
        o.x = cx * CELL + lx;
        o.y = cy * CELL + ly;
        if f & 1 == 0 {
            o.door_step = 0;
            o.on = f != o.door_closed;
        }
        if let Some(t) = self.level.tile_mut(cx, cy) {
            t.block_west = f == 0 || t.west.is_some();
            t.block_north = f == 2 || t.north.is_some();
        }
    }

    /// Advance one tick.
    pub fn step(&mut self) {
        self.tick += 1;
        self.party_tick();
        self.update_objects();
        self.run_logic();
    }

    fn update_objects(&mut self) {
        let scripts: Vec<Option<Scripts>> = self
            .level
            .objects
            .iter()
            .map(|o| self.scripts(&o.type_name).cloned())
            .collect();
        for i in 0..self.level.objects.len() {
            if self.level.objects[i].hidden {
                continue;
            }
            // switches / levers / doors: apply requested state changes
            if self.level.objects[i].change_requested {
                self.level.objects[i].change_requested = false;
                let o = &mut self.level.objects[i];
                if o.beh.removes_wall {
                    self.destroy_wall(i);
                } else if let Some(m) = o.beh.motion {
                    o.door_step = match m {
                        // portcullis: up from closed, back down from anywhere else
                        Motion::Lift if o.frame & 3 != 0 => -1,
                        // sliding and swinging doors, levers and bricks: one phase per tick
                        // through 0 → 1 → 2 (open, on) → 3 → 0
                        _ => 1,
                    };
                } else if o.beh.gate_input {
                    o.on = !o.on;
                    if o.beh.pressed_frame {
                        // the floor switch shows frame 1 while pressed (tfswitch tick)
                        o.frame = (o.frame & !1) | o.on as u16;
                    }
                }
            }
            if self.level.objects[i].door_step != 0 {
                self.step_door(i);
            }
            if self.level.objects[i].monster.is_some() {
                crate::monster::tick(&mut self.level, i, scripts[i].as_ref(), &mut self.rng);
            } else if let Some(c) = self.level.objects[i].beh.cycle {
                // frame loops: torch flames, teleporters, fountains, altar bowls
                let o = &mut self.level.objects[i];
                let phase = (o.frame & 3) as u8;
                if self.tick.is_multiple_of(c.period.max(1) as u64)
                    && (!c.when_lit || o.lit)
                    && c.below_frame.is_none_or(|b| o.frame < b)
                    && c.stop_phase != Some(phase)
                {
                    o.frame = (o.frame & !3) | ((phase + 1) % c.len.max(1)) as u16;
                }
            }
        }
    }

    fn run_logic(&mut self) {
        let lvl = &mut self.level;
        // 1. inputs: every gate starts empty, inputs that are on set their bit. The first
        //    signal after an input turns on queues a toggle on itself for every gate entry
        //    with a self-reset delay (raw ticks; `$2B46`); toggles due in the same pass merge
        //    into one state change.
        for g in &mut lvl.gates {
            g.inputs = 0;
        }
        for (oi, o) in lvl.objects.iter_mut().enumerate() {
            let on = !o.hidden && o.on && o.beh.gate_input;
            let first = on && !o.signalled;
            o.signalled = on;
            if !on {
                continue;
            }
            for &gi in &o.outputs {
                let Some(g) = lvl.gates.get_mut(gi) else {
                    continue;
                };
                let Some(bit) = g.def.inputs.iter().position(|inp| inp.object == Some(oi)) else {
                    continue;
                };
                g.inputs |= 1 << bit;
                let delay = g.def.inputs[bit].reset_delay;
                if first && delay != 0 {
                    lvl.events.push(Event {
                        remaining: delay as u32,
                        target: oi,
                        action: 0,
                        gate: None,
                    });
                }
            }
        }
        // 2. the event pass: due events run, the rest count down
        let mut i = 0;
        while i < lvl.events.len() {
            if lvl.events[i].remaining > 0 {
                lvl.events[i].remaining -= 1;
                i += 1;
                continue;
            }
            let e = lvl.events.remove(i);
            apply_action(lvl, e.target, e.action);
            if e.action & crate::logic::REARM != 0
                && let Some(g) = e.gate.and_then(|gi| lvl.gates.get_mut(gi))
            {
                g.latched = false;
            }
        }
        // 3. the gate pass: events queued here run from the next tick's pass
        for (gi, g) in lvl.gates.iter_mut().enumerate() {
            g.evaluate(gi, &mut lvl.events);
        }
    }
}

/// Sliding doors move along their edge as they open: the tick routine sets the low bytes of
/// the position (sub-cell x, y) from a table per direction (record +0x08) and frame & 3:
/// the motion's `path`.
/// tsdoor (in a y-edge) slides along y, tsdoor1 (in an x-edge) along x; direction 1 slides
/// the other way, so tsdoor1's two wings part. Frame 2 (open) has no image.
fn slide_door(o: &mut Object, path: &[[[u8; 2]; 4]; 2]) {
    let [lx, ly] = path[(o.facing & 1) as usize][(o.frame & 3) as usize];
    o.x = (o.x & !0xff) | lx as i32;
    o.y = (o.y & !0xff) | ly as i32;
}

fn apply_action(lvl: &mut Level, target: usize, action: u16) {
    let Some(o) = lvl.objects.get_mut(target) else {
        return;
    };
    match action & 0xf {
        0 | 1 => o.change_requested = true,
        2 => o.hidden = true,
        3 => {
            // "show" also clears the don't-draw bit, except for exits ($2C84)
            if !o.beh.show_keeps_undrawn {
                o.invisible = false;
            }
            if o.hidden {
                o.hidden = false;
                if o.door_edge.is_some() {
                    let open = o.on;
                    lvl.set_door(target, open);
                }
            }
        }
        4 | 6 => {
            if !o.on {
                o.change_requested = true;
            }
        }
        _ => {
            if o.on {
                o.change_requested = true;
            }
        }
    }
}

/// The name of a gate action (logic.md, Event queue).
pub fn action_name(action: u16) -> &'static str {
    match action & 0xf {
        0 | 1 => "TOGGLE",
        2 => "HIDE",
        3 => "SHOW",
        4 => "ON",
        5 => "OFF",
        6 => "PULSE IF OFF",
        7 => "PULSE IF ON",
        _ => "?",
    }
}

impl World {
    /// What object `i` is and does, as short upper-case lines for an inspect panel: type and
    /// id, position, state, parameters, its gate wiring and its pending events.
    pub fn describe(&self, i: usize) -> Vec<String> {
        let Some(o) = self.level.objects.get(i) else {
            return Vec::new();
        };
        let mut out = vec![
            format!("{} {}  (OBJECT {i})", o.type_name.to_uppercase(), o.id),
            format!(
                "{:?} AT {:.2},{:.2}",
                o.arch,
                o.x as f32 / CELL as f32,
                o.y as f32 / CELL as f32
            )
            .to_uppercase(),
        ];
        let mut state = vec![if o.on { "ON" } else { "OFF" }.to_string()];
        if o.hidden {
            state.push("HIDDEN".into());
        }
        if o.invisible {
            state.push("UNDRAWN".into());
        }
        if o.lit {
            state.push("LIT".into());
        }
        state.push(format!("FRAME {} FACING {}", o.frame, o.facing));
        out.push(state.join(" "));
        if let Some(m) = &o.monster {
            out.push(format!("HP {} STATE {} SPEED {}", m.hp, m.state, m.speed));
        }
        if let Some((l, x, y)) = o.destination() {
            out.push(format!(
                "TO LEVEL {} AT {:.2},{:.2}",
                l + 1,
                x as f32 / CELL as f32,
                y as f32 / CELL as f32
            ));
        }
        if let serde_json::Value::Object(p) = &o.params {
            let skip = [
                "dest_level",
                "dest_x",
                "dest_y",
                "hp",
                "speed",
                "home",
                "range",
            ];
            let rest: Vec<String> = p
                .iter()
                .filter(|(k, v)| !skip.contains(&k.as_str()) && !v.is_null())
                .map(|(k, v)| format!("{k} {v}").to_uppercase())
                .collect();
            for chunk in rest.chunks(3) {
                out.push(chunk.join("  "));
            }
        }
        for &gi in &o.outputs {
            if let Some(g) = self.level.gates.get(gi) {
                let target = g
                    .def
                    .target
                    .and_then(|t| self.level.objects.get(t))
                    .map_or("-".into(), |t| t.id.to_string());
                out.push(format!(
                    "INPUT OF GATE {gi}: {} {target}",
                    action_name(g.def.action_code)
                ));
            }
        }
        for (gi, g) in self.level.gates.iter().enumerate() {
            if g.def.target == Some(i) {
                let inputs: Vec<String> = g
                    .def
                    .inputs
                    .iter()
                    .filter_map(|inp| inp.object.and_then(|j| self.level.objects.get(j)))
                    .map(|s| s.id.to_string())
                    .collect();
                let mut flags = Vec::new();
                if g.def.all_inputs {
                    flags.push("ALL".to_string());
                }
                if g.def.revert_on_release {
                    flags.push("REVERT ON RELEASE".into());
                }
                if g.def.delay_ticks != 0 {
                    flags.push(format!("DELAY {}", g.def.delay_ticks));
                }
                if g.def.revert_after_ticks != 0 {
                    flags.push(format!("REVERT {}", g.def.revert_after_ticks));
                }
                if g.fired {
                    flags.push("FIRED".into());
                }
                if g.latched {
                    flags.push("LATCHED".into());
                }
                out.push(format!(
                    "GATE {gi} {} FROM {}",
                    action_name(g.def.action_code),
                    inputs.join(",")
                ));
                if !flags.is_empty() {
                    out.push(format!("  {}", flags.join(" ")));
                }
            }
        }
        for e in self.level.events.iter().filter(|e| e.target == i) {
            out.push(format!(
                "PENDING {} IN {} TICKS",
                action_name(e.action),
                e.remaining + 1
            ));
        }
        out
    }
}
