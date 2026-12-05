"""Helpers for the round-3 movement.md checks (R3_movement_*.py).

    import importlib.util, os
    _s = importlib.util.spec_from_file_location('r3m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r3_movement.py'))
    r3m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r3m)

load(name)              import a hyphenated helper module (_objects-a, ...)
oaddr(i)                address of object record i
plate(e, i)             (+0x14, +0x07, +0x28, +0x15) of a floor switch, hex strings / int
route(e, m, pts)        walk member m through waypoints (cells), waiting at each
Poll(e, log, fns)       log changes of a dict of named probes every few ms for n ticks
"""
import importlib.util, os, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
sys.path.insert(0, HERE)

OBJ = 0x44E20
CUR_LEVEL = 0x358DA


def load(name):
    s = importlib.util.spec_from_file_location(name.strip('_').replace('-', '_'), os.path.join(HERE, name + '.py'))
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


OA = load('_objects-a')


def oaddr(i):
    return OBJ + 0x30 * i


def plate(e, i):
    a = oaddr(i)
    return (hex(e.r8(a + 0x14)), hex(e.r8(a + 7)), e.r8(a + 0x28), hex(e.r8(a + 0x15)))


def pressed(e, i):
    return bool(e.r8(oaddr(i) + 0x14) & 0x10)


def route(e, m, pts, tol=0.01):
    ok = True
    for x, y in pts:
        ok = OA.walk_wait(e, m, x, y, tol=tol) and ok
    return ok


def poll(e, log, probes, n, label=''):
    """probes: {name: fn()}; logs every change for n ticks; returns rows (tick, values...)"""
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        st = tuple(f() for f in probes.values())
        if st != last:
            log(f'  {label} t{e.ticks()} ' + ' '.join(f'{k}={v}' for k, v in zip(probes, st)))
            rows.append((e.ticks(),) + st)
            last = st
        time.sleep(0.003)
    return rows
