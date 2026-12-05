"""Harness self-test (not a retail check): the game-action layer of amiga_emu.Emu.
Takes a sword, throws it, puts it down, casts LIGHT from a scroll, walks; boots at normal speed."""
from testmap import Level, retail_record, rec

WARP = False


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add('tsword', 14.5, 17.5, visible=True, loose=True, x26=0x7F01)
    lv.add(rec(retail_record('tscroll'), x29=(1, 1), x1e=(50, 1), x1f=(50, 1)), 13.5, 18.5,
           visible=True, loose=True, x26=0x7F02)      # spell 1 = LIGHT
    return lv


def run(e, log):
    res = {}
    e.set_warp(True)
    sw, sc = e.find_obj(0x7F01), e.find_obj(0x7F02)
    L = e.r16(0x358DE)
    res['take'] = e.issue(lambda: e.take(L, sw), L) and bool(e.wait_until(lambda: e.hand(L) == sw, 30))
    x0 = e.pos(sw)
    e.issue(lambda: e.throw(L, 20.5, 17.5), L)
    e.wait_ticks(40)
    res['throw'] = (x0, e.pos(sw), e.hand(L))
    e.issue(lambda: e.take(L, sw), L); e.wait_until(lambda: e.hand(L) == sw, 30)
    e.issue(lambda: e.put(L, 16.5, 19.5), L); e.wait_ticks(60)
    res['put'] = (e.pos(sw), e.hand(L))
    e.give(L, sc)
    e.issue(lambda: e.cast(L, sc, *e.pos(L), target=L), L, m14=0, m15=0x40)   # LIGHT/HEAL target a member
    e.wait_ticks(60)
    res['light'] = e.r8(e.ctrl(L) + 0x6E)
    e.issue(lambda: e.walk(L, 22.5, 20.5), L, m14=2, m15=0); e.wait_ticks(150)
    res['walk'] = e.pos(L)
    res['screen_of_leader'] = e.screen_of(*e.pos(L))
    e.set_warp(False)
    t0 = e.ticks(); import time; time.sleep(5); res['rate'] = (e.ticks() - t0) / 5
    for k, v in res.items():
        log(k, v)
    return res
