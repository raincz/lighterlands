"""M5: breaking line of sight around a corner. A north-south corridor x 20..22, y 3..30, a side room
east of it at y 10..12 (x 23..35) and, south of the side room, a pocket x 26..28, y 13..18 open to
the north. The party starts at the top of the corridor (21,11); monster7 chases it from (21.5,28.5).
When the monster is about 8 cells away the party walks east into the side room, then south into the
pocket, out of sight. Expect: state 6 (pursue) straight on in the direction set when sight was lost,
past the side-room opening, until blocked; then look (3)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, Watch, party, fmt, show, walk

IDS = {0x7F01: 'monster7'}


def level():
    lv = Level()
    lv.room(20, 3, 22, 30)
    lv.room(23, 10, 35, 12)
    for y in range(10, 13):
        lv.wall_w(23, y, on=False)
    lv.room(26, 13, 28, 18)
    for x in range(26, 29):
        lv.wall_n(x, 13, on=False)
    lv.start = (21, 11)
    lv.add(monster('monster7', 21.5, 28.5, 0x7F01, hp=200, face=0))
    return lv


def run(e, log):
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    i = e.find_obj(0x7F01)
    w.run(2000, until=lambda: e.r16(e.obj_addr(i) + 4) < 19 * 256)
    log('party', party(e))
    for m in range(4):
        walk(e, m, 27.25 + (m & 1) * 0.5, 11.25 + (m >> 1) * 0.5)
    w.run(2000, until=lambda: all(abs(p['x'] - 27.5) < 0.6 and abs(p['y'] - 11.5) < 0.6 for p in party(e)))
    log('party', party(e))
    for m in range(4):
        walk(e, m, 27.25 + (m & 1) * 0.5, 16.25 + (m >> 1) * 0.5)
    w.run(900)
    log('party', party(e))
    e.shot('end.png')
    h = w.hist[0x7F01]
    trans, prev = [], None
    for t, d in h:
        if d and (d['state'], d['face']) != prev:
            trans.append((t, d['state'], d['face'], round(d['x'] / 256, 3), round(d['y'] / 256, 3)))
            prev = (d['state'], d['face'])
    return dict(transitions=trans[:60], min_y=min(d['y'] for _, d in h if d) / 256, final=fmt(h[-1][1]))
