"""The final room (level 13, x 41-47, y 27-33) across the day clock: does the room 'light up'
because dawn comes (level 13 is outdoor, palette index 1), not because of any special light?
Retail level 13 as level 1, monsters hidden, the party inside the room without light. The
room's light grid (map flags bits 0-1) and a screenshot are taken by day, at night, then the
night is cut short (countdown poked to 20) and the run goes on through dawn into day, logging
every change of phase and of the room's light counts, with a screenshot at each change."""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from FINALROOM import level, grid, counts, put_party  # noqa: E402,F401  (level() is the case's)
from testmap import TYPE  # noqa: E402


def phase(e):
    return e.r16(0x358C8), e.r16(0x358CE)


def run(e, log):
    mons = {TYPE[n] for n in ('monster1', 'monster4', 'tlyncher')}
    for i in range(4, e.nobj()):
        t = e.s16(e.obj_addr(i))
        if t in mons:
            e.w16(e.obj_addr(i), ~t)
    res = {}
    put_party(e, 43.25, 30.25)
    log(f'day {phase(e)}, inside, no light {counts(e)}\n{grid(e)}')
    e.shot('day-inside.png')
    res['day_inside'] = counts(e)
    # night, with 20 ticks left of it
    e.w16(0x358C8, 3); e.w16(0x358CE, 20); e.w16(0x33070, 1); e.wait_ticks(3)
    log(f'night {phase(e)}, inside, no light {counts(e)}\n{grid(e)}')
    e.shot('night-inside.png')
    res['night_inside'] = counts(e)
    seen = []
    last = (phase(e)[0], counts(e))
    t0 = e.ticks()
    while e.ticks() - t0 < 140:
        e.wait_ticks(1)
        now = (phase(e)[0], counts(e))
        if now != last:
            p, cd = phase(e)
            log(f'tick +{e.ticks() - t0}: phase {p} countdown {cd}, room {now[1]}\n{grid(e)}')
            e.shot(f'phase{p}-{e.ticks() - t0}.png')
            seen.append([e.ticks() - t0, p, now[1]])
            last = now
    res['changes'] = seen
    return res
