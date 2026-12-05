"""W9b: day and night seen from inside the jungle of level index 4 (file 05): the party stands among
the trees at (16.5, 4.5) (sw_amiga_emu.goto) through a day (phase 1) and a night (phase 3);
screenshots in each phase; same on level index 7 (file 08) at (61.5, 5.5) for comparison.
Setup poke: party HP held >= 150."""
import time

DAY_PHASE = 0x3ED20


def until_phase(e, ph, log, tag, settle=60):
    def keep():
        for k in range(4):
            if 0 < e.r16(e.obj_addr(k) + 0x20) < 150:
                e.w16(e.obj_addr(k) + 0x20, 250)
        return e.r16(DAY_PHASE) == ph
    e.wait_until(keep, timeout=600, poll=0.05)
    T = e.ticks()
    e.wait_until(lambda: (keep() or True) and e.ticks() - T > settle, timeout=600, poll=0.05)
    e.shot(f'{tag}-phase{ph}.png')
    log(f'[{tag}] phase {ph} at t{e.ticks()}')


def run(e, log):
    e.goto(4, 16.5, 4.5, log=log)
    for ph in (1, 3, 1):
        until_phase(e, ph, log, 'L4')
    e.goto(7, 61.5, 5.5, log=log)
    for ph in (1, 3):
        until_phase(e, ph, log, 'L7')
    return {}
