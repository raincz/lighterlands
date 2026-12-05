"""R1_magic_5: the facing-0 cast pose (docs/magic.md "Facing 0 while casting"). The cast scripts
write facing 0 before the cast frames ($38-$46). Here member 0 casts HEAL on itself twice and the
emulator is paused (UAE debugger) on the same script step (frame $41/$42, script $0C) for a
screenshot: once as the game runs it (facing 0), once with facing poked to 2 (setup poke) while
paused, then one game frame later. The draw ($D762-$D76E) adds the per-facing pixel bank
module +0x0E[facing] to every frame's offset, so facing 2 should draw a wrong image."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(scroll(5, 0x7F01), 6.5, 8.5)
    return lv


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    e.set_warp(False)
    sc = e.find_obj(0x7F01)
    res = {}
    for name, poke in (('facing0', None), ('facing2', 2), ('facing4', 4)):
        e.wait_until(lambda: e.idle(0), timeout=30, poll=0.01)
        give(e, 0, sc); e.w8(addr(sc) + 0x1E, 50)
        cast(e, 0, *pos(e, 0), sc, target_idx=0)
        ok = e.wait_until(lambda: e.r8(addr(0) + 0x1C) == 0x0C and e.r16(addr(0) + 0x0A) == 0x41,
                          timeout=10, poll=0.002)
        if poke is not None:
            # hold the facing for a few frames so the drawn frame uses it
            t1 = time.time()
            while time.time() - t1 < 0.15:
                e.w8(addr(0) + 8, poke)
        else:
            time.sleep(0.15)
        r = dict(script=e.r8(addr(0) + 0x1C), step=e.r8(addr(0) + 0x1D), frame=hex(e.r16(addr(0) + 0x0A)),
                 facing=e.r8(addr(0) + 8), found=bool(ok))
        e.shot(f'{name}.png')
        if poke is not None:
            e.w8(addr(0) + 8, 0)
        res[name] = r
        log(name, r)
        e.wait_ticks(40)
    return res
