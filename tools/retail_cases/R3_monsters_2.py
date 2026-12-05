"""R3-monsters 2: at a blind corner, does a wandering monster find a standing party by walking into
it (state 0 blocked by a living member -> state 5) or by a scan (state 3 -> 5)?
Map: a 1-cell L corridor, arm A along y 17 (x 24..30), arm B down x 30 (y 17..22), corner cell
(30,17). The quick-start party stands at (30, PY) in arm B (default PY 18: the cell just round the
corner). From arm A the party is visible (cell trace, $15770) only from x >= 28 for PY 18 (from the
corner cell only for PY >= 19); everywhere else in arm A the wall hides it.
Monster (R3_KIND):
  rat: the retail free-roaming rat $2F1F (period 1, box = whole level, +0x25 0: scan every 40 look
       ticks, sight $10).
  m7:  a retail monster7 record rebuilt as a whole-level wanderer with +0x25 $99 (scan every 4 look
       ticks), sight $40, period 1, +0x07 0 (no light rule, no ranged), attack 0.
Per trial the monster is put at (25.5,17.5) with a random facing, state 0, +0x28 1, the scan
counter +0x2A random in 1..reload (a monster that has been wandering a while), target 0, script
$0100 and a random LFSR state; then the state is polled until it targets someone (5/6/7).
Logged per trial: ticks to detection, the state seen just before (0 = walk bump, 3 = scan),
the monster's position and facing then. Members HP 500 so nobody dies."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster

MON = 0x7F02
KIND = os.environ.get('R3_KIND', 'rat')
PY = int(os.environ.get('R3_PY', 18))
TRIALS = int(os.environ.get('R3_N', 30))
LIMIT = int(os.environ.get('R3_LIMIT', 8000))
RNG = 0x35376


def level():
    lv = Level()
    lv.room(24, 17, 30, 17)
    lv.room(30, 17, 30, 22)
    lv.wall_n(30, 18, on=False)          # open the corner: arm A's south wall under the corner cell
    lv.wall_w(30, 17, on=False)          # and arm B's west wall beside it
    lv.start = (30, PY)
    if KIND == 'rat':
        lv.add(retail_record(id=0x2f1f), 25.5, 17.5, x26=MON, x16=(0xFFFF, 2), visible=True)
    else:
        lv.add(monster('monster7', 25.5, 17.5, MON, hp=50, state=0, aggr=0x99, sight=0x40, period=1,
                       f07=0, c28=1, scan=1, hidden=False))
    return lv


def run(e, log):
    rnd = random.Random(int(os.environ.get('R3_RS', 4321)))
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 500)
    log('party', [e.pos(m) for m in range(4)])
    mi = e.find_obj(MON)
    a = e.obj_addr(mi)
    log('monster', e.obj(mi).hex())
    reload_ = (10 - (e.r8(a + 0x25) >> 4)) * 4
    out = []
    for k in range(TRIALS):
        for m in range(4):
            e.w16(e.obj_addr(m) + 0x20, 500)
        e.w8(a + 0x29, 3); e.w8(a + 0x28, 200)          # park while resetting
        e.w16(a + 2, int(25.5 * 256)); e.w16(a + 4, int(17.5 * 256))
        e.w8(a + 0x08, rnd.choice([0, 2, 4, 6]))
        e.w16(a + 0x1C, 0x0100); e.w8(a + 0x2B, 0)
        e.w8(a + 0x2A, rnd.randint(1, reload_))
        e.w32(RNG, rnd.randrange(1, 1 << 32))
        e.w8(a + 0x28, 1); e.w8(a + 0x29, 0)
        t0 = e.ticks()
        prev, path, tdet, via, pos_det, face = None, [], None, None, None, None
        while e.ticks() - t0 < LIMIT:
            st = e.r8(a + 0x29)
            if st != prev:
                t = e.ticks() - t0
                path.append((t, st))
                if st in (5, 6, 7):
                    tdet, via, pos_det, face = t, prev, e.pos(mi), e.r8(a + 0x08)
                    break
                prev = st
            time.sleep(0.0003)
        r = dict(k=k, tdet=tdet, via=via, pos=pos_det, face=face, tgt=e.r8(a + 0x2B),
                 looks=sum(1 for _, s in path if s == 3), path=path[-6:])
        log(r)
        out.append(r)
    vias = {}
    for r in out:
        vias[str(r['via'])] = vias.get(str(r['via']), 0) + 1
    summ = dict(kind=KIND, py=PY, vias=vias, tdet=sorted(r['tdet'] for r in out if r['tdet'] is not None),
                none=sum(1 for r in out if r['tdet'] is None))
    log('summary', summ)
    return summ
