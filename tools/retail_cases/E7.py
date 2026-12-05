"""E7: revert-on-release gates and the event queue on level 10.

Level 10 (map, llist entry, object list, gate table) is copied into the level 1 slot, the party
starting where level 9's stairs land (2.25, 2.125). The event queue $3537E (48 x 10 bytes; free =
delay word $FFFF) is sampled continuously: number of non-free entries, their delays/targets."""
import os, sys, struct, time
from collections import Counter
from testmap import Level, level_records, disk_file, bk_decode, express_levels, write_pak, DISK2

EVQ, N = 0x3537E, 48


def level():
    disk = open(DISK2, 'rb').read()
    m = disk_file('mmap010.pak', disk)
    raw, _ = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
    h = len(raw) // 128
    lv = Level(height=h)
    lv.a, lv.b = bytearray(raw[:64 * h]), bytearray(raw[64 * h:])
    ll = disk_file('llist.obj', disk)
    lv.llist[0:40] = ll[9 * 40:10 * 40]
    lv.objects = list(level_records(10))
    lv.gates = express_levels(disk_file('express.pak', disk))[9][:-2]
    lv.start = (2, 2)
    return _files(lv, disk)


def _files(lv, disk):
    """Level.disk_files, but level 10's own object chunk is emptied so sprites.pak still fits
    (the copy in the level 1 slot is the one played)."""
    lv.objects, objs = [], lv.objects
    f = lv.disk_files()
    f['sprites.pak'] = write_pak(disk_file('sprites.pak', disk), {0: objs, 9: []}, start=lv.start)
    lv.objects = objs
    return f


def queue(e):
    d = e.rd(EVQ, 10 * N)
    out = []
    for k in range(N):
        delay, tgt, act, gate, lvl = struct.unpack('>HHHHH', d[10 * k:10 * k + 10])
        if delay != 0xFFFF:
            out.append((delay, tgt, act, gate, lvl))
    return out


def run(e, log):
    log('level', e.r16(0x358DA), 'party at', [(e.r16(e.obj_addr(i) + 2) / 256, e.r16(e.obj_addr(i) + 4) / 256) for i in range(4)])
    e.set_warp(False)
    counts = Counter()
    maxq, maxsnap = 0, None
    t0 = e.ticks(); tl = time.time()
    while time.time() - tl < 60:
        q = queue(e)
        counts[len(q)] += 1
        if len(q) > maxq:
            maxq, maxsnap = len(q), q
        time.sleep(0.003)
    ticks = e.ticks() - t0
    log('distribution of busy entries over samples', sorted(counts.items()))
    log('max', maxq, 'snapshot', maxsnap)
    tg = Counter((d, t, a) for d, t, a, g, l in maxsnap or [])
    e.shot('e7.png')
    return {'ticks': ticks, 'samples': sum(counts.values()), 'busy_distribution': sorted(counts.items()),
            'max_busy': maxq, 'max_snapshot_targets': sorted(tg.items())[:60]}
