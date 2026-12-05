"""R2_magic_2: can an away member brought to HP 0 by a blast be saved before the game switches to
its level? (docs/magic.md "Needs an emulator": away member at HP 0.)

Setup as R1_magic_3b: member 3 alone takes the stairs to level 2 and stands at (2.75,3.75) with
+0x1B = 1; it gets HP 20, FORCE 0 (setup pokes); member 0 (magic level 4, setup poke) strikes its
coordinates on level 1 with LIGHTENING, so member 3 is HP 0, type 0, away.
Then, with real mouse input only:
  A. right-click member 3's portrait (the inventory-open button, $A6CE-$A73E): UI mode, shown member
  B. member 0 holds a HEAL scroll and left-clicks the map at member 3's coordinates (the cell is
     visible from member 0): is anything cast, the scroll spent, member 3 healed?
  C. 400 ticks idle: any HP regeneration while away?
  D. members 1, 2, 0 walk down the stairs one by one (no portrait click): the level switches when
     the last one leaves; does member 3 then die?"""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from R1_magic_3 import *  # noqa
import R1_magic_3 as base

UIMODE = 0xDCFA + 0x112
INV_SHOWN = 0xE312


def level():
    lv = base.level()
    lv.add(scroll(5, 0x7F02), 7.5, 9.5)
    return lv


def m3(e):
    return dict(t=e.ticks(), type=typ(e, 3), hp=hp(e, 3), script=e.r8(addr(3) + 0x1C),
                dead=e.r8(0x358DD), away=e.r8(0x3557C), level=e.r16(0x358DA) + 1,
                bones=len(find_type(e, 12)))


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    e.command(0, 3, cell(10.5), cell(5.5))
    e.wait_until(lambda: e.r8(0x3557C) & 8, timeout=60)
    e.wait_ticks(30)
    e.w16(addr(3) + 0x20, 20)
    e.w8(e.ctrl(3) + 0x52, 0)
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    e.issue(lambda: cast(e, 0, 2.5, 3.5, sc), 0)
    e.wait_until(lambda: hp(e, 3) == 0, timeout=60)
    e.wait_ticks(20)
    res['killed'] = m3(e); log('killed', res['killed'])

    # A0. control: the same right-click on member 1's portrait opens its inventory screen
    x, y = pa.portrait_xy(e, 1)
    e.click_at(x + 24, y + 30, b=3)
    e.wait_ticks(5)
    res['A0_control_member1'] = dict(mode=e.r16(UIMODE), shown=e.r16(INV_SHOWN))
    log('A0', res['A0_control_member1'])
    e.shot('A0_control.png')
    # leave the inventory screen with its exit (the right-click toggles back; else Escape)
    for _ in range(3):
        if e.r16(UIMODE) != 0xB:
            break
        e.click_at(x + 24, y + 30, b=3); e.wait_ticks(5)
    res['A0_after_exit_mode'] = e.r16(UIMODE)
    # the inventory exit makes the shown member leader ($E832): make member 0 leader again
    x0, y0 = pa.portrait_xy(e, 0)
    e.click_at(x0 + 24, y0 + 30)
    e.wait_ticks(5)
    res['A0_leader'] = e.r16(0x358DE)
    # A. inventory button on its portrait
    x, y = pa.portrait_xy(e, 3)
    before = dict(mode=e.r16(UIMODE), shown=e.r16(INV_SHOWN))
    e.click_at(x + 24, y + 30, b=3)
    e.wait_ticks(5)
    res['A_right_click'] = dict(before=before, after=dict(mode=e.r16(UIMODE), shown=e.r16(INV_SHOWN)),
                                m3=m3(e))
    e.shot('A_right_click.png')
    log('A', res['A_right_click'])
    if e.r16(UIMODE) == 0xB:
        e.key('Escape'); e.wait_ticks(5)

    # B. HEAL clicked on its coordinates, from close by (member 0 walks to (3.5,5.5) first)
    hs = e.find_obj(0x7F02)
    e.issue(lambda: e.walk(0, 3.5, 5.5), 0)
    e.wait_until(lambda: e.idle(0) and abs(pos(e, 0)[1] - 5.5) < 0.3, timeout=60)
    e.wait_ticks(10)
    give(e, 0, hs)
    e.wait_ticks(3)
    res['B_m0_pos'] = pos(e, 0)
    res['B_visible_2_3'] = visible(e, 2, 3)
    res['B_vis_grid_0_0_8_8'] = gstr(vis_grid(e, 0, 0, 8, 8))
    res['B_leader'] = e.r16(0x358DE)
    e.set_mode(6)
    e.click_map(2.75, 3.75)
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 60:
        s = (e.r8(addr(0) + 0x1C), e.r8(addr(hs) + 0x1E), hp(e, 3), typ(e, 3))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.003)
    res['B_heal_trace_t_m0script_scrollpower_m3hp_m3type'] = hist
    res['B_click_point'] = floor_click(e)
    log('B', res['B_m0_pos'], res['B_visible_2_3'], hist, res['B_click_point'])
    log('\n'.join(res['B_vis_grid_0_0_8_8']))
    e.shot('B_heal.png')
    # control: the same kind of click on member 1 (HP lowered to 100) casts HEAL on it
    e.w16(addr(1) + 0x20, 100)
    e.set_mode(6)
    e.click_map(*pos(e, 1))
    e.wait_ticks(40)
    res['B_control_member1'] = dict(m1pos=pos(e, 1), m1hp=hp(e, 1), scroll=e.r8(addr(hs) + 0x1E))
    log('B control', res['B_control_member1'])

    # C. idle
    e.wait_ticks(400)
    res['C_idle'] = m3(e); log('C', res['C_idle'])

    # D. the rest walk down the stairs
    hist, last = [], None
    for m in (1, 2, 0):
        e.issue(lambda m=m: e.command(0, m, cell(10.5), cell(5.5)), m)
        t0 = e.ticks()
        while e.ticks() - t0 < 150:
            s = tuple(m3(e).values())[1:]
            if s != last:
                hist.append((e.ticks(),) + s); last = s
            if e.r8(0x3557C) & (1 << m) or (e.r16(0x358DA) == 1 and m == 0):
                break
            time.sleep(0.003)
    t0 = e.ticks()
    while e.ticks() - t0 < 80:
        s = tuple(m3(e).values())[1:]
        if s != last:
            hist.append((e.ticks(),) + s); last = s
        time.sleep(0.003)
    res['D_trace_t_type_hp_script_dead_away_level_bones'] = hist
    log('D', hist)
    res['end'] = m3(e)
    e.shot('D_end.png')
    return res
