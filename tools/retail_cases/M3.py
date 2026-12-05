"""M3: a chasing monster that bumps into a column, a table or another monster gives up (state 3,
look) and only re-acquires the party at a later scan. Room x 8..40, y 10..26; the party at
(12,17). Three monster7 chase member 0 from the east along rows 12.5, 17.5 and 22.5; in their way:
a column at x 20.5, a stationary monster (monster7 boxed into one cell) at 20.5, and a table at 20.5."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, rec, cell
from _monsters import monster, Watch, party, fmt, show

IDS = {0x7F01: 'vs column', 0x7F02: 'vs monster', 0x7F03: 'vs table', 0x7F04: 'blocker monster'}


def level():
    lv = Level()
    lv.room(8, 10, 40, 26)
    lv.start = (12, 17)
    lv.add(monster('monster7', 28.5, 12.5, 0x7F01, hp=200))
    lv.add(monster('monster7', 28.5, 17.5, 0x7F02, hp=200))
    lv.add(monster('monster7', 28.5, 22.5, 0x7F03, hp=200))
    # the blocker: box = its own cell, idle
    lv.add(monster('monster7', 20.5, 17.5, 0x7F04, hp=200, terr=(20, 17, 1, 1), state=3, c28=200, scan=200))
    lv.add(retail_record('tcolumn'), 20.5, 12.5, x26=0x7F05)
    lv.add(retail_record('ttable'), 20.5, 22.5, x26=0x7F06)
    return lv


def run(e, log):
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    w.run(1500)
    e.shot('end.png')
    out = {}
    for id_, name in IDS.items():
        h = w.hist[id_]
        trans = []
        prev = None
        for t, d in h:
            if d and d['state'] != prev:
                trans.append((t, d['state'], round(d['x'] / 256, 3), round(d['y'] / 256, 3)))
                prev = d['state']
        out[name] = dict(transitions=trans[:40], final=fmt(h[-1][1]))
    return out
