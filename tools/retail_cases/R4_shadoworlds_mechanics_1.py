"""R4-1: does lever 10628 (door 10598, strips 11102-11104) draw roamer monster6 10914 to the idle party
in file 05's corridor, or is the early arrival (R3-3: 630-730 ticks after the lever in 2 of 3 runs) just
the RNG stream?

Setup: the party is sent from level 11 to level index 4 (file 05) at (27.5, 19.5) by a retargeted
teleporter; a UAE memwatch stops the emulation at the cur_level write and both RNG states are poked
(env R4_SEED_M monster_rng_state $17F10, R4_SEED_R rng_state $3E77E), so every run starts file 05
from the same stream. Env R4_PODS=hide: the four pods are hidden as soon as the level's objects are loaded (so no alien
draws from the RNG). Env R4_LEVER=1: lever 10628 is used through the use queue R4_LEVER_T ticks after
arrival. Party HP held >= 150. Every change of cell / AI state / target of the free roamers is
recorded until R4_N ticks or until a roamer is in melee (state 7) with the party for 50 ticks."""
import os, struct, time
from _r4_shadoworlds_mechanics import seeded_goto, track, hp

SEED_M = int(os.environ.get('R4_SEED_M', '12345678'), 16)
SEED_R = int(os.environ.get('R4_SEED_R', '9ABCDEF0'), 16)
PODS = os.environ.get('R4_PODS', 'keep')
LEVER = os.environ.get('R4_LEVER', '0') == '1'
LEVER_T = int(os.environ.get('R4_LEVER_T', '20'))
N = int(os.environ.get('R4_N', '4000'))
ROAM = [10903, 10904, 10914, 10915, 10916]
POD_IDS = [11098, 11099, 11100, 11101]


def run(e, log):
    def on_break(e):
        if PODS == 'hide':
            for pid in POD_IDS:
                k = e.find_obj(pid)
                if k is None:
                    log('pod', pid, 'not loaded yet at the break')
                    continue
                t = e.s16(e.obj_addr(k))
                if t >= 0:
                    e.w16(e.obj_addr(k), ~t & 0xFFFF)
        log('objects loaded at break:', {i: e.find_obj(i) for i in ROAM + POD_IDS})
    hit = seeded_goto(e, 4, 27.5, 19.5, SEED_M, SEED_R, log=log, on_break=on_break)
    T0 = hit
    if PODS == 'hide':                      # the level's objects are loaded after the cur_level write
        e.wait_until(lambda: all(e.find_obj(p) is not None for p in POD_IDS), timeout=30, poll=0.01)
        for pid in POD_IDS:
            a = e.obj_addr(e.find_obj(pid)); t = e.s16(a)
            if t >= 0:
                e.w16(a, ~t & 0xFFFF)
        log(f'pods hidden at tick {e.ticks() - T0}')
    log(f'arrival tick {T0}, now {e.ticks()}; pods', [e.s16(e.obj_addr(e.find_obj(p))) for p in POD_IDS])
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 250)
    state = dict(lever=None, melee=None)

    def on_poll(t):
        if LEVER and state['lever'] is None and t >= LEVER_T:
            e.use(e.find_obj(10628)); state['lever'] = t
            log(f't{t} lever used')
        for m in range(4):
            if 0 < hp(e, m) < 150:
                e.w16(e.obj_addr(m) + 0x20, 250)

    def stop(t):
        k = e.find_obj(10914)
        if k is not None and e.obj(k)[0x29] == 7 and e.obj(k)[0x2B] < 4:
            if state['melee'] is None:
                state['melee'] = t
                log(f't{t} roamer 10914 in melee, target {e.obj(k)[0x2B]}')
        return state['melee'] is not None and t - state['melee'] > 50
    hist = track(e, ROAM, N, T0, log, on_poll=on_poll, stop=stop)
    e.shot('r4-1-end.png')
    for i in ROAM:
        log(f'id {i}: {len(hist[i])} changes; first 60:', hist[i][:60])
    final = {}
    for i in ROAM:
        k = e.find_obj(i)
        final[i] = (tuple(round(v, 2) for v in e.pos(k)), e.obj(k)[0x29]) if k is not None else None
    return dict(seed_m=f'{SEED_M:08X}', seed_r=f'{SEED_R:08X}', pods=PODS, lever=LEVER, lever_t=state['lever'],
                melee_10914=state['melee'], ticks=e.ticks() - T0, final=final,
                h10914=hist[10914], h10915=hist[10915])
