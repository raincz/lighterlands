"""R2_magic_1: do blasts hit creatures sent to another level by the retail triggers themselves?
(docs/magic.md "Needs an emulator": blasts on level-sent creatures.)

Level: blank level 1, party start (6,8), member 0 at magic level 4 (setup poke) with a LIGHTENING
scroll. Two retail triggers copied from the data, with their destination moved next to the party:
  TELE  copy of ttele 10698 (level 6 -> level 7 in retail), at (10.5,4.5), dest (3.5,3.5), level 7
  PIT   copy of tpit 10085 (level 2 -> level 3 in retail), at (10.5,6.5), dest (4.5,3.5), level 3
Three penned monsters (HP 300, +0x14 = 0 so they avoid neither trigger):
  MT    monster7 standing on TELE    (monster7 / tvalk free roamers on level 6 have +0x14 = 0)
  MP    monster1 standing on PIT
  CTRL  monster1 at (3.5,4.5) on level 1 (f1 of a strike at (3.5,3.5))
The triggers are also woken by a poke of +0x07 bit 7 (what a mover's scan does), but in the run
both monsters had already been sent before it, within the first 5 ticks after the level start
(the level-entry trigger wake); everything is the retail code. Then LIGHTENING is cast at (3.5,3.5) (command 8 as the UI builds it): the teleported
monster is at f0, the pit-fallen one at f1, the control at f1 (D = 54 at L 4: f0 54, f1 41)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa
from testmap import retail_record, cell


def level():
    lv = Level()
    lv.start = (6, 8)
    lv.add(rec(retail_record(id=10698), x16=cell(3.5), x18=cell(3.5), x12=6, x1b=(0, 1), x26=0x7F21),
           10.5, 4.5)
    lv.add(rec(retail_record(id=10085), x16=cell(4.5), x18=cell(3.5), x12=2, x1b=(0, 1), x26=0x7F22),
           10.5, 6.5)
    lv.add(rec(penned(retail_record('monster7'), 10.5, 4.5, 300, 0x7E01), x14=(0, 1)))
    lv.add(rec(penned(retail_record('monster1'), 10.5, 6.5, 300, 0x7E02), x14=(0, 1)))
    lv.add(penned(retail_record('monster1'), 3.5, 4.5, 300, 0x7E03))
    lv.add(scroll(9, 0x7F01), 7.5, 9.5)
    return lv


def ms(e, i):
    a = addr(i)
    return dict(t=typ(e, i), hp=hp(e, i), rel=e.s16(a + 0x1A) & 0xFF, pos=pos(e, i),
                f14='%02x' % e.r8(a + 0x14), tr=e.r8(a + 9))


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    M = {'MT': e.find_obj(0x7E01), 'MP': e.find_obj(0x7E02), 'CTRL': e.find_obj(0x7E03)}
    T = {'TELE': e.find_obj(0x7F21), 'PIT': e.find_obj(0x7F22)}
    res['idx'] = dict(M=M, T=T)
    res['before'] = {k: ms(e, i) for k, i in M.items()}; log('before', res['before'])
    hist, last = [], None
    t0 = e.ticks()
    for k in T.values():
        e.w8(addr(k) + 7, e.r8(addr(k) + 7) | 0x80)
    while e.ticks() - t0 < 40:
        s = tuple((ms(e, M['MT'])['hp'], ms(e, M['MT'])['rel'], ms(e, M['MT'])['f14'], ms(e, M['MT'])['pos'],
                   ms(e, M['MP'])['hp'], ms(e, M['MP'])['rel'], ms(e, M['MP'])['pos']))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.002)
    res['send_trace_t_MThp_rel_f14_pos_MPhp_rel_pos'] = hist; log('send', hist)
    res['sent'] = {k: ms(e, i) for k, i in M.items()}; log('sent', res['sent'])
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    n0 = len(find_type(e, T_LIGHTIN))
    e.issue(lambda: cast(e, 0, 3.5, 3.5, sc), 0)
    tk = wait_type(e, T_LIGHTIN, n0, limit=60)
    res['lightning_tick'] = tk
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 30:
        s = (hp(e, M['MT']), hp(e, M['MP']), hp(e, M['CTRL']))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.002)
    res['strike_trace_t_MT_MP_CTRL'] = hist; log('strike', hist)
    res['scroll_power'] = e.r8(addr(sc) + 0x1E)
    res['after'] = {k: ms(e, i) for k, i in M.items()}; log('after', res['after'])
    e.wait_ticks(60)
    res['after60'] = {k: ms(e, i) for k, i in M.items()}; log('after60', res['after60'])
    e.shot('after.png')
    return res
