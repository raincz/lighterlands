"""R1-2: tick rate on the busiest levels at normal (non-warp) speed. After boot the rate on the start
level (index 11, file 12) is measured as a reference; then the party is moved (sw_amiga_emu.goto,
a retargeted teleporter) next to each level's densest monster cluster, waits 150 ticks (free
roamers converge, W2), and the real rate is measured over 20 s with warp off, together with the
game's own max_frames_per_flip ($1B386, reset to 0 before) and flips ($3E782). Party HP is held at
999 so nothing dies. File 04 (hub, T9's 12.3-12.5/s) is measured first as a cross-check. Levels: file 08 (17 monsters, outdoor), 05 (13 + pods), 09 (11), 03 (12,
159 objects)."""
import time
from _shadoworlds import real_rate
from _r1_shadoworlds_mechanics import near, MONS, hp

SPOTS = [(3, 61.5, 19.5), (7, 47.5, 6.5), (4, 27.5, 5.75), (8, 7.5, 24.5), (2, 5.5, 35.5)]
MAXF = 0x1B386     # max_frames_per_flip: the flip $1B388 keeps the largest frame_count it saw
FLIPS = 0x3E782    # long, +1 per flip


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 900:
            e.w16(e.obj_addr(m) + 0x20, 999)


def measure(e, log, tag, secs=20):
    keep(e)
    e.set_warp(False)
    time.sleep(3)
    e.w16(MAXF, 0)
    t0, k0, f0 = time.time(), e.ticks(), e.r32(FLIPS)
    while time.time() - t0 < secs:
        keep(e); time.sleep(0.05)
    rate = (e.ticks() - k0) / (time.time() - t0)
    flips = e.r32(FLIPS) - f0
    maxf = e.r16(MAXF)
    x, y = e.pos(e.leader())
    nb = near(e, x, y, 9, MONS)
    e.shot(f'rate-{tag}.png')
    e.set_warp(True)
    log(f'[{tag}] level {e.level()} rate {rate:.2f} ticks/s ({50 / rate:.2f} frames/tick); '
        f'{len(nb)} monsters within 9 cells; objects on level {len(e.all_objs())}; max frames per flip {maxf}; '
        f'flips per tick {flips / max(1, e.ticks() - k0):.2f}; HP {[hp(e, m) for m in range(4)]}')
    return dict(rate=round(rate, 2), fpt=round(50 / rate, 2), near=len(nb), objs=len(e.all_objs()), maxf=maxf,
                hp=[hp(e, m) for m in range(4)])


def run(e, log):
    res = {'start': measure(e, log, 'start')}
    for lv, x, y in SPOTS:
        ok = e.goto(lv, x, y, log=log, settle=False)
        keep(e)
        if not ok:
            res[lv] = 'goto failed'
            continue
        T = e.ticks()
        while e.ticks() - T < 150:
            keep(e); time.sleep(0.05)
        res[lv] = measure(e, log, f'L{lv}')
    return res
