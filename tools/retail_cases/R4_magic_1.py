"""R4_magic_1 (docs/magic.md "Needs an emulator": save/load of off-level creatures).

Code read: game_save ($159E8) sets level_pack_all_flag; level_store_objects ($1320) ->
level_pack_objects ($100A) keeps off-level records (pack_offlevel_objects $1240) and makes +0x1B
absolute ($12D4); with the flag set, level_store_all ($13B8) crunches every record 4..N, off-level
ones included, into the current level's bank. A load then unpacks that bank and rebases +0x1B
($12FA). So the teleported creature should come back with the current level, still off-level and
still exposed (while its module is loaded), and later be stored with its own level.

Level: as R3_magic_1 (blank level 1, start (6,8)), only the two teleporter copies:
  TELE7 copy of ttele 10698 at (10.5,4.5) -> level 7 (20.5,20.5); MT7 monster7 penned on it
  TELE2 copy of ttele 10698 at (14.5,4.5) -> level 2 (30.5,8.5);  MT2 monster7 penned on it
  MC    monster7 penned at (18.5,10.5): stays on level 1 so the monster7 module is loaded there
  EXIT  texit at (6.5,12.5) -> retail level 2 (2.25,3.125)
Member 0 magic level 4, LIGHTENING scroll (D = 54), power poked back to 50 between casts.
Steps: A triggers fire; B save on level 1 + load; C strike MT7's and MT2's destinations on level 1;
D exit to level 2 (MT2 should become ordinary there); E save on level 2 + load, strike MT7's
destination on level 2; F stairs back to level 1: MT2 gone (stored with level 2), MT7 present.

    .venv/bin/python tools/retail_cases/R4_magic_1.py --slot 20 --work DIR
"""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from _r3_magic import *  # noqa
import _r1_party as r1  # noqa: E402
import R1_party_5 as p5  # noqa: E402  (save/load UI sequence)

SAVE_DISK = True
IDS = dict(MT7=0x7E01, MT2=0x7E04, MC=0x7E06)
D_MT7, D_MT2 = (20.5, 20.5), (30.5, 8.5)


def level():
    lv = Level()
    lv.start = (6, 8)
    tele = retail_record(id=10698)
    lv.add(rec(tele, x16=cell(D_MT7[0]), x18=cell(D_MT7[1]), x12=6, x26=0x7F21), 10.5, 4.5)
    lv.add(rec(tele, x16=cell(D_MT2[0]), x18=cell(D_MT2[1]), x12=1, x26=0x7F23), 14.5, 4.5)
    m7 = retail_record('monster7')
    lv.add(rec(penned(m7, 10.5, 4.5, 300, IDS['MT7']), x14=(0, 1)))
    lv.add(rec(penned(m7, 14.5, 4.5, 300, IDS['MT2']), x14=(0, 1)))
    lv.add(rec(penned(m7, 18.5, 10.5, 300, IDS['MC']), x14=(0, 1)))
    lv.add_exit(6.5, 12.5, 2, (2.25, 3.125))
    lv.add(scroll(9, 0x7F01), 7.5, 9.5)
    return lv


def state(e):
    out = by_id(e, IDS)
    for k, v in out.items():
        if v is not None:
            v['mod'] = '%08x' % e.r32(addr(v['i']) + 0x0C)
    return out


def strike(e, log, at, tag):
    sc = e.find_obj(0x7F01)
    e.w8(addr(sc) + 0x1E, 50)
    if hand(e, 0) != sc:
        give(e, 0, sc)
    n0 = len(find_type(e, T_LIGHTIN))
    before = state(e)
    ok = e.issue(lambda: cast(e, 0, at[0], at[1], sc), 0)
    tk = wait_type(e, T_LIGHTIN, n0, limit=60)
    e.wait_ticks(20)
    after = state(e)
    r = dict(level=level_no(e), at=at, issued=ok, lightning_tick=tk,
             hp={k: (None if before[k] is None else before[k]['hp'],
                     None if after[k] is None else after[k]['hp']) for k in IDS},
             scroll_power=e.r8(addr(e.find_obj(0x7F01)) + 0x1E))
    log(tag, r)
    return r


def save_load(e, log, tag):
    p5.open_inventory(e)
    e.click_at(*p5.DISK_BUTTON); time.sleep(1.5)
    e.key('F6'); time.sleep(1)
    e.click_at(*p5.SAVE_BTN); time.sleep(4)
    e.click_at(*p5.DLG_LEFT); time.sleep(4)
    e.click_at(*p5.RETRY); time.sleep(10)
    e.shot(f'{tag}-saved.png')
    e.key('Return'); time.sleep(1.5)
    st_saved = state(e)
    log(tag, 'after save', st_saved)
    # scramble in RAM so the post-load state must come from saved.dat
    for k in ('MT7', 'MT2'):
        v = st_saved.get(k)
        if v is not None:
            e.w16(addr(v['i']) + 0x20, 111)
    e.set_warp(False); time.sleep(1)
    ld = p5.do_load(e, log, f'{tag}-load', True)
    for _ in range(3):
        time.sleep(1.5); e.key('Return')
    e.set_warp(True)
    e.wait_ticks(2)
    st = state(e)
    log(tag, 'after load', ld, st, 'level', level_no(e), 't', e.ticks())
    return dict(after_save=st_saved, load=ld, after_load=st, level=level_no(e), t=e.ticks())


def run(e, log):
    res = {}
    e.wait_ticks(60)
    res['A'] = state(e); log('A', res['A'])
    res['B'] = save_load(e, log, 'B')
    e.wait_ticks(40)
    res['B_40'] = state(e); log('B+40', res['B_40'])
    tough(e); set_magic(e, 0, 4)
    res['C_MT7_on_L1'] = strike(e, log, D_MT7, 'C MT7')
    res['C_MT2_on_L1'] = strike(e, log, D_MT2, 'C MT2')
    t = walk_all(e, 6.5, 12.5, log)
    res['D_switch'] = t
    e.wait_ticks(60)
    res['D'] = state(e); log('D', t, level_no(e), res['D'])
    res['E'] = save_load(e, log, 'E')
    e.wait_ticks(40)
    res['E_40'] = state(e); log('E+40', res['E_40'])
    tough(e); set_magic(e, 0, 4)
    res['E_MT7_on_L2'] = strike(e, log, D_MT7, 'E MT7')
    t = walk_all(e, 1.5, 0.5, log)
    res['F_switch'] = t
    e.wait_ticks(40)
    res['F'] = state(e); log('F', t, level_no(e), res['F'])
    e.shot('F_level1.png')
    if level_no(e) == 1:
        tough(e); set_magic(e, 0, 4)
        res['F_MT7_on_L1'] = strike(e, log, D_MT7, 'F MT7')
    return res


if __name__ == '__main__':
    r1.main(sys.modules[__name__])
