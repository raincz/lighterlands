"""R1_magic_3b: as R1_magic_3, but the away member (member 3 on level 2) has HP 20 and FORCE 0
(setup pokes) when the LIGHTENING strikes its cell on level 1. Does it die while away (death
script 3, bones, dead mask), and what happens when the game switches to its level?"""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from R1_magic_3 import *  # noqa
import R1_magic_3 as base


def level():
    return base.level()


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    mons = {'CTRL': e.find_obj(0x7E01)}
    e.command(0, 3, cell(10.5), cell(5.5))
    e.wait_until(lambda: e.r8(0x3557C) & 8, timeout=60)
    e.wait_ticks(30)
    e.w16(addr(3) + 0x20, 20)
    e.w8(e.ctrl(3) + 0x52, 0)
    res['before'] = state(e, mons); log('before', res['before'])
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    e.issue(lambda: cast(e, 0, 2.5, 3.5, sc), 0)
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 120:
        s = (typ(e, 3), hp(e, 3), e.r8(addr(3) + 0x1C), e.r8(0x358DD), len(find_type(e, 12)))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.002)
    res['trace_t_type_hp_script_deadmask_bones'] = hist
    log('trace', hist)
    res['after'] = state(e, mons); log('after', res['after'])
    e.shot('after.png')
    x, y = pa.portrait_xy(e, 3); e.click_at(x + 24, y + 30)
    e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=20)
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 120:
        s = (e.r16(0x358DA) + 1, typ(e, 3), hp(e, 3), e.r8(addr(3) + 0x1C), e.r8(0x358DD), len(find_type(e, 12)))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.002)
    res['after_click_t_level_type_hp_script_deadmask_bones'] = hist
    log('after portrait click', hist)
    res['end'] = state(e, mons); log('end', res['end'])
    e.shot('end.png')
    return res
