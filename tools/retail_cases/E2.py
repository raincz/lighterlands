"""E2: real game ticks per second on a stock A500 (FS-UAE A500, cycle-exact 68000, Kickstart from
reference/rom, retail disks; no test level). Two clocks: frame_count_c5a4 ($C5A4, ++ every PAL
frame by the frame interrupt; also valid in warp) and, at normal speed, the host clock (FS-UAE
paces to 50.0 emulated frames per host second; checked). The frame counter is reset every frame
during a view scroll ($C63A while $12B3A is set), so scrolls are timed with the host clock.

Result (2026-12-05): quiet blank room 16.7 (the 3-frame cap); inventory screen 16.3-16.6; dungeon
level 2 standing 12.0-12.4; outdoor level 1 at the start 11.4-11.6, walking 10.2 between scrolls;
every view scroll freezes the game for about 1.8-1.9 s (6 steps, ~1 game tick in all), so a walk
with scrolls averages 7.6-8.3 ticks/s.
"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _timing import *  # noqa


def level():
    return None


def run(e, log):
    c = Clock(e)
    res = {}
    e.wait_ticks(20)
    res['l1_start_standing'] = c.rate(1000)[0]
    e.shot('E2_l1_start.png')
    e.set_warp(False); time.sleep(2)
    s = host_series(e, 6)
    res['l1_start_standing_hostclock'] = round((s[-1][1] - s[0][1]) / (s[-1][0] - s[0][0]), 2)
    e.command(0, 0, cell(22.5), cell(12.5))
    s = host_series(e, 20)
    res['l1_walk_with_scrolls'] = round((s[-1][1] - s[0][1]) / (s[-1][0] - s[0][0]), 2)
    res['l1_scrolls (start s, duration s, ticks)'] = scroll_spans(s)
    pre = [x for x in s if x[0] < (res['l1_scrolls (start s, duration s, ticks)'] or [(99,)])[0][0]]
    if len(pre) > 10:
        res['l1_walk_before_first_scroll'] = round((pre[-1][1] - pre[0][1]) / (pre[-1][0] - pre[0][0]), 2)
    log(res)
    # inventory screen: other button on the first portrait
    e.mouse_to(44, 175, tol=1); e.click(3); time.sleep(3)
    e.shot('E2_inventory.png')
    res['inventory'] = c.rate(500)[0]
    e.mouse_to(44, 175, tol=1); e.click(3); time.sleep(3)          # close: same click again
    e.shot('E2_after_inventory.png')
    log(res)
    # dungeon: put the party next to level 1's stairs (59.5, 0.5) (setup poke) and walk in
    e.set_warp(True)
    for m, (dx, dy) in enumerate([(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]):
        e.w16(OBJ + 0x30 * m + 2, cell(59 + dx)); e.w16(OBJ + 0x30 * m + 4, cell(2 + dy))
    time.sleep(2)
    for m in range(4):
        e.command(0, m, cell(59.5), cell(0.5)); time.sleep(0.2)
    e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=60)
    e.wait_ticks(50)
    e.shot('E2_level2.png')
    res['l2_standing'] = c.rate(1000)[0]
    e.set_warp(False); time.sleep(2)
    e.command(0, 0, cell(9.5), cell(3.5))
    s = host_series(e, 10)
    res['l2_walk'] = round((s[-1][1] - s[0][1]) / (s[-1][0] - s[0][0]), 2)
    res['l2_scrolls'] = scroll_spans(s)
    log(res)
    return res
