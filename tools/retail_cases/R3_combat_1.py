"""R3 combat 1 (combat.md open list, "boxed monster drift"): attack a RETAIL boxed monster from
outside its territory across an open (wall-less) box edge, and watch where the fight ends.

Retail level R3C1_LEVEL (default 2) is installed as level 1 with all its objects. The monster is
the retail record with id R3C1_ID (default $2DA7: monster7, period 1, aggression 5, box x 46..51,
y 39..44, walled N and E, open W and S). Only its position (R3C1_M, cells), HP (30000, so it
doesn't die) and state (3 look) are changed; its period, aggression and box are retail. Member 0
(sword, combat level 40, HP 999) is poked to R3C1_P, outside the box, and ordered to attack; the
other members are poked far away (R3C1_AWAY) so they don't interfere. Logs member/monster per tick
for R3C1_N ticks and reports: whether the member is inside the box at each blow, the cut blows
(blows before the monster's first melee state 7), the tick melee starts, how far the member's
centre is inside the box then, and the monster's drift.

    R3C1_ID=0x2da7 .venv/bin/python tools/retail_run.py tools/retail_cases/R3_combat_1.py --slot 12 --work DIR
"""
import os, sys, importlib, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, cell
_h = importlib.import_module('_r2_combat')

WARP = False
LEVEL = int(os.environ.get('R3C1_LEVEL', '2'))
MID = int(os.environ.get('R3C1_ID', '0x2da7'), 16)
MPOS = tuple(float(v) for v in os.environ.get('R3C1_M', '48.5,44.5').split(','))
PPOS = tuple(float(v) for v in os.environ.get('R3C1_P', '48.5,46.25').split(','))
AWAY = tuple(float(v) for v in os.environ.get('R3C1_AWAY', '40.5,46.5').split(','))
N = int(os.environ.get('R3C1_N', '1500'))


def level():
    lv = Level.from_retail(LEVEL)
    lv.start = (int(PPOS[0]), int(PPOS[1]))
    lv.set(MID, x02=cell(MPOS[0]), x04=cell(MPOS[1]), x20=30000, x29=(3, 1))
    from testmap import retail_record
    lv.add(retail_record('tsword', nth=0), PPOS[0], PPOS[1] + 0.5, x26=0x7F10, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def box(e, b):
    return e.r8(b + 0x1E), e.r8(b + 0x1F), e.r8(b + 0x12), e.r8(b + 0x13)


def inside(bx, x, y):
    x0, y0, w, h = bx
    return x0 * 256 <= x < (x0 + w) * 256 and y0 * 256 <= y < (y0 + h) * 256


def depth(bx, x, y):
    """how far (units) the point is inside the box (min distance to an edge; <0 outside)"""
    x0, y0, w, h = bx
    return min(x - x0 * 256, (x0 + w) * 256 - 1 - x, y - y0 * 256, (y0 + h) * 256 - 1 - y)


def run(e, log):
    mi = e.find_obj(MID)
    b = e.obj_addr(mi)
    bx = box(e, b)
    log(f'monster {MID:#x} idx {mi} period {e.r8(b + 0x10)} +0x25 {e.r8(b + 0x25):#x} box {bx} '
        f'type {e.r16(b):#x} pos {e.r16(b + 2):#x},{e.r16(b + 4):#x}')
    e.give(0, e.find_obj(0x7F10), 0)
    a = e.obj_addr(0)
    e.w8(a + 0x24, 40)
    for k in range(4):
        e.w16(e.obj_addr(k) + 0x20, 999)
    for k in (1, 2, 3):
        ak = e.obj_addr(k)
        e.w16(ak + 2, cell(AWAY[0]) + 0x40 * k); e.w16(ak + 4, cell(AWAY[1]))
    e.w16(a + 2, cell(PPOS[0])); e.w16(a + 4, cell(PPOS[1]))
    e.w16(b + 2, cell(MPOS[0])); e.w16(b + 4, cell(MPOS[1])); e.w8(b + 0x29, 3)
    e.wait_ticks(2)
    x, y = e.r16(b + 2), e.r16(b + 4)
    log(f't{e.ticks()} attack; monster at {x:#x},{y:#x} member at {e.r16(a + 2):#x},{e.r16(a + 4):#x}')
    e.command(6, 0, x, y, mi)
    rows = _h.trace(e, 0, mi, N)
    for s in _h.fmt(rows, 6000):
        log(s)
    bl = _h.blows(rows)
    t_mel = next((t for t, v in rows if v['ost'] == 7), None)
    at = {}
    for t, v in rows:
        at[t] = v
    def state_at(t):
        best = None
        for tt, v in rows:
            if tt <= t:
                best = v
        return best
    blow_info = []
    for x_ in bl:
        v = state_at(x_['t'])
        blow_info.append((x_['t'], x_['dxp'] > 20, inside(bx, v['mx'], v['my']), v['ost']))
    v0 = rows[0][1]
    vm = state_at(t_mel) if t_mel is not None else None
    first_in = next((t for t, v in rows if inside(bx, v['mx'], v['my'])), None)
    mdrift = max(abs(v['ox'] - v0['ox']) + abs(v['oy'] - v0['oy']) for t, v in rows)
    pdepth = max(depth(bx, v['mx'], v['my']) for t, v in rows)
    res = {'monster': hex(MID), 'period': e.r8(b + 0x10), 'aggr': e.r8(b + 0x25) & 15, 'box': bx,
           'blows': len(bl), 'blows_before_melee': sum(1 for t, *_ in blow_info if t_mel is None or t < t_mel),
           'blows_member_outside': sum(1 for i in blow_info if not i[2]),
           'first_blow': bl[0]['t'] if bl else None, 'member_first_inside': first_in, 'melee_from': t_mel,
           'member_at_melee': (hex(vm['mx']), hex(vm['my'])) if vm else None,
           'member_depth_at_melee': depth(bx, vm['mx'], vm['my']) if vm else None,
           'member_max_depth': pdepth,
           'monster_start': (hex(v0['ox']), hex(v0['oy'])),
           'monster_end': (hex(rows[-1][1]['ox']), hex(rows[-1][1]['oy'])),
           'monster_max_drift': hex(mdrift),
           'states': sorted(set(v['ost'] for t, v in rows)),
           'gaps': sorted(set(x_['gap'] for x_ in bl if 'gap' in x_)),
           'hp_lost': 30000 - e.r16(b + 0x20)}
    e.shot(f'r3c1_{MID:x}.png')
    return res
