"""R4-sound 2 (Shadoworlds Amiga): are sounds requested in the 11 unmuted sub_1570 ticks of a level
change heard?

Run with `tools/retail_cases/_r4_sound.py CASE WORK --slot N --wav`. Party on level 0 at (42.5, 20.5)
(as R4-sound 1). Per trial, member 3 is first walked one cell away (to a cell D), then the teleporter
is shown under the other members' cell (sw_amiga_emu.goto, level 11) and member 3 is sent back
onto it right away. The leader and two members step in together (three `$13` in one tick: the level
change starts, sub_1570 runs 11 ticks under the old level); member 3 should step in during those
ticks. The api_ee hook drops the first three `$13` requests (CTL_SKIP = 3) and lets one more pass,
so the only exit sound left is member 3's: if it is requested in a sub_1570 tick (level byte still
0, mute 0) and the play count rises, the wav shows whether Paula played it.
A control trial lets all requests pass with member 3 in place (as R4-sound 1 C)."""
import time
import _r4_sound as r4
from R4_sound_1 import trial as _trial  # noqa: F401  (same logging style)

WARP = True
HOME = (42.5, 20.5)


def walk_to(e, m, x, y, log, ticks=40):
    e.command(0, m, int(x * 256), int(y * 256))
    e.wait_ticks(ticks)
    log(f'member {m} -> ({x},{y}): at {e.pos(m)}')
    return e.pos(m)


def run(e, log):
    L = e.leader()
    p = e.pos(L)
    start = (int(p[0]) + 0.5, int(p[1]) + 0.5)
    lv11 = e.level()
    r4.install(e, log)
    e.goto(0, *HOME, log=log)
    e.wait_ticks(30)
    res = []
    # find a free neighbour cell for member 3
    D = None
    for dx, dy in ((1, 0), (0, 1), (-1, 0), (0, -1)):
        q = walk_to(e, 3, HOME[0] + dx + 0.25, HOME[1] + dy + 0.25, log)
        if int(q[0]) == int(HOME[0] + dx) and int(q[1]) == int(HOME[1] + dy):
            D = (HOME[0] + dx, HOME[1] + dy)
            break
    log('neighbour cell', D)
    if D is None:
        return dict(error='no free neighbour cell')
    e.set_warp(False)
    time.sleep(1)
    for k in range(3):
        if k:
            e.goto(0, *HOME, log=log); e.wait_ticks(20)
            walk_to(e, 3, D[0] + 0.25, D[1] + 0.25, log)
        r4.log_since(e)
        r4.single_exit(e, 1, skip=3)
        time.sleep(0.5)
        w0 = r4.wav_frames(e); t0 = e.ticks()
        # send member 3 back home in the same breath as the show
        e.command(0, 3, int((HOME[0] + 0.25) * 256), int((HOME[1] + 0.25) * 256))
        ok = e.goto(lv11, *start, log=log)
        e.wait_ticks(25); time.sleep(0.5)
        w1 = r4.wav_frames(e)
        reqs = [r for r in r4.log_since(e) if r != 'OVERFLOW']
        r4.single_exit(e, None)
        log(f'[G{k}] ok={ok} ticks {t0}->{e.ticks()} wav {w0}->{w1} mute iterations {e.r16(r4.MUTE_ITER)}')
        for r in reqs:
            log(f'[G{k}]   ', r)
        L_, R_, rate = r4.read_wav(r4.wav_path(e), w0, w1)
        b = r4.bursts(L_, R_, rate)
        log(f'[G{k}] bursts', b)
        res.append(dict(tag=f'G{k}', ok=ok, t0=t0, wav=(w0, w1), bursts=b,
                        reqs=[(r['tick'], r['ev'], hex(r['id']), r['plays'], r['mute'], r['level'], r['frame'])
                              for r in reqs]))
        e.wait_ticks(10)
    e.set_warp(True)
    return res
