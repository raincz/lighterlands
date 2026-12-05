"""R1_party_7 (party.md "Scroll stall in Shadoworlds"): does a Shadoworlds view scroll stop the
game the way Shadowlands' does (E2: ~1.9 s, one game tick per scroll)?

SW's scroll step counter is $14B76 (found by the SL pattern: `move.w #6` at $14BE2, two
`subq.w #1`, two `tst.w`, two `clr.w`; SL $12898). At normal speed the leader walks 8 cells in
each direction in turn; host time, game ticks ($3ED22), the counter and the frame counter
($3C8A2) are sampled every ~2 ms, and each span with the counter non-zero is reported.

    .venv/bin/python tools/retail_cases/R1_party_7.py --slot 10 --work DIR
"""
import time

SCROLL = 0x14B76
FRAMES = 0x3C8A2
# warp is switched off in run() (booting at normal speed times out)


def series(e, secs):
    out = []
    t0 = time.time()
    while time.time() - t0 < secs:
        out.append((time.time() - t0, e.ticks(), e.r16(SCROLL), e.r16(FRAMES)))
        time.sleep(0.002)
    return out


def spans(s):
    res, cur = [], None
    for t, k, sc, f in s:
        if sc and cur is None:
            cur = (t, k, f)
        elif not sc and cur is not None:
            res.append(dict(start_s=round(cur[0], 2), dur_s=round(t - cur[0], 2), ticks=k - cur[1],
                            frames=(f - cur[2]) & 0xFFFF))
            cur = None
    return res


def run(e, log):
    res = {}
    e.set_warp(False)
    time.sleep(2)
    L = e.leader()
    s = series(e, 5)
    res['standing_rate'] = round((s[-1][1] - s[0][1]) / (s[-1][0] - s[0][0]), 2)
    for name, (dx, dy) in dict(east=(8, 0), west=(-8, 0), south=(0, 8), north=(0, -8)).items():
        x, y = e.pos(L)
        e.walk(max(0.5, x + dx), max(0.5, y + dy), member=L)
        s = series(e, 12)
        sp = spans(s)
        res[name] = dict(start=(round(x, 2), round(y, 2)), end=e.pos(L), spans=sp,
                         rate=round((s[-1][1] - s[0][1]) / (s[-1][0] - s[0][0]), 2))
        log(name, res[name])
        e.shot(f'r1p7-{name}.png')
    return res


if __name__ == '__main__':
    # sw_amiga_emu.py run currently fails to find the program (see _r1_party.sw_main)
    import os, sys, importlib.util
    _s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
    r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)
    r1.sw_main(sys.modules[__name__])
