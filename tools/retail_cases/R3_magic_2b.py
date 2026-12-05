"""R3_magic_2b: as R3_magic_2, but with the corridor to teleporter 10698 open.
In R3_magic_2 the only way to 10698 (x = 32, y 1..17) is through the three swinging doors 10699,
10700, 10701, all closed in the data, and no roamer got past them. Here the three door records are
replaced by a loose coin at the same spot (same record slot, so list offsets stay valid), which is
what the corridor looks like once the party has opened the doors. The party's food and water are
topped up every 5000 ticks (setup poke) so it doesn't starve in its walled cell (R3_magic_2 run 2
died of it at t57450)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import R3_magic_2 as base
from R3_magic_2 import *  # noqa

COIN = retail_record('tcoin')


def level():
    lv = base.level()
    for i, r in enumerate(lv.objects):
        rid = struct.unpack('>H', r[0x26:0x28])[0]
        if rid in (10699, 10700, 10701):
            lv.objects[i] = rec(COIN, x02=struct.unpack('>H', r[2:4])[0], x04=struct.unpack('>H', r[4:6])[0] + 0x80,
                                x14=(0, 1), x16=0xFFFF, x26=rid, x1b=(0, 1))
    return lv


_wait = None


def run(e, log):
    orig = e.wait_ticks
    state = dict(n=0)

    def wt(n, **k):
        state['n'] += n
        if state['n'] >= 5000:
            state['n'] = 0
            tough(e)
        return orig(n, **k)
    e.wait_ticks = wt
    tough(e)
    return base.run(e, log)
