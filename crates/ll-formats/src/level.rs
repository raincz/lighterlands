//! Level table (`llist.obj`), map grids (`mmapNNN`) and object lists (`sprites.pak`).
//! See `docs/levels.md`.

use crate::{Error, Result, be16, bytekiller};

pub const LEVEL_RECORD: usize = 40;

#[derive(Debug, Clone)]
pub struct LevelInfo {
    pub width: u16,
    pub height: u16,
    pub floor_ids: [u8; 16],
    pub wall_ids: [u8; 16],
    pub extra: [u16; 2],
}

/// Parse the 14-record level table.
pub fn level_table(data: &[u8]) -> Result<Vec<LevelInfo>> {
    data.as_chunks::<LEVEL_RECORD>()
        .0
        .iter()
        .map(|r| {
            Ok(LevelInfo {
                width: be16(r, 0)?,
                height: be16(r, 2)?,
                floor_ids: r[4..20].try_into().unwrap(),
                wall_ids: r[20..36].try_into().unwrap(),
                extra: [be16(r, 36)?, be16(r, 38)?],
            })
        })
        .collect()
}

/// One map cell, decoded from planes A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    /// Local floor slot (index into `LevelInfo::floor_ids`).
    pub floor: u8,
    /// Wall on the north edge: local wall slot.
    pub north: Option<u8>,
    /// Wall on the west edge: local wall slot.
    pub west: Option<u8>,
}

/// Cells between the starts of two map rows in the stored map.
pub const MAP_STRIDE: usize = 64;

pub struct Map {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Cell>,
}

impl Map {
    /// Parse a decompressed map for a level of the given dimensions.
    ///
    /// Rows are stored `MAP_STRIDE` (64) cells apart whatever the level's width: a narrower level
    /// pads its rows (Shadoworlds levels 3, 5, 9 and 11; every Shadowlands level is 64 wide).
    pub fn parse(data: &[u8], width: usize, height: usize) -> Result<Self> {
        let stride = if data.len() >= 2 * MAP_STRIDE * height {
            MAP_STRIDE
        } else {
            width
        };
        let plane = stride * height;
        if width > stride || data.len() < 2 * plane {
            return Err(Error::Truncated("map smaller than 2 × width × height"));
        }
        let cells = (0..width * height)
            .map(|i| {
                let j = (i / width) * stride + i % width;
                let (a, b) = (data[j], data[plane + j]);
                Cell {
                    floor: a & 15,
                    west: (a & 0x10 != 0).then_some(b & 15),
                    north: (a & 0x20 != 0).then_some(b >> 4),
                }
            })
            .collect();
        Ok(Map {
            width,
            height,
            cells,
        })
    }

    pub fn cell(&self, x: usize, y: usize) -> Cell {
        self.cells[y * self.width + x]
    }
}

pub const OBJECT_RECORD: usize = 48;
const OBJ_INDEX_ENTRIES: usize = 18;
const OBJ_DATA_BASE: usize = OBJ_INDEX_ENTRIES * 4;
/// Number of chunks that hold real data (the rest of the index is runtime scratch).
pub const OBJECT_CHUNKS: usize = 13;

/// Decode the per-level object lists from `sprites.pak`. Each item holds raw 48-byte records.
pub fn object_lists(data: &[u8]) -> Result<Vec<Vec<[u8; OBJECT_RECORD]>>> {
    let mut out = Vec::new();
    for i in 0..OBJECT_CHUNKS {
        let off = be16(data, 4 * i)? as usize + OBJ_DATA_BASE;
        let len = be16(data, 4 * i + 2)? as usize;
        let count = be16(data, off)? as usize;
        if count == 0 {
            // an empty level: the count alone, no stream (Shadoworlds level 13)
            out.push(Vec::new());
            continue;
        }
        let raw = bytekiller::decode_stream(data, off + 2, off + len)?;
        if raw.len() != count * OBJECT_RECORD {
            return Err(Error::Corrupt("object chunk size does not match its count"));
        }
        out.push(raw.as_chunks::<OBJECT_RECORD>().0.to_vec());
    }
    Ok(out)
}

/// Fields of a 48-byte object record that are understood so far. See `docs/objects.md`.
#[derive(Debug, Clone)]
pub struct ObjectRecord {
    /// Type id (index into `module::TYPE_NAMES`).
    pub kind: u16,
    /// Stored as `!kind` (negative) in the file: present but inactive/hidden.
    pub inactive: bool,
    /// Position in 1/256 cell units.
    pub x: u16,
    pub y: u16,
    pub frame: u16,
    pub flags: u16,
    /// Global object id; also the key of the object's message in `text.dat`.
    pub id: u16,
    /// Contained objects (chests, books): indices into the same level's list.
    pub contents: Vec<usize>,
    /// Gate offsets (into this level's `logic` table) this object drives (input types only).
    pub outputs: Vec<u16>,
    /// Orientation flag (+0x08 bit 1): footprint rotated 90°.
    pub rotated: bool,
    /// Initial state bytes +0x14 (bit 4 = on) and +0x15 (bit 6 = lit/active for torches).
    pub state: [u8; 2],
    /// Weight (+0x1A) as summed by floor switches (party members and bones count ×4).
    /// Coin slots reuse this byte as a coin counter.
    pub weight: u8,
    /// Type-specific parameters that are understood.
    pub params: Params,
}

