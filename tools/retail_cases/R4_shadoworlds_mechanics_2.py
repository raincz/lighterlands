"""R4-2: two guns on one target (shadoworlds-mechanics.md, Needs an emulator): why does one of two
members firing at the same monster stop after 0-1 shots or never fire (R3-sound 1, volleys C/D)?

Fresh boot per scenario (R3-sound 1 moved guns between members with pokes and stopped volleys by
poking scripts, so its later volleys started from a dirty state). Setup as R3-sound 1: level index 0
(file 01), party at (42.5, 20.5); monster4 10136, defence 0, HP held at 999. Guns given by setup
pokes (give) before any command; hand charges topped up. Env R4G: scenario
  'F1P2d0'  tflame (stock 10977 + barrel 10978, both frame 0) on member 1, pistol 11252 on member 2,
            both attack commands queued in the same poll (delay 0)
  'F0B1dK'  tflame on member 0, burst (stock 10943 frame 1 + barrel 10202 frame 0) on member 1, the
            second command K ticks after the first
  'F1'/'P2'/'F0'/'B1'  one gunner alone.
Every party HP drop is logged with the objects within 1 cell (projectiles with their shooter, +0x20).
Shots are logged exactly (gun_fire_shot hook from _r3_sound). Every tick: each gunner's script
(+0x1C/+0x1D), ctrl +0x3A, hand/slot-1 offsets, hand charge, record +0x14/+0x15, position.
Env R4G_WATCH=m: after the commands a UAE memwatch on member m's +0x1C logs the PCs that write it."""
import os, re, time, struct
from _shadoworlds import give, slots
from _r3_sound import install_hooks, shot_log

MON, PISTOL, BODY, BARREL, BODY0, BARREL0 = 10136, 11252, 10943, 10202, 10977, 10978
SCEN = os.environ.get('R4G', 'F1P2d0')
WATCH = os.environ.get('R4G_WATCH')
N = int(os.environ.get('R4G_N', '80'))


def parse(s):
    m = re.match(r'^([FPB])(\d)(?:([FPB])(\d))?(?:d(\d+))?$', s)
    a = [(m.group(1), int(m.group(2)))]
    if m.group(3):
        a.append((m.group(3), int(m.group(4))))
    return a, int(m.group(5) or 0)


def run(e, log):
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    install_hooks(e, log)
    mon = e.find_obj(MON)
    ma = e.obj_addr(mon)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    ids = {k: e.find_obj(k) for k in (BODY, BARREL, PISTOL, BODY0, BARREL0)}
    gunners, delay = parse(SCEN)
    for kind, m in gunners:
        if kind == 'F':
            give(e, m, ids[BODY0], 0); give(e, m, ids[BARREL0], 1)
        elif kind == 'B':
            give(e, m, ids[BODY], 0); give(e, m, ids[BARREL], 1)
        else:
            give(e, m, ids[PISTOL], 0)
    e.wait_ticks(5)
    log('scenario', SCEN, 'leader', e.leader(), 'monster', mon, 'at', e.pos(mon),
        'party', [tuple(round(v, 2) for v in e.pos(m)) for m in range(4)],
        'slots', [slots(e, m)[:2] for m in range(4)])
    shot_log(e)
    members = [m for _, m in gunners]

    def snap(m):
        a = e.obj_addr(m); c = e.ctrl(m)
        h = e.s16(c + 8)
        return (e.r8(a + 0x1C), e.r8(a + 0x1D), e.r8(c + 0x3A), h, e.s16(c + 10),
                e.r8(0x40FF0 + h + 0x1E) if h >= 0 else None, e.r8(a + 0x14), e.r8(a + 0x15),
                tuple(round(v, 2) for v in e.pos(m)), e.r16(a + 0x20))
    T0 = e.ticks()
    pending = list(members); nxt = T0
    trace = []; last = {}; shots = []
    watch_out = None
    hurt = []; lasthp = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    while e.ticks() - T0 < N:
        t = e.ticks() - T0
        for m in members:
            v = snap(m)
            if last.get(m) != v:
                trace.append((t, m, v)); last[m] = v
        if pending and e.ticks() >= nxt:
            m = pending.pop(0)
            k = e.command(6, m, e.r16(ma + 2), e.r16(ma + 4), mon)
            log(f't{t} attack command for member {m} in queue slot {k}')
            nxt = e.ticks() + delay
            if not pending and WATCH is not None:
                wm = int(WATCH)
                e.dbg(f'w 0 {e.obj_addr(wm) + 0x1C:X} 1 W')
                e.go()
                outs = []
                for _ in range(6):
                    o = e.wait_break(timeout=20)
                    if o is None:
                        break
                    pcs = re.findall(r'PC[:=]?\s*([0-9A-Fa-f]{6,8})', o)
                    outs.append(dict(tick=e.ticks() - T0, script=e.r8(e.obj_addr(wm) + 0x1C),
                                     tail=o[-600:], pcs=pcs[-3:]))
                    log('memwatch', outs[-1]['tick'], outs[-1]['script'], outs[-1]['pcs'])
                    e.go()
                e.dbg('w 0'); e.dbg('g')
                watch_out = outs
        hp4 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
        for m in range(4):
            if hp4[m] < lasthp[m]:
                x, y = e.pos(m)
                nb = []
                for i, r in e.all_objs():
                    ty = struct.unpack('>h', r[:2])[0]
                    if i == m or ty < 0:
                        continue
                    ox, oy = struct.unpack('>HH', r[2:6])
                    if abs(ox / 256 - x) <= 1.0 and abs(oy / 256 - y) <= 1.0:
                        own = struct.unpack('>H', r[0x20:0x22])[0]
                        nb.append((i, ty, round(ox / 256, 2), round(oy / 256, 2),
                                   own // 0x30 if ty in (28, 67, 68, 69, 70, 71, 72, 73, 74) else None))
                hurt.append((t, m, lasthp[m], hp4[m], nb))
                log(f't{t} member {m} hurt {lasthp[m]} -> {hp4[m]}; objects within 1 cell (idx, type, x, y, shooter):', nb)
        lasthp = hp4
        if e.r16(ma + 0x20) < 900:
            e.w16(ma + 0x20, 999)
        for m in members:
            h = slots(e, m)[0]
            if h >= 0 and e.r8(0x40FF0 + h + 0x1E) < 20:
                e.w8(0x40FF0 + h + 0x1E, 60)
        shots += [s for s in shot_log(e) if s != 'OVERFLOW']
        time.sleep(0.002)
    shots += [s for s in shot_log(e) if s != 'OVERFLOW']
    e.shot('r4-2-end.png')
    sh = [(s['tick'] - T0, s['shooter'], s['type']) for s in shots]
    per = {m: sum(1 for s in sh if s[1] == m) for m in members}
    log('shots', sh)
    log('per member', per)
    for row in trace[:120]:
        log('  ', row)
    return dict(scen=SCEN, shots=sh, per=per, hurt=hurt, trace=trace[:200], watch=watch_out)
