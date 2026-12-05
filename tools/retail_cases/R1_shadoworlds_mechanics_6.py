"""R1-6: do the free-roaming monster6 (HP 30, attack 0) hurt the party when they reach it?
Setup: the party is moved to file 05 at (27.5, 5.75) (where W2 saw the roamers converge) by a
retargeted teleporter (sw_amiga_emu.goto) and stands still for 2500 ticks. Every party HP change
is logged with the objects within 3 cells of the member (type, id, distance, AI state, script);
HP below 12 is restored to 250 (logged). Every 100 ticks: monsters within 6 cells."""
from _r1_shadoworlds_mechanics import hp, near, hp_watch, MONS


def run(e, log):
    e.goto(4, 27.5, 5.75, log=log, settle=False)
    e.wait_until(lambda: e.find_obj(10914) is not None, timeout=60, poll=0.05)
    log('party HP', [hp(e, m) for m in range(4)], 'armour', [e.r8(e.obj_addr(m) + 0x22) for m in range(4)])
    seen = []

    def tick(t):
        if t // 100 > len(seen):
            x, y = e.pos(e.leader())
            nb = near(e, x, y, 6, MONS)
            seen.append([(n['t'], n['id'], n['d'], n['st'], n['sc']) for n in nb])
            log(f'  t+{t} within 6:', seen[-1])
            if nb and len(seen) % 4 == 0:
                e.shot(f'm6-{len(seen)}.png')

    ev = hp_watch(e, log, 2500, keep=12, rad=3.0, on_tick=tick, maxlog=200)
    by = {}
    for x in ev:
        if x['hp'][1] < x['hp'][0]:
            adj = [n for n in x['near'] if n[2] < 1.6]
            k = ','.join(sorted({f'{n[0]}:{n[1]}' for n in adj})) or 'none'
            by.setdefault(k, []).append(x['hp'][0] - x['hp'][1])
    return dict(drops=sum(len(v) for v in by.values()), by_neighbour=by)
