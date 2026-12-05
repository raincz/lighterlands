"""R4-monsters 1: light census for every light-bound monster (+0x07 bit 5) of one retail level.

Retail level R4_LEVEL (1..13) installed as level 1 (testmap.Level.from_retail), party at (5,5).
After boot and a few ticks (light computed at level entry / light_dirty), dumps the whole light
plane (bits 0-1 of the map flags) and every monster record (types 31-37, 56-61, hidden ones too)
with its box, position, +0x07, period. On the outdoor levels (palette $3381C == 1) it also sets
the day phase to night ($358C8 = 3, light_dirty) and dumps the light again.
The party's own cells and the light at them are logged (a carried lit emitter would light them).
Analysis (box lit/dark/partly lit) is done offline from the returned JSON (_r4_monsters.census)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level

LEVEL = int(os.environ.get('R4_LEVEL', 2))
MONSTER_TYPES = set(range(31, 38)) | set(range(56, 62))
PHASE = 0x358C8
PHASE_CD = 0x358CE
PALETTE = 0x3381C
LIGHT_DIRTY = 0x33070


def level():
    lv = Level.from_retail(LEVEL)
    lv.start = (5, 5)
    return lv


def light_plane(e, h):
    base = e.r32(0x34B4C)
    raw = e.rd(base, 64 * h)
    return [''.join('.12#'[raw[y * 64 + x] & 3] for x in range(64)) for y in range(h)]


def run(e, log):
    e.wait_ticks(6)
    # map height: from the level's llist record (word at +2), as from_retail uses
    lv = level()
    h = len(lv.a) // 64
    mons = []
    for i in range(4, e.nobj()):
        r = e.obj(i)
        t = struct.unpack('>h', r[:2])[0]
        tv = ~t if t < 0 else t
        if tv in MONSTER_TYPES:
            mons.append(dict(idx=i, id=struct.unpack('>H', r[0x26:0x28])[0], type=tv, hidden=t < 0,
                             x=struct.unpack('>H', r[2:4])[0], y=struct.unpack('>H', r[4:6])[0],
                             f07=r[7], per=r[0x10], box=(r[0x1E], r[0x1F], r[0x12], r[0x13]),
                             hp=struct.unpack('>H', r[0x20:0x22])[0], f15=r[0x15], f2d=r[0x2D]))
    party = [(int(e.pos(m)[0]), int(e.pos(m)[1])) for m in range(4)]
    out = dict(level=LEVEL, height=h, palette=e.r16(PALETTE), phase=e.r16(PHASE), mons=mons,
               party=party, tick=e.ticks())
    out['party_light'] = [e.light_at(x, y) for x, y in party]
    out['light'] = light_plane(e, h)
    log(f'level {LEVEL} h {h} palette {out["palette"]} phase {out["phase"]} party {party} '
        f'light {out["party_light"]} monsters {len(mons)} (bit5: {sum(1 for m in mons if m["f07"] & 0x20)})')
    for row in out['light']:
        log('  ' + row)
    if out['palette'] == 1:
        e.w16(PHASE, 3)
        e.w16(PHASE_CD, 16000)
        e.w16(LIGHT_DIRTY, 1)
        e.wait_ticks(4)
        out['light_night'] = light_plane(e, h)
        out['phase_night'] = e.r16(PHASE)
        log('night:')
        for row in out['light_night']:
            log('  ' + row)
    return out
