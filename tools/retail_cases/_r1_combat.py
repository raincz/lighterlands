"""Helpers for the R1 combat cases: per-member blow accounting from combat XP.
A blow adds 20 combat XP; a hit adds 2*damage more in the same call. With to-hit 99 (combat level
40) a blow worth exactly 20 is, with ~99 % certainty, a swing at nothing (air swing)."""
import time, struct


def watch_blows(e, members, n_ticks, extra=None, poll=0.002):
    """Poll members' XP/positions/scripts for n_ticks. Returns per member: list of blows
    (tick, xp_delta, x, y, scr_after) and position-change events (tick, x, y, scr)."""
    xp = {m: e.r16(e.ctrl(m) + 0x36) for m in members}
    pos = {m: e.rd(e.obj_addr(m) + 2, 4) for m in members}
    blows = {m: [] for m in members}
    moves = {m: [] for m in members}
    ext = []
    last_ext = None
    t0 = e.ticks()
    while e.ticks() - t0 < n_ticks:
        t = e.ticks()
        for m in members:
            a = e.obj_addr(m)
            x = e.r16(e.ctrl(m) + 0x36)
            if x != xp[m]:
                d = (x - xp[m]) & 0xFFFF
                if d < 0x8000:
                    x2, y2 = struct.unpack('>HH', e.rd(a + 2, 4))
                    if blows[m] and t - blows[m][-1][0] <= 2:      # the 2*damage add of the same blow
                        b = blows[m][-1]
                        blows[m][-1] = (b[0], b[1] + d, x2, y2, e.r16(a + 0x1C), e.r8(a + 8))
                    else:
                        blows[m].append((t, d, x2, y2, e.r16(a + 0x1C), e.r8(a + 8)))
                xp[m] = x
            p = e.rd(a + 2, 4)
            if p != pos[m]:
                x2, y2 = struct.unpack('>HH', p)
                moves[m].append((t, x2, y2, e.r16(a + 0x1C)))
                pos[m] = p
        if extra:
            v = extra()
            if v != last_ext:
                ext.append((t, v)); last_ext = v
        time.sleep(poll)
    return blows, moves, ext


def summarise(blows, moves):
    out = {}
    for m in blows:
        b = blows[m]
        hits = sum(1 for x in b if x[1] > 20)
        air = [x for x in b if x[1] == 20]
        first = b[0][0] if b else None
        mv = [x for x in moves[m] if first is not None and x[0] > first]
        out[m] = {'blows': len(b), 'hits': hits, 'xp20_only': len(air), 'air': [(x[0], hex(x[2]), hex(x[3]), x[5]) for x in air][:12],
                  'hit_pos': sorted(set((hex(x[2]), hex(x[3]), x[5]) for x in b if x[1] > 20))[:6],
                  'moves_after_first_blow': len(mv), 'move_ticks': [x[0] for x in mv][:30],
                  'gaps': sorted(set(b[i + 1][0] - b[i][0] for i in range(len(b) - 1)))[:20]}
    return out
