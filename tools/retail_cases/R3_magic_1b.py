"""R3_magic_1b: rerun of R3_magic_1 with the last step changed: after the round trip (level 1 ->
2 -> 1) LIGHTENING is cast on MT7's destination first, then on MT2's, with the lightning objects
(type 45) and MT7's HP traced tick by tick. Same level and setup as R3_magic_1."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from R3_magic_1 import *  # noqa
import R3_magic_1 as base

level = base.level


def lstrike(e, log, at, tag):
    sc = e.find_obj(0x7F01)
    e.w8(addr(sc) + 0x1E, 50)
    if hand(e, 0) != sc:
        give(e, 0, sc)
    mt7 = e.find_obj(IDS['MT7'])
    ok = e.issue(lambda: cast(e, 0, at[0], at[1], sc), 0)
    hist, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 50:
        s = (tuple((i, typ(e, i), pos(e, i), e.r8(addr(i) + 0x1B)) for i in find_type(e, T_LIGHTIN)),
             hp(e, mt7), e.r8(addr(sc) + 0x1E), e.r8(addr(0) + 0x1C), e.nobj())
        if s != last:
            hist.append((e.ticks(),) + s); last = s
        time.sleep(0.002)
    r = dict(at=at, issued=ok, mt7=ostate(e, mt7), trace_t_lightins_mt7hp_power_m0script_nobj=hist)
    log(tag, r)
    return r


def run(e, log):
    res = {}
    e.wait_ticks(5)
    tough(e); set_magic(e, 0, 4)
    res['A_state'] = by_id(e, IDS); log('A', res['A_state'])
    res['C_switch'] = walk_all(e, 6.5, 12.5, log)
    e.wait_ticks(40)
    res['C_state'] = by_id(e, IDS); log('C', res['C_state'])
    res['E_switch'] = walk_all(e, 1.5, 0.5, log)
    e.wait_ticks(40)
    res['E_state'] = by_id(e, IDS); log('E', res['E_state'])
    tough(e)
    res['E1_MT7'] = lstrike(e, log, D_MT7, 'E1')
    e.wait_ticks(30)
    res['E2_MT7_again'] = lstrike(e, log, D_MT7, 'E2')
    res['objs'] = e.objs(); log('\n'.join(res['objs']))
    e.shot('E.png')
    return res
