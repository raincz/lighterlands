"""C9: attack with a lit torch: damage up to 8, fuel drops faster.
Setup: a retail (lit, wall) torch record placed on the floor, fuel 99/99, a still harmless
monster4 (AI period $60, defence 0, 999 HP). Member 0's combat level poked to 40 (to-hit 99) so
nearly every blow lands; its strength (11-30 -> no strength bonus) is logged.
Phase 1: carry the lit torch idle for 920 ticks (fuel drop by burning alone).
Phase 2: attack for 1840 ticks: per-blow damage, fuel drop."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, hand, pos

N = 920


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('ttorch'), 13.5, 17.5, x26=0x7F01, x1e=(99, 1), x1f=(99, 1))   # +0x15 bit 6 = lit: keep
    lv.add(monster(MONSTER4, 17.5, 17.5, 999, 0x7F02, period=0x60, box=(15, 15, 6, 6)))
    return lv


def run(e, log):
    ti, mi = e.find_obj(0x7F01), e.find_obj(0x7F02)
    ok = take(e, 0, ti, log)
    e.set_warp(False)
    c = e.ctrl(0); ta = e.obj_addr(ti); ma = e.obj_addr(mi)
    e.w8(e.obj_addr(0) + 0x24, 40)
    log(f'strength {e.r8(c + 0x3C)}/{e.r8(c + 0x4C)}, torch frame {e.r16(ta + 0x0A)}, fuel {e.r8(ta + 0x1E)}/{e.r8(ta + 0x1F)}, light flag {e.r8(c + 0x2A)}, torch +0x14/15 {e.r16(ta + 0x14):04x}')
    res = {'took': ok, 'strength': e.r8(c + 0x3C), 'frame_carried': e.r16(ta + 0x0A)}
    # phase 1: idle
    f0, t0 = e.r8(ta + 0x1E), e.ticks()
    fuel_ev = []
    while e.ticks() - t0 < N:
        f = e.r8(ta + 0x1E)
        if f != f0:
            fuel_ev.append(e.ticks() - t0); f0 = f
        time.sleep(0.01)
    res['idle'] = {'ticks': e.ticks() - t0, 'fuel_drops_at': fuel_ev, 'fuel_end': e.r8(ta + 0x1E)}
    log('idle', res['idle'])
    # phase 2: attack
    mx, my = pos(e, mi)
    e.command(6, 0, mx, my, mi)
    f0, hp0, xp0, t0 = e.r8(ta + 0x1E), e.r16(ma + 0x20), e.r16(c + 0x36), e.ticks()
    fuel_ev, dmg, blows = [], [], 0
    while e.ticks() - t0 < 2 * N:
        f, hp, xp = e.r8(ta + 0x1E), e.r16(ma + 0x20), e.r16(c + 0x36)
        if f != f0:
            fuel_ev.append(e.ticks() - t0); f0 = f
        if hp != hp0:
            dmg.append(hp0 - hp); hp0 = hp
        if xp != xp0:
            blows += 1; xp0 = xp
        time.sleep(0.003)
    e.shot('c9_attack.png')
    res['attack'] = {'ticks': e.ticks() - t0, 'fuel_drops_at': fuel_ev, 'fuel_end': e.r8(ta + 0x1E),
                     'damages': dmg, 'max': max(dmg) if dmg else None, 'xp_changes': blows,
                     'torch_frame': e.r16(ta + 0x0A)}
    log('attack', res['attack'])
    return res
