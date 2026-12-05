"""R1_magic_2c: why did real LIGHTENING clicks start one tick later than MINE clicks (R1_magic_2,
2b)? Same setup as R1_magic_2 (normal speed). Real clicks, 3 reps each: MINE and LIGHTENING at
point A (lx+3, ly+3) and at point B (lx+4, ly-3); then both injected (command 8) at both points.
Also logs the leader's hand slot before each cast."""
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
    pts = {'A': (lx + 3, ly + 3), 'B': (lx + 4, ly - 3)}
    res = {}
    for mode in ('click', 'cmd'):
        for rep in range(3):
            for name in ('MINE', 'LIGHTENING'):
                for p, xy in pts.items():
                    tough(e, 999)
                    sc = prep(e, name)
                    if mode == 'click':
                        go = real_click(e, *xy)
                    else:
                        go = lambda: cast(e, 0, *xy, sc)
                    m = measure(e, name, go)
                    k = f'{mode}_{name}_{p}'
                    res.setdefault(k, []).append(m)
                    log(k, m, 'hand', e.hand(0), sc)
                    e.wait_ticks(30)
    return res
