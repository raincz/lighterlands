"""R3-monsters 1: do the level-2 light-bound rats with partly lit boxes ($2F22, $2F23) all end up
held in the lit part of their box, and how long does that take?
Retail level 2 installed as level 1 (testmap.Level.from_retail), party at the level-2 arrival cell
(2,3), outside both boxes (so no scan succeeds and the rats only wander). With R3_HIDE=1 (default)
every other monster is hidden at the start (type ~t), so nothing reaches the idle party in a long
run; the two rats keep their retail records and initial state. R3_SEED pokes another LFSR state
($35376) for another RNG stream.
Polled about every 10 game ticks: each rat's cell, its light bits, +0x07 bit 6 and state. Logged:
every change of lit/dark, the first tick in a lit cell, every lit -> dark move (expected never
while wandering), and at the end the cell histogram of the lit phase."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import snap, fmt, light_at, LIGHT_DIRTY

TICKS = int(os.environ.get('R3_T', 30000))
HIDE = int(os.environ.get('R3_HIDE', 1))
RATS = (0x2F22, 0x2F23)
MONSTERS = set(range(31, 38)) | set(range(56, 62))


def level():
    lv = Level.from_retail(2)
    lv.start = (2, 3)
    return lv


def run(e, log):
    seed = os.environ.get('R3_SEED')
    if seed:
        e.w32(0x35376, int(seed, 16))
    hidden = []
    for i in range(4, e.nobj()):
        a = e.obj_addr(i)
        t = e.s16(a)
        tt = ~t if t < 0 else t
        rid = e.r16(a + 0x26)
        if tt in MONSTERS and rid not in RATS and t >= 0 and HIDE:
            e.w16(a, ~t & 0xFFFF)
            hidden.append(rid)
    e.w16(LIGHT_DIRTY, 1)
    log(f'hid {len(hidden)} monsters; seed {seed}')
    idx = {r: e.find_obj(r) for r in RATS}
    info = {}
    for r, i in idx.items():
        rr = e.obj(i)
        info[r] = dict(box=(rr[0x1E], rr[0x1F], rr[0x12], rr[0x13]))
        log(f'rat {r:04x} idx {i} box {info[r]["box"]}: {fmt(snap(e, i))}')
    e.wait_ticks(3)
    t0 = e.ticks()
    st = {r: dict(first_lit=None, lit_to_dark=[], dark_to_lit=[], last=None, cells={}, states={},
                  chase=0) for r in RATS}
    while True:
        t = e.ticks() - t0
        for r, i in idx.items():
            d = snap(e, i)
            cx, cy = d['x'] >> 8, d['y'] >> 8
            L = light_at(e, cx, cy)
            s = st[r]
            lit = L != 0
            if s['last'] is not None and lit != s['last']:
                (s['dark_to_lit'] if lit else s['lit_to_dark']).append(t)
                log(f't+{t} rat {r:04x} {"dark->lit" if lit else "LIT->DARK"} cell ({cx},{cy}) L{L} {fmt(d)}')
            if lit and s['first_lit'] is None:
                s['first_lit'] = t
                log(f't+{t} rat {r:04x} first lit cell ({cx},{cy}) L{L}')
            s['last'] = lit
            if lit:
                s['cells'][f'{cx},{cy}'] = s['cells'].get(f'{cx},{cy}', 0) + 1
            s['states'][d['state']] = s['states'].get(d['state'], 0) + 1
            if d['state'] in (5, 6, 7, 8):
                s['chase'] += 1
        if t >= TICKS:
            break
        if all(st[r]['first_lit'] is not None for r in RATS) and t > max(st[r]['first_lit'] for r in RATS) + 4000 \
                and os.environ.get('R3_EARLY', '1') == '1':
            break
        e.wait_ticks(10)
    out = {}
    for r, i in idx.items():
        d = snap(e, i)
        s = st[r]
        out[f'{r:04x}'] = dict(box=info[r]['box'], first_lit=s['first_lit'], lit_to_dark=s['lit_to_dark'],
                               dark_to_lit=s['dark_to_lit'], lit_cells_visited=s['cells'],
                               states=s['states'], chase_polls=s['chase'], end=fmt(d),
                               end_light=light_at(e, d['x'] >> 8, d['y'] >> 8))
        log(f'end t+{e.ticks() - t0} rat {r:04x} {fmt(d)}')
    out['ticks'] = e.ticks() - t0
    return out
