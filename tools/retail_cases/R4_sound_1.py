"""R4-sound 1 (Shadoworlds Amiga): the party's `$13` exit/teleport requests and the level-change mute.

Run with `tools/retail_cases/_r4_sound.py CASE WORK --slot N --wav` (api_ee hook + audio capture).
Transits by sw_amiga_emu.goto (a teleporter shown under the party's cell; all four members stand in
that cell), at normal speed, between level 11 (start, (5.5, 2.5)) and level 0 ((42.5, 20.5)).
Each trial logs every api_ee request (tick, id, call site, play count, mute flag, cur_level, frame),
sub_1B0A0's iteration count $1B09E (= muted ticks) and the wav frames written before and after.
  N  normal: every member's `$13` reaches api_ee
  S  single: the hook lets only the first `$13` through (reference for one request)
Order: A 11->0 N (first visit to level 0: its monsters take their first tick in the mute),
B 0->11 S, C 11->0 N, D 0->11 N, E 11->0 S, F 0->11 N."""
import time
import _r4_sound as r4

WARP = True


def trial(e, log, tag, level, x, y, single):
    r4.log_since(e)
    r4.single_exit(e, 1 if single else None)
    time.sleep(0.5)
    w0 = r4.wav_frames(e); t0 = e.ticks(); tt0 = time.time()
    ok = e.goto(level, x, y, log=log)
    e.wait_ticks(25)
    time.sleep(0.5)
    w1 = r4.wav_frames(e)
    reqs = r4.log_since(e)
    it = e.r16(r4.MUTE_ITER)
    r4.single_exit(e, None)
    log(f'[{tag}] ok={ok} ticks {t0}->{e.ticks()} wav {w0}->{w1} mute iterations {it} intact {r4.intact(e)}')
    for r in reqs:
        log(f'[{tag}]   ', r)
    return dict(tag=tag, ok=ok, t0=t0, wall=round(time.time() - tt0, 2), wav=(w0, w1), mute_iter=it,
                reqs=[(r['tick'], r['ev'], hex(r['id']), r['plays'], r['mute'], r['level'], r['frame'])
                      for r in reqs if r != 'OVERFLOW'])


def run(e, log):
    L = e.leader()
    p = e.pos(L)
    start = (int(p[0]) + 0.5, int(p[1]) + 0.5)
    lv11 = e.level()
    r4.install(e, log)
    e.set_warp(False)
    time.sleep(1)
    plan = [('A', 0, 42.5, 20.5, False), ('B', lv11, *start, True), ('C', 0, 42.5, 20.5, False),
            ('D', lv11, *start, False), ('E', 0, 42.5, 20.5, True), ('F', lv11, *start, False)]
    res = []
    for tag, lv, x, y, s in plan:
        res.append(trial(e, log, tag, lv, x, y, s))
        e.wait_ticks(10)
    e.set_warp(True)
    # audio: bursts per trial
    path = r4.wav_path(e)
    for r in res:
        a, b = r['wav']
        if a is None or b is None:
            continue
        L_, R_, rate = r4.read_wav(path, a, b)
        r['bursts'] = r4.bursts(L_, R_, rate)
        log(f"[{r['tag']}] bursts", r['bursts'])
    return res
