"""R1_balance_1: why does torch wear in a fight measure ~1 per 7 blows when the code says rng&3==0?
Setup as C9 (lit retail torch, fuel 99/99, still monster4 999 HP, member 0 combat level 40).
The wear roll at $107A2 is routed through a counting stub (_r1_balance), so every roll, every
wear result, and the two rng carry bits it depends on are counted exactly. Fuel is tracked by value
(summed drops); burning alone is measured in an idle phase first."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, pos
from _r1_balance import install_wear_counter, wear_counts

WARP = False
N = 2400


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('ttorch'), 13.5, 17.5, x26=0x7F01, x1e=(99, 1), x1f=(99, 1))
    lv.add(monster(MONSTER4, 17.5, 17.5, 999, 0x7F02, period=0x60, box=(15, 15, 6, 6)))
    return lv


def run(e, log):
    ti, mi = e.find_obj(0x7F01), e.find_obj(0x7F02)
    ok = take(e, 0, ti, log)
    c = e.ctrl(0); ta = e.obj_addr(ti); ma = e.obj_addr(mi)
    e.w8(e.obj_addr(0) + 0x24, 40)
    install_wear_counter(e, log)
    res = {'took': ok}
    # idle phase: burn only
    f0, t0 = e.r8(ta + 0x1E), e.ticks()
    e.wait_ticks(460)
    res['idle'] = {'ticks': e.ticks() - t0, 'fuel_drop': f0 - e.r8(ta + 0x1E), 'counts': wear_counts(e)}
    log('idle', res['idle'])
    e.w8(ta + 0x1E, 99)
    mx, my = pos(e, mi)
    e.command(6, 0, mx, my, mi)
    e.wr(0x2F0, bytes(16))
    f_prev, t0, hp0 = e.r8(ta + 0x1E), e.ticks(), e.r16(ma + 0x20)
    drops, hits, refills = 0, 0, 0
    last_hp = hp0
    while e.ticks() - t0 < N:
        f, hp = e.r8(ta + 0x1E), e.r16(ma + 0x20)
        if f < f_prev:
            drops += f_prev - f
        f_prev = f
        if f < 40:
            e.w8(ta + 0x1E, 99); f_prev = 99; refills += 1
        if hp != last_hp:
            hits += 1; last_hp = hp
        if hp < 300:
            e.w16(ma + 0x20, 999); last_hp = 999
        time.sleep(0.004)
    ticks = e.ticks() - t0
    cnt = wear_counts(e)
    res['attack'] = {'ticks': ticks, 'fuel_drops_total': drops, 'refills': refills, 'hp_change_events': hits,
                     'counts': cnt, 'burn_expected': ticks / 92,
                     'wear_rate': cnt['wear'] / max(1, cnt['calls']),
                     'prev_carry_rate': cnt['prev_carry'] / max(1, cnt['calls']),
                     'carry_now_rate': cnt['carry_now'] / max(1, cnt['calls'])}
    log('attack', res['attack'])
    e.shot('r1b1_attack.png')
    return res
