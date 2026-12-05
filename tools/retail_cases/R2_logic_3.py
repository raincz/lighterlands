"""R2-logic 3: retail level 9's brick-box (Amiga reference for the DOS run, logic.md Open).

Retail level 9 installed as level 1 (Level.from_retail(9)), party start (32, 21), next to plate
11299 (32.5, 22.5). Plate 11299 -> gate 412 pulses brick 11271 -> gates 286-328 toggle the four
destroy walls 11269 (31.5,26), 11270 (32.5,26), 11274 (31.5,28), 11273 (32.5,28): all frame 0,
north-edge walls. All four walk onto the plate (weight range 1320..3999). Logged: the four walls' records, the map-flags
bytes of cells (31..32, 26..28) and their plane-A bytes, every tick; screenshots and the 64x64 flags plane (flags_before/after.bin) before/after.
R2L3_SX/R2L3_SY: start cell; (32, 22) puts all four members on the plate at boot (no walk needed)."""
import importlib.util, os, struct, time
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import Level

OBJ = 0x44E20
WALLS = [11269, 11270, 11274, 11273]
CELLS = [(31, 26), (32, 26), (31, 27), (32, 27), (31, 28), (32, 28), (31, 29), (32, 29)]
START = (int(os.environ.get('R2L3_SX', '32')), int(os.environ.get('R2L3_SY', '21')))


def level():
    lv = Level.from_retail(9)
    lv.start = START
    return lv


def snap(e, ix):
    d = {w: (e.s16(OBJ + 0x30 * i), e.r16(OBJ + 0x30 * i + 0x0A), hex(e.r8(OBJ + 0x30 * i + 0x14))) for w, i in ix.items()}
    d['flags'] = {f'{x},{y}': hex(e.map_cell(x, y)) for x, y in CELLS}
    return d


def run(e, log):
    ix = {w: e.find_obj(w) for w in WALLS}
    plate, brick = e.find_obj(11299), e.find_obj(11271)
    e.wait_ticks(5)
    log('party', [OA.pos(e, m) for m in range(4)], 'plate', hex(e.r8(OBJ + 0x30 * plate + 0x14)))
    log('before', snap(e, ix))
    e.shot('before.png')
    open(os.path.join(e.work, 'flags_before.bin'), 'wb').write(e.rd(e.r32(0x34B4C), 64 * 64))
    for m in range(4):                       # plate range 1320..3999: needs several members
        e.issue(lambda: OA.walk(e, m, 32.5, 22.5), m)
    prev = None; t0 = e.ticks(); rows = []
    while e.ticks() - t0 < 150:
        d = snap(e, ix)
        d['plate'] = hex(e.r8(OBJ + 0x30 * plate + 0x14)); d['brick'] = hex(e.r8(OBJ + 0x30 * brick + 0x14))
        if d != prev:
            log(f'  t{e.ticks()}', d); rows.append((e.ticks(), d)); prev = d
        e.wait_ticks(1)
    e.shot('after.png')
    open(os.path.join(e.work, 'flags_after.bin'), 'wb').write(e.rd(e.r32(0x34B4C), 64 * 64))
    return {'before': rows[0], 'after': rows[-1]}
