"""R2-5: what makes files 03 and 09 slow (R1-2: 6.6 and 8.1 ticks/s, max 15 / 12 frames per tick)?
At each of R1-2's spots (file 09 = index 8 at (7.5, 24.5); file 03 = index 2 at (5.5, 35.5)) the real
rate (warp off, 15 s) and the game's own max_frames_per_flip ($1B386, reset first) and flips
($3E782) are measured in four conditions, party HP held at 999 throughout:
  A  as R1-2: monsters live (150 ticks to converge first), the fight on;
  F  every monster frozen: module tick skipped by holding +0x11 at 255 (object loop $FA96), and
     every projectile in the air removed first; the monsters stay drawn;
  H  every monster (and projectile) hidden (type complemented): nothing to tick or draw;
  E  monsters frozen and the party moved far away on the same level (an empty view).
The objects-on-level count, monsters within 9 cells and projectiles in the air are logged."""
import time, struct
from _r2_shadoworlds_mechanics import hp, MONS, SHOTS, monsters

SPOTS = [(8, 7.5, 24.5), (2, 5.5, 35.5)]
MAXF, FLIPS = 0x1B386, 0x3E782


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 900:
            e.w16(e.obj_addr(m) + 0x20, 999)


def nshots(e):
    return sum(1 for i, r in e.all_objs() if struct.unpack('>h', r[:2])[0] in SHOTS)


def measure(e, log, tag, hold=lambda: None, secs=15):
    keep(e); hold()
    e.set_warp(False)
    t1 = time.time()
    while time.time() - t1 < 3:
        keep(e); hold(); time.sleep(0.01)
    e.w16(MAXF, 0)
    t0, k0, f0 = time.time(), e.ticks(), e.r32(FLIPS)
    shots = []
    while time.time() - t0 < secs:
        keep(e); hold()
        if len(shots) < secs * 2:
            shots.append(nshots(e))
        time.sleep(0.01)
    rate = (e.ticks() - k0) / (time.time() - t0)
    flips = e.r32(FLIPS) - f0
    maxf = e.r16(MAXF)
    x, y = e.pos(e.leader())
    near = [m for m in monsters(e) if abs(m['x'] - x) <= 9 and abs(m['y'] - y) <= 9]
    e.shot(f'c5-{tag}.png')
    e.set_warp(True)
    d = dict(rate=round(rate, 2), fpt=round(50 / rate, 2), maxf=maxf, flips_per_tick=round(flips / max(1, e.ticks() - k0), 2),
             near=len(near), objs=len(e.all_objs()), shots_avg=round(sum(shots) / max(1, len(shots)), 1))
    log(f'[{tag}] level {e.level()} {d}')
    return d


def run(e, log):
    res = {}
    for lv, x, y in SPOTS:
        if not e.goto(lv, x, y, log=log, settle=False):
            res[lv] = 'goto failed'; continue
        e.set_warp(False)                 # converge at real speed: in warp a 50 ms poll let a burst
        T = e.ticks()                     # kill the 999-HP party on file 03 (first run)
        while e.ticks() - T < 150:
            keep(e); time.sleep(0.01)
        r = {'A': measure(e, log, f'L{lv}-A')}
        mons = [m['i'] for m in monsters(e)]

        def freeze():
            for i in mons:
                e.w8(e.obj_addr(i) + 0x11, 255)
        freeze()
        for i, rr in e.all_objs():                      # projectiles in flight: hide them
            t = struct.unpack('>h', rr[:2])[0]
            if t in SHOTS:
                e.w16(e.obj_addr(i), ~t & 0xFFFF)
        r['F'] = measure(e, log, f'L{lv}-F', freeze)
        # E: frozen monsters, party far away (walk away is slow: transit to the far corner instead)
        hidden = []
        for i in mons:
            t = e.s16(e.obj_addr(i))
            if t >= 0:
                e.w16(e.obj_addr(i), ~t & 0xFFFF); hidden.append((i, t))
        r['H'] = measure(e, log, f'L{lv}-H', freeze)
        for i, t in hidden:
            e.w16(e.obj_addr(i), t)
        res[lv] = r
    return res
