"""R1_magic_2b: as R1_magic_2 (real-click timing at normal speed), with the party kept alive and
watched: HP 999 / max 999 / FORCE 70 restored before every cast (setup pokes), party HP logged after
each cast. Targets kept out of every blast's reach of the party. Adds: a press-and-hold click
(button held ~0.6 s) to see whether the press or the release queues the cast; the POISON CLOUD's
path (position per tick) and its first damage tick against a penned monster at the target."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from R1_magic_2 import *  # noqa
import R1_magic_2 as base

WARP = False


def level():
    lv = base.level()
    lv.add(penned(retail_record('monster1'), 17.5, 14.5, 500, 0x7E01))
    return lv


def party(e):
    return [(hp(e, m), e.r8(e.ctrl(m) + 0x52), typ(e, m)) for m in range(4)]


def heal_up(e):
    tough(e, 999)


def run(e, log):
    e.wait_ticks(5)
    heal_up(e)
    set_magic(e, 0, 4)
    lx, ly = pos(e, 0)
    res = {'leader': (lx, ly)}
    targets = {'FIREBALL': (lx + 5, ly), 'MINE': (lx + 3, ly + 3), 'LIGHTENING': (lx + 4, ly - 3),
               'POISON CLOUD': (17.5, 14.5)}
    for rep in range(3):
        for name in ('FIREBALL', 'MINE', 'LIGHTENING', 'POISON CLOUD'):
            heal_up(e)
            prep(e, name)
            go = real_click(e, *targets[name])
            m = measure(e, name, go)
            m['pick'] = floor_click(e)
            res.setdefault('click_' + name, []).append(m)
            e.wait_ticks(40)
            log('click', name, m, 'party', party(e))
    # press and hold
    for name in ('FIREBALL', 'MINE'):
        heal_up(e)
        prep(e, name)
        e.set_mode(6)
        e.mouse_to(*e.screen_of(*targets[name]), tol=0)
        def hold():
            e.button(1, down=True)
        t0 = e.ticks()
        m = measure(e, name, hold, limit=4)
        held = e.ticks() - t0
        time.sleep(0.4)
        t_rel = e.ticks() - t0
        e.button(1, down=False)
        m2 = measure(e, name, lambda: None, limit=40)
        res['hold_' + name] = dict(marks_while_held=m, ticks_at_release=t_rel,
                                   marks_after_release={k: v + t_rel for k, v in m2.items()})
        log('hold', name, res['hold_' + name])
        e.wait_ticks(40)
    # injected commands
    for rep in range(2):
        for name in ('FIREBALL', 'MINE', 'POISON CLOUD'):
            heal_up(e)
            sc = prep(e, name)
            m = measure(e, name, lambda: cast(e, 0, *targets[name], sc))
            res.setdefault('cmd_' + name, []).append(m)
            e.wait_ticks(40)
            log('cmd', name, m, 'party', party(e))
    # POISON CLOUD trace
    heal_up(e)
    sc = prep(e, 'POISON CLOUD')
    mon = e.find_obj(0x7E01)
    e.w16(addr(mon) + 0x20, 500)
    hist, last = [], None
    n0 = effect_count(e, T_PCLOUD)
    t0 = e.ticks()
    cast(e, 0, *targets['POISON CLOUD'], sc)
    new = None
    while e.ticks() - t0 < 80:
        if new is None:
            l = [i for i in find_type(e, T_PCLOUD) if typ(e, i) == T_PCLOUD]
            if len(l) > n0:
                new = max(l)
        s = (e.r8(addr(0) + 0x1C), e.r8(addr(0) + 0x1D), queued(e),
             pos(e, new) if new else None, hp(e, mon))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.001)
    res['pcloud_trace_t_script_step_queued_cloudpos_monhp'] = hist
    log('pcloud trace', hist)
    log('party', party(e))
    e.shot('end.png')
    return res
