"""W6b: what happens to a walk order given during a volley. Setup as W6 (level index 0, file 01,
monster4 10136 HP held at 999, party at (42.5, 20.5), pistol 11252 given). Setup poke: the
pistol's charge +0x1E set to 6, so the volley ends by itself after a few shots.
A: an attack command, then a walk command to (46.5, 22.5) queued every tick for 40 ticks (each
   one is either dropped or handled by the walk handler, which only sets the walk bit and target);
   then watch until the volley ends and whether the member walks afterwards.
B: the same without any walk command."""
import time, struct
from _shadoworlds import give

MON, PISTOL = 10136, 11252


def run_one(e, log, L, m, pi, spam, tag):
    e.w8(e.obj_addr(pi) + 0x1E, 6)
    a = e.obj_addr(m)
    e.w16(a + 0x20, 999)
    p0 = e.pos(L)
    T = e.ticks()
    e.command(6, L, e.r16(a + 2), e.r16(a + 4), m)
    trace, last = [], None
    while e.ticks() - T < 400:
        t = e.ticks() - T
        r = e.obj(L)
        v = (r[0x1C], r[0x14], e.r8(e.ctrl(L) + 0x3A), e.r8(e.obj_addr(pi) + 0x1E), tuple(round(x, 2) for x in e.pos(L)))
        if v != last:
            trace.append((t,) + v); last = v
        if spam and 2 <= t <= 42:
            e.walk(46.5, 22.5, L)
        time.sleep(0.003)
    log(f'[{tag}] start {p0} end {e.pos(L)}')
    for x in trace[:60]:
        log('   (tick, script, rec+14, ctrl+3A, charge, pos)', x)
    e.shot(f'{tag}.png')
    return dict(start=p0, end=e.pos(L), trace=trace[:60])


def run(e, log):
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    L = e.leader()
    m = e.find_obj(MON)
    pi = e.find_obj(PISTOL)
    give(e, L, pi, 0)
    res = {'B_no_walk': run_one(e, log, L, m, pi, False, 'B')}
    res['A_walk_spam'] = run_one(e, log, L, m, pi, True, 'A')
    return res
