"""R3_magic_1: life of creatures sent off by pits and teleporters, and their carried items.
(docs/magic.md "Needs an emulator": teleported creature's stay in the table; pit-fallen creature at HP 0.)

Level: blank level 1, party start (6,8). Retail trigger copies (as R2_magic_1), destinations moved:
  TELE7 copy of ttele 10698 at (10.5,4.5) -> level 7 (20.5,20.5); MT7 monster7 penned on it
  TELE2 copy of ttele 10698 at (14.5,4.5) -> level 2 (30.5,8.5);  MT2 monster7 penned on it
  PIT2  copy of tpit 10085  at (10.5,6.5) -> level 2 (4.5,3.5);   MP monster1 on it, carries key K1
  PITS  copy of tpit 10085  at (14.5,6.5) -> level 1 (20.5,12.5); MS monster1 on it, carries key K2
  EXIT  texit at (6.5,12.5) -> retail level 2 (2.25,3.125) (beside level 2's up stairs 10032)
All monsters HP 300, +0x14 = 0. Keys: copies of retail tkey 10540 as carried items (+0x14 bit 0) at
the carrier's position. Member 0 magic level 4 (setup poke) with a LIGHTENING scroll (D = 54);
the scroll's +0x1E is poked back to 50 between casts (setup). Casts are command 8 as the UI builds
it, at map points that may not be visible (the question is about the table, not the click).
Steps: A level start (triggers fire); B LIGHTENING on MT2's destination on level 1 (control);
C all four walk into EXIT -> level 2: trace MP (dies?), K1, MT7, MT2; D LIGHTENING on MT7's
destination on level 2 (third level); E all four take stairs 10032 back up -> level 1: is MT2 still
in the table? strike MT2's and MT7's destinations again."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r3_magic import *  # noqa

IDS = dict(MT7=0x7E01, MP=0x7E02, MT2=0x7E04, MS=0x7E05, K1=0x7E11, K2=0x7E12)
D_MT7, D_MT2, D_MP, D_MS = (20.5, 20.5), (30.5, 8.5), (4.5, 3.5), (20.5, 12.5)


def level():
    lv = Level()
    lv.start = (6, 8)
    tele, pit = retail_record(id=10698), retail_record(id=10085)
    lv.add(rec(tele, x16=cell(D_MT7[0]), x18=cell(D_MT7[1]), x12=6, x26=0x7F21), 10.5, 4.5)
    lv.add(rec(tele, x16=cell(D_MT2[0]), x18=cell(D_MT2[1]), x12=1, x26=0x7F23), 14.5, 4.5)
    lv.add(rec(pit, x16=cell(D_MP[0]), x18=cell(D_MP[1]), x12=1, x26=0x7F22), 10.5, 6.5)
    lv.add(rec(pit, x16=cell(D_MS[0]), x18=cell(D_MS[1]), x12=0, x26=0x7F24), 14.5, 6.5)
    m7, m1 = retail_record('monster7'), retail_record('monster1')
    lv.add(rec(penned(m7, 10.5, 4.5, 300, IDS['MT7']), x14=(0, 1)))
    lv.add(rec(penned(m7, 14.5, 4.5, 300, IDS['MT2']), x14=(0, 1)))
    lv.add(carrier(m1, 10.5, 6.5, 300, IDS['MP'], IDS['K1'], x14=(0, 1)))
    lv.add(carried_key(10.5, 6.5, IDS['K1'], IDS['MP']))
    lv.add(carrier(m1, 14.5, 6.5, 300, IDS['MS'], IDS['K2'], x14=(0, 1)))
    lv.add(carried_key(14.5, 6.5, IDS['K2'], IDS['MS']))
    lv.add_exit(6.5, 12.5, 2, (2.25, 3.125))
    lv.add(scroll(9, 0x7F01), 7.5, 9.5)
    return lv


def strike(e, log, at, watch, tag):
    sc = e.find_obj(0x7F01)
    e.w8(addr(sc) + 0x1E, 50)
    if hand(e, 0) != sc:
        give(e, 0, sc)
    n0 = len(find_type(e, T_LIGHTIN))
    before = {k: (hp(e, e.find_obj(IDS[k])) if e.find_obj(IDS[k]) is not None else None) for k in watch}
    ok = e.issue(lambda: cast(e, 0, at[0], at[1], sc), 0)
    tk = wait_type(e, T_LIGHTIN, n0, limit=60)
    e.wait_ticks(20)
    after = {k: (hp(e, e.find_obj(IDS[k])) if e.find_obj(IDS[k]) is not None else None) for k in watch}
    r = dict(level=level_no(e), at=at, issued=ok, lightning_tick=tk, hp_before=before, hp_after=after,
             scroll_power=e.r8(addr(sc) + 0x1E))
    log(tag, r)
    return r


def trace(e, keys, n, log, tag):
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        st = by_id(e, {k: IDS[k] for k in keys})
        s = tuple((None if v is None else (v['t'], v['pos'], v['rel'], v['hp'], v['st'], v['scr'], v['f14']))
                  for v in st.values())
        if s != last:
            hist.append((e.ticks(), level_no(e)) + s); last = s
        time.sleep(0.002)
    log(tag, keys, hist)
    return dict(keys=keys, trace=hist)


def run(e, log):
    res = {}
    res['A_trace'] = trace(e, ['MT7', 'MT2', 'MP', 'MS', 'K1', 'K2'], 60, log, 'A')
    tough(e)
    set_magic(e, 0, 4)
    res['A_state'] = by_id(e, IDS); log('A state', res['A_state'])
    res['B_strike_MT2_on_L1'] = strike(e, log, D_MT2, ['MT2', 'MT7'], 'B')
    res['B_state'] = by_id(e, IDS)
    e.shot('B.png')
    t = walk_all(e, 6.5, 12.5, log)
    res['C_switch_tick'] = t; log('C switch', t, level_no(e))
    res['C_trace'] = trace(e, ['MP', 'K1', 'MT7', 'MT2', 'MS', 'K2'], 80, log, 'C')
    res['C_state'] = by_id(e, IDS); log('C state', res['C_state'])
    res['C_party'] = [pos(e, m) for m in range(4)]
    e.shot('C_level2.png')
    tough(e)
    res['D_strike_MT7_on_L2'] = strike(e, log, D_MT7, ['MT7', 'MT2', 'MP'], 'D')
    t = walk_all(e, 1.5, 0.5, log)
    res['E_switch_tick'] = t; log('E switch', t, level_no(e))
    e.wait_ticks(40)
    res['E_state'] = by_id(e, IDS); log('E state', res['E_state'])
    res['E_party'] = [pos(e, m) for m in range(4)]
    e.shot('E_level1.png')
    if level_no(e) == 1:
        tough(e)
        res['E_strike_MT2_on_L1'] = strike(e, log, D_MT2, ['MT2', 'MT7'], 'E MT2')
        res['E_strike_MT7_on_L1'] = strike(e, log, D_MT7, ['MT2', 'MT7'], 'E MT7')
    res['end_state'] = by_id(e, IDS)
    return res
