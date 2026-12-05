"""Level 9 "TOSS A COIN": corridor row 17 with pits at x 49.5/47.5/45.5/43.5 and plates (exactly 1)
at 48.5/46.5/44.5/42.5. A coin thrown onto a plate hides the pit before it. Can one coin carry the
leader through all four, and is it kept at the end? Retail level 9 as level 1; real commands."""
import struct
from testmap import Level, retail_record

COIN = 0x7F01
PITS = (11249, 11250, 11251, 11252)


def level():
    lv = Level.from_retail(9)
    lv.start = (53, 17)
    lv.add(retail_record('tcoin'), 52.5, 17.5, visible=True, loose=True, x0a=(0, 2), x26=COIN)
    return lv


def run(e, log):
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 500)
    L = e.r16(0x358DE); i = e.find_obj(COIN)
    pits = lambda: [e.s16(e.obj_addr(e.find_obj(p))) >= 0 for p in PITS]
    e.issue(lambda: e.take(L, i), L); e.wait_until(lambda: e.hand(L) == i, 30); e.wait_ticks(10)
    e.issue(lambda: e.walk(L, 51.5, 17.5), L); e.wait_ticks(80)
    log('start', e.pos(L), 'pits shown', pits())
    steps = []
    for plate in (48.5, 46.5, 44.5, 42.5):
        e.issue(lambda: e.throw(L, plate, 17.5), L); e.wait_ticks(40)
        log(f'thrown to {plate}: coin {e.pos(i)}, pits shown {pits()}')
        e.issue(lambda: e.take(L, i), L)
        ok = e.wait_until(lambda: i in e.slots(L), 40); e.wait_ticks(10)
        log(f'  took it: {bool(ok)}, leader {e.pos(L)} level byte {e.r8(e.obj_addr(L) + 0x1B)}, pits shown {pits()}')
        steps.append((plate, e.pos(L), bool(ok)))
        if not ok:
            break
    e.shot('l9.png')
    return {'steps': steps, 'coin_kept': i in e.slots(L), 'leader': e.pos(L)}
