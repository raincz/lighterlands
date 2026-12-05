"""T1-T8 (timing) in one run. Every duration is counted in game ticks ($358CA) by polling RAM faster
than the game ticks (warp on), so each number is exact to the tick. Seconds need the real tick rate:
see E2.py. Setup pokes (not the behaviour under test): magic level ctrl+$3B, scroll power +$1E
restored to 50 between casts, member 0 HP, monsters switched on from hidden, day-phase countdown
(T5 dawn). Everything else runs through the game's own command queue ($33960), built exactly as
the UI builders do.

Results (2026-12-05, slot 10/11; logs in assets/analysis/skr/checks/T/):
  T1 LIGHT: release 24 ticks after the command is taken; rise 4 ticks (8/tick to $20); steady 2240
     (ML 0) / 2560 (ML 1); fade 16 ticks (2/tick).
  T2 FREEZE: +$11 += 170 (ML 3, command injected: the UI refuses FREEZE below ML 4) / 220 (ML 4);
     the monster stands still for that many ticks. The freeze ball spawns 18 ticks after the command
     and freezes 8 ticks later about half a cell from the caster.
  T3 torch: taken lit from the wall at fuel 36, out 3220 ticks later (fuel -1 every 92); light
     $24 -> $20 (fuel 19) -> $16 (15) -> $0E (7) -> 0 (2) -> out (1). The wall torch stays at 36.
  T4 food: -1 every 600 ticks exactly (water every 500); 70 -> 0 in 42000.
  T5 day 16250, dusk 60, night 16250, dawn 60 (phase 1, 2, 3, 0); a new game starts at the
     beginning of day (phase 1).
  T6 command -> effect: FIREBALL object +18, HEAL HP +24, MINE / LIGHTENING object +12, LIGHT +24.
  T7 sword swing every 16 ticks (blow at +11), punch every 14 (blow at +3) against a monster in
     melee; against a monster that never reaches melee each punch is cut short: one every 7.
  T8 party: 0x20 per tick on each axis (8 ticks per cell, straight or diagonal), 1 tick per 45 deg
     turn. Monster: 0x10 per AI tick, AI every +$10 + 1 ticks: 16 / 32 / 48 ticks per cell.
"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _timing import *  # noqa


def level():
    return timing_level()


def member_pos(e, m):
    return struct.unpack('>HH', e.rd(OBJ + 0x30 * m + 2, 4))


def cast_and_watch(e, log, spell, ml, target=None, point=None, n=60):
    """cast `spell` from member 0 at magic level ml; return (command tick, history)"""
    m = 0
    cb = e.ctrl(m)
    e.w8(cb + 0x3B, ml)
    idx = e.find_obj(ID_SCROLL + SPELLS[spell])
    e.w8(OBJ + 0x30 * idx + 0x1E, 50)
    if hand(e, m) != idx * 0x30:
        drop_hand(e, m)
        assert take_item(e, m, idx), f'could not take {spell}'
    wait_idle(e, m)
    x, y = point if point else member_pos(e, target if target is not None else m)
    t_cmd = e.ticks()
    cast(e, m, idx, x, y, target_idx=target)
    return t_cmd, idx


def t1(e, log):
    out = {}
    cb = e.ctrl(0)
    for ml in (0, 1):
        t_cmd, idx = cast_and_watch(e, log, 'LIGHT', ml, target=0)
        def st():
            d = e.rd(cb + 0x6C, 4)
            return (e.r8(cb + 0x2A) & 0x30, d[2])
        seen = []
        def stop(t, s, h):
            if s[1] and not seen:
                seen.append(e.r16(cb + 0x6C))
            return seen and s == (0, 0)
        h = watch(e, st, stop, timeout=600, poll=0.001)
        rel = next(t for t, s in h if s[0] & 0x10)
        full = next(t for t, s in h if s[1] and not s[0])
        fade = next(t for t, s in h if s[0] & 0x20)
        out[f'ML{ml}'] = dict(release=rel - t_cmd, rise=full - rel, steady=fade - full,
                              fade=h[-1][0] - fade, duration_field=seen[0])
        log('T1', ml, out[f'ML{ml}'])
    return out


def t2(e, log):
    out = {}
    drop_hand(e, 0)
    take_item(e, 0, e.find_obj(ID_SCROLL + SPELLS['FREEZE']))      # take first: taking walks back
    walk_to(e, 0, 11.5, 19.5)                                      # FREEZE reaches ~half a cell
    mi = activate(e, ID_FROZEN, territory=((11, 21), (1, 1)), period=1)
    ma = OBJ + 0x30 * mi
    e.wait_ticks(20)
    for ml in (3, 4):
        e.wait_until(lambda: e.r8(ma + 0x11) <= 1, timeout=60)
        t_cmd, idx = cast_and_watch(e, log, 'FREEZE', ml, target=mi, point=member_pos(e, mi))
        def st():
            r = e.rd(ma, 0x30)
            return (r[0x11], r[2:6], r[0x0B])
        hit = []
        def stop(t, s, h):
            if s[0] > 20 and not hit:
                hit.append((t, s[0]))
            return hit and s[0] <= 1 and t - hit[0][0] > 50 and len(h) > 2 and h[-1][1][1] != h[-2][1][1]
        h = watch(e, st, stop, timeout=120, poll=0.001)
        moves = [t for (t0, a), (t, b) in zip(h, h[1:]) if a[1] != b[1] or a[2] != b[2]]
        before = max(t for t in moves if t <= hit[0][0])
        after = min(t for t in moves if t > hit[0][0])
        out[f'ML{ml}'] = dict(freeze=hit[0][1], hit_after_cmd=hit[0][0] - t_cmd, still_ticks=after - before)
        log('T2', ml, out[f'ML{ml}'])
    deactivate(e, mi)
    return out


def t6(e, log):
    out = {}
    walk_to(e, 0, 14.5, 17.5)
    for spell, kind in (('FIREBALL', 0x11), ('HEAL', None), ('MINE', 0x2A), ('LIGHTENING', 0x2D)):
        if spell == 'HEAL':
            e.w16(OBJ + 0x20, 3)
            t_cmd, idx = cast_and_watch(e, log, spell, 4, target=0)
        else:
            t_cmd, idx = cast_and_watch(e, log, spell, 4, point=(cell(20.5), cell(14.5)))
        n0 = sum(1 for i in range(4, e.nobj()) if e.s16(OBJ + 0x30 * i) == kind)
        def st():
            if kind is None:
                return e.r16(OBJ + 0x20)
            return sum(1 for i in range(4, e.nobj()) if e.s16(OBJ + 0x30 * i) == kind)
        h = watch(e, st, lambda t, s, h: len(h) > 1 or t - t_cmd > 60, timeout=60, poll=0.001)
        out[spell] = h[-1][0] - t_cmd
        log('T6', spell, 'effect', out[spell], 'ticks after the command was queued')
        wait_idle(e, 0)
    return out


def t7(e, log):
    out = {}
    cb = e.ctrl(0)
    for mode in ('punch', 'sword'):
        e.w16(OBJ + 0x20, 999)
        if mode == 'punch':
            drop_hand(e, 0)
        else:
            take_item(e, 0, e.find_obj(ID_SWORD))
        fi = activate(e, ID_FIGHTER, period=0, hp=30000)
        fa = OBJ + 0x30 * fi
        e.w16(fa + 2, cell(20.5)); e.w16(fa + 4, cell(21.5))
        e.wait_until(lambda: e.r8(fa + 0x29) == 7, timeout=60)       # monster in melee
        x, y = member_pos(e, fi)
        t_cmd = e.ticks()
        retry_cmd(e, 0, lambda: enqueue(e, 6, 0, x, y, fa, 0), lambda: e.r8(OBJ + 0x15) & 0x10)
        h = watch(e, lambda: (e.r8(OBJ + 0x1C), e.r16(cb + 0x36)), lambda t, s, h: t - t_cmd > 200,
                  timeout=120, poll=0.001)
        starts = [t for (t0, a), (t, b) in zip(h, h[1:]) if b[0] in (2, 0x12) and a[0] not in (2, 0x12)]
        blows = [t for (t0, a), (t, b) in zip(h, h[1:]) if b[1] != a[1]]
        gaps = [b - a for a, b in zip(starts, starts[1:])]
        land = [min(b - s for b in blows if b >= s) for s in starts if any(b >= s for b in blows)]
        out[mode] = dict(cadence=sorted(set(gaps)), blow_after_start=sorted(set(land)), swings=len(starts))
        log('T7', mode, out[mode])
        deactivate(e, fi)                                          # a hidden target cancels the attack
        wait_idle(e, 0)
    return out


def t8(e, log):
    out = {}
    walk_to(e, 0, 10.5, 12.5)
    for name, (tx, ty) in (('east', (18.5, 12.5)), ('diagonal', (14.5, 16.5))):
        t_cmd = e.ticks()
        e.command(0, 0, cell(tx), cell(ty))
        h = watch(e, lambda: (e.rd(OBJ + 2, 4), e.r8(OBJ + 8)),
                  lambda t, s, h: t - t_cmd > 5 and e.r8(OBJ + 0x1C) == 0 and not (e.r8(OBJ + 0x14) & 2),
                  timeout=60, poll=0.001)
        steps = [(t, struct.unpack('>HH', s[0])) for t, s in h]
        d = set()
        for (ta, pa), (tb, pb) in zip(steps, steps[1:]):
            if pa != pb:
                d.add((tb - ta, abs(pb[0] - pa[0]), abs(pb[1] - pa[1])))
        moved = [t for (t, p), (t2, p2) in zip(steps, steps[1:]) if p != p2]
        out[f'party_{name}'] = dict(step_kinds=sorted(d), ticks_moving=moved[-1] - moved[0] if moved else None,
                                    turn_ticks=(moved[0] - t_cmd) if moved else None)
        log('T8', name, out[f'party_{name}'])
    wi = activate(e, ID_WALKER)
    wa = OBJ + 0x30 * wi
    for period in (0, 1, 2):
        e.w8(wa + 0x10, period)
        e.w16(wa + 2, cell(24.5)); e.w16(wa + 4, cell(22.5))
        t0 = e.ticks()
        h = watch(e, lambda: e.rd(wa + 2, 4), lambda t, s, h: t - t0 > 100, timeout=60, poll=0.001)
        mv = [(t, struct.unpack('>HH', s)) for t, s in h]
        gaps = sorted(set(b[0] - a[0] for a, b in zip(mv[1:], mv[2:])))
        stepsz = sorted(set(max(abs(b[1][0] - a[1][0]), abs(b[1][1] - a[1][1])) for a, b in zip(mv, mv[1:])))
        out[f'monster_period{period}'] = dict(ticks_between_steps=gaps, step=stepsz)
        log('T8 monster', period, out[f'monster_period{period}'])
    deactivate(e, wi)
    return out


def t3(e, log):
    walk_to(e, 0, 13.5, 11.5)
    drop_hand(e, 0)
    ti, wi = e.find_obj(ID_TORCH), e.find_obj(ID_TORCH_WALL)
    assert take_item(e, 0, ti, wall_north=True), 'torch take failed'
    t0 = e.ticks()
    def st():
        r, w = e.obj(ti), e.obj(wi)
        return (r[0x15] & 0x40, r[0x1E], r[0x23], w[0x1E])
    shots = set()
    def stop(t, s, h):
        if s[1] in (20, 16, 8, 3, 2) and s[1] not in shots:
            shots.add(s[1]); e.shot(f'T3_fuel{s[1]}.png')
        return not s[0] or t - t0 > 4000
    h = watch(e, st, stop, timeout=900, poll=0.002)
    fuel = [(t, s[1]) for i, (t, s) in enumerate(h) if i == 0 or h[i - 1][1][1] != s[1]]
    light = [(s[1], s[2]) for i, (t, s) in enumerate(h) if i and h[i - 1][1][2] != s[2]]
    gaps = sorted(set(b[0] - a[0] for a, b in zip(fuel[1:], fuel[2:])))
    out = dict(burn_ticks=h[-1][0] - t0, fuel_step_gaps=gaps, light_by_fuel=light, wall_torch_fuel=h[-1][1][3])
    log('T3', out)
    return out


def t4(e, log, points=3):
    cb = e.ctrl(1)
    h = watch(e, lambda: (e.r8(cb + 0x41), e.r8(cb + 0x40)), lambda t, s, h: len(h) > 2 * points + 1,
              timeout=300, poll=0.003)
    food = [t for i, (t, s) in enumerate(h) if i and s[0] != h[i - 1][1][0]]
    water = [t for i, (t, s) in enumerate(h) if i and s[1] != h[i - 1][1][1]]
    out = dict(food_gaps=sorted(set(b - a for a, b in zip(food, food[1:]))),
               water_gaps=sorted(set(b - a for a, b in zip(water, water[1:]))))
    log('T4', out)
    return out


def t5(e, log):
    out = {}
    e.w16(0x358C8, 3); e.w16(0x358CE, 30)                 # setup poke: the last 30 ticks of night
    h = watch(e, lambda: e.r16(0x358C8), lambda t, s, h: len(h) >= 3, timeout=60, poll=0.001)
    out['dawn'] = h[2][0] - h[1][0]
    out['day_countdown'] = e.r16(0x358CE)
    e.w16(0x358CE, 30)                                    # last 30 ticks of day
    h = watch(e, lambda: e.r16(0x358C8), lambda t, s, h: len(h) >= 3, timeout=60, poll=0.001)
    out['dusk'] = h[2][0] - h[1][0]
    out['night_countdown'] = e.r16(0x358CE)
    log('T5', out)
    return out


def run(e, log):
    res = {}
    e.wait_ticks(10)
    log('phase at start', e.r16(0x358C8), 'countdown', e.r16(0x358CE), 'tick', e.ticks())
    for name, fn in (('T6', t6), ('T1', t1), ('T2', t2), ('T7', t7), ('T8', t8), ('T3', t3), ('T4', t4), ('T5', t5)):
        try:
            res[name] = fn(e, log)
        except Exception as x:
            import traceback
            log(traceback.format_exc())
            res[name] = f'error: {x}'
        e.shot(f'after_{name}.png')
    return res
