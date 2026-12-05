"""M7: the uninitialised +0x2E (low byte of HP at the last tick) makes a monster with a hurt sound
play it with probability 1/2 on its first AI tick, without being hit.
Part A: six tmummy present from the level start (retail +0x2E = 0), in a box (44..49, 4..9) the
  party never enters (so no alert sound): read the effect counter and +0x2E after boot.
Part B: six tanubis stored hidden (+0x2E = 0) in a box (44..49, 20..25), shown after the level has
  settled (as a gate's "show" spawns them). The effect counter sfx_play_count ($28456, ++ per effect
  actually played) counts grunts; the party stands still, so nothing else makes sounds.
  Repeated: +0x2E poked back to 0 on all six (setup), so each round is another 'first tick'."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, show, snap, SFX_COUNT, SFX_MUTE

A = [0x7F10 + k for k in range(6)]
B = [0x7F20 + k for k in range(6)]


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.room(44, 4, 49, 9)
    lv.room(44, 20, 49, 25)
    lv.start = (12, 17)
    for k, id_ in enumerate(A):
        lv.add(monster('tmummy', 44.5 + k % 3 * 2, 4.5 + k // 3 * 3, id_, hp=0x1E, terr=(44, 4, 6, 6),
                       state=0, hp2e=0, hidden=False, sight=0x10, aggr=0))
    for k, id_ in enumerate(B):
        lv.add(monster('tanubis', 44.5 + k % 3 * 2, 20.5 + k // 3 * 3, id_, hp=0x79, terr=(44, 20, 6, 6),
                       state=0, hp2e=0, sight=0x40, aggr=0x99))
    return lv


def run(e, log):
    out = {}
    out['A_sfx_count_after_boot'] = e.r16(SFX_COUNT)
    out['A_mute_now'] = e.r8(SFX_MUTE)
    out['A_2e'] = [snap(e, e.find_obj(i))['hp2e'] for i in A]
    log('A', out)
    e.wait_ticks(50)
    e.set_warp(False)
    rounds = []
    for rnd in range(6):
        if rnd:
            for i in B:
                e.w8(e.obj_addr(e.find_obj(i)) + 0x2E, 0)
        else:
            show(e, B)
        c0 = e.r16(SFX_COUNT)
        t0 = e.ticks()
        e.wait_ticks(12)
        c1 = e.r16(SFX_COUNT)
        st = [snap(e, e.find_obj(i))['hp2e'] for i in B]
        e.wait_ticks(30)
        c2 = e.r16(SFX_COUNT)
        rounds.append(dict(t=t0, grunts=c1 - c0, later=c2 - c1, hp2e=st))
        log(f'round {rnd} t{t0}: effects in 12 ticks {c1 - c0}, in the next 30 {c2 - c1}, +0x2E {st}')
    e.set_warp(True)
    out['B_rounds'] = rounds
    out['B_total_grunts'] = sum(r['grunts'] for r in rounds)
    out['B_samples'] = 6 * len(rounds)
    return out
