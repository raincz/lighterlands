"""R3-1: why a directly queued "on" (action 4) left tnsdoor 10598 closed in R2-2. Party sent to file 05
(27.5, 19.5) next to the pod-room door, lever 10628 untouched (off). Per game tick (warp off) the door's
frame (+0x0A), +0x14 (b1 animating, b4 on, b5 closing, b6 request) and the queued events for 10598 are
logged. Phase A: e.event(10598, 4) as in R2-2. Phase B: lever gate 9's revert-on-release bit (mode
bit 0) is cleared, then the same "on" is queued again."""
import time
from _r3_shadoworlds_mechanics import evq, gates, mrd, mwr

DOOR = 10598


def trace(e, log, di, n, tag):
    T = e.ticks(); last = None; rows = []
    while e.ticks() - T < n:
        r = e.obj(di)
        v = (int.from_bytes(r[0xA:0xC], 'big'), hex(r[0x14]),
             tuple(sorted({(a, d) for d, t, a, g, l in evq(e, DOOR)})), len(evq(e, DOOR)))
        if v != last:
            rows.append((e.ticks() - T,) + v); last = v
        time.sleep(0.003)
    log(f'[{tag}] (t, frame, +0x14, set of (action, delay) queued for door, count)')
    for r in rows[:60]:
        log('   ', r)
    return rows


def run(e, log):
    e.goto(4, 27.5, 19.5, log=log)
    e.set_warp(False)
    e.wait_ticks(10)
    di = e.find_obj(DOOR)
    log('door index', di, 'rec', e.obj(di).hex())
    gl = gates(e)
    g9 = [g for g in gl if g[4] == DOOR]
    log('gate list', hex(e.r32(0x3C904)), [(o, hex(a), m, n, t, ac) for o, a, m, n, t, ac in gl[:12]], len(gl))
    log('gates targeting door (off, addr, mode, n, target, action):', [(o, hex(a), m, n, t, ac) for o, a, m, n, t, ac in g9])
    res = {'idle': trace(e, log, di, 15, 'idle, lever off')}
    e.event(DOOR, 4)
    res['A'] = trace(e, log, di, 60, 'A: on queued, revert flood active')
    for o, a, m, n, t, ac in g9:
        mwr(e, a + 2, bytes([m & ~1 & 0xFF]))
    log('modes after clear', [mrd(e, a + 2, 1).hex() for o, a, m, n, t, ac in g9])
    e.wait_ticks(3)
    res['flood_after_clear'] = evq(e, DOOR)
    e.event(DOOR, 4)
    res['B'] = trace(e, log, di, 60, 'B: on queued, revert bit cleared')
    e.shot('r3-1-B.png')
    return {k: (v[:30] if isinstance(v, list) else v) for k, v in res.items()}
