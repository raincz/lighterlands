"""R1-logic 2: level 10 event queue under several timed gates at once (logic.md Open).

Level 10 as level 1 (Level.from_retail(10), objects live, unlike E7). Idle baseline: 34 busy entries (revert-on-release flood).
Then lever 11303 (gates 0/1: on doors 11301/11302, delay 8, revert 56, revert-on-release) and
brick 11311 (gates 2-5: toggle four walls, delay 8) get a change request in the same tick
(+0x14 bit 6, as the event 'toggle' sets it). The queue $3537E is read every game tick
(debugger break at $FA52) for 80 ticks: busy count, delayed (non-flood) entries, flood size.
Accounting to check: each fired gate adds its main event (+ its revert event), and a latched
revert-on-release gate stops adding its flood entry while latched."""
import os, struct, importlib.util, re
_s = importlib.util.spec_from_file_location('e7', os.path.join(os.path.dirname(__file__), 'E7.py'))
e7 = importlib.util.module_from_spec(_s); _s.loader.exec_module(e7)

from testmap import Level


def level():
    # E7 copies level 10's records with +0x1B = 9 (absolute level), so in E7 every level 10 object
    # was off-level and inert (no ticks, no gate inputs). from_retail clears +0x1B.
    lv = Level.from_retail(10)
    lv.start = (2, 2)
    return lv
INPUTS = [int(x) for x in os.environ.get('R1L2_INPUTS', '11303,11311').split(',')]


def summary(q):
    flood = [x for x in q if x[0] == 0 and x[2] in (2, 5) or x[0] == 0 and x[2] in (3, 4) and False]
    delayed = [x for x in q if x[0] != 0]
    return dict(busy=len(q), delayed=len(delayed), zero=len(q) - len(delayed),
                delayed_entries=sorted((d, t, a) for d, t, a, g, l in delayed))


def run(e, log):
    e.wait_ticks(30)
    base = e7.queue(e)
    log('baseline', summary(base))
    idx = {i: e.find_obj(i) for i in INPUTS}
    log('inputs', idx)
    e.dbg('f fa52')
    rows = []
    for k in range(90):
        if k == 3:
            for i, n in idx.items():
                a = e.obj_addr(n)
                e.w8(a + 0x14, e.r8(a + 0x14) | 0x40)
                e.w16(a + 0x1C, 0xFFFF)
            log('requests poked at tick', e.ticks(), {i: e.rd(e.obj_addr(n), 0x30).hex() for i, n in idx.items()})
        e.go()
        s = e.wait_break(timeout=20)
        if s is None:
            log('no break'); break
        q = e7.queue(e)
        r = dict(t=e.ticks(), **summary(q))
        rows.append(r)
        if k < 20 or k % 5 == 0:
            log(r, {i: e.rd(e.obj_addr(n), 0x30)[0x0A:0x1E].hex() for i, n in idx.items()})
    peak = max(rows, key=lambda r: r['busy'])
    log('peak', peak)
    return {'baseline_busy': len(base), 'peak': peak,
            'busy_series': [r['busy'] for r in rows], 'delayed_series': [r['delayed'] for r in rows]}
