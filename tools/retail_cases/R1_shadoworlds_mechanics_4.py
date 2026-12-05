"""R1-4: does a non-leader's head lamp light the cell of its target object ($DF52)?
Setup on the start level (index 11, file 12): the charged battery 11240 is given to member B (not
the leader) in slot 2; B is made leader by a portrait click and its lamp switched on for real
(button held on the panel head); the original leader is made leader again (portrait click).
monster4 11233 (stationary) gets HP 999 (poke) so a fight lasts. B is ordered to attack it
(command 6, empty hand = fists). Logged per tick change: B's record +0x15 bit 4 (attack order),
ctrl +4 (target), ctrl +0xA2 beam point / +0xA6 beam target, the light bits of the target's cell
and of B's cell. Then the order ends (target HP poked to 0 is avoided; instead B is ordered to walk
away) and the beam is logged again."""
import time, struct
from _shadoworlds import give, make_leader
from _r1_shadoworlds_mechanics import hp
from R1_shadoworlds_mechanics_3 import light, grid, lamp_on

BAT = 11240
MON = 11233


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


def state(e, B, mi):
    c = e.ctrl(B)
    a2 = e.rd(c + 0xA2, 8)
    mx, my = (int(v) for v in e.pos(mi))
    bx, by = (int(v) for v in e.pos(B))
    tgt = e.r32(c + 4)
    return (bool(e.r8(e.obj_addr(B) + 0x15) & 0x10), hex(tgt), (a2[0], a2[2]), (a2[4], a2[6]),
            light(e, mx, my), (bx, by), light(e, bx, by), bool(e.r8(c + 0x2A) & 0x80))


def trace(e, log, B, mi, n, tag):
    T = e.ticks(); last = None; tr = []
    while e.ticks() - T < n:
        keep(e)
        e.w16(e.obj_addr(mi) + 0x20, 999)
        v = state(e, B, mi)
        if v != last:
            tr.append((e.ticks() - T,) + v); last = v
        time.sleep(0.01)
    log(f'[{tag}] (t, order bit, ctrl+4, beam a2, target a6, target-cell light, B cell, B-cell light, lamp)')
    for t in tr[:60]:
        log('   ', t)
    return tr


def run(e, log):
    L = e.leader()
    B = (L + 1) % 4
    give(e, B, e.find_obj(BAT), 2)
    e.wait_ticks(5)
    make_leader(e, B, log)
    ok = lamp_on(e, B, log)
    log('B', B, 'lamp on', ok, 'leader', e.leader())
    make_leader(e, L, log)
    e.wait_ticks(10)
    mi = e.find_obj(MON)
    e.w16(e.obj_addr(mi) + 0x20, 999)
    mx, my = e.pos(mi)
    log('leader', e.leader(), 'B', B, 'B pos', e.pos(B), 'monster', mi, (mx, my), e.obj(mi).hex())
    res = {'idle': trace(e, log, B, mi, 30, 'idle non-leader')}
    log('grid around B', grid(e, *(int(v) for v in e.pos(B))))
    e.command(6, B, int(mx * 256), int(my * 256), mi)
    res['attack'] = trace(e, log, B, mi, 400, 'attack order')
    e.shot('attack.png')
    log('grid around monster', grid(e, int(mx), int(my)))
    bx, by = e.pos(B)
    e.walk(bx - 2, by + 0.5, B)
    res['after'] = trace(e, log, B, mi, 120, 'walk away')
    return res
