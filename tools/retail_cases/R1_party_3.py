"""R1_party_3, two party.md questions on the retail game:

A. "Interrupt work during a scroll": the frame interrupt keeps running the mouse/UI handler $AAEE
   during a view scroll ($C6DC-$C6E4; $31C5C is not set by the scroll). Does a portrait click during
   the scroll's stall take effect then (leader number $358DE changes while the scroll counter
   $12898 is non-zero and no game tick passes)? At normal speed: the pointer is parked on member
   2's portrait, the leader walks east (E2's scrolling walk), and the click is made as soon as
   $12898 turns non-zero.
B. "Day and night in a dungeon": on level 2 (reached as in E2), the phase countdown $358CE is set
   to 5 in the day phase, so dusk (and 60 ticks later night) come naturally through $B608. The
   whole map's light bits and the screen are compared before, at dusk and at night.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R1_party_3.py --slot 10 --work DIR
"""
import os, sys, time, importlib.util
from PIL import ImageChops
_s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)
from testmap import cell

SCROLL = 0x12898


def level():
    return None


def run(e, log):
    res = {}
    e.wait_ticks(20)
    # ---- A ----
    e.set_warp(False); time.sleep(1)
    x, y = r1.portrait_xy(e, 2)
    e.mouse_to(x + 24, y + 30, tol=1)
    res['A_leader_before'] = e.r16(r1.LEADER)
    e.command(0, 0, cell(22.5), cell(12.5))
    if not e.wait_until(lambda: e.r16(SCROLL) != 0, timeout=30, poll=0.002):
        res['A'] = 'no scroll'
    else:
        t_s = e.ticks()
        e.click()
        samples = []
        while e.r16(SCROLL) != 0:
            samples.append((e.ticks() - t_s, e.r16(SCROLL), e.r16(r1.LEADER)))
            time.sleep(0.01)
        t_e = e.ticks()
        ch = [s for s in samples if s[2] != res['A_leader_before']]
        res['A'] = dict(scroll_ticks=t_e - t_s, samples=len(samples),
                        first_change=ch[0] if ch else None, leader_after=e.r16(r1.LEADER),
                        distinct=sorted(set(samples)))
    log('A', res.get('A'))
    e.shot('r1p3-A.png')
    # ---- B ----
    e.set_warp(True)
    ok = r1.to_level2(e)
    res['B_level2'] = bool(ok)
    e.wait_ticks(60)
    full = lambda: r1.light_grid(e, 0, 0, 63, 33)
    g0 = full(); im0 = e.shot('r1p3-B-day.png')
    res['B_day'] = dict(phase=e.r16(r1.DAY_PHASE), cd=e.r16(r1.PHASE_CD))
    e.w16(r1.DAY_PHASE, 1); e.w16(r1.PHASE_CD, 5)
    e.wait_until(lambda: e.r16(r1.DAY_PHASE) == 2, timeout=30, poll=0.002)
    e.wait_ticks(3)
    g1 = full(); im1 = e.shot('r1p3-B-dusk.png')
    res['B_dusk'] = dict(t=e.ticks(), phase=e.r16(r1.DAY_PHASE), cd=e.r16(r1.PHASE_CD))
    e.wait_until(lambda: e.r16(r1.DAY_PHASE) == 3, timeout=60, poll=0.002)
    e.wait_ticks(3)
    g2 = full(); im2 = e.shot('r1p3-B-night.png')
    res['B_night'] = dict(t=e.ticks(), phase=e.r16(r1.DAY_PHASE), cd=e.r16(r1.PHASE_CD))
    res['B_light_changed_cells_dusk'] = sum(a != b for ra, rb in zip(g0, g1) for a, b in zip(ra, rb))
    res['B_light_changed_cells_night'] = sum(a != b for ra, rb in zip(g0, g2) for a, b in zip(ra, rb))
    res['B_light_hist_day'] = {v: sum(r.count(v) for r in g0) for v in range(3)}
    # the view (top part of the screen, without the portraits) pixel difference
    res['B_pixels_diff_dusk'] = ImageChops.difference(im0, im1).getbbox()
    res['B_pixels_diff_night'] = ImageChops.difference(im0, im2).getbbox()
    log('B', res)
    return res
