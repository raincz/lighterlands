"""S2: friendly fire from the back row. Quickstart formation: members 0/1 at y 17.25 (back), 2/3
at y 17.75 (front), facing 4 (south). Leader 0 casts FIREBALL south past member 2 (command 8 as the
UI builds it). Control: the same cast north (nobody in front)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(scroll(0, 0x7F01), 9.5, 9.5)
    return lv


def watch(e, log, fb_scroll, tx, ty, tag):
    st0 = [member_state(e, m) for m in range(4)]
    log(tag, 'before', st0)
    t0 = e.ticks()
    cast(e, 0, tx, ty, fb_scroll)
    track, first = [], None
    dmg = {m: 0 for m in range(4)}
    for _ in range(400):
        f = find_type(e, 17)
        t = e.ticks() - t0
        for m in range(4):
            p = e.r16(e.ctrl(m) + 0x44)
            dmg[m] = max(dmg[m], p)
        if f:
            i = f[0]
            r = e.obj(i)
            st = (t, pos(e, i), r[0x1C], r[0x1D])
            if not track or track[-1][1:] != st[1:]:
                track.append(st)
            if first is None:
                first = t
        elif first is not None and t - first > 30:
            break
        if t > 300:
            break
        e.wait_until(lambda: e.ticks() != t0 + t, timeout=2, poll=0.005)
    st1 = [member_state(e, m) for m in range(4)]
    log(tag, 'fireball track (tick, pos, +1c, +1d):', track[:40])
    log(tag, 'after', st1)
    return dict(track=[(t, p) for t, p, *_ in track[:12]], spawned_at=first,
                hp_before=[s['hp'] for s in st0], hp_after=[s['hp'] for s in st1],
                force_before=[s['force'] for s in st0], force_after=[s['force'] for s in st1],
                pending_max=list(dmg.values()))


def run(e, log):
    e.wait_ticks(5)
    log('\n'.join(e.objs()[:6]))
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    tough(e)                                    # setup: survive the blast so it can be measured
    res = {'positions': [pos(e, m) for m in range(4)], 'facing': [e.r8(addr(m) + 8) for m in range(4)]}
    e.shot('before.png')
    res['south'] = watch(e, log, sc, 12.25, 22.0, 'south')
    e.shot('after_south.png')
    e.wait_ticks(40)
    e.w8(addr(sc) + 0x1E, 50)                  # recharge (setup)
    tough(e)
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 70)
    res['north'] = watch(e, log, sc, 12.25, 10.0, 'north')
    e.shot('after_north.png')
    return res
