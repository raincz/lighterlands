"""R3-2: SW melee swing cadence with a weapon and with fists. On the start level (file 12) member B
(not the leader) is given the sword 11241 from chest 11236 (setup poke); the party is then sent to
file 05 (48.5, 12.5), where roamer monster6 10916 comes into melee (R2-1/R2-3). Party HP held >= 150,
the monster's HP put back to 30 after every blow. With the monster in state 7, B is ordered to attack
it (command 6); per game tick (warp off) B's script +0x1C, +0x1D, period +0x10/+0x11 and the
monster's HP drops are logged for 160 ticks. Then the sword is taken out of B's hand (ctrl+8 = -1)
and the same is logged for fists."""
import time
from _r3_shadoworlds_mechanics import hp
from _shadoworlds import give, slots

MON = 10916
SWORD = 11241


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


def trace(e, log, B, mi, n, tag):
    T = e.ticks(); last = None; rows = []; blows = []; starts = []
    a = e.obj_addr(B); ma = e.obj_addr(mi)
    prev_sc = None
    while e.ticks() - T < n:
        keep(e)
        t = e.ticks() - T
        h = e.r16(ma + 0x20)
        if h != 30:
            blows.append((t, 30 - h)); e.w16(ma + 0x20, 30)
        sc = e.r8(a + 0x1C)
        v = (sc, e.r8(a + 0x1D), e.r8(a + 0x10), e.r8(a + 0x0B), e.r8(a + 0x08))
        if v != last:
            rows.append((t,) + v); last = v
            if sc in (2, 0x12) and prev_sc not in (2, 0x12):
                starts.append(t)
            prev_sc = sc
        time.sleep(0.003)
    log(f'[{tag}] (t, script, +0x1D, period, frame lo, facing)')
    for r in rows[:70]:
        log('   ', r)
    d = [b - a_ for a_, b in zip(starts, starts[1:])]
    log(f'  swing starts {starts}\n  intervals {d}\n  blows (t, dmg) {blows}')
    return dict(starts=starts, intervals=d, blows=blows)


def run(e, log):
    L = e.leader(); B = (L + 1) % 4
    si = e.find_obj(SWORD)
    log('sword index', si, e.obj(si).hex())
    give(e, B, si, 0)
    e.wait_ticks(5)
    e.goto(4, 48.5, 12.5, log=log)
    si = e.find_obj(SWORD)
    log('after transit: sword', si, 'B slots', slots(e, B)[:4], 'B', B, 'leader', e.leader())
    mi = e.find_obj(MON)
    T = e.ticks()
    while e.ticks() - T < 800:
        keep(e)
        if e.r8(e.obj_addr(mi) + 0x29) == 7:
            break
        time.sleep(0.02)
    log('monster state', e.r8(e.obj_addr(mi) + 0x29), 'at', e.ticks() - T, e.pos(mi), 'B', e.pos(B))
    e.set_warp(False)
    e.w16(e.obj_addr(mi) + 0x20, 30)
    res = {}
    mx, my = e.pos(mi)
    e.command(6, B, int(mx * 256), int(my * 256), mi)
    res['sword'] = trace(e, log, B, mi, 160, 'sword')
    e.w16(e.ctrl(B) + 8, 0xFFFF)
    e.wait_ticks(30)
    mx, my = e.pos(mi)
    e.command(6, B, int(mx * 256), int(my * 256), mi)
    res['fist'] = trace(e, log, B, mi, 160, 'fists')
    return res
