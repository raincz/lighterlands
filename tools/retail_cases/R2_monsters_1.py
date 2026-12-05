"""R2-monsters 1: how quickly does a free-roaming rat engage a party, and how (scan or walk bump)?
The retail free-roaming rat record $2F1F (period 1, whole-level box, +0x25 = 0: scan every 40 look
ticks, aggression 0; sight $10 = 15 cells; +0x07 = 0) in one long room x 8..52, y 10..24. The party
stands still in cell (12,17).
Each trial: the rat is hidden, put d cells east of the party cell, (12 + d + 0.5, 17.5), in its
retail initial AI state (state 0, +0x28 1, +0x2A 1, facing 0, script $0100), then shown. That is
what a party entering its level meets. Logged per trial: ticks to the first chase (state 5) and the
state it came from (3 = look, i.e. a scan; 0 = walk, i.e. a bump), ticks to melee (state 7) and to
the first bite (script 2). Party FORCE/HP are restored between trials.
Distances and repeats: R2_D (comma list, default 1,3,6,10,14,20,30), R2_REP (default 6), interleaved."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
from _monsters import snap, fmt
from _r2_monsters import place, hide, unhide, party_refresh

RAT = 0x7F02
DS = [int(v) for v in os.environ.get('R2_D', '1,3,6,10,14,20,30').split(',')]
REP = int(os.environ.get('R2_REP', 6))
LIMIT = int(os.environ.get('R2_LIMIT', 3000))


def level():
    lv = Level()
    lv.room(8, 10, 52, 24)
    lv.start = (12, 17)
    r = retail_record(id=0x2f1f)
    lv.add(r, 13.5, 17.5, x26=RAT, x16=(0xFFFF, 2), visible=False)
    return lv


def run(e, log):
    i = e.find_obj(RAT)
    hp0 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    log('party', [(e.pos(m), hp0[m]) for m in range(4)])
    log('rat', fmt(snap(e, i)))
    order = [d for _ in range(REP) for d in DS]
    trials = []
    for k, d in enumerate(order):
        hide(e, i)
        party_refresh(e, hp0, 70)
        place(e, i, x=cell(12 + d + 0.5), y=cell(17.5), state=0, c28=1, scan=1, face=0, script=0x0100,
              tgt=0, cool=0, hp=30, f07=0)
        unhide(e, i)
        t0 = e.ticks()
        prev = None
        tr = dict(d=d, t0=t0, chase=None, via=None, melee=None, bite=None, looks=0, walks=0, path=[])
        last_cell = None
        while e.ticks() - t0 < LIMIT:
            dd = snap(e, i)
            t = e.ticks() - t0
            s = dd['state']
            c = (dd['x'] >> 8, dd['y'] >> 8)
            if c != last_cell:
                tr['path'].append((t, c)); last_cell = c
            if prev is not None and s != prev:
                if s == 3:
                    tr['looks'] += 1
                if s == 0:
                    tr['walks'] += 1
                if s == 5 and tr['chase'] is None:
                    tr['chase'] = t; tr['via'] = prev
                    tr['chase_pos'] = (round(dd['x'] / 256, 2), round(dd['y'] / 256, 2))
                if s == 7 and tr['melee'] is None:
                    tr['melee'] = t
            if s == 7 and dd['script'] == 2 and tr['bite'] is None:
                tr['bite'] = t
                break
            prev = s
            time.sleep(0.002)
        tr['path'] = tr['path'][:12]
        log(f"trial {k} d={d}: chase t+{tr['chase']} via {tr['via']} at {tr.get('chase_pos')} melee t+{tr['melee']} "
            f"bite t+{tr['bite']} looks {tr['looks']} walks {tr['walks']}")
        trials.append(tr)
        e.wait_ticks(random.Random(k).randrange(0, 12))
    hide(e, i)
    summ = {}
    for d in DS:
        ts = [t for t in trials if t['d'] == d]
        summ[d] = dict(bite=[t['bite'] for t in ts], chase=[t['chase'] for t in ts], via=[t['via'] for t in ts])
        log(f'd={d}: bites {summ[d]["bite"]} chase {summ[d]["chase"]} via {summ[d]["via"]}')
    return dict(summary=summ, trials=[{k: v for k, v in t.items() if k != 'path'} for t in trials])
