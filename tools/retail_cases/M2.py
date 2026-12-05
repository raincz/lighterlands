"""M2: big monsters (box 0x80: monster1, monster4) can't follow into a one-cell corridor.
Room x 8..20, y 10..24; a one-cell corridor y=17 from x 21 to 30 leads east out of it.
The party stands in the corridor at (26,17); three monsters chase member 0 from the room:
monster4 and monster1 (0x80) and, as a control, monster7 (0x40)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, Watch, party, snap, fmt, show

IDS = {0x7F01: 'monster4', 0x7F02: 'monster1', 0x7F03: 'monster7'}


def level():
    lv = Level()
    lv.room(8, 10, 20, 24)
    lv.wall_w(21, 17, on=False)              # opening into the corridor
    for x in range(21, 31):
        lv.wall_n(x, 17); lv.wall_n(x, 18)
    lv.wall_w(31, 17)
    lv.start = (26, 17)
    lv.add(monster('monster4', 15.5, 17.5, 0x7F01, hp=200))
    lv.add(monster('monster1', 12.5, 13.5, 0x7F02, hp=200))
    lv.add(monster('monster7', 12.5, 21.5, 0x7F03, hp=200))
    return lv


def run(e, log):
    log('party', party(e))
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    w.run(1200)
    e.shot('corridor.png')
    res = {}
    for id_, name in IDS.items():
        xs = [d['x'] / 256 for _, d in w.hist[id_] if d]
        last = w.hist[id_][-1][1]
        states = sorted({d['state'] for _, d in w.hist[id_] if d})
        res[name] = dict(max_x=max(xs), final=fmt(last), states=states)
    res['party'] = party(e)
    return res
