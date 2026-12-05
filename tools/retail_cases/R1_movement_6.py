"""R1_movement_6: does a natural hit-and-run on a volleying monster7 reach script 6's crash?
(E4 reached it by poking the alert.)

E4's field and monster7 (ranged bit only in +0x07, attack 0, HP 999, scan off), this time chasing
member 1, who stands far west. Member 0 shadows the monster diagonally (plain walk commands).
Geometry (from monster_st5_chase $14F26: melee needs |dx| <= $80 and |dy| <= $80):
  - a straight bump leaves the member at $80 (or $90) on the bump axis, so the monster's next
    chase tick puts it in melee (state 7), which resets the script (seen: first version of this
    case, trial 0: alert at t+2, melee in the same AI tick);
  - a diagonal bump from (+$90, -$80) (member on the 1/8 lattice, monster on an odd 1/16 x) is
    blocked with the member left at (+$90, -$80): the monster first steps along x, and a member
    that turns 90 degrees and runs is more than $80 away on y by the monster's next tick.
So member 0 waits at monster + ($90, -$80) (only volleys where that point is on the member's 1/8
lattice are used), walks SW into the monster when a volley starts (state 8, script 6, position
<= 3), and runs NW as soon as the alert shows. Nothing is poked into the monster or the member
during a trial; between failed trials the monster is put back on member 1 (state 5, target 1:
setup poke). The party's HP is topped up against the fireballs (setup poke, as in E4).
A trial succeeds if script 6 runs past position 12 (its end) during the chase; the crash shows as
the tick counter stopping.

Result (2026-12-05, slot 16, assets/analysis/skr/checks/R1-movement/c6e..c6g): with the bump
queued when the monster's countdown +0x11 was 1 (c6e/c6f), the alert came in a tick where the
monster's AI also ran: it stepped to (+$80, -$80) at once and was in melee 2 ticks later, before
the turning member had moved (3 trials). Queued at +0x11 = 0 (c6g trial 0), the alert came at t+4
on an off tick; the monster stepped at t+5, the member (two 45 degree turns) stepped NW at t+7 and
was at (+$50, -$A0), out of melee range. The chase then ran the stale script 6 on: positions 7, 8,
9, 12, 13 (frame 78), 14 (frame 117) at t+19, and the machine crashed with Guru #0000000B
(error.png) about 9 chase steps after the alert."""
import os, sys, struct, time
from testmap import Level, retail_record, cell

M7 = (30.5, 17.5)

SIDES = [  # name, shadow offset (x, y) from the monster, bump vector, run vector (in 1/256 cell)
    ('NE', (0x90, -0x80), (-0x400, 0x400), (-0x800, -0x800)),
]
TRIALS = 8          # alternating a 0 / 1 tick delay before the bump, to change the alert's parity
                    # against the monster's every-2nd-tick AI (period 1)


def level():
    lv = Level()
    lv.room(4, 4, 44, 30)
    lv.start = (8, 17)
    r = retail_record('monster7')
    lv.add(r, *M7, x07=(0x80, 1), x24=(0, 1), x12=(0x40, 1), x13=(0x40, 1), x1e=0, x1f=0, x20=999,
           x23=(0, 1), x25=(0x99, 1), x26=0x7F01, x28=1, x29=5, x2a=(0xFF, 1), x2b=1, x16=0xFFFF)
    return lv


def mstate(e, a):
    r = e.rd(a, 0x30)
    return dict(state=r[0x29], tgt=r[0x2B], scr=r[0x1C], spos=r[0x1D], frame=struct.unpack('>H', r[0xA:0xC])[0],
                x=struct.unpack('>H', r[2:4])[0], y=struct.unpack('>H', r[4:6])[0], face=r[8], per=r[0x10])


def heal(e):
    for m in range(4):
        if e.r16(e.obj_addr(m) + 0x20) < 15:
            e.w16(e.obj_addr(m) + 0x20, 30)


def walk(e, m, x, y):
    try:
        e.command(0, m, int(x) & 0xFFE0, int(y) & 0xFFE0)
    except RuntimeError:          # queue full: the game drops commands for busy members; try later
        pass


def kite(e, s):
    """keep member 1 (the volley target) 6+ cells from the monster: run to the far end of the room"""
    x1 = e.r16(e.obj_addr(1) + 2)
    if abs(x1 - s['x']) < 0x600 and e.idle(1) and not (e.r8(e.obj_addr(1) + 0x14) & 2):
        tx = 42.5 if s['x'] < x1 else 6.5
        if abs(tx * 256 - s['x']) < 0x600:
            tx = 6.5 if tx > 20 else 42.5
        walk(e, 1, tx * 256, 17.5 * 256)


def mpos(e):
    return e.r16(e.obj_addr(0) + 2), e.r16(e.obj_addr(0) + 4)


