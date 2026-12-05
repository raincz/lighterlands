"""R3-4: what costs the extra frame per tick on file 03 with every monster frozen (R2-7: 3.99 frames
per tick frozen, 3.0 hidden). Party sent to file 03 (index 2) at (5.5, 35.5), HP held at 999, monsters
converge for 150 ticks at real speed (as R2-5/R2-7). Then every monster is frozen (+0x11 held at 255,
module tick skipped) and projectiles hidden. Conditions (warp off; frames per tick from the real rate
over 10 s, max_frames_per_flip $1B386):
  F    all monsters frozen;
  Hn   frozen, only the monsters within 9 cells of the leader hidden;
  Hf   frozen, only the monsters farther than 9 cells hidden;
  H    all monsters hidden.
In F and H the CPU is sampled: the UAE debugger is entered at random real times and the PC read
(N samples each); the PCs are bucketed offline by routine. light_dirty ($3C974) is polled too."""
import time, re, random, struct
from _r3_shadoworlds_mechanics import hp, MONS, SHOTS, monsters

MAXF = 0x1B386
LIGHT_DIRTY = 0x3C974
NSAMP = 220


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 900:
            e.w16(e.obj_addr(m) + 0x20, 999)


def pc(e):
    out = e.dbg('r')
    m = re.search(r'PC\s*[:=]?\s*([0-9A-Fa-f]{6,8})', out)
    if not m:
        pcs = re.findall(r'^([0-9A-F]{8}) ', out, re.M)
        return pcs[-1] if pcs else None
    return m.group(1)


def measure(e, log, tag, hold, secs=10):
    keep(e); hold()
    t1 = time.time()
    while time.time() - t1 < 2:
        keep(e); hold(); time.sleep(0.01)
    e.w16(MAXF, 0)
    t0, k0 = time.time(), e.ticks()
    dirty = 0; polls = 0
    while time.time() - t0 < secs:
        keep(e); hold()
        polls += 1; dirty += e.r16(LIGHT_DIRTY) != 0
        time.sleep(0.005)
    rate = (e.ticks() - k0) / (time.time() - t0)
    d = dict(rate=round(rate, 2), fpt=round(50 / rate, 2), maxf=e.r16(MAXF), light_dirty_polls=f'{dirty}/{polls}')
    log(f'[{tag}] {d}')
    return d


def sample(e, log, tag, hold, n=NSAMP):
    pcs = []
    for k in range(n):
        keep(e); hold()
        time.sleep(random.uniform(0.05, 0.25))
        try:
            p = pc(e)
        except Exception as ex:
            log('dbg error', ex); p = None
        e.dbg('g')
        if p:
            pcs.append(p)
    log(f'[{tag}] {len(pcs)} PC samples: {" ".join(pcs)}')
    return pcs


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
    log('leader', (lx, ly), 'monsters', [(m['i'], m['t'], m['id'], m['x'], m['y'], m['st']) for m in ms])
    for i in mons:
        a = e.obj_addr(i); mod = e.r32(a + 0xC)
        log(f'  mon {i} type {e.s16(a)} frame {e.r16(a + 0xA)} +0x14 {e.r8(a + 0x14):02x} +0x15 {e.r8(a + 0x15):02x} module {mod:x} class {e.r16(mod + 0x24):04x}')

    def freeze():
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
    freeze()
    for i, rr in e.all_objs():
        t = struct.unpack('>h', rr[:2])[0]
        if t in SHOTS:
            e.w16(e.obj_addr(i), ~t & 0xFFFF)
    types = {i: e.s16(e.obj_addr(i)) for i in mons}

    def hide(ids):
        for i in mons:
            e.w16(e.obj_addr(i), (~types[i] if i in ids else types[i]) & 0xFFFF)
    res = {'near': nearl, 'n': len(mons)}
    res['F'] = measure(e, log, 'F', freeze)
    res['F_pcs'] = sample(e, log, 'F', freeze)
    hide(set(nearl)); res['Hn'] = measure(e, log, 'Hn', freeze)
    hide(set(mons) - set(nearl)); res['Hf'] = measure(e, log, 'Hf', freeze)
    hide(set(mons)); res['H'] = measure(e, log, 'H', freeze)
    res['H_pcs'] = sample(e, log, 'H', freeze)
    hide(set())
    res['F2'] = measure(e, log, 'F2', freeze)
    return res
