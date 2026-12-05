"""R1 combat 2: why does a torch wear about 1 per 7 blows instead of 1 per 4 (C9)?
Same setup as C9 (lit retail torch, fuel 99/99, still harmless monster4, combat level 40).
A UAE breakpoint at $107A6 (right after the wear roll's rng_lfsr call, d0 = new RNG state) logs
d0, the torch fuel and the tick at every blow. Consecutive d0 values are linked by counting LFSR
steps between them, which shows how many other RNG draws happen per swing cycle.
Then the same with a sword (99/99) for comparison."""
import os, sys, re, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, pos

NBLOWS = 90
REG = re.compile(r'([DA][0-7]) ([0-9A-F]{8})')


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('ttorch'), 13.5, 17.5, x26=0x7F01, x1e=(99, 1), x1f=(99, 1))
    lv.add(monster(MONSTER4, 17.5, 17.5, 9999 & 0xFFFF, 0x7F02, period=0x60, box=(15, 15, 6, 6)))
    lv.add(retail_record('tsword', nth=0), 13.5, 18.5, x26=0x7F03, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def lfsr(x):
    y = (x << 1) & 0xFFFFFFFF
    if not (x >> 31) & 1:
        y ^= 0x1D872B41
    return y


def dist(a, b, lim=5000):
    x = a
    for k in range(1, lim):
        x = lfsr(x)
        if x == b:
            return k
    return None


def collect(e, log, ta, n, member):
    rows = []
    e.dbg('f 107a6')
    while len(rows) < n:
        e.go()
        s = e.wait_break(timeout=30)
        if s is None:
            log('no break'); break
        r = dict(REG.findall(s))
        if int(r['A0'], 16) != e.obj_addr(member):
            continue
        d0 = int(r['D0'], 16)
        rows.append((e.ticks(), d0, e.r8(ta + 0x1E), member))
    e.dbg('fd')
    e.go()
    return rows


def analyse(rows, log):
    out = []
    for i, (t, d0, f, _) in enumerate(rows):
        nxt = rows[i + 1][2] if i + 1 < len(rows) else None
        k = dist(rows[i - 1][1], d0) if i else None
        out.append({'t': t, 'd0': f'{d0:08x}', 'low2': (d0 & 0xFFFF) & 3, 'fuel': f, 'fuel_next': nxt, 'steps_since_prev': k})
    wear_rolls = sum(1 for o in out if o['low2'] == 0)
    drops = sum(1 for o in out if o['fuel_next'] is not None and o['fuel_next'] < o['fuel'])
    steps = [o['steps_since_prev'] for o in out if o['steps_since_prev']]
    hist = {}
    for s in steps:
        hist[s] = hist.get(s, 0) + 1
    log('blows', len(out), 'rolls with low2==0', wear_rolls, 'fuel drops (wear+burn)', drops, 'step hist', sorted(hist.items()))
    return {'blows': len(out), 'wear_rolls': wear_rolls, 'drops': drops, 'steps_hist': sorted(hist.items()),
            'first': out[:12]}


def run(e, log):
    ti, mi, si = e.find_obj(0x7F01), e.find_obj(0x7F02), e.find_obj(0x7F03)
    ok = take(e, 0, ti, log)
    ok2 = take(e, 1, si, log)
    e.w8(e.obj_addr(0) + 0x24, 40)
    e.w8(e.obj_addr(1) + 0x24, 40)
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 500)
    ta = e.obj_addr(ti)
    mx, my = pos(e, mi)
    e.command(6, 0, mx, my, mi)
    e.wait_ticks(40)
    rows = collect(e, log, ta, NBLOWS, 0)
    for r in rows[:20]:
        log(r)
    res = {'took': ok, 'torch': analyse(rows, log)}
    # sword: member 0 walks off, member 1 attacks
    e.issue(lambda: e.walk(0, 10.5, 12.5), 0)
    e.wait_ticks(60)
    sa = e.obj_addr(si)
    mx, my = pos(e, mi)
    e.command(6, 1, mx, my, mi)
    e.wait_ticks(60)
    rows2 = collect(e, log, sa, NBLOWS, 1)
    res['sword'] = analyse(rows2, log)
    res['sword']['took'] = ok2
    return res
