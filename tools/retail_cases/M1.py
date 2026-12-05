"""M1 (Amiga re-check): a light-sensitive monster (+0x07 bits 5 and 2: wants light) keeps to lit
cells. Level 1 is made a dungeon (llist palette index 0, so light_reset leaves every cell dark);
a lit wall torch (retail ttorch record, intensity $24) lies on the floor at (16.5,17.5), lighting a
disc of about 2-3 cells. An Anubis (ranged off, harmless) starts at (17.5,17.5) in the light; the
party waits in the dark at (28,17), in plain sight. Expect: chase steps into dark cells are refused
except when the RNG low byte happens to be 0 mod 8 (about 1 in 8 attempts, chase/pursue only);
once in a dark cell it walks freely."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster, Watch, party, fmt, show, snap, light_at

IDS = {0x7F01: 'tanubis light-bound'}


def level():
    lv = Level()
    lv.llist[36:40] = b'\0\0\0\0'          # palette index 0 (dungeon): no daylight
    lv.room(8, 10, 34, 24)
    lv.start = (28, 17)
    lv.add(retail_record('ttorch'), 16.5, 17.5, x26=0x7F05)
    lv.add(monster('tanubis', 17.5, 17.5, 0x7F01, hp=200, f07=0x24, state=3, c28=1, scan=1))
    return lv


def run(e, log):
    for y in range(13, 23):
        log(f'light row {y}: ' + ''.join('.12#'[light_at(e, x, y)] for x in range(8, 35)))
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    i = e.find_obj(0x7F01)
    t0 = e.ticks()
    cells = {}
    first_dark = None
    while e.ticks() - t0 < 3000:
        w.poll()
        d = snap(e, i)
        if d['type'] == -1:
            break
        c = (d['x'] >> 8, d['y'] >> 8)
        L = light_at(e, *c)
        cells[c] = L
        if L == 0 and first_dark is None:
            first_dark = (e.ticks(), c, fmt(d)); log('FIRST DARK CELL', first_dark); e.shot('first-dark.png')
        time.sleep(0.01)
    e.shot('end.png')
    for y in range(13, 23):
        log(f'light row {y}: ' + ''.join('.12#'[light_at(e, x, y)] for x in range(8, 35)))
    h = w.hist[0x7F01]
    chases = sum(1 for k in range(1, len(h)) if h[k][1] and h[k - 1][1] and h[k][1]['state'] == 5 and h[k - 1][1]['state'] != 5)
    return dict(first_dark=first_dark, cells_visited={f'{k}': v for k, v in sorted(cells.items())},
                chase_entries=chases, final=fmt(h[-1][1]), party=party(e))
