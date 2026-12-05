"""R2_shadoworlds_2: retail cut walls near the south-east corner of the level index 4 (file 05) room
whose east wall is column 50 and south wall row 17 (shadoworlds.md, Cut walls; R1_shadoworlds_2).
R1's screenshot at (48.25, 12.25) was taken while the game ticks had stalled right after the
transit, so it is retaken here once the ticks run, and then at more spots walking south and west.
Each spot logs the tick counter before and after, so a frozen frame is visible in the log."""
import time

SPOTS = [(48.5, 12.5), (48.5, 15.5), (46.5, 16.5), (44.5, 14.5), (48.5, 9.5)]


def _ticking(e, n=6, timeout=40):
    t0 = e.ticks()
    return e.wait_until(lambda: e.ticks() - t0 >= n, timeout=timeout)


def run(e, log):
    res = {}
    e.set_warp(False)
    for k, (x, y) in enumerate(SPOTS):
        if k == 0:
            ok = e.goto(4, x, y, log=log)
        else:
            L = e.leader()
            e.walk(x, y, L)
            ok = e.wait_until(lambda: abs(e.pos(L)[0] - x) < 0.6 and abs(e.pos(L)[1] - y) < 0.6,
                              timeout=90)
        tk0 = e.ticks()
        run_ok = _ticking(e, 12)
        time.sleep(3)
        tk1 = e.ticks()
        e.shot(f'cut-{k}.png')
        res[k] = dict(spot=(x, y), arrived=ok, ticking=run_ok, ticks=(tk0, tk1), level=e.level(),
                      pos=[tuple(round(v, 2) for v in e.pos(m)) for m in range(4)])
        log(k, res[k])
    return res
