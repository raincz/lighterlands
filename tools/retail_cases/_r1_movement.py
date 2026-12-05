"""Helpers for the round-1 movement.md checks (R1_movement_*.py).

    import importlib.util, os
    _s = importlib.util.spec_from_file_location('r1m', os.path.join(os.path.dirname(__file__), '_r1_movement.py'))
    r1m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1m)

load(name)          import a hyphenated helper module (_party-a, _objects-b, ...)
oaddr(i)            address of object record i
member(e, n)        compact state of party member n (pos, facing, script, +0x14/+0x15, HP, damage)
place(e, n, x, y)   setup poke: put an idle party member at (x, y) cells (snapped to 1/8)
"""
import importlib.util, os, sys, struct, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
sys.path.insert(0, HERE)
import amiga_emu  # noqa: E402

OBJ = 0x44E20
THROWN = 0x358E6            # 8 x 14 bytes: timer, vx, vy, object ptr, thrower ptr


def load(name):
    s = importlib.util.spec_from_file_location(name.strip('_').replace('-', '_'), os.path.join(HERE, name + '.py'))
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


def oaddr(i):
    return OBJ + 0x30 * i


def member(e, n):
    r = e.obj(n)
    x, y = struct.unpack('>HH', r[2:6])
    c = e.r32(oaddr(n) + 0x16)
    return dict(x=x / 256, y=y / 256, face=r[8], scr=r[0x1C], spos=r[0x1D], f14=r[0x14], f15=r[0x15],
                hp=struct.unpack('>H', r[0x20:0x22])[0], dmg=e.r16(c + 0x44) if c else None)


def place(e, n, x, y):
    a = oaddr(n)
    e.w16(a + 2, int(x * 256) & 0xFFE0)
    e.w16(a + 4, int(y * 256) & 0xFFE0)


def thrown(e):
    out = []
    for k in range(8):
        b = e.rd(THROWN + 14 * k, 14)
        t, vx, vy, obj, thr = struct.unpack('>hhhII', b)
        if t >= 0:
            out.append((k, t, vx, vy, (obj - OBJ) // 0x30, (thr - OBJ) // 0x30 if thr else None))
    return out
