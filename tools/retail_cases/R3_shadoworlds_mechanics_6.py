"""R3-6: which of file 03's near frozen monsters cost the extra frame, and does it depend on where they
are? Setup as R3-4/R3-5 (file 03 at (5.5, 35.5), converge 150 ticks, every monster frozen, projectiles
hidden). Conditions: F; each near monster hidden alone; all near monsters moved (position poked) to
the far spots of hidden far monsters' neighbourhood ((40.5, 45.5) etc.); one far monster moved next
to the party (at (7.5, 37.5)) while the near ones stay moved away."""
import time, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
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
    farl = [m['i'] for m in ms if m['i'] not in nearl]
    log('near', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms if m['i'] in nearl])
    log('far', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms if m['i'] in farl])

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    types = {i: e.s16(e.obj_addr(i)) for i in mons}
    pos0 = {i: e.rd(e.obj_addr(i) + 2, 4) for i in mons}

    def hide(ids):
        for i in mons:
            e.w16(e.obj_addr(i), (~types[i] if i in ids else types[i]) & 0xFFFF)
    res = {}
    res['F'] = measure(e, log, 'F', freeze)
    for k in nearl:
        hide({k}); res[f'hide_{k}'] = measure(e, log, f'hide only {k}', freeze)
    hide(set())
    # move the near ones far away (next to far monsters' start positions, offset by half a cell)
    for n, k in enumerate(nearl):
        f = farl[n % len(farl)]
        x, y = struct.unpack('>HH', pos0[f])
        e.wr(e.obj_addr(k) + 2, struct.pack('>HH', (x + 0x80 * (1 + n // len(farl))) & 0xFFFF, y))
    e.wait_ticks(3)
    log('moved near ones to', [(k, e.pos(k)) for k in nearl])
    res['near_moved_far'] = measure(e, log, 'near ones moved far', freeze)
    e.shot('r3-6-moved.png')
    f = farl[0]
    e.wr(e.obj_addr(f) + 2, struct.pack('>HH', int(7.5 * 256), int(37.5 * 256)))
    e.wait_ticks(3)
    res['one_far_near'] = measure(e, log, f'far {f} moved to (7.5, 37.5)', freeze)
    e.shot('r3-6-onenear.png')
    return res