/// Type-specific record parameters, as read by the type's own code.
#[derive(Debug, Clone, PartialEq)]
pub enum Params {
    None,
    /// Stairs (5), exits (13), pits (23), teleporters (20): +0x12 level (0-based), +0x16/+0x18 x/y.
    Destination {
        level: u16,
        x: u16,
        y: u16,
    },
    /// Floor switch (19): pressed while the weight on it is within [min, max].
    WeightRange {
        min: u16,
        max: u16,
    },
    /// Lock (9) and key (4): byte +0x20 must match.
    KeyCode(u8),
    /// Coin slot (21): coins still required, by coin frame 0/1/2 (+0x1A, +0x21, +0x20).
    Coins([u8; 3]),
    /// Torch (1): fuel (+0x1E, one unit per 46 ticks; max +0x1F, refilled by altars), light value (+0x23).
    Torch {
        fuel: u8,
        max_fuel: u8,
        light: u8,
    },
    /// Carryable item: current/max at +0x1E/+0x1F (food: nourishment; bows: likely arrows;
    /// weapons, books, staffs: charges or condition, restored to max by altars).
    Item {
        charges: u8,
        max: u8,
    },
    /// Scroll (16): an item whose `+0x29` is its spell (magic.md, The spells).
    Scroll {
        charges: u8,
        max: u8,
        spell: u8,
    },
    /// Altar (41): remaining uses (+0x12).
    Altar {
        uses: u16,
    },
    /// Monster (31–37, 56–61). Shared AI at `$14CCE`, see docs/monsters.md.
    Monster(MonsterParams),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterParams {
    pub hp: u16,
    /// To-hit: 50 + 2·attack − (target defence − 25); also ranged attack power.
    pub attack: u8,
    pub defence: u8,
    /// Index into the melee damage table (`MELEE_DAMAGE`).
    pub damage_class: u8,
    /// `+0x25` high nibble n: the party scan comes every `(10 − n)·4` look ticks (not a speed).
    pub scan_nibble: u8,
    /// `+0x25` low nibble, 0–15: higher attacks more often.
    pub aggression: u8,
    /// AI tick period / countdown (`+0x10` / `+0x11`): the AI runs every `period + 1` ticks.
    pub period: u8,
    pub countdown: u8,
    /// State countdown `+0x28` and scan countdown `+0x2A`.
    pub counter: u8,
    pub scan: u8,
    /// Sight range in cells (`+0x2C`): the line of sight reaches `sight − 1` cells.
    pub sight: u8,
    /// Light-zone flags (`+0x07` bit 5 light-bound, bit 2 wants light) and the ranged
    /// attack flag (`+0x07` bit 7).
    pub light_bound: bool,
    pub wants_light: bool,
    pub ranged: bool,
    /// Territory: home cell and roaming range (cells).
    pub home: (u8, u8),
    pub range: (u8, u8),
    /// Object id of the item it carries and drops (None = nothing).
    pub carries: Option<u16>,
    /// Initial AI state (+0x29).
    pub state: u8,
    /// What its steps refuse to walk onto (movement.md, Object scans): pits (+0x14 bit 1),
    /// teleporters (+0x14 bit 4), floor switches (+0x07 bit 1).
    pub avoid_pits: bool,
    pub avoid_teleporters: bool,
    pub avoid_plates: bool,
}

/// Melee damage table at `$151B8`, indexed by `MonsterParams::damage_class`: inclusive
/// (min, max) for `rand_range` (monsters.md, Combat formulas).
pub const MELEE_DAMAGE: [(u16, u16); 16] = [
    (0, 2),
    (1, 3),
    (0, 6),
    (1, 5),
    (0, 10),
    (0, 20),
    (0, 30),
    (0, 40),
    (8, 50),
    (8, 60),
    (10, 70),
    (10, 80),
    (10, 90),
    (10, 100),
    (50, 200),
    (100, 300),
];

const LINK_FIELDS: [usize; 6] = [0x12, 0x18, 0x1c, 0x20, 0x22, 0x24];

/// How a type's own code reads the type-specific part of its record. The engine's record
/// format is shared; which fields mean what depends on the type, so each game supplies a
/// layout per type id (`shadowlands_layout` for Shadowlands).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecordLayout {
    /// Holds other objects (chests, books): link fields are indices into the list.
    pub contents: bool,
    /// Feeds gates (calls the gate-signal routine `$2B0E`): link fields are gate offsets.
    pub outputs: bool,
    pub params: ParamKind,
}

