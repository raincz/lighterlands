"""R2_balance_4: how soon does a free-roaming rat find a standing party, by distance?
Long room (x 4..60, y 10..24), quick-start party standing at cell (8, 17). One retail free-roaming
rat (trat 0x2f1f: period 1, box = whole level, scan nibble 0 -> every 40 look ticks, sight +0x2C
$10) is reset per trial to the retail initial AI state (state 0, +0x28 1, +0x2A 1, script $0100,
target 0) at (8.5 + d, 17.5) with a random facing and a poked LFSR state ($35376), then polled
until it targets someone (state 5/6/7). Logged: ticks to the first chase state, the state seen just
before it (3 = scan, 0 = walk bump), the rat's distance then, ticks to melee (state 7).
Members FORCE 0 / HP 500 so nobody dies. Runs in warp; poll granularity a few ticks."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record

RAT = 0x7F02
DISTS = [int(v) for v in os.environ.get('R2B4_D', '2,5,10,15,16,20,35,50').split(',')]
TRIALS = int(os.environ.get('R2B4_N', 6))
LIMIT = int(os.environ.get('R2B4_LIMIT', 4000))
RNG = 0x35376


def level():
    lv = Level()
    lv.room(4, 10, 60, 24)
    lv.start = (8, 17)
    lv.add(retail_record(id=0x2f1f), 30.5, 12.5, x26=RAT, x16=(0xFFFF, 2), visible=True)
    return lv


def run(e, log):
    rnd = random.Random(1234)
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
        e.w16(e.obj_addr(m) + 0x20, 500)
    ri = e.find_obj(RAT)
    a = e.obj_addr(ri)
    out = []
    for d in DISTS:
        for k in range(TRIALS):
            for m in range(4):
                e.w16(e.obj_addr(m) + 0x20, 500)
            # park the rat far away and idle while resetting (state 3 with a long count)
            x, y = int((8.5 + d) * 256), int(17.5 * 256)
            e.w16(a + 2, x); e.w16(a + 4, y)
            e.w8(a + 0x08, rnd.choice([0, 2, 4, 6]))
            e.w16(a + 0x1C, 0x0100); e.w8(a + 0x2B, 0)
            e.w8(a + 0x28, 1); e.w8(a + 0x2A, 1); e.w8(a + 0x29, 0)
            e.w32(RNG, rnd.randrange(1, 1 << 32))
            t0 = e.ticks()
            prev, path, tdet, tmel, via, pos_det = None, [], None, None, None, None
            while e.ticks() - t0 < LIMIT:
                st = e.r8(a + 0x29)
                t = e.ticks() - t0
                if st != prev:
                    path.append((t, st))
                    if st in (5, 6, 7) and tdet is None:
                        tdet, via, pos_det = t, prev, e.pos(ri)
                    if st == 7 and tmel is None:
                        tmel = t
                        break
                    prev = st
                time.sleep(0.0005)
            looks = sum(1 for _, s in path if s == 3)
            r = dict(d=d, k=k, tdet=tdet, via=via, pos_det=pos_det, tmel=tmel, tgt=e.r8(a + 0x2B),
                     looks_before=sum(1 for tt, s in path if s == 3 and (tdet is None or tt < tdet)),
                     path=path[:12])
            log(r)
            out.append(r)
    summ = {}
    for d in DISTS:
        rs = [r for r in out if r['d'] == d]
        summ[d] = dict(tdet=[r['tdet'] for r in rs], via=[r['via'] for r in rs], tmel=[r['tmel'] for r in rs])
    log('summary', summ)
    return summ
