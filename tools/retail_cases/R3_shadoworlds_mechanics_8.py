"""R3-8: a CPU profile of file 03's frozen-monster cost. The UAE debugger is entered (F12+d, which
only takes effect at a frame boundary), then 'fc N' runs a random N colour clocks (0..12 frames, a
multiple of both 3- and 4-frame ticks) and the PC is read: a time-uniform PC sample. Setup as R3-4
(file 03 at (5.5, 35.5), converge 150 ticks, HP held at 999, every monster frozen, projectiles hidden).
Conditions F (frozen) and H (all monsters hidden), NS samples each, interleaved in blocks of 25 so a
drift can't bias one side. PCs are bucketed offline by routine."""
import time, re, random, struct
from _r3_shadoworlds_mechanics import hp, SHOTS, monsters
from R3_shadoworlds_mechanics_4 import keep

NS = 300
FRAME_CCK = 227 * 313


def pc_sample(e):
    n = random.randrange(0, 12 * FRAME_CCK)
    e.dbg(f'fc {n}', timeout=20)
    out = e.dbg('r')
    m = re.findall(r'^([0-9A-F]{8}) [0-9a-f]{4}', out, re.M)
    e.dbg('g')
    return m[-1] if m else None


def run(e, log):
    e.goto(2, 5.5, 35.5, log=log, settle=False)
    e.set_warp(False)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(e); time.sleep(0.01)
    ms = monsters(e)
    mons = [m['i'] for m in ms]
    log('monsters', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms])

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    types = {i: e.s16(e.obj_addr(i)) for i in mons}

    def setup(hidden):
        for i in mons:
            e.w16(e.obj_addr(i), (~types[i] if hidden else types[i]) & 0xFFFF)
    pcs = {'F': [], 'H': []}
    for blk in range(NS // 25):
        for tag in ('F', 'H'):
            setup(tag == 'H'); freeze(); keep(e)
            time.sleep(1.0)
            k0 = e.ticks(); t0 = time.time()
            for _ in range(25):
                keep(e); freeze()
                p = pc_sample(e)
                if p:
                    pcs[tag].append(p)
                time.sleep(random.uniform(0.02, 0.1))
    for tag in pcs:
        log(f'[{tag}] {len(pcs[tag])} PC samples: {" ".join(pcs[tag])}')
    return {k: len(v) for k, v in pcs.items()}
