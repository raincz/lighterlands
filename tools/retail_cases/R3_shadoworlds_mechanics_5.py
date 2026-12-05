"""R3-5: R3-4 found the frozen-monster cost on file 03 comes from the monsters within 9 cells (hiding
them gave 3.07 frames per tick, hiding the far ones nothing) and not from light rebuilds (light_dirty
never seen set). Here the near monsters stay present (type positive, frozen) but are taken out of the
draw list by +0x14 bit 3 ('not drawn', skipped by the draw-list builder, SL $DE76): if the extra frame
goes, it is drawing. Then one near monster at a time is left drawable. Screenshots per condition, and
the light bits of the near monsters' cells (slow-RAM light plane)."""
import time, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
from _r1_shadoworlds_mechanics import light
from R3_shadoworlds_mechanics_4 import keep, measure


def run(e, log):
    e.goto(2, 5.5, 35.5, log=log, settle=False)
    e.set_warp(False)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(e); time.sleep(0.01)
    L = e.leader(); lx, ly = e.pos(L)
    ms = monsters(e)
    mons = [m['i'] for m in ms]
    nearl = [m['i'] for m in ms if abs(m['x'] - lx) <= 9 and abs(m['y'] - ly) <= 9]
    def lt(x, y):
        try:
            return light(e, x, y)
        except Exception as ex:
            return f'? ({ex})'
    for m in ms:
        if m['i'] in nearl:
            log('near', m['i'], m['t'], m['id'], (m['x'], m['y']), 'light', lt(int(m['x']), int(m['y'])))

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    b14 = {i: e.r8(e.obj_addr(i) + 0x14) for i in mons}

    def nodraw(ids):
        def h():
            freeze()
            for i in mons:
                e.w8(e.obj_addr(i) + 0x14, (b14[i] | 8) if i in ids else (b14[i] & ~8))
        return h
    res = {'near': nearl}
    res['F'] = measure(e, log, 'F', nodraw(set())); e.shot('r3-5-F.png')
    res['D_near'] = measure(e, log, 'D_near (near not drawn)', nodraw(set(nearl))); e.shot('r3-5-Dnear.png')
    res['D_all'] = measure(e, log, 'D_all (none drawn)', nodraw(set(mons)))
    for k in nearl:
        res[f'only_{k}'] = measure(e, log, f'only {k} drawable', nodraw(set(nearl) - {k}))
    res['F2'] = measure(e, log, 'F2', nodraw(set()))
    return res
