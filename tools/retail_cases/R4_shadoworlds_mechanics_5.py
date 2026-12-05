"""R4-5: what sets file 03's baseline work per tick with every monster hidden (R3-7: 852-875 PAL lines,
R3-10: 943-970, by the breakpoint method)?

Setup as R3-7/R3-10: goto file 03 (level index 2) at (5.5, 35.5), 150 ticks with the fight on (HP held
at 999), then every monster frozen (+0x11 held at 255) and hidden (type complemented) and every
projectile hidden. The flip hook (_r4_shadoworlds_mechanics.flip_stub, no debugger) gives the mean work
per tick over R4B_TICKS (120) ticks for:
  H-Lm   each member m as the leader in turn (portrait click), so the view is centred on another
         member's position in the 2x2 block;
  H-dbg  the same with R3-7's UAE breakpoint on $1B388 active (work_samples), to see whether
         debugger mode itself changes the emulated work;
  H-pos  the party moved (walk) one cell east and back, to see whether the drawn view changes it.
Also logged: each member's position and facing (+0x08) and the leader."""
import os, time, struct
from _r4_shadoworlds_mechanics import install_flip_hook, acc_read, acc_delta, acc_reset, hp, SHOTS
from _r2_shadoworlds_mechanics import monsters
from _shadoworlds import make_leader
from R3_shadoworlds_mechanics_7 import work_samples

NT = int(os.environ.get('R4B_TICKS', '120'))


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 900:
            e.w16(e.obj_addr(m) + 0x20, 999)


def run(e, log):
    install_flip_hook(e, log)
    e.goto(2, 5.5, 35.5, log=log, settle=False)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(e); time.sleep(0.01)
    ms = monsters(e); mons = [m['i'] for m in ms]
    log('monsters', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms])
    types = {i: e.s16(e.obj_addr(i)) for i in mons}

    def hold():
        keep(e)
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
            e.w16(e.obj_addr(i), ~types[i] & 0xFFFF)
        for i, rr in e.all_objs():
            t = struct.unpack('>h', rr[:2])[0]
            if t in SHOTS:
                e.w16(e.obj_addr(i), ~t & 0xFFFF)
    hold()

    def party():
        return [(tuple(round(v, 3) for v in e.pos(m)), e.r8(e.obj_addr(m) + 8)) for m in range(4)]

    def measure(tag, n=NT):
        hold(); e.wait_ticks(5); hold()
        acc_reset(e); a = acc_read(e); T = e.ticks()
        while e.ticks() - T < n:
            hold(); time.sleep(0.01)
        d = acc_delta(a, acc_read(e))
        d['leader'] = e.leader(); d['party'] = party()
        log(f'[{tag}] {d}')
        return d
    res = {}
    L0 = e.leader()
    res['H-start'] = measure(f'H-start (leader {L0})')
    for m in range(4):
        ok = make_leader(e, m, log)
        res[f'H-L{m}'] = measure(f'H-L{m}') if ok else 'leader change failed'
    make_leader(e, L0, log)
    res['H-again'] = measure('H-again')
    # debugger-mode comparison: R3-7's breakpoint sampling while the hook also counts
    acc_reset(e); a = acc_read(e)
    log(e.dbg('f 1b388'))
    res['H-dbg-breakpoint'] = work_samples(e, log, 'H-dbg', hold, n=30)
    log(e.dbg('f 1b388')); e.dbg('g')
    res['H-dbg-hook'] = acc_delta(a, acc_read(e))
    log('[H-dbg hook over the same ticks]', res['H-dbg-hook'])
    res['H-after-dbg'] = measure('H-after-dbg')
    # move the party one cell east and back
    lx, ly = e.pos(e.leader())
    e.walk(lx + 1, ly); e.wait_ticks(40); hold()
    res['H-east'] = measure('H-east')
    e.walk(lx, ly); e.wait_ticks(40); hold()
    res['H-back'] = measure('H-back')
    return res
