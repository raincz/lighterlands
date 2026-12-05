"""E1: RNG seeding. The LFSR state $35376 is read as soon as the quick-start game ticks; its
distance in LFSR steps from the power-on seed is computed. Then (at real speed, polling every
~2 ms) the state is recorded at every game tick, so two runs can be compared tick by tick:
identical sequences mean an idle quick-start game is deterministic.

Found with a memwatch (see harness notes): the startup code at $17B44 copies $6E3C6..$7D150 over
the save block $35296 (image bytes $4E7EE.., moved up by the $17B3E copy), which sets the RNG
to $89ABCDEF (image $4E8CE); the $DFF0BFF0 at $35376 in the image is dead."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _emulator import RNG, lfsr_distance

SEED = 0x89ABCDEF



def run(e, log):
    t0, x0 = e.ticks(), e.r32(RNG)
    d0 = lfsr_distance(SEED, x0)
    log(f'first sample: tick {t0} rng {x0:08x}, {d0} steps from $89ABCDEF')
    e.set_warp(False)          # boot needs warp (harness); record at real speed
    seq = {}
    last_t = None
    t_end = time.time() + 40
    while time.time() < t_end:
        t, x = e.ticks(), e.r32(RNG)
        if t != last_t:
            seq[t] = x; last_t = t
        time.sleep(0.002)
    ticks = sorted(seq)
    # draws per tick (from the tick snapshot to the next)
    per = []
    for a, b in zip(ticks, ticks[1:]):
        if b == a + 1:
            per.append(lfsr_distance(seq[a], seq[b], limit=10000))
    log('per-tick draws (first 60):', per[:60])
    out = os.path.join(e.work, 'rng_by_tick.txt')
    open(out, 'w').write(''.join(f'{t} {seq[t]:08x}\n' for t in ticks))
    return {'tick0': t0, 'rng0': f'{x0:08x}', 'steps_from_seed': d0, 'ticks_recorded': len(ticks),
            'first_tick': ticks[0], 'last_tick': ticks[-1], 'per_tick_draws_head': per[:30]}
