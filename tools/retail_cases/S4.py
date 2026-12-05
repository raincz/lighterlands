"""S4: start a FIREBALL and empty the hand before the release (18 ticks after the click).
Setup pokes: the hand item is moved to backpack slot 1 (as dragging it in the inventory screen
would; the panel ring buttons can't be used because every panel press cancels the leader's action).
Part B: the hand is swapped to a different scroll (LIGHT) instead of emptied.
Part C: panel-button path: what a ring-rotate press does to the running cast (poked via the same
cancel code is not possible from here, so C just checks the action survives a ring move)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(scroll(0, 0x7F01), 9.5, 9.5)       # FIREBALL
    lv.add(scroll(1, 0x7F02), 9.5, 10.5)      # LIGHT
    return lv


def trial(e, log, tag, sc, after, mutate):
    xp0 = e.r16(e.ctrl(0) + 0x38)
    t0 = e.ticks()
    cast(e, 0, 12.25, 12.0, sc)               # north, nobody in the way
    e.wait_until(lambda: e.ticks() - t0 >= after, timeout=10, poll=0.003)
    mutate()
    tm = e.ticks() - t0
    seen = []
    while e.ticks() - t0 < 60:
        f = find_type(e, 17)
        if f and not seen:
            seen = [(e.ticks() - t0, f)]
        e.wait_until(lambda: True, timeout=0.01, poll=0.005)
    r = dict(mutated_at=tm, fireball=seen, scroll_power=e.r8(addr(sc) + 0x1E),
             magic_xp_gain=e.r16(e.ctrl(0) + 0x38) - xp0, script=e.r8(addr(0) + 0x1C),
             hand=hand(e, 0), slot1=hand(e, 0, 1))
    log(tag, r)
    return r


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    fb, li = e.find_obj(0x7F01), e.find_obj(0x7F02)
    give(e, 0, li)
    give(e, 0, fb)                            # hand = fireball, slot 1 = light
    c = e.ctrl(0)
    res = {}

    def empty_hand():                         # hand -> first free slot (2), hand empty
        e.w16(c + 0x0C, e.r16(c + 8)); e.w16(c + 8, 0xFFFF)

    res['A_empty_at_3'] = trial(e, log, 'A', fb, 3, empty_hand)
    e.wait_ticks(30)
    # restore: fireball back into the hand
    e.w16(c + 8, e.r16(c + 0x0C)); e.w16(c + 0x0C, 0xFFFF)
    res['A2_empty_at_15'] = trial(e, log, 'A2', fb, 15, empty_hand)
    e.wait_ticks(30)
    e.w16(c + 8, e.r16(c + 0x0C)); e.w16(c + 0x0C, 0xFFFF)

    def swap_to_light():                      # rotate: hand <-> slot 1
        a, b = e.r16(c + 8), e.r16(c + 0x0A)
        e.w16(c + 8, b); e.w16(c + 0x0A, a)
    res['B_swap_light_at_3'] = trial(e, log, 'B', fb, 3, swap_to_light)
    res['B_light_power'] = e.r8(addr(li) + 0x1E)
    res['B_light_timer'] = e.rd(c + 0x6C, 4).hex()
    e.wait_ticks(30)
    # control: fireball cast untouched
    e.w16(c + 8, fb * 0x30); e.w16(c + 0x0A, li * 0x30)
    res['control'] = trial(e, log, 'ctl', fb, 3, lambda: None)
    return res
