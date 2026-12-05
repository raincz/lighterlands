"""R2_balance_1: rat targeting. Does a biting rat switch target when its target walks away?
Free-roaming retail rat (trat 0x2f1f: period 1, box = whole level, scan nibble 0, aggr 0) two cells
east of the quick-start party, which stands still until the rat has bitten 3 times. Then the
bitten member T walks 6 cells north-east, away from the others; the rat's state / target / position
are traced for 900 ticks. Phase B: T walks back next to the party's west side, behind the others
as seen from the rat, and the rat is traced again for 900 ticks.
All members get FORCE 0 / HP 500 so nobody dies (target choice doesn't read HP beyond != 0)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _r1_monsters import PartyMonWatch

WARP = False
RAT = 0x7F02


def level():
    lv = Level()
    lv.room(4, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(retail_record(id=0x2f1f), 14.5, 17.5, x26=RAT, x16=(0xFFFF, 2), visible=True)
    return lv


def party(e):
    return [(m, e.pos(m)) for m in range(4)]


def run(e, log):
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
        e.w16(e.obj_addr(m) + 0x20, 500)
    log('party', party(e))
    w = PartyMonWatch(e, log, [RAT])
    w.poll()
    w.run(2000, until=lambda: len(w.blows) >= 3)
    res = {'pre_blows': w.blows, 'party0': party(e)}
    T = w.blows[-1][2]
    res['T'] = T
    ri = e.find_obj(RAT)
    log('target', T, 'rat at', e.pos(ri))
    e.shot('r2b1_pre.png')
    x, y = e.pos(T)
    ok = e.issue(lambda: e.walk(T, 18.5, 12.5), T)
    log('walk issued', ok)
    w.blows = []
    w.run(900)
    res['A_blows'] = w.blows
    res['A_party'] = party(e)
    res['A_rat'] = e.pos(ri)
    e.shot('r2b1_A.png')
    # phase B: back to the west side of the party
    others = [m for m in range(4) if m != T]
    wx = min(e.pos(m)[0] for m in others) - 1.0
    wy = sum(e.pos(m)[1] for m in others) / 3
    ok = e.issue(lambda: e.walk(T, wx, wy), T)
    log('walk B issued', ok, (wx, wy))
    w.blows = []
    w.run(900)
    res['B_blows'] = w.blows
    res['B_party'] = party(e)
    res['B_rat'] = e.pos(ri)
    e.shot('r2b1_B.png')
    return res
