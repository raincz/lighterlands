"""R2-logic 2: the retail level 5 light-sensor ambush re-shows a dead monster (logic.md Open, $2D26).

Retail level 5 installed as level 1 (Level.from_retail(5)). Light sensors 10611/10612 (west faces
at (30.88, 56.5)/(30.88, 54.5)) feed gate 608 (mode 1: pulse lever 10620 if off; on release the
inverse every pass), and lever 10620 feeds gates 524-566 (mode 1: show monster7 10616-10619,
delay 0; on release hide every pass). So the four monsters stand there while the sensors see
light and vanish when it goes.

Party start (24, 55); a lit torch (first retail ttorch record, fuel 99) at (24.5, 55.5).
Member 0 takes the torch and walks to (28.5, 55.5) -> sensors lit -> monsters shown.
Monster 10616's HP is poked to 0 (setup poke; the death itself is the game's, $154B4).
Member 0 walks west to (17.5, 55.5) (dark sensors: the live monsters vanish), then back.
Logged every tick: the four monster records, sensor/lever +0x14, object count."""
import importlib.util, os, struct, time
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import Level, retail_record

OBJ = 0x44E20
MON = [10616, 10617, 10618, 10619]
SENS = [10611, 10612]
LEVER = 10620
TORCH = 0x7F01
VICTIM = int(os.environ.get('R2L2_VICTIM', '10616'))


def level():
    lv = Level.from_retail(5)
    lv.start = (24, 55)
    lv.add(retail_record('ttorch'), 24.5, 55.5, x26=TORCH, x1e=(99, 1), x1f=(99, 1))
    return lv


def mrec(e, i):
    r = e.rd(OBJ + 0x30 * i, 0x30)
    t, x, y = struct.unpack('>hHH', r[:6])
    return (t, round(x / 256, 2), round(y / 256, 2), hex(struct.unpack('>H', r[0x26:0x28])[0]),
            hex(struct.unpack('>H', r[0x1C:0x1E])[0]), struct.unpack('>H', r[0x20:0x22])[0])


def snap(e, ix):
    d = {k: mrec(e, i) for k, i in ix['mon'].items()}
    d['sens'] = [hex(e.r8(OBJ + 0x30 * i + 0x14)) for i in ix['sens']]
    d['lever'] = (hex(e.r8(OBJ + 0x30 * ix['lever'] + 0x14)), e.r16(OBJ + 0x30 * ix['lever'] + 0x0A))
    d['n'] = e.r16(0x33006)
    d['m0'] = OA.pos(e, 0)
    return d


def trace(e, log, ix, ticks, tag, stop=None):
    last = None; t0 = e.ticks(); wall = time.time(); prev = None; rows = []
    while e.ticks() - t0 < ticks:
        t = e.ticks()
        if t == last:
            if time.time() - wall > 15:
                log(tag, 'ticks stalled at', t); rows.append(('stall', t)); return rows
            time.sleep(0.002); continue
        last = t; wall = time.time()
        d = snap(e, ix)
        key = {k: v for k, v in d.items() if k != 'm0'}
        if key != prev:
            log(f'  {tag} t{t}', d); rows.append((t, d)); prev = key
        if stop and stop(d):
            break
    return rows


def run(e, log):
    ix = dict(mon={m: e.find_obj(m) for m in MON}, sens=[e.find_obj(s) for s in SENS], lever=e.find_obj(LEVER))
    ti = e.find_obj(TORCH)
    log('indices', ix, 'torch', ti, 'count-1', e.r16(0x33006))
    e.wait_ticks(5)
    log('start', snap(e, ix))
    res = {'took_torch': OA.take(e, 0, ti, log)}
    log('torch +0x14/15', hex(e.r16(OBJ + 0x30 * ti + 0x14)))
    e.issue(lambda: OA.walk(e, 0, 28.5, 55.5), 0)
    vi = ix['mon'][VICTIM]
    rows = trace(e, log, ix, 120, 'light', stop=lambda d: d[VICTIM][0] >= 0)
    res['shown'] = rows[-1] if rows else None
    e.wait_ticks(3)
    e.shot('shown.png')
    e.w16(OBJ + 0x30 * vi + 0x20, 0)
    e.wait_until(lambda: e.s16(OBJ + 0x30 * vi) == -1, timeout=60)
    res['dead'] = mrec(e, vi)
    log('victim dead', res['dead'], 't', e.ticks())
    e.issue(lambda: OA.walk(e, 0, 17.5, 55.5), 0)
    rows = trace(e, log, ix, 150, 'dark')
    res['dark_end'] = snap(e, ix)
    e.shot('dark.png')
    log('before relight: victim record', mrec(e, vi))
    e.issue(lambda: OA.walk(e, 0, 28.5, 55.5), 0)
    rows = trace(e, log, ix, 200, 'relight')
    res['relight_tail'] = rows[-5:]
    e.shot('relight.png')
    res['end_ticks'] = e.ticks()
    return res
