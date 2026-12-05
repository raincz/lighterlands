"""S11: caster facing after each cast script. Setup pokes: magic level 4 (MINE needs 4), HP raised.
Casts (commands as the UI builds them) from a party facing 4 (south): HEAL on self, LIGHT on self,
FIREBALL east, FIREBALL north-west, MINE east. Facing = record +0x08 (0 N, 2 E, 4 S, 6 W)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    for k, sp in enumerate((5, 1, 0, 0, 3)):
        lv.add(scroll(sp, 0x7F01 + k), 9.5, 9.5 + k)
    return lv


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    plan = [('HEAL', 0x7F01, None, 0), ('LIGHT', 0x7F02, None, 0), ('FIREBALL_E', 0x7F03, (16.0, 17.25), None),
            ('FIREBALL_NW', 0x7F04, (9.0, 14.0), None), ('MINE_E', 0x7F05, (14.25, 17.25), None)]
    for name, id_, pt, tgt in plan:
        sc = e.find_obj(id_)
        give(e, 0, sc)
        e.w8(addr(0) + 8, 4)                  # face south again (setup)
        t0 = e.ticks()
        x, y = pt if pt else pos(e, 0)
        cast(e, 0, x, y, sc, target_idx=tgt)
        hist, last = [], None
        while e.ticks() - t0 < 45:
            s = (e.r8(addr(0) + 8), e.r8(addr(0) + 0x1C), e.r8(addr(0) + 0x1D))
            if s != last:
                hist.append((e.ticks() - t0,) + s); last = s
            e.wait_until(lambda: True, timeout=0.01, poll=0.003)
        res[name] = dict(final_facing=e.r8(addr(0) + 8), trace_t_face_script_step=hist,
                         spent=e.r8(addr(sc) + 0x1E) == 1)
        log(name, res[name])
        e.wait_ticks(10)
    return res
