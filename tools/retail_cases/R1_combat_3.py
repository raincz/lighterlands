"""R1 combat 3: weapon wear rate with independent RNG windows.
R1_combat_2 showed (breakpoint at $107A6) that every blow with RNG state & 3 == 0 wears the hand
item by 1, and that a swing cycle against a still monster draws only 2-4 RNG values, so the wear
rolls replay the boot-seeded stream. C9 and R1_combat_2 sampled about the same window.
Here the RNG state $35376 is poked to a different value before each phase, and an UNLIT torch
(no burning: every fuel drop is wear) and a sword (condition 99/99) are swung at a still harmless
monster4 by members 0 and 1 with combat level 40. Blows are counted from combat XP changes."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, pos

RNG = 0x35376
SEEDS = (0x12345678, 0xCAFEBABE, 0x0BADF00D, 0x7F00FF01)
N = 1200


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('ttorch'), 13.5, 17.5, x26=0x7F01, x1e=(99, 1), x1f=(99, 1), x15=(0x08, 1))
    lv.add(monster(MONSTER4, 17.5, 17.5, 0xFFF0, 0x7F02, period=0x60, box=(15, 15, 6, 6)))
    lv.add(retail_record('tsword', nth=0), 13.5, 18.5, x26=0x7F03, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def phase(e, log, members, items, seed):
    for it in items:
        e.w8(e.obj_addr(it) + 0x1E, 99)
    e.w16(e.obj_addr(e.find_obj(0x7F02)) + 0x20, 0xFFF0)
    e.w32(RNG, seed)
    xp0 = {m: e.r16(e.ctrl(m) + 0x36) for m in members}
    blows = {m: 0 for m in members}
    t0 = e.ticks()
    while e.ticks() - t0 < N:
        for m in members:
            x = e.r16(e.ctrl(m) + 0x36)
            if x > xp0[m]:
                blows[m] += 1
            xp0[m] = x
        time.sleep(0.002)
    wear = [99 - e.r8(e.obj_addr(it) + 0x1E) for it in items]
    return {'seed': f'{seed:08x}', 'ticks': e.ticks() - t0, 'blows': [blows[m] for m in members], 'wear': wear,
            'lit_flag_torch': e.r8(e.obj_addr(items[0]) + 0x15)}


def run(e, log):
    ti, mi, si = e.find_obj(0x7F01), e.find_obj(0x7F02), e.find_obj(0x7F03)
    ok = take(e, 0, ti, log), take(e, 1, si, log)
    for m in (0, 1):
        e.w8(e.obj_addr(m) + 0x24, 40)
        e.w16(e.obj_addr(m) + 0x20, 500)
    mx, my = pos(e, mi)
    e.command(6, 0, mx, my, mi)
    e.command(6, 1, mx, my, mi)
    e.wait_ticks(80)
    res = {'took': ok, 'phases': []}
    for s in SEEDS:
        r = phase(e, log, (0, 1), (ti, si), s)
        log(r)
        res['phases'].append(r)
    e.shot('r1c3.png')
    tb = [sum(p['blows'][i] for p in res['phases']) for i in (0, 1)]
    tw = [sum(p['wear'][i] for p in res['phases']) for i in (0, 1)]
    res['total'] = {'blows': tb, 'wear': tw, 'rate': [round(tw[i] / max(1, tb[i]), 3) for i in (0, 1)]}
    log(res['total'])
    return res
