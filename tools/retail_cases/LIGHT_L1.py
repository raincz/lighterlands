"""LIGHT_L1: retail level 1 (outdoor, palette 1) at the start, by day, dawn (base light 1: every cell
dim), night (base 0) and night with a lit torch in the leader's hand; reference captures for the
renderer (party.md, Light, Drawing). Monsters are hidden; the day phase is poked
($358C8 phase, $358CE countdown) and light_dirty raised. Each scene saves <scene>.png and logs the
light bits of x 2..30, y 6..30 (0 '.', 1 ':', 2 '#'). Run with tools/retail_run.py."""
import importlib.util
import os

_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
from testmap import Level, TYPE  # noqa: E402

TORCH = 0x7F31
BOX = (2, 6, 30, 30)


def level():
    lv = Level.from_retail(1)
    lv.start = (12, 17)
    lv.add('ttorch', 11.5, 16.5, visible=True, loose=True, x26=TORCH)
    return lv


def dump(e, log, name):
    x0, y0, x1, y1 = BOX
    fp = e.r32(pa.MAP_FLAGS_PTR)
    d = e.rd(fp, 64 * (y1 + 1))
    rows = [f'{y:2} ' + ''.join('.:#?'[d[y * 64 + x] & 3] for x in range(x0, x1 + 1)) for y in range(y0, y1 + 1)]
    vo = e.r32(0x18446) - fp
    log(f'== {name}: light (x {x0}..{x1}), view origin cell ({vo % 64},{vo // 64}), members '
        f'{[pa.member_cell(e, m) for m in range(4)]}')
    log('   ' + ''.join(str(x % 10) for x in range(x0, x1 + 1)))
    log('\n'.join(rows))
    flat = [d[y * 64 + x] & 3 for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
    return {'counts': [flat.count(i) for i in range(4)], 'grid': rows}


def phase(e, p):
    e.w16(pa.DAY_PHASE, p)
    e.w16(pa.PHASE_CD, 30000)


def scene(e, log, name, res):
    e.w16(pa.LIGHT_DIRTY, 1)
    e.wait_ticks(6)
    res[name] = dump(e, log, name)
    e.shot(f'{name}.png')


def run(e, log):
    mons = {TYPE[n] for n in ('monster1', 'monster2', 'monster3', 'monster4', 'monster5', 'monster6',
                              'monster7', 'tlyncher', 'tmummy', 'tanubis', 'tvalk', 'trat', 'tfireman')}
    for i in range(4, e.nobj()):
        t = e.s16(e.obj_addr(i))
        if t in mons:
            e.w16(e.obj_addr(i), ~t)
    res = {}
    torch = e.find_obj(TORCH)
    a = e.obj_addr(torch)
    e.w8(a + 0x15, e.r8(a + 0x15) & ~0x40)
    for name, p in (('day', 1), ('dawn', 0), ('night', 3)):
        phase(e, p)
        scene(e, log, name, res)
    e.give(0, torch)
    e.w8(a + 0x1E, 36)
    e.w8(a + 0x23, 0x24)
    e.w8(a + 0x15, e.r8(a + 0x15) | 0x40)
    scene(e, log, 'night_torch', res)
    return res
