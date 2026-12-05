"""M4: a monster never leaves its territory box, even while chasing, and drops a target that
leaves the box. Room x 8..40, y 10..24. monster7 (ranged off, harmless) has the box
x 22..29, y 13..21 (corner (22,13), size 8x9) and chases member 0; the party starts inside the box
at (24,17), then walks west out of it to (12.5,17.5) and waits."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, Watch, party, fmt, show, walk, Shots
import time

IDS = {0x7F01: 'monster7 box x22-29', 0x7F02: 'tanubis box x34-39'}


def level():
    lv = Level()
    lv.room(8, 10, 40, 24)
    lv.start = (24, 17)
    lv.add(monster('monster7', 28.5, 17.5, 0x7F01, hp=200, terr=(22, 13, 8, 9), state=3, c28=1, scan=1))
    # a ranged Anubis boxed x 34..39, y 12..22, the party in sight but outside its box
    lv.add(monster('tanubis', 37.5, 17.5, 0x7F02, hp=200, terr=(34, 12, 6, 11), state=3, c28=1, scan=1,
                   f07=0x80))
    return lv


def run(e, log):
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    w.run(60)
    for m in range(4):
        walk(e, m, 12.5 + (m & 1) * 0.5, 17.25 + (m >> 1) * 0.5)
    sh = Shots(e, log)
    t0 = e.ticks()
    while e.ticks() - t0 < 1500:
        w.poll(); sh.poll(); time.sleep(0.01)
    shots_outside = len(sh.all)
    log('party', party(e))
    e.shot('end-box.png')
    # phase 2: the party walks into the Anubis box (x 34..39) and stays there
    for m in range(4):
        walk(e, m, 35.5 + (m & 1) * 0.5, 17.25 + (m >> 1) * 0.5)
    t0 = e.ticks()
    while e.ticks() - t0 < 600:
        w.poll(); sh.poll(); time.sleep(0.01)
    log('party', party(e))
    e.shot('end-anubis.png')
    ha = w.hist[0x7F02]
    h = w.hist[0x7F01]
    xs = [d['x'] / 256 for _, d in h if d]
    return dict(min_x=min(xs), max_x=max(xs), box_x='22.0..30.0 (exclusive)',
                states=sorted({d['state'] for _, d in h if d}), final=fmt(h[-1][1]),
                party=party(e), anubis_states=sorted({d['state'] for _, d in ha if d}),
                anubis_xrange=(min(d['x'] for _, d in ha if d) / 256, max(d['x'] for _, d in ha if d) / 256),
                shots_party_outside=shots_outside, shots_after_entering=len(sh.all) - shots_outside)
