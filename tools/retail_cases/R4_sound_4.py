"""R4-sound 4 (Shadowlands Amiga SKR): is a sliding-door sound due before the walk's first footstep
(walk command + 0..4 ticks) heard?

Procedure of R2_sound_1 / R3_sound_2 (retail level 1, start (12,17), retail tsdoor 11074 out of the
way, leader stands still for 3 ticks, then a random 0-1.5 s wait, then a 2-cell walk), but the door
toggle (+0x14 bit 6) is requested 0, 1 or 2 ticks after the walk command instead of 5, so the door's
own tick (every 3rd tick) falls before the first footstep (walk + 5). Per trial: walk-start tick,
footstep ticks, door sound tick, frames since the previous request at the door tick, and whether
the play count rose for it."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
R2 = importlib.import_module('R2_sound_1')
rs = R2.rs

WARP = True
level = R2.level


def run(e, log):
    L = e.r16(rs.pb.LEADER)
    D = e.obj_addr(e.find_obj(R2.DOOR))
    x0, y0 = e.pos(L)
    log('leader', L, 'at', (x0, y0), 'footsteps', hex(e.r8(rs.FOOTSTEPS)))
    rs.pb.panel_button(e, L, 2); time.sleep(0.3)
    e.set_warp(False); time.sleep(0.5)
    hops = [(x0 + 2, y0), (x0 + 2, y0 + 2), (x0, y0 + 2), (x0, y0), (x0 - 2, y0), (x0 - 2, y0 - 2), (x0, y0 - 2), (x0, y0)]
    rnd = random.Random(4)
    trials = []
    for k in range(int(os.environ.get('R4S4_TRIALS', '45'))):
        off = k % 3
        a = e.obj_addr(L)
        last = None; same = 0; t_wait = time.time()
        while same < 3 and time.time() - t_wait < 20:
            p = (e.pos(L), e.r8(a + 0x1C))
            same = same + 1 if p == last and p[1] == 0 else 0
            last = p
            e.wait_ticks(1)
        time.sleep(rnd.uniform(0, 1.5))
        t_start = e.ticks()
        e.walk(L, *hops[k % len(hops)])
        samples = R2.poll(e, L, D, 0.0)
        while e.ticks() - t_start < off:
            samples += R2.poll(e, L, D, 0.005)
        t_poke = e.ticks()
        e.w8(D + 0x14, e.r8(D + 0x14) | 0x40)
        samples += R2.poll(e, L, D, 1.2)
        ticks = R2.analyse(samples)
        tl = sorted(ticks)
        fsteps = [t for t in tl if ticks[t]['req'] and not ticks[t]['door']]
        dt = [t for t in tl if ticks[t]['door']]
        rec = dict(k=k, off=off, t_start=t_start, t_poke=t_poke, footsteps=fsteps, door_tick=dt)
        if dt:
            T = dt[0]
            fs_in_T = 1 if T in fsteps or (ticks[T]['req'] > 1) else 0
            rec.update(door_after_walk=T - t_start, gap=ticks[T]['gap'], req=ticks[T]['req'],
                       play=ticks[T]['play'], first_step_after_walk=(fsteps[0] - t_start) if fsteps else None,
                       heard=ticks[T]['play'] - (ticks[T]['req'] - 1))
        log(rec)
        trials.append(rec)
    e.set_warp(True)
    from collections import Counter
    c = Counter((r.get('door_after_walk'), r.get('heard', 0) > 0) for r in trials)
    return dict(n=len(trials), by_door_after_walk=sorted((str(k), v) for k, v in c.items()),
                trials=[(r['k'], r['off'], r.get('door_after_walk'), r.get('first_step_after_walk'), r.get('gap'),
                         r.get('req'), r.get('play'), r.get('heard')) for r in trials])
