"""R2-logic 5 (DOS, DOSBox): every retail `destroy` wall of one level, run on DOS (logic.md Open).

Standalone: .venv/bin/python tools/retail_cases/R2_logic_5.py WORK LEVEL [--slot 23] [--delay 40]

Retail level LEVEL (objects, DOS EXPRESS.PAK gates, MMAPnnn.CRU as MMAP001.CRU, llist record)
installed as level 1. Added: a floor plate (retail 10293 record, weight 0..3999) at the party start
cell, and one gate per destroy wall of the level (plate -> toggle, delay byte --delay, i.e.
8*delay event passes, so the flags plane can be found and read before the walls go).
The flags plane is found in guest RAM as plane B (unchanged by play) minus 8192 bytes (layout
seen in R2_logic_4: flags, A, B, 64x64 each), and checked by its north bits (3) against plane A's
north walls ($20). Logged: the flags bytes of each wall's cell and the cell east of it, from the
start until 150 s; screenshots."""
import os, sys, time, struct, importlib.util, argparse, json
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE)))
_s = importlib.util.spec_from_file_location('r2', os.path.join(HERE, '_r2_logic.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)
from testmap import Level, retail_record, level_records, disk_file, bk_decode, DISK2, TYPE

DOSDIR = r2.DOS


def walls(n):
    out = []
    for r in level_records(n):
        t = struct.unpack('>h', r[:2])[0]
        if (t if t >= 0 else ~t) == TYPE['destroy']:
            x, y = struct.unpack('>HH', r[2:6])
            out.append(dict(id=struct.unpack('>H', r[0x26:0x28])[0], x=x / 256, y=y / 256,
                            frame=struct.unpack('>H', r[10:12])[0]))
    return out


def planes(n):
    disk = open(DISK2, 'rb').read()
    m = disk_file(f'mmap{n:03d}.pak', disk)
    raw, _ = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
    return raw[:4096], raw[4096:8192]


def files(n, delay, start):
    lv = Level.from_retail(n)
    lv.start = start
    lv.express = open(os.path.join(DOSDIR, 'GRA/EXPRESS.PAK'), 'rb').read()
    P = 0x7F61
    offs = [lv.gate([(P, 0)], target=w['id'], action=0, delay=delay) for w in walls(n)]
    # a plate lists up to 4 output gates (+0x22, +0x24, +0x1E, +0x12); chain extra plates if needed
    for k in range(0, len(offs), 4):
        o = offs[k:k + 4] + [0xFFFF] * (4 - len(offs[k:k + 4]))
        pid = P if k == 0 else P + k
        lv.add(retail_record(id=10293), start[0] + 0.5, start[1] + 0.5, x26=pid, x22=o[0], x24=o[1],
               x1e=o[2], x12=o[3], x16=1, x18=3999)
    # gates for plates beyond the first take their own plate id as input
    g = bytearray(lv.gates)
    for k, off in enumerate(offs):
        struct.pack_into('>H', g, off + 4, P + (k // 4) * 4)
    lv.gates = bytes(g)
    f = lv.disk_files()
    return {'GRA/LLIST.OBJ': f['llist.obj'], 'GRA/SPRITES.PAK': f['sprites.pak'],
            'GRA/EXPRESS.PAK': f['express.pak'],
            'GRA/MMAP001.CRU': open(os.path.join(DOSDIR, f'GRA/MMAP{n:03d}.CRU'), 'rb').read()}


def find_flags(d, A, B):
    hits = []
    fmem = open(f'/proc/{d.pid()}/mem', 'rb', 0)
    pat = B[16 * 64:32 * 64]
    for a, b in d.maps():
        if b - a < 0x100000 or b - a > 0x10000000:
            continue
        try:
            fmem.seek(a); m = fmem.read(b - a)
        except OSError:
            continue
        i = m.find(pat)
        while i >= 0:
            Bh = a + i - 16 * 64
            F = d.read(Bh - 8192, 4096)
            score = sum(((F[k] >> 3) & 1) == ((A[k] >> 5) & 1) for k in range(4096))
            hits.append((Bh - 8192, score))
            i = m.find(pat, i + 1)
    return hits


def find_records(d, ws):
    """DOS object records (little-endian words): type $27 + x + y of each wall"""
    out = {}
    fmem = open(f'/proc/{d.pid()}/mem', 'rb', 0)
    for a, b in d.maps():
        if b - a < 0x100000 or b - a > 0x10000000:
            continue
        try:
            fmem.seek(a); m = fmem.read(b - a)
        except OSError:
            continue
        for w in ws:
            pat = struct.pack('<HHH', TYPE['destroy'], int(w['x'] * 256), int(w['y'] * 256))
            i = m.find(pat)
            while i >= 0:
                if struct.unpack('<H', m[i + 0x26:i + 0x28])[0] == w['id']:
                    out[w['id']] = a + i
                i = m.find(pat, i + 1)
    return out


def run(work, n, slot, delay, log, start=None):
    ws = walls(n)
    A, B = planes(n)
    if start is None:
        w = ws[0]
        start = (int(w['x']), int(w['y']) if w['y'] % 1 else int(w['y']))
    log('level', n, 'walls', ws, 'start', start)
    cells = []
    for w in ws:
        cx, cy = int(w['x']), int(w['y'])
        cells += [(cx, cy), (cx + 1, cy)]
    d = r2.Dos.launch(work, slot, files=files(n, delay, start))
    res = dict(level=n, walls=ws)
    try:
        time.sleep(6); d.key('v'); time.sleep(10)
        d.click_game(160, 100); time.sleep(5)
        d.click_game(155, 120); time.sleep(3)
        t0 = time.time()
        hits = find_flags(d, A, B)
        log('flags candidates (host, north-bit agreement /4096)', [(hex(h), s) for h, s in hits])
        hits = [h for h in hits if h[1] > 3900]
        if not hits:
            res['error'] = 'flags plane not found'; return res
        base = hits[0][0]
        d.shot('start.png')
        recs = find_records(d, ws)
        log('wall records (host)', {k: hex(v) for k, v in recs.items()})
        snaps = []
        while time.time() - t0 < 150:
            F = d.read(base, 4096)
            c = {f'{x},{y}': hex(F[y * 64 + x]) for x, y in cells}
            for k, h in recs.items():
                r = d.read(h, 0x30)
                c[k] = 'type %d frame %d +14 %02x' % (struct.unpack('<h', r[:2])[0], struct.unpack('<H', r[10:12])[0], r[0x14])
            if not snaps or snaps[-1][1] != c:
                log(f'  +{time.time() - t0:.0f}s', c); snaps.append((round(time.time() - t0), c))
            time.sleep(3)
        d.shot('end.png')
        res['plane_A'] = {f'{x},{y}': hex(A[y * 64 + x]) for x, y in cells}
        res['first'] = snaps[0]; res['last'] = snaps[-1]
    finally:
        d.stop()
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('work'); ap.add_argument('level', type=int)
    ap.add_argument('--slot', type=int, default=23); ap.add_argument('--delay', type=int, default=40)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    lf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); lf.write(s + '\n'); lf.flush()
    log('RESULT ' + json.dumps(run(os.path.abspath(a.work), a.level, a.slot, a.delay, log)))
