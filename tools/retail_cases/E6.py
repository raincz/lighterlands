"""E6: thrown items over a pit from slot 7, and on their last flight tick.

The flight scan ($D96A -> $9942) passes the slot as the mover: the pit/teleporter avoid test at
$99E8 reads slot+$14 (for slot 7 that is $3595C, byte 4 of the portraits at $35958) and the
"is it a party member" test at $99D6 reads the slot's timer word (0 on the last tick).

Each member gets a dagger (command 1) and its own lane with an open pit two cells north (pits
lead far away, to (20.5, 10.5)). Three throws north:
  A  member 0, ordinary slot (control), lands about a cell beyond its pit;
  B  member 1 from slot 7, the same throw: slots 0-6 are first filled with a dummy coin whose +0x14 bit 7
     (teleporter freeze) is set, so the flight code skips them (setup poke);
  C  member 2 aimed at the pit centre, so the last flight tick is over the pit.
Each item is followed tick by tick (position, height, slot, timer)."""
import os, sys, struct, time
from testmap import Level, retail_record, cell, TYPE
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _emulator import take

SLOTS = 0x358E6
LANES = (10.5, 12.5, 14.5)       # one lane (and one pit) per throw
PIT_Y = 22.5
DEST = (20.5, 10.5)


def level():
    lv = Level()
    lv.room(6, 6, 24, 26)
    lv.start = (12, 24)
    for k, x in enumerate(LANES):
        lv.add(retail_record('tpit'), x, PIT_Y, x12=(0, 2), x16=cell(DEST[0]), x18=cell(DEST[1]), x26=0x7F01 + k)
    d = retail_record('tdagger')
    for k, x in enumerate((11.5, 12.5, 13.5)):
        lv.add(d, x, 25.5, x14=(0, 1), x16=0xFFFF, x26=0x7F10 + k)
    lv.add(retail_record('tcoin'), 22.5, 24.5, x14=(0x80, 1), x16=0xFFFF, x26=0x7F05)
    return lv


def slots(e):
    d = e.rd(SLOTS, 14 * 8)
    return [(k,) + struct.unpack('>hhhII', d[14 * k:14 * k + 14]) for k in range(8)
            if struct.unpack('>h', d[14 * k:14 * k + 2])[0] >= 0]


def follow(e, log, idx, label, n=60):
    a = e.obj_addr(idx)
    seen, track = None, []
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        r = e.rd(a, 0x30)
        sl = [s for s in slots(e) if s[4] == a]
        st = (struct.unpack('>h', r[:2])[0], struct.unpack('>H', r[2:4])[0] / 256,
              struct.unpack('>H', r[4:6])[0] / 256, r[6], r[0x14], sl[0][0] if sl else None,
              sl[0][1] if sl else None)
        if st != seen:
            log(f'  {label} t+{e.ticks() - t0}: type {st[0]} pos ({st[1]:.2f},{st[2]:.2f}) h {st[3]:#x} '
                f'+14 {st[4]:#04x} slot {st[5]} timer {st[6]}')
            track.append((e.ticks() - t0,) + st)
            seen = st
        time.sleep(0.004)
    return track


def throw(e, m, tx, ty):
    mx, my = e.r16(e.obj_addr(m) + 2), e.r16(e.obj_addr(m) + 4)
    e.command(5, m, cell(tx) - mx, cell(ty) - my)      # relative to the thrower ($B5C8)


def run(e, log):
    faces = e.rd(0x35958, 8)
    log(f'$35958.. {faces.hex()}  ($3595C = {faces[4]:#04x}: bit1 {faces[4] >> 1 & 1}, bit4 {faces[4] >> 4 & 1})')
    pits = [e.find_obj(0x7F01 + k) for k in range(3)]
    items = [e.find_obj(0x7F10 + k) for k in range(3)]
    for m in range(3):
        log('take', m, take(e, m, items[m]))
    for m in range(3):                                  # each member to its lane
        e.command(0, m, cell(LANES[m]), cell(24.5))
    e.command(0, 3, cell(17.5), cell(25.5))
    e.wait_ticks(60)
    log('members', [(e.r16(e.obj_addr(m) + 2) / 256, e.r16(e.obj_addr(m) + 4) / 256) for m in range(4)])
    e.set_warp(False)
    res = {'faces_3595C': f'{faces[4]:#04x}'}
    # A: ordinary slot
    throw(e, 0, LANES[0], 19.0)
    res['A'] = follow(e, log, items[0], 'A')
    # B: slot 7
    coin = e.obj_addr(e.find_obj(0x7F05))
    for k in range(7):
        e.wr(SLOTS + 14 * k, struct.pack('>hhhII', 0x10, 0, 0, coin, e.obj_addr(0)))
    throw(e, 1, LANES[1], 19.0)
    res['B'] = follow(e, log, items[1], 'B')
    for k in range(7):
        e.w16(SLOTS + 14 * k, 0xFFFF)
    # C: aimed at the pit centre
    throw(e, 2, LANES[2], PIT_Y)
    res['C'] = follow(e, log, items[2], 'C')
    for p in pits:
        log('pit record', e.obj(p).hex())
    e.shot('e6.png')
    return res
