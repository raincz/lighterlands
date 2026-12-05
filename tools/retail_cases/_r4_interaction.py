"""Helpers for the R4_interaction cases (interaction.md open list, round 4).

load(name, file): import a hyphenated / case module from tools/retail_cases.
Plate probe: plate_sum() re-implements the tfswitch weight scan (tfswitch+$122..$1B0: skip self,
hidden (type < 0), other level (+0x1B), airborne (+0x06 != 0) and in transit (+0x09); overlap when
|d| < half-extent(module +0x20/+0x1E, swapped if +0x08 bit 1) + $40; weight +0x1A, x4 for bones
(type 12) and records 0-3), optionally without the height test. plate_probe() then lets the real
module decide: it pokes the range to [v, v], wakes the plate (+0x07 bit 7, which its tick turns into a
4-tick rescan, tfswitch+$8A..$92) and reads 'pressed' (+0x14 bit 4) a few ticks later.
"""
import os, struct, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))

OBJ = 0x44E20
SLOTS = 0x358E6


def load(name, fn):
    s = importlib.util.spec_from_file_location(name, os.path.join(HERE, fn))
    m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
    return m


def oa(i):
    return OBJ + 0x30 * i


def plate_sum(e, pidx, height_test=True, detail=False):
    p = e.obj(pidx)
    px, py = struct.unpack('>HH', p[2:6])
    tot, parts = 0, []
    for i in range(e.nobj() + 1):
        if i == pidx:
            continue
        r = e.obj(i)
        t = struct.unpack('>h', r[:2])[0]
        if t < 0 or r[0x1B] or r[9] or (height_test and r[6]):
            continue
        mod = struct.unpack('>I', r[0xC:0x10])[0]
        w4, w5 = e.r16(mod + 0x20), e.r16(mod + 0x1E)
        if r[8] & 2:
            w4, w5 = w5, w4
        x, y = struct.unpack('>HH', r[2:6])
        if abs(x - px) >= w4 + 0x40 or abs(y - py) >= w5 + 0x40:
            continue
        w = r[0x1A] * (4 if (t == 12 or i < 4) else 1)
        tot += w
        parts.append((i, t, w, r[6]))
    return (tot, parts) if detail else tot


def plate_probe(e, pidx, v, wait=6):
    a = oa(pidx)
    e.w16(a + 0x16, v); e.w16(a + 0x18, v)
    e.w8(a + 7, e.r8(a + 7) | 0x80)
    e.wait_ticks(wait)
    return bool(e.r8(a + 0x14) & 0x10)


def slots(e):
    d = e.rd(SLOTS, 14 * 8)
    out = []
    for k in range(8):
        tm, vx, vy, obj, thr = struct.unpack('>hhhII', d[14 * k:14 * k + 14])
        if tm >= 0:
            out.append((k, tm, vx, vy, hex(obj)))
    return out


def ost(e, i):
    if i is None:
        return None
    r = e.obj(i)
    return dict(i=i, type=struct.unpack('>h', r[:2])[0], x=struct.unpack('>H', r[2:4])[0] / 256,
                y=struct.unpack('>H', r[4:6])[0] / 256, h=r[6], f14=hex(r[0x14]), f09=r[9], f1b=r[0x1B])
