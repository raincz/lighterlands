"""R1-monsters 1: do rats hurt the party, how much and how often?
A retail free-roaming rat (level 2 record 0x2f1f: per 1, box = whole level, scan nibble 0,
aggression 0, attack 0, damage class 0 = 0..2) starts 2 cells east of the party, in its
retail initial AI state (state 0, +0x28 1, scan 1). The party stands still.
Phase A (retail FORCE 70, retail HP): acquisition time, blows, FORCE / HP changes.
Phase B (FORCE poked to 0 for all): HP changes per blow.
Real time (WARP False) so every blow is seen."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _r1_monsters import PartyMonWatch

WARP = False
RAT = 0x7F02
TICKS_A = int(os.environ.get('R1_TA', 1500))
TICKS_B = int(os.environ.get('R1_TB', 1500))


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    r = retail_record(id=0x2f1f)
    lv.add(r, 14.5, 17.5, x26=RAT, x16=(0xFFFF, 2), visible=True)
    return lv


def run(e, log):
    log('party', [(e.pos(m), e.r16(e.obj_addr(m) + 0x20), e.r8(e.obj_addr(m) + 0x22), e.r8(e.ctrl(m) + 0x52))
                  for m in range(4)])
    w = PartyMonWatch(e, log, [RAT])
    t0 = e.ticks()
    w.poll()
    w.run(TICKS_A)
    res = {'t0': t0, 'A_blows': w.blows, 'A_member_events': w.events}
    e.shot('r1m1_A.png')
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
    w.events, w.blows = [], []
    w.poll(); tB = e.ticks()
    w.run(TICKS_B)
    res.update(tB=tB, B_blows=w.blows, B_member_events=w.events)
    e.shot('r1m1_B.png')
    return res
