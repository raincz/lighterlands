"""R2 combat 3: does a monster that can't target its attacker still wander between blows, at AI
period 2 as well as 1? R1_combat_6 setup (monster7 0x40 in a walled 1-cell N-S strip x 15, y 10..23,
open to the west only at y 17; the member with a sword attacks from the west, outside the strip),
with the monster's tick period PERIOD (env R2C3_PERIOD, default 2) and aggression AGGR
(env R2C3_AGGR, default 9 as in R1_combat_6). Setup pokes put both in R1_combat_6's fighting position. Logs the monster's position,
state and +0x28 on every change, the member's position (to check it stays outside the strip), and
the blows."""
import os, sys, importlib, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER7, pos
_h = importlib.import_module('_r2_combat')

WARP = False
PERIOD = int(os.environ.get('R2C3_PERIOD', '2'))
DELAY = int(os.environ.get('R2C3_DELAY', '0'))
AGGR = int(os.environ.get('R2C3_AGGR', '9'))     # +0x25 low nibble (scan nibble stays 9)


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    for y in range(10, 25):
        lv.wall_w(16, y)
        if y != 17:
            lv.wall_w(15, y)
    lv.add(monster(MONSTER7, 15.25, 15.5, 30000, 0x7F01, state=0, box=(15, 10, 1, 14), period=PERIOD),
           x08=(4, 1), x25=(0x90 | AGGR, 1))
    lv.add(retail_record('tsword', nth=0), 10.5, 12.5, x26=0x7F10, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def run(e, log):
    mi = e.find_obj(0x7F01)
    b = e.obj_addr(mi)
    e.give(0, e.find_obj(0x7F10), 0)
    a = e.obj_addr(0)
    e.w8(a + 0x24, 40)
    e.w16(a + 0x20, 300)
    log('monster period word', hex(e.r16(b + 0x10)))
    if DELAY:
        e.wait_ticks(DELAY)
    # setup pokes: the R1_combat_6 fighting position - monster at (0xF40, 0x1180) facing S in look,
    # member at (0xEC0, 0x1180) in cell 14 (outside the strip), both idle
    e.w16(b + 2, 0xF40); e.w16(b + 4, 0x1180); e.w8(b + 8, 4); e.w8(b + 0x29, 3); e.w8(b + 0x28, 4)
    e.w16(a + 2, 0xEC0); e.w16(a + 4, 0x1180)
    e.wait_ticks(1)
    x, y = pos(e, mi)
    log(f't{e.ticks()} attack, monster at {x:#x},{y:#x}')
    e.command(6, 0, x, y, mi)
    rows = _h.trace(e, 0, mi, 900)
    bl = _h.blows(rows)
    t_first = bl[0]['t'] if bl else None
    after = [v for t, v in rows if t_first is not None and t >= t_first]
    oy = [v['oy'] for v in after]; ox = [v['ox'] for v in after]
    mxs = sorted(set(v['mx'] for v in after)); mys = sorted(set(v['my'] for v in after))
    # monster steps between consecutive blows
    steps = []
    for i in range(len(bl) - 1):
        seg = [v for t, v in rows if bl[i]['t'] <= t < bl[i + 1]['t']]
        p = set((v['ox'], v['oy']) for v in seg)
        steps.append(len(p) - 1)
    for s in _h.fmt(rows, 5000):
        log(s)
    res = {'period': PERIOD, 'aggression': AGGR, 'blows': len(bl), 'hits': sum(1 for x in bl if x['dxp'] > 20),
           'gaps': sorted(set(x['gap'] for x in bl if 'gap' in x)),
           'states': sorted(set(v['ost'] for v in after)),
           'monster_x': [hex(min(ox)), hex(max(ox))] if ox else None,
           'monster_y': [hex(min(oy)), hex(max(oy))] if oy else None,
           'member_x': [hex(v) for v in mxs][:6], 'member_y': [hex(v) for v in mys][:6],
           'positions_per_interval': {k: steps.count(k) for k in sorted(set(steps))},
           'monster_hp_lost': 30000 - e.r16(b + 0x20)}
    e.shot(f'r2c3_p{PERIOD}_a{AGGR}.png')
    return res
