"""R2_party_3 (party.md open list, "Ticks above the 3-frame floor"): R1-sound 2 reported about
2.7 frames per tick on an empty test level (8-9 frames between footsteps 3 ticks apart). frame_flip
$18554 waits until the frame-irq counter $32F9E is >= 3 and clears it; the irq ($C612) adds 1 per
frame ($C6EC) and is its only incrementer. Is the measurement off?

R1-sound 2's number came from _r1_sound.watch: on a drop of sfx_frames_since ($283F0, ++ per frame
irq at $C616, cleared by sfx_request $2847A) it logged the value seen at the PREVIOUS poll. A
footstep request is made in the game tick that starts right after the flip that ended the 3-frame
wait, i.e. just after a frame irq, so that last poll usually missed the final increment.

Here, on the same kind of empty level (R1_sound_2's room), at normal speed:
A. standing 15 s: ticks vs frame_count $C5A4 (++ per frame irq, reset only during a scroll) vs
   frame_flip calls $3537A vs wall time;
B. walking in short hops (footsteps on) for 25 s, polling every ~2 ms: per footstep request both
   the R1-sound value (last poll before the drop) and the exact interval from $C5A4; per tick the
   $C5A4 frames between successive tick-counter changes.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R2_party_3.py --slot 10 --work DIR
"""
import os, time, collections, importlib.util
from testmap import Level
_s = importlib.util.spec_from_file_location('r2', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_party.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)


def level():
    lv = Level()
    lv.room(4, 4, 60, 30)
    lv.start = (7, 20)
    return lv


def snap(e):
    return time.time(), e.ticks(), e.r16(r2.FRAMES_C5A4), e.r32(r2.FLIPS), e.r16(r2.SCROLL)


def run(e, log):
    res = {}
    e.wait_ticks(20)
    e.set_warp(False); time.sleep(1.5)
    a0 = snap(e); time.sleep(15); a1 = snap(e)
    dt, dtk, dfr, dfl = a1[0] - a0[0], a1[1] - a0[1], (a1[2] - a0[2]) & 0xFFFF, a1[3] - a0[3]
    res['A_standing'] = dict(secs=round(dt, 2), ticks=dtk, frames=dfr, flips=dfl,
                             ticks_per_s=round(dtk / dt, 2), frames_per_tick=round(dfr / dtk, 3),
                             frames_per_s=round(dfr / dt, 2))
    log('A', res['A_standing'])
    # B: walking
    L = e.r16(r2.r1.LEADER)
    t0 = time.time()
    last_f = e.r16(r2.SFX_FRAMES_SINCE)
    last_tick, last_tick_fr = e.ticks(), e.r16(r2.FRAMES_C5A4)
    reqs, tick_frames = [], []
    tgt, dirn = None, 1
    scrolled = False
    n_polls = 0
    while time.time() - t0 < 25:
        f = e.r16(r2.SFX_FRAMES_SINCE); fr = e.r16(r2.FRAMES_C5A4); tk = e.ticks(); sc = e.r16(r2.SCROLL)
        n_polls += 1
        if sc:
            scrolled = True
        if tk != last_tick:
            if not scrolled:
                tick_frames.append(((fr - last_tick_fr) & 0xFFFF, tk - last_tick))
            last_tick, last_tick_fr, scrolled = tk, fr, False if not sc else True
        if f < last_f:
            reqs.append(dict(tick=tk, old_method=last_f, f_now=f, base=(fr - f) & 0xFFFF, scroll=sc))
        last_f = f
        if tgt is None or n_polls % 400 == 0:
            x, y = e.pos(L)
            if x > 14: dirn = -1
            elif x < 8: dirn = 1
            tgt = (x + 2.5 * dirn, 20.5)
            e.walk(L, *tgt)
        time.sleep(0.002)
    e.set_warp(True)
    for p, q in zip(reqs, reqs[1:]):
        q['exact'] = (q['base'] - p['base']) & 0xFFFF
        q['dticks'] = q['tick'] - p['tick']
    steps = [q for q in reqs[1:] if q['dticks'] == 3 and q['exact'] < 100]
    res['B_requests'] = len(reqs)
    res['B_3tick_pairs'] = [(q['old_method'], q['exact']) for q in steps]
    res['B_old_method_hist'] = dict(collections.Counter(q['old_method'] for q in steps))
    res['B_exact_hist'] = dict(collections.Counter(q['exact'] for q in steps))
    single = [fpt for fpt, n in tick_frames if n == 1]
    res['B_frames_per_single_tick_hist'] = dict(collections.Counter(single))
    res['B_polls'] = n_polls
    log('B', res)
    return res
