"""R2-3: a walk order given to a non-leader that holds a melee attack order. Party sent (real transit)
to file 05 (48.5, 12.5), where roamer monster6 10916 comes into melee within ~250 ticks (R2-1).
Party HP held >= 150; the monster's HP held at 30 until the end phase. Member B (not the leader,
empty hand = fists) is ordered to attack 10916 (command 6, as the attack cursor builds it). Then
walk orders (command 0) to (44.5, 12.5) are queued every 10 ticks for 200 ticks. Logged on every
change: B's script +0x1C, record +0x14 bit 1 (walk), +0x15 bit 4 (attack order), ctrl +0/+2 (walk
target), ctrl +4 (target) and B's cell. Finally the monster's HP is set to 1, and once it dies one
more walk order is given."""
import time
from _r2_shadoworlds_mechanics import hp

MON = 10916
WX, WY = 44.5, 12.5


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


def st(e, B):
    a = e.obj_addr(B); c = e.ctrl(B)
    x, y = e.pos(B)
    return (e.r8(a + 0x1C), bool(e.r8(a + 0x14) & 2), bool(e.r8(a + 0x15) & 0x10),
            (round(e.r16(c) / 256, 2), round(e.r16(c + 2) / 256, 2)), hex(e.r32(c + 4)), (round(x, 2), round(y, 2)))


def trace(e, log, B, n, every=None, mi=None, hold=True, tag=''):
    T = e.ticks(); last = None; tr = []; nxt = 0; orders = []
    while e.ticks() - T < n:
        keep(e)
        if hold and mi is not None and e.r16(e.obj_addr(mi) + 0x20) not in (0, 30):
            e.w16(e.obj_addr(mi) + 0x20, 30)
        t = e.ticks() - T
        if every and t >= nxt:
            v = st(e, B)
            e.walk(WX, WY, B); orders.append((t, v[0])); nxt = t + every
        v = st(e, B)
        if v != last:
            tr.append((t,) + v); last = v
        time.sleep(0.004)
    log(f'[{tag}] (t, script, walk bit, attack bit, ctrl+0/+2, ctrl+4, pos)')
    for r in tr[:80]:
        log('   ', r)
    if orders:
        log(f'  walk orders (t, B script at queue time): {orders}')
    return tr, orders


def run(e, log):
    e.goto(4, 48.5, 12.5, log=log)
    mi = e.find_obj(MON)
    L = e.leader(); B = (L + 1) % 4
    T = e.ticks()
    while e.ticks() - T < 600:
        keep(e)
        mx, my = e.pos(mi)
        if e.r8(e.obj_addr(mi) + 0x29) == 7:
            break
        time.sleep(0.02)
    log('monster', mi, e.pos(mi), 'state', e.r8(e.obj_addr(mi) + 0x29), 'tick', e.ticks() - T, 'B', B, e.pos(B))
    mx, my = e.pos(mi)
    e.command(6, B, int(mx * 256), int(my * 256), mi)
    res = {'attack': trace(e, log, B, 60, mi=mi, tag='attack order')[0]}
    res['walks'] = trace(e, log, B, 200, every=10, mi=mi, tag='walk orders during attack')
    e.w16(e.obj_addr(mi) + 0x20, 1)
    res['kill'] = trace(e, log, B, 150, mi=mi, hold=False, tag='monster HP 1')[0]
    log('monster HP', e.r16(e.obj_addr(mi) + 0x20), 'type', e.s16(e.obj_addr(mi)))
    res['after'] = trace(e, log, B, 120, every=200, mi=mi, hold=False, tag='walk order after')[0]
    return {k: v[-6:] if isinstance(v, list) else v for k, v in res.items()}
