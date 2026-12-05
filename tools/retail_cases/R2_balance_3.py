"""R2_balance_3: rat target switching by a chase block. As R2_balance_1, but after 3 bites the bitten
member T walks straight to the west side of the party (11.25, 17.5), so the rat's greedy x-first
chase from the east runs into the members still standing in cell (12, 17). Phase B: the rat's new
target (if any) walks 6 cells east; is it followed? 900 ticks traced per phase, real time."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_monsters import PartyMonWatch
import importlib
b1 = importlib.import_module('R2_balance_1')

WARP = False
RAT = b1.RAT
level = b1.level


def run(e, log):
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
        e.w16(e.obj_addr(m) + 0x20, 500)
    log('party', b1.party(e))
    w = PartyMonWatch(e, log, [RAT])
    w.poll()
    w.run(2000, until=lambda: len(w.blows) >= 3)
    T = w.blows[-1][2]
    ri = e.find_obj(RAT)
    res = {'pre_blows': w.blows, 'T': T, 'rat0': e.pos(ri)}
    log('target', T, 'rat at', e.pos(ri))
    log('walk A issued', e.issue(lambda: e.walk(T, 11.25, 17.5), T))
    w.blows = []
    w.run(900)
    res.update(A_blows=w.blows, A_party=b1.party(e), A_rat=e.pos(ri))
    e.shot('r2b3_A.png')
    T2 = w.blows[-1][2] if w.blows else T
    log('walk B issued', T2, e.issue(lambda: e.walk(T2, 18.5, 17.5), T2))
    w.blows = []
    w.run(900)
    res.update(T2=T2, B_blows=w.blows, B_party=b1.party(e), B_rat=e.pos(ri))
    e.shot('r2b3_B.png')
    return res
