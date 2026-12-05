"""R1-3: head-lamp beam lit area and pod exposure time. Setup as W4b: the charged battery 11240 is
given to the leader on level 11, the party moved to file 05's pod room at (27.5, 25.5) (goto), the
battery's holder made leader (portrait click) and the lamp switched on for real (button held on the
panel head). The pointer then stays on the panel, so the cursor handler doesn't move the beam; the
beam target ctrl +0xA6/+0xA8 is poked (the idle leader's beam_follow_leader $DE50 copies it to
+0xA2 and sets light_dirty). Party HP held >= 150.
Part A: the light bits (map plane [$3E42C] = $C00000 in slow RAM, + row table $3C9B8, bits 0-1) of a 9x9 window around the
beam point, for beam points 0..7 cells south of the leader (and lamp off as the baseline).
Part B: a pod's +0x2A exposure counter, frame +0x0B and its cell's light bits per game tick, beam
put on the pod cell from darkness, until the alien appears; once with a near beam (bright cell)
and once with a far beam (dim cell). Part C: lit for ~6 pod ticks then dark: does +0x2A reset."""
import time, struct
from _shadoworlds import give, make_leader
from _r1_shadoworlds_mechanics import hp

BAT = 11240
PODS = (11101, 11098, 11099, 11100)
HEAD = (395, 385)


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


from _r1_shadoworlds_mechanics import light   # the map is in slow RAM ($C00000)


def grid(e, cx, cy, r=4):
    rows = []
    for y in range(cy - r, cy + r + 1):
        rows.append(''.join('.dB?'[light(e, x, y)] for x in range(cx - r, cx + r + 1)))
    return rows


def aim(e, L, x, y):
    c = e.ctrl(L)
    e.w16(c + 0xA6, x << 8); e.w16(c + 0xA8, y << 8)


def beam(e, L):
    b = e.rd(e.ctrl(L) + 0xA2, 8)
    return (b[0], b[2]), (b[4], b[6])


def lamp_on(e, L, log):
    e.point(*HEAD)
    e.wait_ticks(10)
    e.button(1, down=True)
    t_end = time.time() + 1.5
    while time.time() < t_end:
        if e.r8(e.ctrl(L) + 0x2A) & 0x80:
            break
        time.sleep(0.002)
    time.sleep(0.05)
    e.button(1, down=False)
    return bool(e.r8(e.ctrl(L) + 0x2A) & 0x80)


def pod_trace(e, log, L, pod, cell, aimcell, limit=200):
    i = e.find_obj(pod)
    T = e.ticks()
    tr, last, alien = [], None, None
    aim(e, L, *aimcell)
    while e.ticks() - T < limit:
        keep(e)
        r = e.obj(i)
        v = (r[0x0B], r[0x28], r[0x2A], light(e, *cell), beam(e, L)[0])
        if v != last:
            tr.append((e.ticks() - T,) + v); last = v
        if alien is None:
            for k, rr in e.all_objs():
                if struct.unpack('>h', rr[:2])[0] == 58:
                    alien = (e.ticks() - T, k, tuple(round(q, 2) for q in e.pos(k)))
        if r[0x0B] == 5 and alien:
            break
        time.sleep(0.002)
    log(f'pod {pod} cell {cell} beam->{aimcell}: (t, frame, +28, +2A, cell light, beam) {tr}')
    log(f'  alien {alien}')
    return dict(trace=tr, alien=alien)


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 25.5, log=log)
    e.wait_ticks(20)
    make_leader(e, L, log)
    L = e.leader()
    e.wait_until(lambda: all(e.find_obj(p) is not None for p in PODS), timeout=120, poll=0.2)
    lx, ly = (int(v) for v in e.pos(L))
    log('leader', L, 'cell', (lx, ly), 'pos', e.pos(L))
    res = {'off': grid(e, lx, ly + 3)}
    log('lamp off, around', (lx, ly + 3), res['off'])
    if not lamp_on(e, L, log):
        return {'error': 'lamp did not come on'}
    e.wait_ticks(4)
    log('lamp on; beam', beam(e, L), 'mode', e.r16(0xFA3C))
    # Part A: lit window for beam points k cells south (x = leader x, inside the room) and east-south
    A = {}
    for (dx, dy) in [(0, 0), (0, 1), (1, 1), (0, 2), (1, 2), (0, 3), (0, 4), (0, 5), (0, 6), (0, 8), (0, 10)]:
        bx, by = lx + dx, ly + dy
        aim(e, L, bx, by)
        e.wait_ticks(3)
        keep(e)
        g = grid(e, bx, by)
        A[f'{dx},{dy}'] = dict(beam=beam(e, L), grid=g)
        log(f'beam at +({dx},{dy}) = ({bx},{by}); beam {beam(e, L)}; leader pos {tuple(round(v, 2) for v in e.pos(L))}')
        for row in g:
            log('    ' + row)
    res['A'] = A
    # Part C: reset in darkness (pod 11099 cell (27,32)): lit 6 pod ticks, then away
    aim(e, L, lx, ly); e.wait_ticks(30)
    i99 = e.find_obj(11099)
    aim(e, L, 27, 32)
    T = e.ticks(); trc = []
    while e.ticks() - T < 13:
        r = e.obj(i99); trc.append((e.ticks() - T, r[0x0B], r[0x2A], light(e, 27, 32))); time.sleep(0.01)
    aim(e, L, lx, ly)
    while e.ticks() - T < 30:
        r = e.obj(i99); trc.append((e.ticks() - T, r[0x0B], r[0x2A], light(e, 27, 32))); time.sleep(0.01)
    trc = [t for k, t in enumerate(trc) if k == 0 or t[1:] != trc[k - 1][1:]]
    log('Part C pod 11099 (t, frame, +2A, light):', trc)
    res['C'] = trc
    # Part B: full hatch, near (bright) and far (dim)
    aim(e, L, lx, ly); e.wait_ticks(10)
    res['B_near'] = pod_trace(e, log, L, 11101, (28, 23), (28, 23))       # d ~ 2: spread, pod bright
    aim(e, L, lx, ly); e.wait_ticks(10)
    res['B_far'] = pod_trace(e, log, L, 11100, (29, 38), (29, 38))        # d ~ 13: dim spread $14
    aim(e, L, lx, ly); e.wait_ticks(10)
    res['B_C'] = pod_trace(e, log, L, 11099, (27, 32), (27, 32))
    e.shot('pods.png')
    return res
