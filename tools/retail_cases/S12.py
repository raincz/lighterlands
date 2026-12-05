"""S12: LIGHT intensity over its life, and a recast during the fade. Setup pokes: caster magic level
(6, then 20 for the out-of-table case), HP/food. LIGHT on the caster itself (command 8 as the UI
builds it). Sampled: ctrl +0x6C (duration word), +0x6E (current), +0x6F (target), +0x2A flags."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    for k in range(4):
        lv.add(scroll(1, 0x7F01 + k), 6.5, 8.5 + k)
    return lv


def lstate(e):
    c = e.ctrl(0)
    return (e.r16(c + 0x6C), e.r8(c + 0x6E), e.r8(c + 0x6F), f'{e.r8(c + 0x2A):02x}')


def sample(e, log, t0, until, tag, stop=None):
    out, last = [], None
    while e.ticks() - t0 < until:
        s = lstate(e)
        key = (s[1], s[2], s[3], s[0] == 0)
        if key != last:
            out.append((e.ticks() - t0,) + s); last = key
            log(tag, out[-1])
        if stop and stop(s):
            break
        e.wait_until(lambda: True, timeout=0.01, poll=0.003)
    return out


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    res = {}
    # tables as the game sees them: intensity $1418A[L], duration add $1419C[L], L 0..31
    res['tab_1418A'] = e.rd(0x1418A, 32).hex()
    res['tab_1419C'] = e.rd(0x1419C, 32).hex()
    set_magic(e, 0, 6)
    sc = [e.find_obj(0x7F01 + k) for k in range(4)]
    give(e, 0, sc[0])
    t0 = e.ticks()
    cast(e, 0, *pos(e, 0), sc[0], target_idx=0)
    # run until the fade starts (current drops below target or fading bit)
    e.wait_until(lambda: lstate(e)[1] == 0x60, timeout=30, poll=0.01)
    tr = sample(e, log, t0, 4000, 'L6', stop=lambda s: s[0] == 0 and s[1] <= 0x40)
    res['L6_first'] = tr
    # recast during the fade
    give(e, 0, sc[1])
    t1 = e.ticks()
    cast(e, 0, *pos(e, 0), sc[1], target_idx=0)
    res['L6_recast_at'] = t1 - t0
    tr2 = sample(e, log, t1, 3500, 'L6re', stop=lambda s: s[0] == 0 and s[1] == 0 and e.ticks() - t1 > 100)
    res['L6_recast'] = tr2
    e.shot('recast.png')
    # out-of-table magic level
    set_magic(e, 0, 20)
    give(e, 0, sc[2])
    t2 = e.ticks()
    cast(e, 0, *pos(e, 0), sc[2], target_idx=0)
    res['L20'] = sample(e, log, t2, 7000, 'L20', stop=lambda s: s[0] == 0 and s[1] == 0 and e.ticks() - t2 > 100)
    return res
