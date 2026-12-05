"""W6: a walk order while a character fires. Level index 0 (file 01), monster4 10136 (HP held at
999), party at (42.5, 20.5) (sw_amiga_emu.goto). The leader holds the pistol 11252, later the gun
body 10943 + frame-0 barrel 10202 (setup: give). A real attack command starts the auto-fire; then,
every `step` ticks from tick `phase`, one walk command is queued (what a floor click builds) until
one is taken. Logged per attempt: tick in the volley, script +0x1C, ctrl +0x3A (bit 2 = 'may take
commands', set by the fire script, cleared every tick), and whether the member started walking.
The walk alternates between two spots, so each volley starts from an idle member."""
import time, struct
from _shadoworlds import give

MON, PISTOL, BODY, BARREL = 10136, 11252, 10943, 10202
SPOTS = [(46.5, 22.5), (42.5, 20.5)]


def volley(e, log, L, m, phase, step, n, tag):
    a = e.obj_addr(m)
    e.w16(a + 0x20, 999)
    T = e.ticks()
    e.command(6, L, e.r16(a + 2), e.r16(a + 4), m)
    e.wait_until(lambda: e.r8(e.obj_addr(L) + 0x1C) in (0x11, 0x0C) or e.ticks() - T > 30, timeout=30, poll=0.002)
    Tf = e.ticks()
    attempts, taken = [], None
    nxt = Tf + phase
    trace = []
    while e.ticks() - Tf < 200 and taken is None:
        t = e.ticks()
        sc = e.r8(e.obj_addr(L) + 0x1C); c3a = e.r8(e.ctrl(L) + 0x3A)
        if not trace or trace[-1][1:] != (sc, c3a):
            trace.append((t - Tf, sc, c3a))
        if t >= nxt:
            dest = SPOTS[n % 2]
            e.walk(*dest, member=L)
            tq = e.ticks()
            e.wait_until(lambda: e.ticks() - tq >= 2, timeout=10, poll=0.002)
            sc2 = e.r8(e.obj_addr(L) + 0x1C)
            ok = sc2 not in (0x11, 0x0C)
            attempts.append((t - Tf, sc, c3a, ok))
            if ok:
                taken = t - Tf
            nxt = t + step
        time.sleep(0.001)
    log(f'[{tag} phase {phase}] taken at volley tick {taken}; attempts {attempts}')
    log(f'      fire-script trace (tick, script, ctrl+3A) {trace[:30]}')
    e.wait_until(lambda: e.r8(e.obj_addr(L) + 0x1C) == 0, timeout=60, poll=0.01)
    e.wait_ticks(10)
    return dict(taken=taken, attempts=attempts, trace=trace[:30])


def run(e, log):
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    L = e.leader()
    m = e.find_obj(MON)
    res = {}
    give(e, L, e.find_obj(PISTOL), 0)
    n = 0
    for ph in (1, 2, 3):
        res[f'pistol_ph{ph}'] = volley(e, log, L, m, ph, 3, n, 'pistol'); n += 1
    give(e, L, e.find_obj(BODY), 0); give(e, L, e.find_obj(BARREL), 1)
    for ph in (1, 2, 3):
        res[f'gun0_ph{ph}'] = volley(e, log, L, m, ph, 3, n, 'body+barrel0'); n += 1
    return res
