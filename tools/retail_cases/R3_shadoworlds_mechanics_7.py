"""R3-7: the per-tick work time on file 03, measured below the frame quantum. A tick takes a whole
number of frames (>= 3), so R2-7/R3-4..6's frames-per-tick only say on which side of 3 frames the
work falls. Here a UAE breakpoint on frame_flip $1B388 (entered once per game tick after the work)
reads frame_count $3C8A2 and the beam line (VPOSR/VHPOSR). The flip clears frame_count ($1B3AA), swaps
the buffers and then waits for the next vblank ($1B438 -> $1B308), where the next tick's work starts with
frame_count = 1; so work = (frames - 1) x 313 + line, in PAL lines of 64 us, and a tick lasts
max(3, ceil(work)) frames. The breakpoint is set once ('f' toggles) and the conditions are switched
while the emulator is stopped at it; the first 4 hits of each condition are dropped. Setup as R3-4 (file 03 at (5.5, 35.5), converge 150
ticks, HP held at 999). Conditions: A (live fight), F (all monsters frozen, projectiles hidden),
D (frozen and all not drawn, +0x14 bit 3), Hf (frozen, the monsters farther than 9 cells hidden),
Hn (frozen, the near ones hidden), H (all hidden)."""
import time, re, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
from R3_shadoworlds_mechanics_4 import keep

NHITS = 36


def work_samples(e, log, tag, hold, n=NHITS):
    keep(e); hold()
    e.go()
    vals = []
    misses = 0; skip = 4
    while len(vals) < n and misses < 5:
        s = e.wait_break(timeout=10)
        if not s:
            misses += 1; continue
        fc = e.r16(0x3C8A2)
        out = e.dbg('e')
        m1 = re.search(r'004 VPOSR\s+([0-9A-F]{4})', out); m2 = re.search(r'006 VHPOSR\s+([0-9A-F]{4})', out)
        if m1 and m2 and skip <= 0:
            v = ((int(m1.group(1), 16) & 1) << 8) | (int(m2.group(1), 16) >> 8)
            vals.append((fc, v, (fc - 1) * 313 + v))
        skip -= 1
        keep(e); hold()
        e.go()
    s = e.dbg('r')                        # stop again (at the breakpoint or anywhere) for the next condition
    w = sorted(x[2] for x in vals)
    d = dict(n=len(w), mean_lines=round(sum(w) / max(1, len(w)), 1), median=w[len(w) // 2] if w else None,
             min=w[0] if w else None, max=w[-1] if w else None, mean_frames=round(sum(w) / max(1, len(w)) / 313, 3))
    log(f'[{tag}] work per tick {d}\n   samples (frames, line, lines): {vals}')
    return d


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
    log('monsters', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms], 'near', nearl)
    res = {}
    log(e.dbg('f 1b388'))
    res['A'] = work_samples(e, log, 'A live fight', lambda: None)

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

    def setup(hidden=(), nodraw=()):
        def h():
            freeze()
            for i in mons:
                e.w16(e.obj_addr(i), (~types[i] if i in hidden else types[i]) & 0xFFFF)
                e.w8(e.obj_addr(i) + 0x14, (b14[i] | 8) if i in nodraw else b14[i])
        return h
    res['F'] = work_samples(e, log, 'F frozen', setup())
    res['D'] = work_samples(e, log, 'D frozen, none drawn', setup(nodraw=set(mons)))
    res['Hf'] = work_samples(e, log, 'Hf far hidden', setup(hidden=set(mons) - set(nearl)))
    res['Hn'] = work_samples(e, log, 'Hn near hidden', setup(hidden=set(nearl)))
    res['H'] = work_samples(e, log, 'H all hidden', setup(hidden=set(mons)))
    res['F2'] = work_samples(e, log, 'F2 frozen again', setup())
    log(e.dbg('f 1b388')); e.dbg('g')
    return res
