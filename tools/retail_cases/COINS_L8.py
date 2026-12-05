"""Level 8 "3 COINS": after the puzzle opens doors 10861/10862, can the party take the three coins
back from plate 10904, and do the doors stay open? Retail level 8 as level 1; the leader puts three
gold coins on plate 10905 one at a time (real put commands), then the party is moved next to plate
10904 by poke and takes the coins (real take commands)."""
import struct
from testmap import Level, retail_record

COINS = (0x7F01, 0x7F02, 0x7F03)


def level():
    lv = Level.from_retail(8)
    lv.start = (60, 1)
    for k, c in enumerate(COINS):
        lv.add(retail_record('tcoin'), 60.25 + 0.25 * k, 2.5, visible=True, loose=True, x0a=(0, 2), x26=c)
    return lv


def doors(e):
    return [(e.r16(e.obj_addr(e.find_obj(i)) + 0x0A), e.r8(e.obj_addr(e.find_obj(i)) + 0x14) & 0x10) for i in (10861, 10862)]


def run(e, log):
    for m in range(4):                                  # keep the party alive (setup poke)
        e.w16(e.obj_addr(m) + 0x20, 500)
    L = e.r16(0x358DE)
    for c in COINS:
        i = e.find_obj(c)
        e.issue(lambda: e.take(L, i), L); e.wait_until(lambda: e.hand(L) == i, 30); e.wait_ticks(10)
        e.issue(lambda: e.put(L, 62.5, 0.5), L); e.wait_until(lambda: e.hand(L) is None, 30)
        e.issue(lambda: e.walk(L, 60.5, 1.5), L); e.wait_ticks(60)
        log(f't{e.ticks()} coin {c:04x} at {e.pos(i)}, doors {doors(e)}')
    e.wait_ticks(60)
    log('after puzzle: doors', doors(e), 'coins', [e.pos(e.find_obj(c)) for c in COINS])
    for m in range(4):
        e.wr(e.obj_addr(m) + 2, struct.pack('>HH', int((38.25 + 0.25 * m) * 256), int(4.75 * 256)))
    e.w16(0x33070, 1); e.wait_ticks(10)
    got = []
    for c in COINS:
        i = e.find_obj(c)
        e.issue(lambda: e.take(L, i), L)
        ok = e.wait_until(lambda: i in e.slots(L), 30)
        got.append(bool(ok)); e.wait_ticks(10)
    e.issue(lambda: e.walk(L, 38.5, 5.5), L); e.wait_ticks(100)
    log('taken', got, 'doors now', doors(e), 'plate 10904 +14', hex(e.r8(e.obj_addr(e.find_obj(10904)) + 0x14)))
    e.shot('l8.png')
    return {'taken': got, 'doors_after': doors(e)}
