"""S5: lay a MINE two cells ahead, wait, walk the leader over it. Setup pokes: caster magic level 4
(MINE needs 4); party HP raised. The walk is command 0 as the floor click builds it."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(scroll(3, 0x7F01), 9.5, 9.5)       # MINE
    return lv


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    res = {}
    t0 = e.ticks()
    cast(e, 0, 12.3, 19.6, sc)
    mine = e.wait_until(lambda: find_type(e, 42), timeout=20, poll=0.005)
    m = mine[0]
    res['mine_at'] = (e.ticks() - t0, pos(e, m), e.r16(addr(m) + 0x1E))
    log('mine', res['mine_at'])
    frames = []
    while e.ticks() - t0 < 80:
        fr = e.obj(m)[0x10:0x12].hex() + '/' + e.obj(m)[0x1C:0x1E].hex()
        if not frames or frames[-1][1] != fr:
            frames.append((e.ticks() - t0, fr))
        e.wait_until(lambda: True, timeout=0.01, poll=0.005)
    res['mine_frames_+10/+1c'] = frames
    e.shot('mine_armed.png')
    before = [member_state(e, k) for k in range(4)]
    t1 = e.ticks()
    e.command(0, 0, cell(12.4), cell(21.5))
    trace = []
    while e.ticks() - t1 < 150:
        st = (pos(e, 0), typ(e, m), e.obj(m)[0x1C], [hp(e, k) for k in range(4)],
              [e.r8(e.ctrl(k) + 0x52) for k in range(4)])
        if not trace or trace[-1][1:] != st:
            trace.append((e.ticks() - t1,) + st)
        e.wait_until(lambda: True, timeout=0.01, poll=0.005)
    for x in trace:
        log('walk', x)
    res['walk_trace'] = trace[:40]
    res['hp_before'] = [s['hp'] for s in before]
    res['hp_after'] = [hp(e, k) for k in range(4)]
    res['force_after'] = [e.r8(e.ctrl(k) + 0x52) for k in range(4)]
    e.shot('after_walk.png')
    return res
