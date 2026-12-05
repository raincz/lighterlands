"""R2-1: the file 05 transit death. The party is sent by a real transit (sw_amiga_emu.goto) to
(48.5, 12.5) on level index 4 (file 05), as R1_shadoworlds_2 did, and stands idle with no HP held
(warp on). Every party HP change is logged with the objects within 3 cells (type, id, distance,
AI state, script); every 250 ticks the monsters within 12 cells of the party are listed with their
state and target. 8000 ticks or the wipe."""
from _r2_shadoworlds_mechanics import hp, monsters
from _r1_shadoworlds_mechanics import hp_watch


def run(e, log):
    e.goto(4, 48.5, 12.5, log=log)
    log('HP', [hp(e, m) for m in range(4)])
    snap = []

    def tick(t):
        if t // 250 > len(snap):
            x, y = e.pos(0)
            ms = [m for m in monsters(e) if abs(m['x'] - x) + abs(m['y'] - y) < 12]
            snap.append(t)
            log(f'  t+{t} party {[tuple(round(v, 2) for v in e.pos(k)) for k in range(4)]} hp '
                f'{[hp(e, k) for k in range(4)]} near {[(m["t"], m["id"], m["x"], m["y"], m["st"], m["tg"], m["hp"]) for m in ms]}')
            if len(snap) % 4 == 1:
                e.shot(f'c1-{len(snap)}.png')

    ev = hp_watch(e, log, 8000, keep=None, rad=3.0, on_tick=tick, maxlog=300)
    return dict(events=len(ev), first=ev[:5], final_hp=[hp(e, m) for m in range(4)],
                attackers=sorted({(n[0], n[1]) for v in ev for n in v['near']}))
