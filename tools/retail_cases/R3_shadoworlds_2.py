"""R3_shadoworlds_2: the R3_shadoworlds_1 cutaway-rule check on level index 4 (file 05, palette 2), with the
transit taken straight after boot (sw_amiga_emu.goto from the level 12 start, as in R2_shadoworlds_2).
Spots as R2_shadoworlds_2. See R3_shadoworlds_1 for the rule being checked."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import R3_shadoworlds_1 as R1

SPOTS = [(48.5, 12.5), (48.5, 15.5), (46.5, 16.5), (44.5, 14.5), (40.5, 12.5)]


def run(e, log):
    res = {}
    e.set_warp(False)
    R1.slow_offset(e)                    # calibrate on level 12 (its raw map is small and unique)
    L = e.leader()
    for k, (x, y) in enumerate(SPOTS):
        if k == 0:
            e.goto(4, x, y, log=log)
        else:
            e.walk(x, y, L)
            e.wait_until(lambda: abs(e.pos(L)[0] - x) < 0.6 and abs(e.pos(L)[1] - y) < 0.6, timeout=90)
        res[f'l5-{k}'] = R1.check(e, log, f'l5-{k}')
    return res
