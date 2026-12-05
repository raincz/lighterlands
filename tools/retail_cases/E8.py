"""E8: a thrown item frozen by a teleporter while the level changes. What is left in the thrown
slots $358E6 after the switch, and what do they do on the new level?

A same-level teleporter whose destination is its own square: a thrown item crossing it is caught,
sent (22-tick transit), lands on it and is caught again, so it spends most of its flight frozen
(+0x14 bit 7) with its slot alive. Member 0 throws its hand item across it; then all four walk
onto an open pit to level 2, which switches the level while the item is frozen."""
import os, sys, struct, time
from testmap import Level, retail_record, cell, TYPE
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _emulator import take

SLOTS = 0x358E6
TELE = (12.5, 13.5)
PIT = (16.5, 17.5)


def level():
    lv = Level()
    lv.room(6, 8, 24, 24)
    lv.start = (12, 17)
    t = retail_record('ttele')
    lv.add(t, *TELE, x00=TYPE['ttele'], x12=(0, 2), x14=(0x08, 1), x16=cell(TELE[0]), x18=cell(TELE[1]),
           x26=0x7F01)
    pit = retail_record('tpit')
    lv.add(pit, *PIT, x12=(1, 2), x16=0x0240, x18=0x0320, x26=0x7F02)
    lv.add(retail_record('tdagger'), 12.5, 16.5, x14=(0, 1), x16=0xFFFF, x26=0x7F03)   # retail template is carried
    return lv


def slots(e):
    d = e.rd(SLOTS, 14 * 8)
    out = []
    for k in range(8):
        tm, vx, vy, obj, thr = struct.unpack('>hhhII', d[14 * k:14 * k + 14])
        if tm >= 0:
            out.append((k, tm, vx, vy, hex(obj), hex(thr)))
    return out


def objdesc(e, addr):
    i = (addr - 0x44E20) // 0x30
    r = e.rd(addr, 0x30)
    return f'#{i} type {struct.unpack(">h", r[:2])[0]} id {struct.unpack(">H", r[0x26:0x28])[0]} ' \
           f'pos ({struct.unpack(">H", r[2:4])[0] / 256:.2f},{struct.unpack(">H", r[4:6])[0] / 256:.2f}) ' \
           f'+06 {r[6]:02x} +14 {r[0x14]:02x} +1b {r[0x1b]:02x}'


def run(e, log):
    for m in range(4):
        c = e.ctrl(m)
        log(f'member {m} ctrl {c:#x} hand slot {e.s16(c + 8)}')
    ok = take(e, 0, e.find_obj(0x7F03))
    log('take', ok)
    hand = e.s16(e.ctrl(0) + 8)
    if hand < 0:
        return {'error': 'member 0 has nothing in hand'}
    item = 0x44E20 + hand
    log('hand item', objdesc(e, item))
    e.set_warp(False)
    # command 5 takes x/y RELATIVE to the thrower ($B5C8 subtracts the leader's position)
    mx, my = e.r16(e.obj_addr(0) + 2), e.r16(e.obj_addr(0) + 4)
    e.command(5, 0, cell(TELE[0]) - mx, cell(TELE[1] - 3) - my)
    t0 = e.ticks()
    seen = None
    for _ in range(400):
        s = slots(e)
        st = (s, objdesc(e, item))
        if st != seen:
            log(f't+{e.ticks() - t0} lvl {e.r16(0x358DA)} slots {s} item {st[1]}')
            seen = st
        if s and e.ticks() - t0 > 8:
            break
        time.sleep(0.01)
    e.shot('e8-thrown.png')
    for m in range(4):
        e.command(0, m, cell(PIT[0]), cell(PIT[1]))
    lvl0 = e.r16(0x358DA)
    t1 = e.ticks()
    switched_at = None
    after = []
    while e.ticks() - t1 < 600:
        s = slots(e)
        lv = e.r16(0x358DA)
        st = (lv, s, objdesc(e, item), tuple(objdesc(e, int(x[4], 16)) for x in s))
        if st != seen:
            log(f't+{e.ticks() - t0} lvl {lv} slots {s} item@ {st[2]} slot objs {st[3]}')
            seen = st
            if switched_at is not None:
                after.append((e.ticks() - t0, s, st[3]))
        if lv != lvl0 and switched_at is None:
            switched_at = e.ticks() - t0
            e.shot('e8-switched.png')
        time.sleep(0.01)
    e.shot('e8-after.png')
    return {'switched_at_tick': switched_at, 'level_after': e.r16(0x358DA), 'slots_after': slots(e),
            'after_log': after[:15]}
