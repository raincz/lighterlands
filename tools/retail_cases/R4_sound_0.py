"""R4-sound 0 (Shadoworlds Amiga, exploration): which chip RAM stays zero across transits 11 -> 0 -> 11,
so the api_ee hook stub of _r4_sound can live there."""
import _r3_sound as r3


def run(e, log):
    runs = {}
    runs['a11'] = r3.free_runs(e, 0x1000, 0x80000, 0x800)
    L = e.leader(); p = e.pos(L)
    start = (int(p[0]) + 0.5, int(p[1]) + 0.5)
    e.goto(0, 42.5, 20.5, log=log); e.wait_ticks(30)
    runs['b0'] = r3.free_runs(e, 0x1000, 0x80000, 0x800)
    e.goto(11, *start, log=log); e.wait_ticks(30)
    runs['c11'] = r3.free_runs(e, 0x1000, 0x80000, 0x800)
    for k, v in runs.items():
        log(k, [(hex(a), hex(n)) for a, n in v])
    # intersection
    def cover(v):
        s = set()
        for a, n in v:
            s.update(range(a >> 8, (a + n) >> 8))
        return s
    inter = sorted(cover(runs['a11']) & cover(runs['b0']) & cover(runs['c11']))
    out = []
    for p in inter:
        if out and out[-1][1] == p - 1:
            out[-1][1] = p
        else:
            out.append([p, p])
    res = [(hex(a << 8), hex((b + 1 - a) << 8)) for a, b in out if b - a >= 8]
    log('common', res)
    return dict(common=res)
