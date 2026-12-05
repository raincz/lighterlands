"""C10: shoot with the bow: charges drop by 1-3 per shot and it stops at 1.
Setup: a retail bow record on the floor (carried bit cleared, 15/15 charges); a still monster4
(AI period $60, 999 HP) 6 cells east. Member 0 takes the bow (real cmd 1) and attacks (real
cmd 6). Every arrow (tmissile, type 28) appearing and every charge change is logged."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, pos


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(retail_record('tbow'), 13.5, 17.5, x26=0x7F01, x14=(0, 1), x15=(0, 1), x1e=(15, 1), x1f=(15, 1))
    lv.add(monster(MONSTER4, 20.5, 17.5, 999, 0x7F02, period=0x60, box=(18, 15, 6, 6)))
    return lv


def missiles(e):
    out = set()
    n = e.nobj()
    t = e.rd(e.obj_addr(0), 0x30 * n)
    for i in range(4, n):
        if struct.unpack('>h', t[0x30 * i:0x30 * i + 2])[0] == 28:
            out.add(i)
    return out


def run(e, log):
    bi, mi = e.find_obj(0x7F01), e.find_obj(0x7F02)
    ok = take(e, 0, bi, log)
    e.command(0, 0, 0xD80, 0x1180)       # step back onto the monster's row
    e.wait_ticks(40)
    e.set_warp(False)
    ba, ma = e.obj_addr(bi), e.obj_addr(mi)
    a0 = e.obj_addr(0)
    mx, my = pos(e, mi)
    ch0, hp0 = e.r8(ba + 0x1E), e.r16(ma + 0x20)
    log(f't{e.ticks()} charges {ch0}, monster hp {hp0}, member at {pos(e, 0)}; attack')
    e.command(6, 0, mx, my, mi)
    t0 = e.ticks(); seen = set(); shots = []; last_change = t0
    while e.ticks() - t0 < 900:
        ch, hp = e.r8(ba + 0x1E), e.r16(ma + 0x20)
        m = missiles(e)
        new = m - seen
        if new:
            log(f't{e.ticks()} arrow(s) {sorted(new)}')
        seen |= m
        if ch != ch0:
            shots.append((e.ticks(), ch0, ch, ch0 - ch))
            log(f't{e.ticks()} charges {ch0} -> {ch} (cost {ch0 - ch})')
            ch0 = ch; last_change = e.ticks()
        if hp != hp0:
            log(f't{e.ticks()} monster hp {hp0} -> {hp} (-{hp0 - hp})'); hp0 = hp
        time.sleep(0.003)
    e.shot('c10_end.png')
    return {'took': ok, 'shots': shots, 'charges_end': e.r8(ba + 0x1E), 'arrows_seen': len(seen),
            'ticks_since_last_change': e.ticks() - last_change, 'member_bowmode': e.r8(a0 + 7) & 1,
            'member_scr': hex(e.r16(a0 + 0x1C))}
