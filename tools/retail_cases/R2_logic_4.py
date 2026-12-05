"""R2-logic 4 (DOS, DOSBox): level 9's brick-box walls on DOS (logic.md Open: the DOS `destroy` edge bug).

Standalone (not retail_run.py): .venv/bin/python tools/retail_cases/R2_logic_4.py WORK [--slot 23]

Same setup as R2_logic_3 (Amiga): retail level 9 (objects, gates from the DOS EXPRESS.PAK, map
MMAP009.CRU copied to MMAP001.CRU, llist record) installed as level 1, party start (32, 22), so all
four members stand on plate 11299 at boot -> brick 11271 -> destroy walls 11269, 11270, 11274,
11273 (north-edge, frame 0). The Amiga clears the north bits of cells (31,26), (32,26), (31,28),
(32,28) and keeps (31,28)'s west wall (flags $FC -> $54).

DOS: boot (V, title click, quick start), wait, then find the 64-byte-row map-flags plane in guest
RAM by matching the Amiga's flags_before.bin wall bits (mask $7C) on rows the destroy doesn't
touch, and read cells (31..32, 26..29) before and after. Screenshots boot*.png, game*.png."""
import os, sys, time, struct, importlib.util, argparse, json
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), 'tools'))
sys.path.insert(0, os.path.dirname(HERE))
_s = importlib.util.spec_from_file_location('r2', os.path.join(HERE, '_r2_logic.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)
from testmap import Level

DOSDIR = r2.DOS
CELLS = [(31, 26), (32, 26), (31, 27), (32, 27), (31, 28), (32, 28), (31, 29), (32, 29)]
AMIGA_REF = os.path.join(r2.ROOT, 'assets/analysis/skr/checks/R2-logic/r2l3b/flags_before.bin')


def files():
    lv = Level.from_retail(9)
    lv.start = (32, 22)
    lv.express = open(os.path.join(DOSDIR, 'GRA/EXPRESS.PAK'), 'rb').read()
    f = lv.disk_files()
    return {'GRA/LLIST.OBJ': f['llist.obj'], 'GRA/SPRITES.PAK': f['sprites.pak'],
            'GRA/EXPRESS.PAK': f['express.pak'],
            'GRA/MMAP001.CRU': open(os.path.join(DOSDIR, 'GRA/MMAP009.CRU'), 'rb').read()}


def find_flags(d, ref, h=64):
    """host address of flags cell (0,0): masked match of rows 10..20 (wall bits $7C)"""
    rows = range(8, 20)
    pat = bytes(ref[y * 64 + x] & 0x7C for y in rows for x in range(64))
    hits = []
    fmem = open(f'/proc/{d.pid()}/mem', 'rb', 0)
    for a, b in d.maps():
        if b - a < 0x100000 or b - a > 0x10000000:
            continue
        try:
            fmem.seek(a); m = fmem.read(b - a)
        except OSError:
            continue
        # candidate scan: first row's nonzero pattern anchor
        first = pat[:64]
        mm = bytes(x & 0x7C for x in m)
        i = mm.find(pat)
        while i >= 0:
            hits.append(a + i - 8 * 64)
            i = mm.find(pat, i + 1)
    return hits


def run(work, slot, log, keep=False):
    d = r2.Dos.launch(work, slot, files=files())
    res = {}
    try:
        time.sleep(6); d.shot('boot0.png')
        d.key('v'); time.sleep(10); d.shot('boot1.png')
        d.click_game(160, 100); time.sleep(5); d.shot('boot2.png')
        d.click_game(155, 120); time.sleep(4); d.shot('game0.png')
        ref = open(AMIGA_REF, 'rb').read()
        hits = find_flags(d, ref)
        log('flags plane candidates', [hex(h) for h in hits])
        res['hits'] = len(hits)
        if hits:
            base = hits[0]
            snaps = []
            for k in range(12):
                fl = d.read(base, 64 * 64)
                c = {f'{x},{y}': hex(fl[y * 64 + x]) for x, y in CELLS}
                if not snaps or snaps[-1][1] != c:
                    log(f'  +{k * 2}s', c); snaps.append((k * 2, c))
                time.sleep(2)
            res['first'] = snaps[0]; res['last'] = snaps[-1]
            fl = d.read(base, 64 * 64)
            open(os.path.join(work, 'dos_flags_after.bin'), 'wb').write(fl)
            res['diff_vs_amiga_before'] = [(i % 64, i // 64, hex(ref[i]), hex(fl[i])) for i in range(64 * 64)
                                           if (ref[i] ^ fl[i]) & 0x7C]
            log('cells whose wall bits differ from the Amiga before-state', res['diff_vs_amiga_before'])
        d.shot('game1.png')
    finally:
        if not keep:
            d.stop()
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('work'); ap.add_argument('--slot', type=int, default=23); ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    lf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); lf.write(s + '\n'); lf.flush()
    log('RESULT ' + json.dumps(run(os.path.abspath(a.work), a.slot, log, a.keep)))
