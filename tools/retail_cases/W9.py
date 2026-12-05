"""W9: day and night. Stay on level index 4 (file 05, jungle) and index 7 (file 08) for a full
cycle (30+1625+30+1625 ticks) each, logging day_phase $3ED20, its countdown $3ED26, the level's
palette word $3D124 (llist +0x24), a histogram of the light map
(low 2 bits per cell) and screenshots at each phase change; then index 3 (hub) as a
control. Party moved by sw_amiga_emu.goto (real transits). Setup poke: party HP held >= 150."""
import time, struct

DAY_PHASE, COUNTDOWN, PALWORD = 0x3ED20, 0x3ED26, 0x3D124


def light_hist(e):
    """histogram of the light map's low 2 bits per cell (buffer at [$3E42C], $3E438 bytes)"""
    buf = e.rd(e.r32(0x3E42C), e.r16(0x3E438))
    h = [0, 0, 0, 0]
    for b in buf:
        h[b & 3] += 1
    return h


def stay(e, log, tag, n):
    T = e.ticks()
    last, phases = None, []
    e.shot(f'{tag}-start.png')
    while e.ticks() - T < n:
        for k in range(4):                      # setup: keep the party alive (monsters)
            if 0 < e.r16(e.obj_addr(k) + 0x20) < 150:
                e.w16(e.obj_addr(k) + 0x20, 250)
        v = (e.r16(DAY_PHASE),)
        if v != last:
            time.sleep(0.3)
            h = light_hist(e)
            log(f'[{tag}] t+{e.ticks() - T} phase {v[0]} countdown {e.r16(COUNTDOWN)} palword {e.r16(PALWORD):04x} light hist (0,1,2,3) {h}')
            phases.append((e.ticks() - T, v[0], h))
            if last is not None:
                e.shot(f'{tag}-p{v[0]}-t{e.ticks() - T}.png')
            last = v
        time.sleep(0.05)
    e.shot(f'{tag}-end.png')
    return phases


def run(e, log):
    res = {}
    e.goto(4, 27.5, 5.75, log=log)
    res['L4 file05'] = stay(e, log, 'L4', 3500)
    e.goto(7, 61.5, 5.5, log=log)
    res['L7 file08'] = stay(e, log, 'L7', 3500)
    e.goto(3, 61.5, 19.5, log=log)
    res['L3 file04'] = stay(e, log, 'L3', 1800)
    return res
