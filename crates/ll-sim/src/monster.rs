//! Monster behaviour without a party present: the original's walk/turn/look decision loop
//! (`$151F8`, dispatch `$14D24`, walk step `$15296`, territory check `$15474`). Chasing and combat
//! need the party and are not implemented yet.
//!
//! States: 0 walk (handler `$14E26` calls the step routine), 1 turn left, 2 turn right,
//! 3 stand and look around (`$14E86`, script 0 with random head turns).

use crate::data::Scripts;
use crate::world::Level;
use crate::{CELL, Rng};

#[derive(Debug, Clone)]
pub struct MonsterAi {
    pub hp: u16,
    pub speed: u8,
    pub home: (i32, i32),
    pub range: (i32, i32),
    pub state: u8,
    pub counter: u8,
}

/// Decision tables at `$1522A`/`$1523A`/`$1523E`: d16 roll → state; per-state duration and script.
/// Walking (state 0) uses script 1, the walk cycle; looking around (state 3) uses script 0.
const DECIDE_STATE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 3, 3];
const STATE_DURATION: [u8; 4] = [8, 1, 1, 4];
const STATE_SCRIPT: [u8; 4] = [1, 0, 0, 0];
/// Walk step per facing (`$152F4`), position units.
const STEP: [(i32, i32); 8] = [
    (0, -16),
    (16, -16),
    (16, 0),
    (16, 16),
    (0, 16),
    (-16, 16),
    (-16, 0),
    (-16, -16),
];

impl MonsterAi {
    pub fn from_params(p: &serde_json::Value, _facing: u8) -> Self {
        let g = |k: &str| p.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
        let pair = |k: &str| {
            p.get(k)
                .and_then(|v| v.as_array())
                .map(|a| {
                    (
                        a[0].as_i64().unwrap_or(0) as i32,
                        a[1].as_i64().unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((0, 0))
        };
        MonsterAi {
            hp: g("hp") as u16,
            speed: g("speed") as u8,
            home: pair("home"),
            range: pair("range"),
            state: 0,
            counter: 1,
        }
    }

    /// Territory box: [home, home + range) in cells (`$15474`).
    fn in_territory(&self, x: i32, y: i32) -> bool {
        let (hx, hy) = (self.home.0 * CELL, self.home.1 * CELL);
        x >= hx && x < hx + self.range.0 * CELL && y >= hy && y < hy + self.range.1 * CELL
    }
}

pub fn tick(lvl: &mut Level, i: usize, scripts: Option<&Scripts>, rng: &mut Rng) {
    let o = &mut lvl.objects[i];
    let ai = o.monster.as_mut().unwrap();
    // decide
    ai.counter = ai.counter.saturating_sub(1);
    if ai.counter == 0 {
        let r = (rng.byte() & 15) as usize;
        ai.state = DECIDE_STATE[r];
        ai.counter = STATE_DURATION[ai.state as usize];
        o.anim.start(STATE_SCRIPT[ai.state as usize]);
        match ai.state {
            1 => o.facing = (o.facing + 6) & 7,
            2 => o.facing = (o.facing + 2) & 7,
            _ => {}
        }
    }
    // animate
    if let Some(s) = scripts {
        let out = o.anim.step(s, rng);
        if let Some(f) = out.frame {
            o.frame = f as u16;
        }
        if let Some(f) = out.facing {
            o.facing = f;
        }
        o.facing = (o.facing as i8 + out.turn).rem_euclid(8) as u8;
    }
    // walk: the whole footprint must stay clear of walls (`$9B98`), the centre in territory
    if ai.state == 0 {
        let (dx, dy) = STEP[o.facing as usize & 7];
        let (nx, ny) = (o.x + dx, o.y + dy);
        let (ex, ey) = if o.facing & 2 != 0 {
            (o.extent.1, o.extent.0)
        } else {
            o.extent
        };
        let in_territory = ai.in_territory(nx, ny);
        let (x0, y0) = (o.x, o.y);
        // a monster placed overlapping a wall may still move as long as its centre can
        let free = lvl.box_free(nx, ny, ex, ey) || !lvl.box_free(x0, y0, ex, ey);
        if in_territory && free && lvl.passable(x0, y0, nx, ny) {
            let o = &mut lvl.objects[i];
            o.x = nx;
            o.y = ny;
        } else {
            // blocked: decide again next tick
            lvl.objects[i].monster.as_mut().unwrap().counter = 1;
        }
    }
}
