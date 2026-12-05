"""C3 (re-check on the Amiga): order an attack on the farther of two monsters in a line: which one
takes the blows? Two still monster4s (AI period $60, 999 HP) in a 1-cell corridor: N (near) and
F (far, one cell behind N, and FIRST in table order so it would win any tie in the reach probe).
Member 0 (fists, combat level 40) is ordered to attack F. Then the same in the open field with
F one cell beyond N on the member's row."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _combat import monster, MONSTER4, pos


def level():
    lv = Level()
    lv.room(8, 10, 20, 24)
    lv.room(21, 17, 35, 17)
    lv.wall_w(21, 17, on=False)
    lv.start = (12, 17)
    lv.add(monster(MONSTER4, 27.5, 17.5, 999, 0x7F02, period=0x60, box=(21, 17, 15, 1)))   # F corridor
    lv.add(monster(MONSTER4, 26.5, 17.5, 999, 0x7F01, period=0x60, box=(21, 17, 15, 1)))   # N corridor
    lv.add(monster(MONSTER4, 17.5, 13.5, 999, 0x7F04, period=0x60, box=(8, 10, 13, 6)))    # F field
    lv.add(monster(MONSTER4, 16.5, 13.5, 999, 0x7F03, period=0x60, box=(8, 10, 13, 6)))    # N field
    return lv


def phase(e, log, n_id, f_id, name, ticks):
    ni, fi = e.find_obj(n_id), e.find_obj(f_id)
    na, fa = e.obj_addr(ni), e.obj_addr(fi)
    fx, fy = pos(e, fi)
    log(f'--- {name}: attack F idx {fi} at {pos(e, fi)}; N idx {ni} at {pos(e, ni)}')
    e.command(6, 0, fx, fy, fi)
    e.wait_ticks(ticks)
    r = {'N_damage': 999 - e.r16(na + 0x20), 'F_damage': 999 - e.r16(fa + 0x20),
         'member': pos(e, 0), 'N_state': e.r8(na + 0x29), 'F_state': e.r8(fa + 0x29),
         'still_attacking': hex(e.r16(e.obj_addr(0) + 0x1C))}
    log(name, r)
    e.shot(f'c3_{name}.png')
    return r


def run(e, log):
    e.w8(e.obj_addr(0) + 0x24, 40)
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 300)
    e.set_warp(False)
    res = {'field': phase(e, log, 0x7F03, 0x7F04, 'field', 300)}
    for i in (0x7F03, 0x7F04):                          # end the field fight: both die (setup poke)
        e.w16(e.obj_addr(e.find_obj(i)) + 0x20, 0)
    e.wait_ticks(60)
    e.command(0, 0, 0x1380, 0x1180); e.wait_ticks(80)
    res['corridor'] = phase(e, log, 0x7F01, 0x7F02, 'corridor', 450)
    return res
