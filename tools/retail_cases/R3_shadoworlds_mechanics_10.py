"""R3-10: R3-7's breakpoint work measurement (emulated beam lines, independent of host speed) repeated
in another order to check that 'not drawn' (+0x14 bit 3) really removes the frozen monsters' cost:
D (all not drawn), F, Dn (only the near ones not drawn), Df (only the far ones not drawn), D again,
F again; then H (all hidden), Hn, Hf in the same run. Setup as R3-7. (R3-9's real-rate check gave 4.0 frames per tick even with every monster
hidden, so rates from host time are not trusted here: under host load or a busy poll loop the
emulator itself runs slower than real time.)"""
import time, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
from R3_shadoworlds_mechanics_4 import keep
from R3_shadoworlds_mechanics_7 import work_samples


def run(e, log):
    e.goto(2, 5.5, 35.5, log=log, settle=False)
    e.set_warp(False)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(e); time.sleep(0.01)
    L = e.leader(); lx, ly = e.pos(L)
    ms = monsters(e); mons = [m['i'] for m in ms]
    nearl = [m['i'] for m in ms if abs(m['x'] - lx) <= 9 and abs(m['y'] - ly) <= 9]
    log('monsters', [(m['i'], m['t'], m['x'], m['y']) for m in ms], 'near', nearl)

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    b14 = {i: e.r8(e.obj_addr(i) + 0x14) for i in mons}

    types = {i: e.s16(e.obj_addr(i)) for i in mons}

    def nd(ids, hidden=()):
        def h():
            freeze()
            for i in mons:
                e.w8(e.obj_addr(i) + 0x14, (b14[i] | 8) if i in ids else b14[i])
                e.w16(e.obj_addr(i), (~types[i] if i in hidden else types[i]) & 0xFFFF)
        return h
    res = {}
    log(e.dbg('f 1b388'))
    for tag, ids, hid in (('D', set(mons), ()), ('F', set(), ()), ('Dn', set(nearl), ()),
                          ('Df', set(mons) - set(nearl), ()), ('H', set(), set(mons)), ('Hn', set(), set(nearl)),
                          ('Hf', set(), set(mons) - set(nearl)), ('D2', set(mons), ()), ('F2', set(), ()),
                          ('H2', set(), set(mons))):
        res[tag] = work_samples(e, log, tag, nd(ids, hid), n=30)
    log(e.dbg('f 1b388')); e.dbg('g')
    e.shot('r3-10-end.png')
    return res
