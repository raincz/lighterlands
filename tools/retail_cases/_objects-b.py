"""Shared helpers for the O-batch (objects/interaction) retail cases.

Import from a case with:
    import importlib.util, os
    _s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
    ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
"""
import struct, time
import testmap
from testmap import Level, level_records, disk_file, express_levels, write_pak, write_express, bk_file, \
    bk_decode, DISK2

OBJ = 0x44E20
CURSOR_MODE = 0xDE0C
TARGET = 0xB19A            # object under the cursor (long, -1 none)
MAP_FLAGS = 0x34B4C
VIEW_BASE = 0x18446        # long: pointer into map_flags of the view origin


class RetailLevel(Level):
    """Retail level n (1-based) installed as level 1: its map, llist record, objects and gates.
    Objects keep their order (so gate offsets in the records stay valid); +0x1B set to 0."""

    def __init__(self, n):
        disk = open(DISK2, 'rb').read()
        ll = disk_file('llist.obj', disk)
        rec = ll[40 * (n - 1):40 * n]
        height = struct.unpack('>H', rec[2:4])[0]
        super().__init__(height=height, blank=True)
        self.llist[0:40] = rec
        m = disk_file(f'mmap{n:03d}.pak', disk)
        raw, _ = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
        k = 64 * height
        self.a, self.b = bytearray(raw[:k]), bytearray(raw[k:2 * k])
        self.objects = []
        for r in level_records(n):
            r = bytearray(r)
            r[0x1B] = 0
            self.objects.append(bytes(r))
        self.n = n
        self.express = disk_file('express.pak', disk)
        self.gates = express_levels(self.express)[n - 1][:-2]
        self.start = (5, 5)

    def find(self, id_):
        for i, r in enumerate(self.objects):
            if struct.unpack('>H', r[0x26:0x28])[0] == id_:
                return i
        raise KeyError(id_)

    def set(self, id_, **f):
        i = self.find(id_)
        self.objects[i] = testmap.rec(self.objects[i], **f)

    def disk_files(self):
        disk = open(DISK2, 'rb').read()
        tables = express_levels(self.express)
        tables[0] = self.gates + b'\x00\xff'
        if self.n != 1:
            tables[self.n - 1] = b'\x00\xff'        # free the space (we never go there)
        recs = {0: self.objects}
        if self.n != 1:
            recs[self.n - 1] = []
        pak = write_pak(disk_file('sprites.pak', disk), recs, start=self.start)
        mm = bk_file(self.map_bytes())
        return {'llist.obj': bytes(self.llist), 'mmap001.pak': mm, 'sprites.pak': pak,
                'express.pak': write_express(self.express, tables)}


# ---------- object helpers ----------
def oaddr(i):
    return OBJ + 0x30 * i


def otype(e, i):
    return e.s16(oaddr(i))


def opos(e, i):
    return e.r16(oaddr(i) + 2) / 256, e.r16(oaddr(i) + 4) / 256


def slots(e, member):
    c = e.ctrl(member)
    return [e.s16(c + 8 + 2 * k) for k in range(17)]


def give(e, member, idx, slot=0):
    """Setup poke: put object idx into a member's slot (default the hand), as party_pickup does:
    +0x14 bit 0 (carried), +0x16 = carrier offset, position = carrier's."""
    c = e.ctrl(member)
    a = oaddr(idx)
    e.w8(a + 0x14, e.r8(a + 0x14) | 1)
    e.w16(a + 0x16, 0x30 * member)
    e.wr(a + 2, e.rd(oaddr(member) + 2, 4))
    e.w16(c + 8 + 2 * slot, 0x30 * idx)


def hand(e, member):
    v = e.s16(e.ctrl(member) + 8)
    return None if v < 0 else v // 0x30


# ---------- screen <-> map (game pointer coordinates, calibrated on retail level 1) ----------
def view_base(e):
    d = e.r32(VIEW_BASE) - e.r32(MAP_FLAGS)
    return d % 64, d // 64


def screen_of(e, x, y):
    """game pointer position of floor point (x, y) (pick_floor_point inverse, floor level)"""
    bx, by = view_base(e)
    u, v = x - bx, y - by
    return int(round(16 * (u + v) - 16)), int(round(8 * (v - u)))


def set_mode(e, m):
    e.w16(CURSOR_MODE, m)


def logger_state(e, idxs, names=None):
    out = {}
    for i in idxs:
        r = e.obj(i)
        out[names.get(i, i) if names else i] = r.hex()
    return out


def approach_args(e, idx, wall=None):
    """x, y, extra of a take/operate/use command for object idx, as ui_mode_take ($B104-$B170)
    builds them: floor object -> its position, extra 0; wall object -> $60 ($C0 if module +0x36
    bit 1) in front of the face, extra 2 north / 1 west."""
    a = oaddr(idx)
    x, y = e.r16(a + 2), e.r16(a + 4)
    if wall is None:
        wall = (x & 0xFF) == 0 or (y & 0xFF) == 0
    if not wall:
        return x, y, 0
    mod = e.r32(a + 0x0C)
    d = 0xC0 if e.r8(mod + 0x36) & 2 else 0x60
    if (y & 0xFF) == 0:
        return x, y + d, 2
    return x - d, y, 1


def act(e, cmd, member, idx, wall=None):
    x, y, ex = approach_args(e, idx, wall)
    return e.command(cmd, member, x, y, target=idx, extra=ex)
