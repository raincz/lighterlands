"""R2-sound 1: on a retail level, how many sliding-door sounds survive the footstep repeat filter?

Retail level 1 (Level.from_retail(1), start (12,17), so the frame load is a real level's) plus one
sliding door (retail tsdoor 11074) out of the way. Per trial: wait until the leader stands still
(walk script left, so the next walk restarts the script at position 0), wait a random 0-0.6 s, walk
2 cells (hop list of R1_sound_2r), and 5 ticks into the walk request a toggle on the door by
setting its +0x14 bit 6 (what a gate's toggle action does). The door plays effect 0 on its own
next tick (period 3, +0x10 = 2); the repeat filter drops it if any effect came < 10 frames before.

Polled every ~2 ms: tick, sfx_frames_since, sfx_play_count, door +0x14/+0x0A. Per tick we get the
play-count delta; footstep ticks are those with a request while walking. The door's sound tick
is the tick its animating bit (+0x14 bit 1) comes on; it was heard iff that tick's play-count delta
exceeds the footsteps in that tick."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
import _r1_sound as rs

DOOR = 0x7C10
WARP = True


def level():
    lv = Level.from_retail(1)
    lv.start = (12, 17)
    lv.add(retail_record(id=11074), 60.5, 30.5, x26=DOOR)
    return lv


def poll(e, L, D, secs):
    out = []
    t0 = time.time()
    while time.time() - t0 < secs:
        a = e.rd(0x283F0, 2); c = e.rd(0x28456, 2)
        out.append((e.ticks(), int.from_bytes(a, 'big'), int.from_bytes(c, 'big'),
                    e.r8(D + 0x14), e.r16(D + 0x0A), e.r8(e.obj_addr(L) + 0x1C)))
        time.sleep(0.002)
    return out


def analyse(samples):
    """-> per-tick list of (tick, n_requests_seen, play_delta, door_anim_on, min frames_since before drop)"""
    ticks = {}
    prev = samples[0]
    for s in samples[1:]:
        t = s[0]
        d = ticks.setdefault(t, dict(req=0, play=0, door=False, gap=None, script=s[5]))
        if s[1] < prev[1] or s[2] != prev[2]:
            d['req'] += 1
            d['gap'] = prev[1]
        d['play'] += (s[2] - prev[2]) & 0xFFFF
        if (s[3] & 2) and not (prev[3] & 2):
            d['door'] = True
        prev = s
    return ticks


def run(e, log):
    L = e.r16(rs.pb.LEADER)
    D = e.obj_addr(e.find_obj(DOOR))
    x0, y0 = e.pos(L)
    log('leader', L, 'at', (x0, y0), 'footsteps', hex(e.r8(rs.FOOTSTEPS)), 'door rec', e.rd(D, 48).hex())
    rs.pb.panel_button(e, L, 2); time.sleep(0.3)
    e.set_warp(False); time.sleep(0.5)
    hops = [(x0 + 2, y0), (x0 + 2, y0 + 2), (x0, y0 + 2), (x0, y0), (x0 - 2, y0), (x0 - 2, y0 - 2), (x0, y0 - 2), (x0, y0)]
    rnd = random.Random(1)
    trials = []
    for k in range(int(os.environ.get('R2S1_TRIALS', '36'))):
        a = e.obj_addr(L)
        # stand still: script 0 and position unchanged for 3 ticks
        last = None; same = 0
        t_wait = time.time()
        while same < 3 and time.time() - t_wait < 20:
            p = (e.pos(L), e.r8(a + 0x1C))
            same = same + 1 if p == last and p[1] == 0 else 0
            last = p
            e.wait_ticks(1)
        time.sleep(rnd.uniform(0, 0.6))
        t_start = e.ticks()
        e.walk(L, *hops[k % len(hops)])
        samples = []
        samples += poll(e, L, D, 0.0)
        # 5 ticks into the walk, request the door toggle
        while e.ticks() - t_start < 5:
            samples += poll(e, L, D, 0.01)
        t_poke = e.ticks()
        e.w8(D + 0x14, e.r8(D + 0x14) | 0x40)
        samples += poll(e, L, D, 1.2)
        ticks = analyse(samples)
        tl = sorted(ticks)
        fsteps = [t for t in tl if ticks[t]['req'] and not ticks[t]['door']]
        dt = [t for t in tl if ticks[t]['door']]
        rec = dict(k=k, t_start=t_start, t_poke=t_poke, footsteps=fsteps, door_tick=dt,
                   per_tick={t: (ticks[t]['req'], ticks[t]['play'], ticks[t]['gap'], ticks[t]['script']) for t in tl})
        if dt:
            T = dt[0]
            prevf = [t for t in fsteps if t < T]
            lastf = prevf[-1] if prevf else None
            # a footstep in the door's own tick: predicted from the 3-tick cadence
            same_tick_step = lastf is not None and (T - lastf) % 3 == 0 and ticks[T]['script'] == 1 \
                and len(prevf) >= 2
            fs_in_T = 1 if (lastf is not None and (T - lastf) == 3 and len(prevf) >= 1 and ticks[T]['script'] == 1) else 0
            heard = ticks[T]['play'] - fs_in_T
            rec.update(since_step=(T - lastf) if lastf is not None else None, gap=ticks[T]['gap'],
                       play=ticks[T]['play'], fs_in_T=fs_in_T, heard=heard)
        log(rec)
        trials.append(rec)
    e.set_warp(True)
    from collections import Counter
    summ = Counter()
    for r in trials:
        if 'heard' in r:
            ph = r['since_step'] % 3 if r['since_step'] is not None else None
            summ[(ph, r['heard'] > 0)] += 1
    return dict(n=len(trials), by_phase_heard=sorted((str(k), v) for k, v in summ.items()),
                trials=[(r['k'], r.get('since_step'), r.get('gap'), r.get('play'), r.get('fs_in_T'),
                         r.get('heard')) for r in trials])
