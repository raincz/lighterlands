"""R1 combat 5: is a swing begun when a monster walks into the member cut by the alert?
monster_alert ($1527A, called at $107C2 for every blow) writes $0100 to the member's script unless
the monster is in melee (state 7). Member 0 holds a sword (99/99). Monsters are harmless monster7
(0x40), 999 HP. Phases (one monster visible at a time):
  A: monster chasing member 0 (state 5, target 0, AI period 1) from 5 cells; attack order at once.
  B: member stands still; a wandering monster (state 0, facing west, walk countdown 8, period 1)
     0.2 cell from contact walks into it. The attack order is given the moment the monster's
     state leaves 0 (the bump: blocked by a party member -> state 5).
  C: as B with AI period 2 (every 3rd game tick, the slowest in the data).
  D: as C, but the attack order is given before the contact while the monster is still walking.
Every game tick is traced (member script/XP/position, monster state/script/position)."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
from _combat import monster, MONSTER7, Tracer, member_fields, obj_fields, pos

WARP = False
SPOTS = {'A': ((12.5, 14.5), (17.5, 14.5)), 'B': ((12.5, 17.5), (13.35, 17.5)),
         'C': ((12.5, 20.5), (13.35, 20.5)), 'D': ((12.5, 22.5), (13.6, 22.5))}


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (10, 11)
    lv.add(monster(MONSTER7, *SPOTS['A'][1], 999, 0x7F01, state=5, target=0), visible=False)
    lv.add(monster(MONSTER7, *SPOTS['B'][1], 999, 0x7F02, state=0, period=1), visible=False, x08=(6, 1), x28=(8, 1))
    lv.add(monster(MONSTER7, *SPOTS['C'][1], 999, 0x7F03, state=0, period=2), visible=False, x08=(6, 1), x28=(8, 1))
    lv.add(monster(MONSTER7, *SPOTS['D'][1], 999, 0x7F04, state=0, period=2), visible=False, x08=(6, 1), x28=(8, 1))
    lv.add(retail_record('tsword', nth=0), 10.5, 12.5, x26=0x7F10, x14=(0, 1), x15=(0, 1), x1e=(99, 1), x1f=(99, 1))
    return lv


def swings(rows, name):
    """per blow: tick, monster state at the blow, member scripts in the next ticks"""
    out = []
    scr_log = [(t, ch['m0.scr']) for t, ch in rows if 'm0.scr' in ch]
    st = None
    st_at = []
    for t, ch in rows:
        if f'{name}.st' in ch:
            st = ch[f'{name}.st']
        st_at.append((t, st))
        if 'm0.xp' in ch and len(st_at) > 1:
            nxt = [f'{s:#06x}@{tt}' for tt, s in scr_log if t <= tt <= t + 8]
            out.append({'t': t, 'mon_state': st, 'scr_after': nxt})
    return out[1:]   # the first row is the initial poll


def run(e, log):
    idx = {k: e.find_obj(0x7F01 + i) for i, k in enumerate('ABCD')}
    e.give(0, e.find_obj(0x7F10), 0)
    for m in (1, 2, 3):
        e.command(0, m, cell(9.5 + m * 0.6), cell(23.5))
    res = {}
    for k in 'ABCD':
        (mx, my), (ox, oy) = SPOTS[k]
        e.issue(lambda: e.walk(0, mx, my), 0)
        e.wait_until(lambda: e.idle(0) and abs(e.r16(e.obj_addr(0) + 2) - cell(mx)) < 0x30, timeout=30)
        e.wait_ticks(10)
        e.w8(e.obj_addr(0) + 8, 2)                 # face east (towards the monster)
        a = e.obj_addr(idx[k])
        e.wr(a + 2, struct.pack('>HH', cell(ox), cell(oy)))
        name = 'mon'
        tr = Tracer(e, log, member_fields(e, 0, [('xp', 0x36, 2)]) +
                    obj_fields(e, idx[k], name, [('st', 0x29, 1), ('scr', 0x1C, 2), ('cd', 0x28, 1), ('x', 2, 2), ('y', 4, 2)]))
        log(f'--- phase {k} t{e.ticks()} member at {e.pos(0)}')
        e.show([0x7F01 + 'ABCD'.index(k)])
        tr.poll()
        if k in ('A', 'D'):
            e.attack(0, idx[k])
        else:
            cur = tr.run(300, until=lambda c: c[f'{name}.st'] not in (0, None))
            log(f't{e.ticks()} monster state left 0: {cur[name + ".st"]}; attack order')
            e.attack(0, idx[k])
        tr.run(160)
        res[k] = swings(tr.rows, name)
        log(k, res[k])
        e.shot(f'r1c5_{k}.png')
        e.issue(lambda: e.walk(0, mx, my - 1), 0)
        e.w16(a + 0x20, 0)
        e.wait_ticks(40)
    return res
