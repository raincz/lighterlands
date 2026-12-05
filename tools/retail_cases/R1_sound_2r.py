"""R1-sound 2r: footstep cadence on the retail level 1 (unmodified game, quick start).

The leader walks short hops (alternating targets around its start) at normal speed with
footsteps on; every request is logged with tick and frame counter ($32F9E). Gives the frames between
footsteps and frames per tick under a real level's load: a sliding-door sound (effect 0) is dropped
when it comes < 10 frames after any request (sound.md, repeat filter)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _r1_sound as rs

FRAMES = 0x32F9E


def level():
    return None


def run(e, log):
    L = e.r16(rs.pb.LEADER)
    x0, y0 = e.pos(L)
    log('leader', L, 'at', (x0, y0), 'footsteps', hex(e.r8(rs.FOOTSTEPS)))
    rs.pb.panel_button(e, L, 2); time.sleep(0.3)
    e.set_warp(False); time.sleep(0.5)
    hops = [(x0 + 2, y0), (x0 + 2, y0 + 2), (x0, y0 + 2), (x0, y0), (x0 - 2, y0), (x0 - 2, y0 - 2), (x0, y0 - 2), (x0, y0)]
    evs = []; k = 0; tick_frames = []
    f0, t0 = e.r16(FRAMES), e.ticks()
    while e.ticks() - t0 < 250:
        e.walk(L, *hops[k % len(hops)]); k += 1
        evs += rs.watch(e, 1.5, None, '', extra=lambda: (e.pos(L), e.ticks(), e.r16(FRAMES)))
    f1, t1 = e.r16(FRAMES), e.ticks()
    e.set_warp(True)
    e.shot('r2r.png')
    for ev in evs:
        log(ev)
    gaps = [ev['frames_since_prev'] for ev in evs if ev['frames_since_prev'] < 60]
    from collections import Counter
    return dict(frames=f1 - f0, ticks=t1 - t0, frames_per_tick=round((f1 - f0) / (t1 - t0), 3),
                gap_hist=sorted(Counter(gaps).items()), n=len(evs),
                tick_gaps=sorted(Counter(b['extra'][1] - a['extra'][1] for a, b in zip(evs, evs[1:])).items()))
