"""S1: starting magic levels; a FREEZE scroll held by a member below level 4 shows a blank icon
and does nothing when the leader clicks in the view (real UI click, not an injected command)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(scroll(4, 0x7F01), 12.5, 19.5)     # FREEZE
    lv.add(scroll(0, 0x7F02), 13.5, 19.5)     # FIREBALL (control)
    return lv


def run(e, log):
    res = {}
    e.wait_ticks(10)
    res['magic_levels'] = [magic(e, m) for m in range(4)]
    res['leader'] = e.r16(0x358DE)
    log('magic levels', res['magic_levels'], 'leader', res['leader'])
    log('\n'.join(e.objs()))
    fr, fb = e.find_obj(0x7F01), e.find_obj(0x7F02)
    L = res['leader']
    tough(e)
    give(e, L, fr)
    e.wait_ticks(5)
    e.shot('freeze_in_hand.png')
    # the real UI: attack/use/cast cursor (mode 6, what panel button 3 selects; poked), click the floor
    e.w16(0xDCFA + 0x112, 6)
    for gx, gy in ((150, 80), (100, 110), (200, 110)):
        e.w16(0xDCFA + 0x112, 6)
        n0 = e.nobj()
        q0 = e.rd(CMDQ, 96)
        e.click_at(gx, gy)
        e.wait_ticks(40)
        log(f'click {gx},{gy} -> map {floor_click(e)}: pointer {e.mouse()} nobj {n0}->{e.nobj()} scroll +1e {e.r8(addr(fr)+0x1e)} '
            f'casting bit {e.r8(addr(L)+0x15):02x} freeze objs {find_type(e, 43)}')
    e.shot('after_freeze_click.png')
    res['freeze_objects_after_clicks'] = find_type(e, 43)
    res['freeze_scroll_power'] = e.r8(addr(fr) + 0x1e)
    res['magic_xp'] = e.r16(e.ctrl(L) + 0x38)
    # control: same clicks with FIREBALL
    give(e, L, fb)
    e.wait_ticks(5)
    e.shot('fireball_in_hand.png')
    e.w16(0xDCFA + 0x112, 6)
    e.click_at(150, 80)
    for _ in range(10):
        e.wait_ticks(3)
        f = find_type(e, 17)
        if f:
            break
    res['fireball_objects'] = find_type(e, 17)
    res['fireball_click_map'] = floor_click(e)
    res['fireball_scroll_power'] = e.r8(addr(fb) + 0x1e)
    e.wait_ticks(40)
    e.shot('after_fireball_click.png')
    # now raise the leader to level 4 and the freeze icon should appear
    set_magic(e, L, 4)
    give(e, L, fr)
    e.wait_ticks(5)
    e.shot('freeze_in_hand_lvl4.png')
    e.w16(0xDCFA + 0x112, 6)
    e.click_at(150, 80)
    for _ in range(15):
        e.wait_ticks(3)
        if find_type(e, 43):
            break
    res['freeze_objects_lvl4'] = find_type(e, 43)
    res['freeze_scroll_power_lvl4'] = e.r8(addr(fr) + 0x1e)
    return res
