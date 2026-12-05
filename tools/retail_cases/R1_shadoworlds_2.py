"""R1_shadoworlds_2: what retail draws at the east edge of level index 4 (file 05, 51 x 64: column 50
is the map's edge column, the row padding x 51-63 holds floor slot 6 = tile 6, the level's beyond
tile is 22 = the starfield). The party is moved by a real transit (sw_amiga_emu.goto) next to the
east wall at two heights and screenshotted; the floor slot bytes of the edge cells are logged."""
import time


def run(e, log):
    res = {}
    for k, (x, y) in enumerate([(48.5, 12.5), (48.5, 56.5)]):
        if k == 0:
            ok = e.goto(4, x, y, log=log)
        else:
            L = e.leader()
            e.walk(x, y, L)
            ok = e.wait_until(lambda: abs(e.pos(L)[0] - x) < 1 and abs(e.pos(L)[1] - y) < 1, timeout=120)
        e.wait_ticks(10)
        e.shot(f'r1-l4-east-{k}.png')
        res[k] = dict(ok=ok, level=e.level(), pos=[e.pos(m) for m in range(4)])
        log(k, res[k])
    return res
