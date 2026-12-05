"""R2-8: split the fight's cost on file 09 (index 8 at (7.5, 24.5), R1-2's spot) and file 03 (index 2
at (5.5, 35.5)) between monster AI and projectiles. Conditions (warp off, 15 s each, party HP held
at 999 with a 10 ms poll, converge at real speed):
  A  as R1-2 (monsters live, the fight on);
  P  monsters live, but every projectile in the air is hidden (type complemented) at each 10 ms
     poll (about 8 polls per tick), so shots exist for at most about one tick;
  F  monsters frozen (+0x11 held at 255) and projectiles removed.
Measured as R2-5: real ticks/s, max_frames_per_flip ($1B386), shots in the air on average."""
import time, struct
import R2_shadoworlds_mechanics_5 as c5
from _r2_shadoworlds_mechanics import monsters, SHOTS

SPOTS = [(8, 7.5, 24.5), (2, 5.5, 35.5)]


def kill_shots(e):
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)


def run(e, log):
    res = {}
    for lv, x, y in SPOTS:
        if not e.goto(lv, x, y, log=log, settle=False):
            res[lv] = 'goto failed'; continue
        e.set_warp(False)
        T = e.ticks()
        while e.ticks() - T < 150:
            c5.keep(e); time.sleep(0.01)
        r = {'A': c5.measure(e, log, f'L{lv}-A')}
        r['P'] = c5.measure(e, log, f'L{lv}-P', lambda: kill_shots(e))
        mons = [m['i'] for m in monsters(e)]

        def freeze():
            for i in mons:
                e.w8(e.obj_addr(i) + 0x11, 255)
        freeze(); kill_shots(e)
        r['F'] = c5.measure(e, log, f'L{lv}-F', freeze)
        r['A2'] = c5.measure(e, log, f'L{lv}-A2', lambda: [e.w8(e.obj_addr(i) + 0x11, 0) for i in mons if e.r8(e.obj_addr(i) + 0x11) == 255])
        res[lv] = r
    return res
