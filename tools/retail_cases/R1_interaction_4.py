"""R1_interaction_4: a thrown item frozen by a teleporter when the party leaves the level: what
happens to it when the party comes back?

E8's set-up (teleporter at (12.5,13.5) whose destination is its own square, so a thrown dagger
crossing it is caught again and again and spends nearly all its time frozen), but the level is
open (outer walls only) so the party can come back: the pit (16.5,17.5) drops all four to retail
level 2 at (2.25,3.125), and the level-2 stairs 10032 at (1.5,0.5) lead back to level 1 at
(61.625,0.5).
A breakpoint at level_store_objects ($1320) records the dagger's state at the moment level 1 is
packed (+0x14, transit +0x09, height).
Cycle 1: as it happens (natural state at packing).
Cycle 2: the party walks back to the pit; at the $1320 break the dagger is put into the phase-1
state by a setup poke (+0x09 = 0, +0x14 bit 3 cleared, bits 2 and 7 set), which a natural switch
produces only if the last member leaves in the one tick of each 23-tick cycle when the dagger is in
phase 1.
After each return the dagger, the teleporter (+0x07: bit 7 awake) and the thrown slots are logged
per tick for 300 ticks."""
import os, re, sys, struct, time, importlib.util
from testmap import Level, retail_record, cell, TYPE
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _emulator import take

SLOTS = 0x358E6
TELE = (12.5, 13.5)
PIT = (16.5, 17.5)
STORE = 0x1320


def level():
    lv = Level()
    lv.start = (12, 17)
    t = retail_record('ttele')
    lv.add(t, *TELE, x00=TYPE['ttele'], x12=(0, 2), x14=(0x08, 1), x16=cell(TELE[0]), x18=cell(TELE[1]),
           x26=0x7F01)
    pit = retail_record('tpit')
    lv.add(pit, *PIT, x12=(1, 2), x16=0x0240, x18=0x0320, x26=0x7F02)
    lv.add(retail_record('tdagger'), 12.5, 16.5, x14=(0, 1), x16=0xFFFF, x26=0x7F03)
    return lv


def slots(e):
    d = e.rd(SLOTS, 14 * 8)
    out = []
    for k in range(8):
        tm, vx, vy, obj, thr = struct.unpack('>hhhII', d[14 * k:14 * k + 14])
        if tm >= 0:
            out.append((k, tm, vx, vy, hex(obj)))
    return out


def dag(e):
    """the dagger by id (its index changes at every level switch): (index, type, x, y, h, +14, +09, +1b)"""
    i = e.find_obj(0x7F03)
    if i is None:
        return None
    r = e.obj(i)
    return (i, struct.unpack('>h', r[:2])[0], struct.unpack('>H', r[2:4])[0] / 256,
            struct.unpack('>H', r[4:6])[0] / 256, r[6], hex(r[0x14]), r[9], r[0x1b])


def tele(e):
    i = e.find_obj(0x7F01)
    if i is None:
        return None
    r = e.obj(i)
    return (struct.unpack('>h', r[:2])[0], hex(r[7]), struct.unpack('>H', r[0xA:0xC])[0])


def leave(e, log, poke_phase1):
    """all four into the pit; break at level_store_objects; returns the dagger's state there"""
    e.dbg(f'f {STORE:x}')
    e.go()
    for m in range(4):
        e.command(0, m, cell(PIT[0]), cell(PIT[1]))
    s = e.wait_break(timeout=120)
    if s is None:
        log('no break at level_store_objects'); e.dbg(f'f {STORE:x}'); e.go()   # 'f ADDR' toggles; 'fd' does not clear in this FS-UAE; return None
    d = dag(e)
    res = dict(tick=e.ticks(), level=e.r16(0x358DA), dagger=d, tele=tele(e), slots=slots(e))
    log('at level_store_objects:', res)
    if poke_phase1 and d:
        a = 0x44E20 + 0x30 * d[0]
        e.w8(a + 9, 0)
        e.w8(a + 0x14, (e.r8(a + 0x14) & ~0x08 | 0x84) & 0xFF)
        res['poked'] = dag(e)
        log('  setup poke -> phase 1:', res['poked'])
    e.dbg(f'f {STORE:x}'); e.go()   # 'f ADDR' toggles; 'fd' does not clear in this FS-UAE
    e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=60)
    e.wait_ticks(20)
    log(f't{e.ticks()} on level 2; party', [e.pos(m) for m in range(4)], 'slots', slots(e))
    return res


def come_back(e, log):
    for m in range(4):
        e.command(0, m, cell(1.5), cell(0.5))
    ok = e.wait_until(lambda: e.r16(0x358DA) == 0 and e.find_obj(0x7F01) is not None, timeout=120)
    log(f't{e.ticks()} back on level 1: {bool(ok)}; party', [e.pos(m) for m in range(4)])
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 300:
        cur = (dag(e), tele(e), slots(e))
        if cur != last:
            rows.append((e.ticks() - t0,) + cur); last = cur
            log(f'  +{e.ticks() - t0} dagger {cur[0]} tele {cur[1]} slots {cur[2]}')
        time.sleep(0.002)
    return rows


def run(e, log):
    ok = take(e, 0, e.find_obj(0x7F03))
    log('take', ok)
    thrown = e.issue(lambda: e.throw(0, TELE[0], TELE[1] - 3), 0)
    log('throw taken', thrown)
    t0 = e.ticks()
    while e.ticks() - t0 < 40:
        time.sleep(0.01)
    log('before leaving', dag(e), tele(e), slots(e))
    out = {}
    out['store1'] = leave(e, log, poke_phase1=False)
    rows1 = come_back(e, log)
    out['return1_first'] = rows1[:6]; out['return1_last'] = rows1[-3:]
    e.shot('return1.png')
    # cycle 2
    out['store2'] = leave(e, log, poke_phase1=True)
    rows2 = come_back(e, log)
    out['return2_first'] = rows2[:6]; out['return2_last'] = rows2[-3:]
    e.shot('return2.png')
    return out
