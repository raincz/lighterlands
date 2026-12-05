"""W4b: pod hatching time under the head lamp. Setup as W4_W7: battery 11240 given on level 11,
party moved to level index 4 (file 05) at (27.5, 25.5) in the pod room, the battery's holder made
leader by a portrait click; party HP held >= 150. The pointer stays on the panel figure's head, so
the beam stays on the leader's own cell (27, 25) when the lamp comes on (hold on the head button).
Logged per tick for 400 ticks: the four pods' records (frame +0x0A, counter +0x29) and the
type-58 aliens that appear; then the aliens for 600 ticks (shots, records)."""
import time, struct
from _shadoworlds import give, make_leader

BAT = 11240
PODS = (11101, 11098, 11099, 11100)
HEAD = (395, 385)


def keep_alive(e):
    for k in range(4):
        if 0 < e.r16(e.obj_addr(k) + 0x20) < 150:
            e.w16(e.obj_addr(k) + 0x20, 250)


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 25.5, log=log)
    e.wait_ticks(20)
    make_leader(e, L, log)
    L = e.leader()
    e.wait_until(lambda: all(e.find_obj(p) is not None for p in PODS), timeout=120, poll=0.2)
    pods = {p: e.find_obj(p) for p in PODS}
    log('pods', {p: (tuple(round(v, 2) for v in e.pos(i)), e.obj(i).hex()) for p, i in pods.items()})
    e.point(*HEAD)
    e.wait_ticks(60)                       # lamp off: nothing should happen
    before = {p: e.obj(i)[0x0A:0x0C].hex() for p, i in pods.items()}
    e.button(1, down=True)
    T0 = None
    t_end = time.time() + 1.5
    while time.time() < t_end:
        if T0 is None and e.r8(e.ctrl(L) + 0x2A) & 0x80:
            T0 = e.ticks()
        time.sleep(0.002)
    e.button(1, down=False)
    if T0 is None:
        return {'error': 'lamp did not come on'}
    b = e.rd(e.ctrl(L) + 0xA2, 8)
    log(f'lamp on at t{T0}; beam a2 {b[0]},{b[2]} target a6 {b[4]},{b[6]}; mode {e.r16(0xFA3C)}')
    res = {}
    for spot in (None, (400, 250), (500, 300)):
        res[str(spot)] = watch(e, log, L, pods, spot)
    return res


def watch(e, log, L, pods, spot):
    """beam on the own cell (spot None), or the pointer at a screen spot (examine mode)"""
    if spot:
        e.point(*spot)
    T0 = e.ticks()
    b = e.rd(e.ctrl(L) + 0xA2, 8)
    log(f'--- spot {spot}: t{T0} beam a2 {b[0]},{b[2]} target a6 {b[4]},{b[6]} lamp {bool(e.r8(e.ctrl(L) + 0x2A) & 0x80)}')
    hist = {p: [] for p in PODS}
    last = {}
    aliens = {}
    while e.ticks() - T0 < 300:
        keep_alive(e)
        t = e.ticks() - T0
        for p, i in pods.items():
            r = e.obj(i)
            v = (r[0x0A:0x0C].hex(), r[0x29])
            if r[0x0B] < 3 and r[0x29] == 0:
                v = ('idle',)
            if last.get(p) != v:
                hist[p].append((t,) + v); last[p] = v
        for i, rr in e.all_objs():
            if struct.unpack('>h', rr[:2])[0] == 58 and i not in aliens:
                aliens[i] = (t, rr.hex())
        time.sleep(0.003)
    e.shot(f'spot-{spot and spot[0]}.png')
    for p in PODS:
        log(f'pod {p}: (tick, frame, +29)', hist[p][:40])
    log('aliens', aliens)
    sh, seen = [], {k: rr[:2] for k, rr in e.all_objs()}
    T = e.ticks()
    while aliens and e.ticks() - T < 600:
        keep_alive(e)
        for k, rr in e.all_objs():
            t = struct.unpack('>h', rr[:2])[0]
            if t in (28, 67, 70, 72) and seen.get(k) != rr[:2]:
                sh.append((e.ticks() - T, t))
            seen[k] = rr[:2]
        time.sleep(0.005)
    later = {i: e.obj(i).hex() for i in aliens}
    if aliens:
        log('aliens after 600 more ticks', later, 'shots', sh)
    return dict(pods={p: hist[p][:40] for p in PODS}, aliens=aliens, later=later, shots=sh)
