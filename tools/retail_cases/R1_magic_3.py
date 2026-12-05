"""R1_magic_3: does an area spell hit objects on another level standing on the blast cells?
(docs/magic.md "Hits on other levels").

Level: blank level 1, party start (6,8), retail stairs 10029 (to level 2, landing (2.75,3.75)) at
(10.5,5.5). Two monsters kept on their cells (penned, HP 500):
  CTRL  (2.5,4.5) on level 1, one cell south of the landing cell: control (f1 of the blast)
  AWAYM (3.5,3.5) whose +0x1B is poked to 1 at runtime (setup: a creature sent to another level,
        as a pit fall leaves it in the table)
Member 3 alone takes the stairs (real walk command), so it stands on level 2 at (2.75,3.75) with
+0x1B = 1 (party.md, split party). Then member 0 (magic level 4, setup poke) casts LIGHTENING at
(2.5,3.5) on level 1 (command 8 as the UI builds it). Member 3's HP / pending damage / FORCE and
the monsters' HP are read before, 2 ticks after the strike and 60 ticks later; then member 3's
portrait is clicked (game switches to level 2) and it is read again."""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)


def level():
    lv = Level()
    lv.start = (6, 8)
    lv.add(retail_record(id=10029), 10.5, 5.5, x26=0x7F14)
    tpl = retail_record('monster1')
    lv.add(penned(tpl, 2.5, 4.5, 500, 0x7E01))
    lv.add(penned(tpl, 3.5, 3.5, 500, 0x7E02))
    lv.add(scroll(9, 0x7F01), 7.5, 9.5)
    return lv


def mstate(e, m):
    c = e.ctrl(m)
    return dict(hp=hp(e, m), pend=e.r16(c + 0x44), force=e.r8(c + 0x52), rel=e.r8(addr(m) + 0x1B),
                pos=pos(e, m), type=typ(e, m))


def state(e, mons):
    return dict(t=e.ticks(), level=e.r16(0x358DA) + 1, away=e.r8(0x3557C),
                m=[mstate(e, k) for k in range(4)],
                mons={n: dict(hp=hp(e, i), rel=e.r8(addr(i) + 0x1B), pos=pos(e, i)) for n, i in mons.items()})


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    mons = {'CTRL': e.find_obj(0x7E01), 'AWAYM': e.find_obj(0x7E02)}
    e.command(0, 3, cell(10.5), cell(5.5))
    ok = e.wait_until(lambda: e.r8(0x3557C) & 8, timeout=60)
    e.wait_ticks(30)
    e.w8(addr(mons['AWAYM']) + 0x1B, 1)
    res['split'] = bool(ok)
    res['before'] = state(e, mons); log('before', res['before'])
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    n0 = len(find_type(e, T_LIGHTIN))
    e.issue(lambda: cast(e, 0, 2.5, 3.5, sc), 0)
    tk = wait_type(e, T_LIGHTIN, n0, limit=60)
    li = [i for i in find_type(e, T_LIGHTIN)]
    res['lightning'] = dict(tick=tk, pos=[pos(e, i) for i in li])
    # the strike is on the object's 3rd object tick (every 2nd game tick)
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 30:
        s = (hp(e, 3), e.r16(e.ctrl(3) + 0x44), e.r8(e.ctrl(3) + 0x52), hp(e, mons['CTRL']), hp(e, mons['AWAYM']))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.002)
    res['trace_t_m3hp_pend_force_ctrlhp_awaymhp'] = hist
    log('trace', hist)
    res['after'] = state(e, mons); log('after', res['after'])
    e.wait_ticks(60)
    res['after60'] = state(e, mons); log('after 60', res['after60'])
    e.shot('after.png')
    x, y = pa.portrait_xy(e, 3); e.click_at(x + 24, y + 30)
    e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=60)
    e.wait_ticks(30)
    res['on_level2'] = state(e, mons); log('on level 2', res['on_level2'])
    e.shot('level2.png')
    return res