def trial(e, log, a, n, side, off, bump, run_v):
    t0 = e.ticks()
    last_cmd = -99
    while True:
        heal(e)
        s = mstate(e, a)
        tx, ty = s['x'] + off[0], s['y'] + off[1]
        aligned = tx % 0x20 == 0 and ty % 0x20 == 0
        px, py = mpos(e)
        if s['state'] == 8 and s['scr'] == 6 and s['spos'] <= 3 and aligned and (px, py) == (tx, ty):
            break
        if e.ticks() - t0 > 6000:
            return dict(trial=n, side=side, result='no usable volley')
        kite(e, s)
        if e.ticks() - last_cmd >= 2 and e.idle(0):
            # wait at the aligned point (or the nearest one beyond it while the monster's x is even)
            wx = tx if aligned else tx + (0x10 if off[0] > 0 else -0x10)
            walk(e, 0, wx, ty)
            last_cmd = e.ticks()
        time.sleep(0.003)
    log(f'trial {n} ({side}): volley at t{e.ticks()} monster {s} member0 ({px / 256:.3f},{py / 256:.3f}) '
        f'rel ({px - s["x"]:+#x},{py - s["y"]:+#x})')
    want = n % 2                  # the monster's AI countdown +0x11 when the bump is queued
    tw = e.ticks()
    while e.r8(a + 0x11) != want and e.ticks() - tw < 4:
        pass
    log(f'  bump queued at t{e.ticks()} with monster +0x11 = {e.r8(a + 0x11)}')
    walk(e, 0, px + bump[0], py + bump[1])
    alerted = None
    track, seen = [], None
    t1 = e.ticks()
    ran = False
    stall_t, stall_wall = e.ticks(), time.time()
    steps_after = 0
    while e.ticks() - t1 < 400:
        heal(e)
        s = mstate(e, a)
        key = (s['state'], s['tgt'], s['scr'], s['spos'], s['frame'], s['x'], s['y'])
        px, py = mpos(e)
        if key != seen:
            track.append((e.ticks() - t1,) + key + ((px, py),))
            log(f'  t+{e.ticks() - t1} state {s["state"]} tgt {s["tgt"]} script {s["scr"]}.{s["spos"]} frame {s["frame"]} '
                f'at ({s["x"] / 256:.3f},{s["y"] / 256:.3f}) face {s["face"]} member0 ({px / 256:.3f},{py / 256:.3f}) '
                f'rel ({px - s["x"]:+#x},{py - s["y"]:+#x}) m0 face {e.r8(e.obj_addr(0) + 8)} scr {e.r8(e.obj_addr(0) + 0x1C)}')
            if seen and (s['x'], s['y']) != seen[5:7] and alerted is not None:
                steps_after += 1
            seen = key
        if alerted is None and s['state'] == 5 and s['tgt'] == 0:
            alerted = e.ticks() - t1
        if alerted is not None and not ran and e.idle(0):
            walk(e, 0, px + run_v[0], py + run_v[1])
            ran = True
            log(f'  t+{e.ticks() - t1} member0 runs from ({px / 256:.3f},{py / 256:.3f})')
        if s['state'] == 7 or (s['scr'] != 6 and alerted is not None):
            break
        if alerted is None and e.ticks() - t1 > 30:
            break
        if e.ticks() != stall_t:
            stall_t, stall_wall = e.ticks(), time.time()
        elif time.time() - stall_wall > 4:
            log('  TICKS STOPPED: game hung')
            e.shot(f'r1m6-trial{n}-hang.png')
            return dict(trial=n, side=side, result='crash', alerted=alerted, chase_steps=steps_after,
                        track=track[-30:])
    maxpos = max((t[4] for t in track if t[3] == 6), default=None)
    return dict(trial=n, side=side, result='state %d script %d' % (s['state'], s['scr']), alerted=alerted,
                chase_steps=steps_after, max_script6_pos=maxpos, track=track[:60])


def run(e, log):
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    log('monster7 period', e.r8(a + 0x10))
    res = []          # warp stays on: waiting for usable volleys takes thousands of ticks
    for n in range(TRIALS):
        side, off, bump, run_v = SIDES[n % len(SIDES)]
        r = trial(e, log, a, n, side, off, bump, run_v)
        r['countdown_at_bump'] = n % 2
        log('TRIAL', {k: v for k, v in r.items() if k != 'track'})
        res.append(r)
        if r['result'] == 'crash':
            break
        # reset: member 0 off to the side, the monster back on member 1
        walk(e, 0, e.r16(a + 2), cell(8.5))
        e.wait_ticks(40)
        e.w8(a + 0x2B, 1); e.w8(a + 0x29, 5); e.w16(a + 0x1C, 0x0100)   # script reset too: a forced
        e.wait_ticks(10)                     # state 5 over a melee script 2 crashed the game (c6f)
    return res
