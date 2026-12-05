"""R2-sound 2 (Shadoworlds Amiga): masked effect ids in play, and the gun-sound delay.

Setup as W5: level index 0 (file 01), party moved to (42.5, 20.5); monster4 10136 (SW monster4 has
no sounds: module +0x38..3B = $FF) with defence 0 and HP held at 999. Items given by setup pokes.
Logged per game tick (poll ~2 ms): api_ee play count $2CCE4 (bumped only by requests that pass the
$9FFEF mask and the repeat filter), the gun-sound countdown $1322C, the pending id/slot $1322E/$13230,
new projectile objects, the monster's HP.
  a) gun body 10943 (frame 1) + frame-0 barrel 10202: burst fire, 100 ticks
  b) pistol 11252 (fires tmissile, type 28 -> table entry 8: $09 slot 2 after 4 ticks), 60 ticks
  c) bare-handed melee (hand slot emptied): hits play $11 = sample 17, masked
  d) melee with sword 10952 in hand: hits play $10
  e) throw the sword: landing plays $11 (6), masked"""
import time, struct
from _shadoworlds import give, slots

MON, PISTOL, BODY, BARREL, SWORD = 10136, 11252, 10943, 10202, 10952
PROJ = {28, 67, 68, 69, 70, 71, 72, 73, 74}
PLAYS = 0x2CCE4


def stop(e, L):
    a = e.obj_addr(L)
    e.w16(a + 0x1C, 0); e.w16(a + 0x10, 0); e.w16(a + 0x0A, 0)
    e.wait_ticks(5)


def watch(e, n_ticks, m, hold_hp=True):
    """per-tick log: {tick: dict(plays, cd, pend, shots, hp)}"""
    a = e.obj_addr(m)
    T0 = e.ticks()
    seen = {i: r[:2] for i, r in e.all_objs()}
    out = {}
    last_p = e.r16(PLAYS)
    while e.ticks() - T0 < n_ticks:
        t = e.ticks() - T0
        d = out.setdefault(t, dict(plays=0, cd=[], pend=None, shots=[], hp=None))
        p = e.r16(PLAYS)
        d['plays'] += (p - last_p) & 0xFFFF; last_p = p
        cd = e.s16(0x1322C)
        if not d['cd'] or d['cd'][-1] != cd:
            d['cd'].append(cd)
        d['pend'] = (e.r16(0x1322E), e.r16(0x13230))
        for i, r in e.all_objs():
            ty = struct.unpack('>h', r[:2])[0]
            if ty in PROJ and seen.get(i, b'') != r[:2]:
                d['shots'].append(ty)
            seen[i] = r[:2]
        hp = e.r16(a + 0x20)
        d['hp'] = hp
        if hold_hp and hp < 900:
            e.w16(a + 0x20, 999)
        time.sleep(0.002)
    return out


def summarise(w):
    shots = [(t, d['shots']) for t, d in sorted(w.items()) if d['shots']]
    plays = [(t, d['plays']) for t, d in sorted(w.items()) if d['plays']]
    hits = []
    prev = None
    for t, d in sorted(w.items()):
        if prev is not None and d['hp'] is not None and d['hp'] < prev:
            hits.append((t, prev - d['hp']))
        prev = d['hp']
    return dict(shots=shots, plays=plays, hits=hits)


def run(e, log):
    res = {}
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    L = e.leader()
    m = e.find_obj(MON)
    ma = e.obj_addr(m)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    bo, ba, pi, sw = (e.find_obj(i) for i in (BODY, BARREL, PISTOL, SWORD))
    log('leader', L, 'monster', m, 'items', bo, ba, pi, sw, 'mon module +0x38', e.rd(e.r32(ma + 0x0C) + 0x38, 4).hex())

    def attack(tag, ticks):
        a = e.obj_addr(m)
        e.command(6, L, e.r16(a + 2), e.r16(a + 4), m)
        w = watch(e, ticks, m)
        s = summarise(w)
        log(f'[{tag}]', s)
        log(f'[{tag}] per tick', {t: (d['plays'], d['cd'], d['pend'], d['shots']) for t, d in sorted(w.items())
                                    if d['plays'] or d['shots'] or d['cd'] != [-1]})
        stop(e, L)
        return s

    give(e, L, bo, 0); give(e, L, ba, 1)
    e.wait_ticks(5)
    res['burst'] = attack('burst body1+barrel0', 100)
    give(e, L, pi, 0); e.w16(e.ctrl(L) + 10, 0xFFFF)
    e.wait_ticks(5)
    res['pistol'] = attack('pistol', 70)
    # bare hands
    e.w16(e.ctrl(L) + 8, 0xFFFF)
    e.wait_ticks(5)
    log('slots', slots(e, L))
    res['fists'] = attack('fists', 150)
    give(e, L, sw, 0)
    e.wait_ticks(5)
    log('slots', slots(e, L))
    res['sword'] = attack('sword', 150)
    # throw the sword 3 cells east of the leader
    stop(e, L)
    x, y = e.pos(L)
    p0 = e.r16(PLAYS); T = e.ticks()
    e.command(5, L, 3 * 256, 0)
    w = watch(e, 40, m)
    res['throw'] = dict(plays=[(t, d['plays']) for t, d in sorted(w.items()) if d['plays']],
                        hand_after=slots(e, L)[0], sword_pos=e.pos(sw), sword_14=hex(e.r8(e.obj_addr(sw) + 0x14)))
    log('[throw]', res['throw'])
    e.shot('end-throw.png')
    return res
