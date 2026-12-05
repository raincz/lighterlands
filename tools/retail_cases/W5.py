"""W5: guns. Level index 0 (file 01), the room x 30-49, y 19-23 with monster4 10136 (HP 30,
territory x 32-38, y 20). Party moved to (42.5, 20.5) by sw_amiga_emu.goto.
Setup pokes: items into the leader's inventory (give): pistol 11252 (loose on this level),
gun body 10943 (frame 1) and barrel 10202 (frame 0); the monster's defence +0x22 (60, 45, 0)
and HP; between tests the leader's firing is stopped like a panel press does (sub $C13C:
record +0x1C/+0x10/+0x0A = 0). The shots are real attack commands (cmd 6: aim x/y + target).
W5a: pistol vs defence 60 / 45 / 0. W5b: body + frame-0 barrel: burst? (and frames 1, 2)."""
import time, struct
from _shadoworlds import give, slots, new_objects

MON, PISTOL, BODY, BARREL = 10136, 11252, 10943, 10202
PROJ = {28, 67, 68, 69, 70, 71, 72, 73, 74}


def fire(e, log, m, L, ticks=60, tag=''):
    """one attack command at the monster; log projectiles spawned and HP over `ticks` ticks"""
    a = e.obj_addr(m)
    x, y = e.r16(a + 2), e.r16(a + 4)
    before = {(i, struct.unpack('>h', r[:2])[0]) for i, r in e.all_objs()}
    hp0 = e.r16(a + 0x20)
    hand = e.s16(e.ctrl(L) + 8)
    ch0 = e.r8(0x40FF0 + hand + 0x1E)
    bar = e.s16(e.ctrl(L) + 10)
    bch0 = e.r8(0x40FF0 + bar + 0x1E) if bar >= 0 else None
    T = e.ticks()
    e.command(6, L, x, y, m)
    spawned, hps, scripts = [], [], []
    seen = {i: r[:6] for i, r in e.all_objs()}
    while e.ticks() - T < ticks:
        for i, r in e.all_objs():
            t = struct.unpack('>h', r[:2])[0]
            if t in PROJ and seen.get(i, b'')[:2] != r[:2]:
                spawned.append((e.ticks() - T, t))
            seen[i] = r[:6]
        hp = e.r16(a + 0x20)
        if not hps or hps[-1][1] != hp:
            hps.append((e.ticks() - T, hp))
        sc = e.r8(e.obj_addr(L) + 0x1C)
        if not scripts or scripts[-1][1] != sc:
            scripts.append((e.ticks() - T, sc))
        time.sleep(0.005)
    ch1 = e.r8(0x40FF0 + hand + 0x1E)
    bch1 = e.r8(0x40FF0 + bar + 0x1E) if bar >= 0 else None
    log(f'[{tag}] shots {spawned} hp {hps} charge {ch0}->{ch1} slot1 charge {bch0}->{bch1} scripts {scripts}')
    return dict(shots=spawned, hp=hps, charge=(ch0, ch1), slot1_charge=(bch0, bch1), scripts=scripts)


def run(e, log):
    res = {}
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    L = e.leader()
    m = e.find_obj(MON)
    pi, bo, ba = e.find_obj(PISTOL), e.find_obj(BODY), e.find_obj(BARREL)
    log('indices', L, m, pi, bo, ba, 'slots', slots(e, L))
    ma = e.obj_addr(m)
    log('monster', e.obj(m).hex())
    # --- W5a: pistol
    give(e, L, pi, 0)
    for d in (60, 45, 0):
        stop(e, L)
        e.w8(ma + 0x22, d); e.w16(ma + 0x20, 30)
        e.wait_ticks(5)
        res[f'pistol_def{d}'] = fire(e, log, m, L, 60, f'pistol def {d}')
        e.shot(f'pistol{d}.png')
    stop(e, L)
    # --- W5b: body (hand) + frame-0 barrel (slot 1)
    give(e, L, bo, 0); give(e, L, ba, 1)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    e.wait_ticks(5)
    log('slots now', slots(e, L), 'barrel frame', e.r16(e.obj_addr(ba) + 0x0A), 'body frame', e.r16(e.obj_addr(bo) + 0x0A))
    res['body1_barrel0'] = fire(e, log, m, L, 150, 'body1+barrel0')
    e.shot('burst.png')
    for fr in (1, 2):
        stop(e, L)
        e.w16(e.obj_addr(ba) + 0x0A, fr)
        e.w16(ma + 0x20, 999)
        e.wait_ticks(5)
        res[f'body1_barrel{fr}'] = fire(e, log, m, L, 150, f'body1+barrel{fr} (frame poked)')
    stop(e, L)
    return res


def stop(e, L):
    a = e.obj_addr(L)
    e.w16(a + 0x1C, 0); e.w16(a + 0x10, 0); e.w16(a + 0x0A, 0)
    e.wait_ticks(5)
