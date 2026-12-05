"""R1 combat 4: where could the DOS air swings and sidesteps come from? Weapon (11-tick wind-up)
variants not covered by C2 (fists only):
  W: member 0 with a sword attacks a wandering monster7 (0x40, AI period 1) that can't take the
     member as a target: its territory is a 1-cell-wide N-S strip (x 15, y 10..23) and it walks at
     x = 15.25, so a member bumping it from the west stands outside the strip. Every blow alerts it
     (state 5 -> target invalid -> look -> wander on), so it keeps moving while being attacked.
  B4: all four members with swords attack one monster4 (0x80, normal AI, idle) - pushing in.
  B7: all four members with swords attack one monster7 (0x40, normal AI, idle).
All members combat level 40 (to-hit 99), HP 300; monsters harmless (attack 0, class 0), 999 HP.
A blow worth exactly 20 XP did no damage (air swing, or a 0.8 % miss)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, MONSTER7, pos
import importlib
_r = importlib.import_module('_r1_combat')

WARP = False
CORRIDOR = False
ONLY_W = False


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    if CORRIDOR:                       # W2: the strip is a walled 1-cell corridor, open to the west only at y 17
        for y in range(10, 25):
            lv.wall_w(16, y)
            if y != 17:
                lv.wall_w(15, y)
    lv.add(monster(MONSTER7, 15.25, 15.5, 999, 0x7F01, state=0, box=(15, 10, 1, 14)), x08=(4, 1))
    lv.add(monster(MONSTER4, 19.5, 17.5, 0xFFF0, 0x7F02), visible=False)
    lv.add(monster(MONSTER7, 19.5, 17.5, 0xFFF0, 0x7F03), visible=False)
    for k in range(4):
        lv.add(retail_record('tsword', nth=0), 10.5 + k, 12.5, x26=0x7F10 + k, x14=(0, 1), x15=(0, 1),
               x1e=(99, 1), x1f=(99, 1))
    return lv


def run(e, log):
    mi = {k: e.find_obj(v) for k, v in (('W', 0x7F01), ('B4', 0x7F02), ('B7', 0x7F03))}
    for m in range(4):
        e.give(m, e.find_obj(0x7F10 + m), 0)
        e.w8(e.obj_addr(m) + 0x24, 40)
        e.w16(e.obj_addr(m) + 0x20, 300)
    log('hands', [e.hand(m) for m in range(4)])
    res = {}
    # W
    a = e.obj_addr(mi['W'])
    x, y = pos(e, mi['W'])
    e.command(6, 0, x, y, mi['W'])
    bl, mv, ext = _r.watch_blows(e, [0], 1100, extra=lambda: (e.r8(a + 0x29), e.r16(a + 2), e.r16(a + 4)))
    res['W'] = _r.summarise(bl, mv)
    res['W']['monster_hp_lost'] = 999 - e.r16(a + 0x20)
    res['W']['monster_states'] = sorted(set(v[0] for _, v in ext))
    res['W']['monster_y_range'] = [min(v[2] for _, v in ext), max(v[2] for _, v in ext)]
    log('W', res['W'])
    log('W blows', bl[0][:40])
    e.shot('r1c4_W.png')
    e.w16(a + 0x20, 0)
    e.wait_ticks(40)
    for k in (() if ONLY_W else ('B4', 'B7')):
        e.show([0x7F02 if k == 'B4' else 0x7F03])
        a = e.obj_addr(mi[k])
        for m in range(4):
            e.issue(lambda m=m: e.attack(m, mi[k]), m)
        bl, mv, ext = _r.watch_blows(e, [0, 1, 2, 3], 800, extra=lambda: (e.r8(a + 0x29), e.r8(a + 0x2B), e.r16(a + 2), e.r16(a + 4)))
        res[k] = _r.summarise(bl, mv)
        res[k + '_monster'] = {'hp_lost': 0xFFF0 - e.r16(a + 0x20), 'pos': [hex(v) for v in pos(e, mi[k])],
                               'members': [[hex(v) for v in pos(e, m)] for m in range(4)], 'states': sorted(set(v[:2] for _, v in ext)),
                               'moved': len(set(v[2:] for _, v in ext))}
        log(k, res[k], res[k + '_monster'])
        e.shot(f'r1c4_{k}.png')
        e.w16(a + 0x20, 0)
        e.wait_ticks(40)
    return res
