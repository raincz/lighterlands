"""R1-1: what hurts the party in the file 05 corridor (x 27, y 16-22, north of the pod room).
Setup: the party is moved from level 11 to level index 4 (file 05) at (27.5, 19.5) by a retargeted
teleporter (sw_amiga_emu.goto), exactly as the W4b run that ended in "YOU HAVE FAILED". The party
stands still. Every party HP change is logged with the objects within 3 cells of the hurt member
(type, id, distance, AI state +0x29, script +0x1C); the monsters near the party every 100 ticks.
No HP is held: the run ends at the wipe or after N_TICKS (3000) ticks."""
import struct
from _r1_shadoworlds_mechanics import hp, near, hp_watch, MONS

N_TICKS = 3000


def run(e, log):
    e.goto(4, 27.5, 19.5, log=log, settle=False)
    e.wait_until(lambda: e.find_obj(11101) is not None, timeout=60, poll=0.05)
    T0 = e.ticks()
    log(f't{T0} party HP', [hp(e, m) for m in range(4)], 'level', e.level())
    for n in near(e, 27.5, 19.5, 12, MONS):
        log('  start mon', {k: v for k, v in n.items() if k != 'raw'})
    shots = []

    def tick(t):
        if t // 100 > len(shots):
            nb = near(e, 27.5, 19.5, 8, MONS)
            shots.append([(n['t'], n['id'], n['x'], n['y'], n['st']) for n in nb])
            log(f'  t+{t} monsters within 8:', shots[-1], 'hp', [hp(e, m) for m in range(4)])
            if len(shots) % 5 == 1:
                e.shot(f'corr-{len(shots)}.png')

    ev = hp_watch(e, log, N_TICKS, keep=None, rad=3.0, on_tick=tick, maxlog=150)
    e.shot('corr-end.png')
    who = {}
    for x in ev:
        if x['hp'][1] < x['hp'][0]:
            k = tuple(sorted({(n[0], n[1]) for n in x['near'] if n[2] < 1.6}))
            who[str(k)] = who.get(str(k), 0) + x['hp'][0] - x['hp'][1]
    return dict(events=len(ev), damage_by_nearby=who, final_hp=[hp(e, m) for m in range(4)],
                ticks=e.ticks() - T0)
