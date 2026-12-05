"""R2-4: does the pod alien hurt the party in melee, and how much? Setup as R1-3: the charged battery
11240 is given to the leader, the party moved (real transit) into file 05's pod room at (27.5, 25.5),
the lamp switched on for real (panel head held), and the beam target (ctrl +0xA6) poked onto pod 11101's cell (28, 23) (R1-3 part B; the first try, pod
11098 at (27, 28), hatched nothing in 300 ticks) until the alien spawns; then back to the leader's cell. The
idle party is then watched for 1500 ticks with HP held >= 150 (a member below 150 is set to 250):
every HP drop is logged with the objects within 3 cells (type, id, distance, AI state, script).
The alien's record (+0x10 period, +0x22..+0x25, state) and the members' armour (+0x22) are logged.
First run: no hit in 1500 ticks; the alien spawns with scan counter +0x2A = 0 ($1825A), so its first
look tick wraps it to 255 ($177BC). Phase 1 now runs up to 6000 ticks or the first hit (+0x2A logged);
if no hit, phase 2 pokes +0x2A = 1 (the value every placed monster starts with) and runs 1500 more."""
import struct, time
from _shadoworlds import give, make_leader
from _r1_shadoworlds_mechanics import hp_watch
from _r2_shadoworlds_mechanics import hp
from R1_shadoworlds_mechanics_3 import lamp_on, aim, BAT, PODS


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 25.5, log=log)
    e.wait_ticks(20)
    make_leader(e, L, log)
    L = e.leader()
    e.wait_until(lambda: all(e.find_obj(p) is not None for p in PODS), timeout=120, poll=0.2)
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 250)
    e.wait_ticks(4)
    log('lamp', lamp_on(e, L, log), 'armour', [e.r8(e.obj_addr(m) + 0x22) for m in range(4)])
    e.wait_ticks(4); aim(e, L, 28, 23)
    log('mode', e.r16(0xFA3C))
    T = e.ticks(); al = None
    while e.ticks() - T < 300 and al is None:
        for k, r in e.all_objs():
            if struct.unpack('>h', r[:2])[0] == 58:
                al = k
        time.sleep(0.01)
    lx, ly = (int(v) for v in e.pos(L))
    aim(e, L, lx, ly)
    if al is None:
        return {'error': 'no alien'}
    r = e.obj(al)
    log(f'alien idx {al} at t+{e.ticks() - T} pos {e.pos(al)} rec {r.hex()}')
    snaps = []

    def tick(t):
        if t // 100 > len(snaps):
            rr = e.obj(al)
            snaps.append((t, tuple(round(v, 2) for v in e.pos(al)), rr[0x29], rr[0x1C], rr[0x2B], rr[0x2A],
                          struct.unpack('>H', rr[0x20:0x22])[0], struct.unpack('>h', rr[:2])[0]))
            log('  alien', snaps[-1])
    class Hit(Exception):
        pass
    T1 = e.ticks()
    hits0 = []

    def tick1(t):
        tick(t)
        if any(hp(e, m) < 250 for m in range(4)):
            hits0.append(t); raise Hit()
    try:
        hp_watch(e, log, 6000, keep=150, rad=3.0, on_tick=tick1, maxlog=10)
    except Hit:
        pass
    phase1 = dict(first_hit=hits0[0] if hits0 else None, ticks=e.ticks() - T1, a2a=e.obj(al)[0x2A])
    log('phase 1', phase1)
    if not hits0:
        e.w8(e.obj_addr(al) + 0x2A, 1); log('poked alien +0x2A = 1')
    snaps.clear()
    ev = hp_watch(e, log, 1500, keep=150, rad=3.0, on_tick=tick, maxlog=400)
    drops = [v['hp'][0] - v['hp'][1] for v in ev if v['hp'][0] > v['hp'][1] and v['hp'][0] != 250 or
             (v['hp'][0] == 250 and v['hp'][1] < 250)]
    first = ev[0]['t'] if ev else None
    by_dmg = {}
    for v in ev:
        d = v['hp'][0] - v['hp'][1]
        if 0 < d < 50:
            by_dmg[d] = by_dmg.get(d, 0) + 1
    ts = [v['t'] for v in ev if 0 < v['hp'][0] - v['hp'][1] < 50]
    gaps = [b - a for a, b in zip(ts, ts[1:])]
    e.shot('c4-end.png')
    return dict(phase1=phase1, n=len(ev), first=first, dmg_hist=by_dmg, gaps=gaps[:60],
                attackers=sorted({(n[0], n[1]) for v in ev for n in v['near'] if n[2] < 1.5}), snaps=snaps[-4:])
