"""R2-monsters 4: are the boxes of the five boxed, light-bound retail rats (+0x07 = $26) lit?
Retail level R2_LEVEL (2 or 3) installed as level 1 (testmap.Level.from_retail), party at the
level-2 arrival cell (2,3) (level 3: (5,5)). After boot (the light is computed at level entry and
on light_dirty), dumps the light bits 0-1 over each boxed rat's box with a 3-cell margin, and where
the rat stands and in which state after R2_T ticks."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, level_records
from _monsters import snap, fmt, light_at
import struct

LEVEL = int(os.environ.get('R2_LEVEL', 2))
TICKS = int(os.environ.get('R2_T', 2000))


def level():
    lv = Level.from_retail(LEVEL)
    lv.start = (2, 3) if LEVEL == 2 else (5, 5)
    return lv


def run(e, log):
    rats = []
    for i in range(4, e.nobj()):
        r = e.obj(i)
        t = struct.unpack('>h', r[:2])[0]
        if (~t if t < 0 else t) == 57:
            log(f'trat idx {i}: {r.hex()}')
            if r[7] & 0xBF == 0x26:
                rats.append(i)
    out = {}
    e.wait_ticks(5)
    h = e.r16(0x358DA)
    for i in rats:
        r = e.obj(i)
        rid = struct.unpack('>H', r[0x26:0x28])[0]
        cx, cy, sx, sy = r[0x1E], r[0x1F], r[0x12], r[0x13]
        log(f'rat {rid:04x} idx {i} box corner ({cx},{cy}) size {sx}x{sy}: {fmt(snap(e, i))}')
        rows = []
        for y in range(max(0, cy - 3), cy + sy + 3):
            row = ''
            for x in range(max(0, cx - 3), min(63, cx + sx + 3)):
                inb = cx <= x < cx + sx and cy <= y < cy + sy
                ch = '.12#'[light_at(e, x, y)]
                row += ch if inb else {'.': ' ', '1': 'd', '2': 'b', '#': '#'}[ch]
            rows.append(f'y{y:2d} x{max(0, cx - 3):2d}: {row}')
        for s in rows:
            log('   ' + s)
        boxlight = [light_at(e, x, y) for y in range(cy, cy + sy) for x in range(cx, cx + sx)]
        out[f'{rid:04x}'] = dict(box=(cx, cy, sx, sy), lit_cells=sum(1 for v in boxlight if v),
                                 cells=len(boxlight), rows=rows)
    t0 = e.ticks()
    e.wait_ticks(TICKS)
    for i in rats:
        d = snap(e, i)
        rid = e.r16(e.obj_addr(i) + 0x26)
        out[f'{rid:04x}']['after'] = fmt(d)
        out[f'{rid:04x}']['after_light'] = light_at(e, d['x'] >> 8, d['y'] >> 8)
        log(f'after {TICKS}: rat {rid:04x} {fmt(d)} light {light_at(e, d["x"] >> 8, d["y"] >> 8)}')
    return out
