"""R1-monsters 2: how often does the light rule let a light-bound monster into the dark?
M1's setup (dungeon palette, floor torch at (16.5,17.5), Anubis f07=$24 wanting light, harmless,
party in the dark in plain sight at (28,17)), in real time so every chase entry is seen.
Each time the Anubis stands in a dark cell (an escape) it is put back at (17.5,17.5) in the light,
state 3 / +0x28 1 / scan 1, and the count starts again. A refusal = chase (5) -> look (3) while
standing in a lit cell. Also logs the RNG low byte $35379 seen at each chase -> look edge."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
from _monsters import monster, snap, fmt, show, light_at

WARP = False
ID = 0x7F01
TICKS = int(os.environ.get('R1_T', 4500))


def level():
    lv = Level()
    lv.llist[36:40] = b'\0\0\0\0'
    lv.room(8, 10, 34, 24)
    lv.start = (28, 17)
    lv.add(retail_record('ttorch'), 16.5, 17.5, x26=0x7F05)
    lv.add(monster('tanubis', 17.5, 17.5, ID, hp=200, f07=0x24, state=3, c28=1, scan=1))
    return lv


def run(e, log):
    delay = int(os.environ.get('R1_DELAY', 0))      # vary the RNG history between runs
    if delay:
        e.wait_ticks(delay)
    seed = os.environ.get('R1_SEED')                # or a different LFSR state ($35376)
    if seed:
        e.w32(0x35376, int(seed, 16))
    show(e, [ID])
    i = e.find_obj(ID)
    a = e.obj_addr(i)
    t0 = e.ticks()
    runs = []          # refusals before each escape
    cur = 0
    chase_entries = 0
    last = None
    escapes = []
    edge_cells = {}
    while e.ticks() - t0 < TICKS:
        d = snap(e, i)
        c = (d['x'] >> 8, d['y'] >> 8)
        L = light_at(e, *c)
        st = d['state']
        if last is not None:
            if st == 5 and last[0] != 5:
                chase_entries += 1
            if last[0] == 5 and st == 3 and L != 0:
                cur += 1
                edge_cells[str(c)] = edge_cells.get(str(c), 0) + 1
        if L == 0:
            t = e.ticks()
            log(f't{t} ESCAPE after {cur} refusals at {c} {fmt(d)}')
            runs.append(cur); escapes.append(t); cur = 0
            # put it back in the light
            e.w16(a + 2, cell(17.5)); e.w16(a + 4, cell(17.5))
            e.w8(a + 0x29, 3); e.w8(a + 0x28, 1); e.w8(a + 0x2A, 1); e.w8(a + 7, 0x24)
            last = None
            time.sleep(0.05)
            continue
        if last is None or (st, c) != last:
            last = (st, c)
        time.sleep(0.004)
    log('refusal runs', runs, 'open run', cur)
    return dict(runs=runs, open_run=cur, escapes=escapes, chase_entries=chase_entries, edge_cells=edge_cells,
                ticks=e.ticks() - t0)
