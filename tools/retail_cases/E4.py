"""E4: monster7's script 6 (ranged) running past its end.

The AI only plays script 6 in state 8, which switches to script 1 on event bit 0, so the script
can run past its end only if the monster leaves state 8 with the script position intact. The one
engine path that does that is monster_alert ($1527A: a member bumps or swings at it): state 5,
target = member, script untouched; the chase then runs the stale script after every step ($15004).

Here a monster7 with only the ranged bit in +0x07 (light rule off) and attack 0 chases member 0 across an open field. When it is in state 8
with script 6 at a position before its end, the alert is SIMULATED by writing exactly what
$1527A writes to the monster (+0x2B = member 0, +0x29 = 5). From then on the game runs untouched:
+0x1C/+0x1D/+0x0A (frame) are followed tick by tick, and whether the game keeps ticking."""
import os, sys, struct, time
from testmap import Level, retail_record, cell, TYPE

M7 = (22.5, 17.5)


def level():
    lv = Level()
    lv.room(6, 8, 40, 26)
    lv.start = (8, 17)
    r = retail_record('monster7')
    lv.add(r, *M7, x07=(0x80, 1), x24=(0, 1), x12=(0x40, 1), x13=(0x40, 1), x1e=0, x1f=0, x20=999,
           x23=(0, 1), x25=(0x99, 1), x26=0x7F01, x28=1, x29=3, x2a=(0xFF, 1), x2b=0, x16=0xFFFF)   # idle, late scan
    return lv


def run(e, log):
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    log('monster7 #', i, e.obj(i).hex())
    log('party HP', [e.r16(e.obj_addr(m) + 0x20) for m in range(4)])
    e.w8(a + 0x2B, 0); e.w8(a + 0x29, 5)              # wake it onto member 0, as a scan would
    e.set_warp(False)
    t0 = e.ticks()
    seen = None
    poked = None
    track = []
    tl = time.time()
    while time.time() - tl < 150:
        r = e.rd(a, 0x30)
        st = (r[0x29], r[0x1C], r[0x1D], struct.unpack('>H', r[0xA:0xC])[0],
              round(struct.unpack('>H', r[2:4])[0] / 256, 2), round(struct.unpack('>H', r[4:6])[0] / 256, 2))
        if st != seen:
            track.append((e.ticks() - t0,) + st)
            log(f't+{e.ticks() - t0} state {st[0]} script {st[1]} pos {st[2]} frame {st[3]} at ({st[4]},{st[5]})')
            seen = st
        if poked is None and st[0] == 8 and st[1] == 6 and 2 <= st[2] <= 6:
            e.w8(a + 0x2B, 0); e.w8(a + 0x29, 5)          # what monster_alert writes
            poked = e.ticks() - t0
            log(f'*** alert simulated at t+{poked} (script 6 pos {st[2]})')
        if poked is not None and e.ticks() - t0 > poked + 200:
            break
        for m in range(4):                       # keep the party alive (fireballs)
            if e.r16(e.obj_addr(m) + 0x20) < 12:
                e.w16(e.obj_addr(m) + 0x20, 30)
        time.sleep(0.003)
    # is the game still running?
    tk = e.ticks(); time.sleep(3); alive = e.ticks() != tk
    e.shot('e4-end.png')
    log('game still ticking:', alive)
    return {'alert_at': poked, 'alive': alive, 'track_after': [t for t in track if poked is not None and t[0] >= poked][:60]}
