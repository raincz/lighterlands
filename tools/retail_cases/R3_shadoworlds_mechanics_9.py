"""R3-9: reconcile R3-5 (frozen monsters marked not drawn, +0x14 bit 3 re-poked every ~10 ms: still
4.0 frames per tick) with R3-7 (bit 3 poked while stopped at the flip: work as with the monsters
hidden). Setup as R3-4. (1) Bit 3 set once on every frozen monster, +0x14 read back each tick for 20
ticks (does the game clear it?). (2) Real rate (warp off, 10 s) for F, D (bit 3 re-poked in a tight
loop) and H, twice each, interleaved."""
import time, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
from R3_shadoworlds_mechanics_4 import keep


def rate(e, hold, secs=10):
    t1 = time.time()
    while time.time() - t1 < 2:
        keep(e); hold()
    t0, k0 = time.time(), e.ticks()
    while time.time() - t0 < secs:
        keep(e); hold()
    return round(50 * (time.time() - t0) / (e.ticks() - k0), 3)


def run(e, log):
    e.goto(2, 5.5, 35.5, log=log, settle=False)
    e.set_warp(False)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(e); time.sleep(0.01)
    ms = monsters(e); mons = [m['i'] for m in ms]

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    types = {i: e.s16(e.obj_addr(i)) for i in mons}
    b14 = {i: e.r8(e.obj_addr(i) + 0x14) for i in mons}
    for i in mons:
        e.w8(e.obj_addr(i) + 0x14, b14[i] | 8)
    rb = []
    T = e.ticks(); last = None
    while e.ticks() - T < 20:
        freeze()
        v = tuple(e.r8(e.obj_addr(i) + 0x14) for i in mons)
        if v != last:
            rb.append((e.ticks() - T, [hex(x) for x in v])); last = v
        time.sleep(0.002)
    log('read-back after setting bit 3 once:', rb)

    def F():
        freeze()
        for i in mons:
            e.w16(e.obj_addr(i), types[i] & 0xFFFF); e.w8(e.obj_addr(i) + 0x14, b14[i])

    def D():
        freeze()
        for i in mons:
            e.w16(e.obj_addr(i), types[i] & 0xFFFF); e.w8(e.obj_addr(i) + 0x14, b14[i] | 8)

    def H():
        freeze()
        for i in mons:
            e.w16(e.obj_addr(i), ~types[i] & 0xFFFF); e.w8(e.obj_addr(i) + 0x14, b14[i])
    res = {'readback': rb}
    for rep in range(2):
        for tag, h in (('F', F), ('D', D), ('H', H)):
            res[f'{tag}{rep}'] = rate(e, h); log(tag, rep, 'frames per tick', res[f'{tag}{rep}'])
    return res
