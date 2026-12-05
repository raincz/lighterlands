"""R2 combat 1: why does a cut weapon swing repeat every 19 ticks in C1 but every 17 in R1_combat_6?
Per-tick trace of the member's facing (+0x08), script, period and walk target between blows.
GEOM='C1': C1 phase B (open room, monster4 0x80 due south, territory a far-away cell).
GEOM='CORR': R1_combat_6 (monster7 0x40 in a walled 1-cell N-S strip, member attacks from the west).
GEOM='C1E': C1 phase B but the member approaches from the west (monster due east)."""
import os, sys, importlib, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, MONSTER7, pos
_h = importlib.import_module('_r2_combat')

WARP = False
GEOM = os.environ.get('R2C1_GEOM', 'C1')


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    if GEOM == 'CORR':
        lv.start = (12, 17)
        for y in range(10, 25):
            lv.wall_w(16, y)
            if y != 17:
                lv.wall_w(15, y)
        lv.add(monster(MONSTER7, 15.25, 15.5, 999, 0x7F01, state=0, box=(15, 10, 1, 14)), x08=(4, 1))
    elif GEOM == 'C1E':
        lv.start = (12, 20)
        lv.add(monster(MONSTER4, 16.5, 20.5, 999, 0x7F01, box=(40, 30, 1, 1)))
    else:
        lv.start = (12, 17)
        lv.add(monster(MONSTER4, 16.5, 20.5, 999, 0x7F01, box=(40, 30, 1, 1)))
    lv.add(retail_record('tsword', nth=0), 10.5, 12.5, x26=0x7F10, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def run(e, log):
    mi = e.find_obj(0x7F01)
    e.give(0, e.find_obj(0x7F10), 0)
    e.w8(e.obj_addr(0) + 0x24, 40)
    e.w16(e.obj_addr(0) + 0x20, 300)
    if GEOM == 'C1':                 # come from the north like C1 (walk to above the monster first)
        e.issue(lambda: e.walk(0, 0x1080, 0x1280), 0)
        e.wait_ticks(60)
    x, y = pos(e, mi)
    log(f'geom {GEOM} t{e.ticks()} attack monster {mi} at {x:#x},{y:#x}')
    e.command(6, 0, x, y, mi)
    rows = _h.trace(e, 0, mi, 400)
    for s in _h.fmt(rows, 260):
        log(s)
    bl = _h.blows(rows)
    for b in bl:
        log('blow', b)
    e.shot(f'r2c1_{GEOM}.png')
    gaps = [b.get('gap') for b in bl if 'gap' in b]
    return {'geom': GEOM, 'gaps': gaps,
            'walk_facings': [[w[2] for w in b['walk']] for b in bl][:12]}
