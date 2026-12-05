"""R1_party_1 (party.md "Rate on other machines"): does an A500 with only 512K chip RAM (no slow
RAM) run the game, and at what tick rate? Same measurements as E2, which used 512K chip + 512K
slow RAM (the FS-UAE A500 default): level 1 at the start standing, then level 2 standing.
Rate = game ticks per emulated second, from frame_count_c5a4 ($C5A4), valid in warp.

    .venv/bin/python tools/retail_cases/R1_party_1.py --slot 10 --work DIR
"""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)
from _timing import Clock  # noqa: E402

EXTRA_CFG = 'chip_memory = 512\nslow_memory = 0\nfast_memory = 0\n'


def level():
    return None


def run(e, log):
    res = {}
    c = Clock(e)
    e.wait_ticks(20)
    res['l1_start_standing'] = [c.rate(1000)[0] for _ in range(3)]
    log(res)
    ok = r1.to_level2(e)
    res['reached_level2'] = bool(ok)
    e.wait_ticks(50)
    e.shot('l2.png')
    res['l2_standing'] = [c.rate(1000)[0] for _ in range(3)]
    log(res)
    return res


if __name__ == '__main__':
    r1.main(sys.modules[__name__])
