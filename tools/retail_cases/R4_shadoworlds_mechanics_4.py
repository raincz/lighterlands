"""R4-4: the "Measured rate" tables (R1-2, R2-5) re-measured in emulated time.

R1-2/R2-5 timed ticks against the host clock (warp off); R3-9 showed that host load can slow the
emulator itself. Here a 6-byte patch at frame_flip $1B388 jumps to a stub in unreachable code
(_r4_shadoworlds_mechanics.flip_stub) that, at every flip, adds the tick's work in PAL lines
((frame_count - 1) * 313 + beam line, as R3-7's breakpoint read) and a histogram of the tick's length
max(3, frame_count) frames. That is emulated time (beam and vblank counter), so warp can stay on.
Spots and procedure as R1-2: the start level (file 12), then goto file 04 (61.5, 19.5), 08 (47.5, 6.5),
05 (27.5, 5.75), 09 (7.5, 24.5), 03 (5.5, 35.5); 150 ticks to converge, then R4R_TICKS (300) ticks
measured with party HP held at 999. Env R4R_WARPCHK=1 also measures the start level with warp off."""
import os, time, struct
from _r4_shadoworlds_mechanics import install_flip_hook, acc_read, acc_delta, acc_reset, hp, near, MONS, SHOTS

SPOTS = [(3, 61.5, 19.5), (7, 47.5, 6.5), (4, 27.5, 5.75), (8, 7.5, 24.5), (2, 5.5, 35.5)]
NT = int(os.environ.get('R4R_TICKS', '300'))


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 900:
            e.w16(e.obj_addr(m) + 0x20, 999)


def measure(e, log, tag, n=NT):
    keep(e)
    acc_reset(e); a = acc_read(e); T = e.ticks()
    nshots = []; nnear = []
    while e.ticks() - T < n:
        keep(e)
        if len(nshots) < (e.ticks() - T) // 10:
            x, y = e.pos(e.leader())
            nnear.append(len(near(e, x, y, 9, MONS)))
            nshots.append(sum(1 for i, r in e.all_objs() if struct.unpack('>h', r[:2])[0] in SHOTS))
        time.sleep(0.003)
    d = acc_delta(a, acc_read(e))
    d['game_ticks'] = e.ticks() - T
    d['near_mean'] = round(sum(nnear) / max(1, len(nnear)), 2)
    d['shots_mean'] = round(sum(nshots) / max(1, len(nshots)), 2)
    d['hp'] = [hp(e, m) for m in range(4)]
    e.shot(f'rate-{tag}.png')
    log(f'[{tag}] level {e.level()}: {d}')
    return d


def run(e, log):
    install_flip_hook(e, log)
    res = {'start': measure(e, log, 'start')}
    if os.environ.get('R4R_WARPCHK') == '1':
        e.set_warp(False); time.sleep(2)
        res['start_nowarp'] = measure(e, log, 'start-nowarp', n=150)
        e.set_warp(True)
    for lv, x, y in SPOTS:
        ok = e.goto(lv, x, y, log=log, settle=False)
        keep(e)
        if not ok:
            res[lv] = 'goto failed'; continue
        T = e.ticks()
        while e.ticks() - T < 150:
            keep(e); time.sleep(0.01)
        res[f'L{lv}'] = measure(e, log, f'L{lv}')
    res['hook_intact'] = e.rd(0x1B388, 2).hex() == '4ef9'
    return res
