"""R1_magic_2d: real-click MINE casts at points spread over the view (normal speed), 2 reps each,
logging the game pointer position: does the extra tick depend on the pointer's screen y (or x)?"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from R1_magic_2 import *  # noqa
import R1_magic_2 as base

WARP = False


def level():
    return base.level()


def run(e, log):
    e.wait_ticks(5)
    tough(e, 999)
    set_magic(e, 0, 4)
    lx, ly = pos(e, 0)
    offs = [(4, -3), (2, -4), (-2, -3), (3, 0), (0, 4), (-3, 3), (4, 3), (-4, 0), (1, -5), (5, -1)]
    res = {}
    for dx, dy in offs:
        for rep in range(2):
            tough(e, 999)
            prep(e, 'MINE')
            xy = (lx + dx, ly + dy)
            if not visible(e, *xy):
                log('skip', xy); break
            go = real_click(e, *xy)
            ptr = e.mouse()
            m = measure(e, 'MINE', go)
            m['ptr'] = ptr
            res.setdefault(f'{dx},{dy}', []).append(m)
            log((dx, dy), m)
            e.wait_ticks(25)
    return res