/// Which `Params` variant a type's record carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParamKind {
    #[default]
    None,
    Destination,
    WeightRange,
    KeyCode,
    Coins,
    Torch,
    Item,
    Scroll,
    Altar,
    Monster,
}

/// Record layouts of Shadowlands' types, by type id (`module::TYPE_NAMES`).
pub fn shadowlands_layout(kind: u16) -> RecordLayout {
    use ParamKind::*;
    let params = match kind {
        5 | 13 | 20 | 23 => Destination,
        19 => WeightRange,
        4 | 9 => KeyCode,
        21 => Coins,
        1 => Torch,
        16 => Scroll,
        11 | 15 | 22 | 27 | 29 | 30 | 40 | 49 | 50 | 51 | 53 | 54 | 55 => Item,
        41 => Altar,
        31..=37 | 56..=61 => Monster,
        _ => None,
    };
    RecordLayout {
        contents: kind == 2 || kind == 15,
        // only the input types call the gate-signal routine; others reuse these fields
        outputs: matches!(kind, 6 | 8 | 9 | 18 | 19 | 21),
        params,
    }
}

/// A Shadowlands object record.
pub fn object_record(r: &[u8; OBJECT_RECORD]) -> ObjectRecord {
    object_record_as(r, shadowlands_layout)
}

/// An object record, read with the layout `layout` gives for its type id.
pub fn object_record_as(
    r: &[u8; OBJECT_RECORD],
    layout: impl Fn(u16) -> RecordLayout,
) -> ObjectRecord {
    let w = |o: usize| u16::from_be_bytes([r[o], r[o + 1]]);
    let raw = w(0) as i16;
    let (kind, inactive) = if raw < 0 {
        (!raw as u16, true)
    } else {
        (raw as u16, false)
    };
    let lay = layout(kind);
    let contents = if lay.contents {
        LINK_FIELDS
            .iter()
            .map(|&o| w(o) as i16)
            .filter(|&v| v >= 0)
            .map(|v| v as usize / OBJECT_RECORD)
            .collect()
    } else {
        vec![]
    };
    let outputs = if lay.outputs {
        [0x22, 0x24, 0x1e, 0x12]
            .iter()
            .map(|&o| w(o) as i16)
            .filter(|&v| v >= 0)
            .map(|v| v as u16)
            .collect()
    } else {
        vec![]
    };
    let params = match lay.params {
        ParamKind::Destination => Params::Destination {
            level: w(0x12),
            x: w(0x16),
            y: w(0x18),
        },
        ParamKind::WeightRange => Params::WeightRange {
            min: w(0x16),
            max: w(0x18),
        },
        ParamKind::KeyCode => Params::KeyCode(r[0x20]),
        ParamKind::Coins => Params::Coins([r[0x1a], r[0x21], r[0x20]]),
        ParamKind::Torch => Params::Torch {
            fuel: r[0x1e],
            max_fuel: r[0x1f],
            light: r[0x23],
        },
        ParamKind::Item => Params::Item {
            charges: r[0x1e],
            max: r[0x1f],
        },
        ParamKind::Scroll => Params::Scroll {
            charges: r[0x1e],
            max: r[0x1f],
            spell: r[0x29],
        },
        ParamKind::Altar => Params::Altar { uses: w(0x12) },
        ParamKind::Monster => Params::Monster(MonsterParams {
            hp: w(0x20),
            attack: r[0x24],
            defence: r[0x22],
            damage_class: r[0x23] & 15,
            scan_nibble: r[0x25] >> 4,
            aggression: r[0x25] & 15,
            period: r[0x10],
            countdown: r[0x11],
            counter: r[0x28],
            scan: r[0x2a],
            sight: r[0x2c],
            light_bound: r[0x07] & 0x20 != 0,
            wants_light: r[0x07] & 0x04 != 0,
            ranged: r[0x07] & 0x80 != 0,
            home: (r[0x1e], r[0x1f]),
            range: (r[0x12], r[0x13]),
            carries: (w(0x16) != 0xffff).then_some(w(0x16)),
            state: r[0x29],
            avoid_pits: r[0x14] & 0x02 != 0,
            avoid_teleporters: r[0x14] & 0x10 != 0,
            avoid_plates: r[0x07] & 0x02 != 0,
        }),
        ParamKind::None => Params::None,
    };
    ObjectRecord {
        kind,
        inactive,
        x: w(2),
        y: w(4),
        frame: w(0x0a),
        flags: w(0x10),
        id: w(0x26),
        contents,
        outputs,
        rotated: r[8] & 2 != 0,
        state: [r[0x14], r[0x15]],
        weight: r[0x1a],
        params,
    }
}
