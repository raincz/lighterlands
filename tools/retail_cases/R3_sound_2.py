"""R3-sound 2 (Shadowlands Amiga SKR): is the door-vs-footstep phase of R2-sound 1 biased?

R2-sound 1 split 45 walk starts 11/20/14 over the three phases (door tick - last footstep, mod 3).
This reruns R2_sound_1's procedure unchanged (same level, door, hops, door toggle 5 ticks into the
walk) with a wider random wait before each walk (0-1.5 s instead of 0-0.6 s, about 0-18 ticks)
and 90 trials, and keeps each trial's walk-start tick, first footstep and door tick, so the phase
can be split into its two parts: the door's own 3-tick cycle (door tick mod 3) and the walk start
(t_start mod 3; the first footstep is walk + 5)."""
import os, sys, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
R2 = importlib.import_module('R2_sound_1')

WARP = True
level = R2.level


class _Wide(random.Random):
    def uniform(self, a, b):
        return super().uniform(0, 1.5)


class _RandomModule:
    Random = _Wide


def run(e, log):
    os.environ['R2S1_TRIALS'] = '90'
    R2.random = _RandomModule
    recs = []

    def mylog(*x):
        if len(x) == 1 and isinstance(x[0], dict) and 'k' in x[0]:
            r = x[0]
            recs.append(r)
            log({k: r.get(k) for k in ('k', 't_start', 't_poke', 'footsteps', 'door_tick', 'since_step',
                                       'gap', 'play', 'fs_in_T', 'heard')})
        else:
            log(*x)
    res = R2.run(e, mylog)
    from collections import Counter
    door_mod = Counter(r['door_tick'][0] % 3 for r in recs if r['door_tick'])
    start_mod = Counter(r['t_start'] % 3 for r in recs)
    first_step = Counter(r['footsteps'][0] - r['t_start'] for r in recs if r['footsteps'])
    phase = Counter(((r['door_tick'][0] - r['t_start'] - 5) % 3, (r.get('heard') or 0) > 0)
                    for r in recs if r['door_tick'])
    gaps = Counter(b['t_start'] - a['t_start'] for a, b in zip(recs, recs[1:]))
    out = dict(n=len(recs), door_tick_mod3=sorted(door_mod.items()), t_start_mod3=sorted(start_mod.items()),
               first_step_after_walk=sorted(first_step.items()),
               phase_door_minus_first_step_heard=sorted((str(k), v) for k, v in phase.items()),
               start_gaps=sorted(gaps.items()), r2_summary=res['by_phase_heard'])
    log(out)
    return out
