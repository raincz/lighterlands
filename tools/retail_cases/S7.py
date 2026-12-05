"""S7: DARKNESS on a member holding a lit torch. Setup: three loose lit torches (retail ttorch
records made loose as pick-up leaves them: +0x08 1, +0x0A 8, +0x15 bit 3 clear, bit 6 lit) put
into the hands of members 1 and 2 and backpack slot 1 of member 0 (the caster); caster magic
level 4 (DARKNESS needs 4). DARKNESS (command 8 as the UI builds it) targets member 1."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *

TORCH = retail_record('ttorch')


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    for k in range(3):
        lv.add(rec(TORCH, x08=(1, 1), x0a=8, x14=(0, 1), x15=(0x40, 1), x26=0x7E01 + k), 6.5, 8.5 + k)
    lv.add(scroll(8, 0x7F01), 9.5, 9.5)       # DARKNESS
    return lv


def tstate(e, i):
    r = e.obj(i)
    return dict(holder=struct.unpack('>H', r[0x16:0x18])[0] // 0x30, x15=f'{r[0x15]:02x}',
                lit=bool(r[0x15] & 0x40), fuel=r[0x1E], light=r[0x23])


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    t = [e.find_obj(0x7E01 + k) for k in range(3)]
    give(e, 0, t[0])
    give(e, 1, t[1])
    give(e, 2, t[2])
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)                            # caster: hand = DARKNESS, slot 1 = torch
    e.wait_ticks(20)
    res = {'before': [tstate(e, i) for i in t],
           'light_flags_before': [e.r8(e.ctrl(m) + 0x2A) for m in range(4)]}
    log(res)
    e.shot('before.png')
    cast(e, 0, *pos(e, 1), sc, target_idx=1)
    e.wait_ticks(60)
    res['after'] = [tstate(e, i) for i in t]
    res['light_flags_after'] = [e.r8(e.ctrl(m) + 0x2A) for m in range(4)]
    res['scroll_spent'] = e.r8(addr(sc) + 0x1E) == 1
    e.wait_ticks(40)
    res['after_100'] = [tstate(e, i) for i in t]
    log(res)
    e.shot('after.png')
    return res
