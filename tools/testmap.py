#!/usr/bin/env python3
"""Build test-case data for retail Shadowlands (Amiga SKR data disk; the object format is shared
with DOS): a replacement level 1 with its own map, objects, gates and start cell.

Library use (see tools/amiga_emu.py and tools/retail_cases/):

    lv = Level()                                  # level 1 replaced: 64 x 34, level 1's tiles
    lv.room(10, 10, 20, 16)                       # walls around cells x 10..20, y 10..16
    lv.start = (12, 12)                           # party start cell
    m = lv.add(retail_record(type='monster4'), x=15.5, y=12.5, x26=0x7F01)
    lv.gate([(0x7F02, 0)], target=0x7F03, action=2)   # returns the gate's byte offset
    files = lv.disk_files()                       # {'mmap001.pak': …, 'sprites.pak': …, …}

Everything written contains retail data derived from the user's own files: keep it out of git.
"""
import struct, sys, os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DISK2 = os.path.join(ROOT, 'reference/shadowlands/amiga/Shadowlands (1992)(Domark)[cr SKR](Disk 2 of 2).adf')

INDEX_ENTRIES = 18          # sprites.pak: u16 offset, u16 length per entry; offsets relative to +0x48
DATA_BASE = INDEX_ENTRIES * 4
LEVEL_CHUNKS = 14           # 13 levels + the empty 14th; entry 14's second word = start cell (x, y)
REC = 48

TYPE_NAMES = '''tplayer ttorch tchest tdoor tkey tstairs tlever tcolumn tbrick tlock ttable tsword
tbones texit tsign tbook tscroll tfireb tlswitch tfswitch ttele tslot tcoin tpit tsdoor tsdoor1
tnsdoor tfood tmissile tbow tflask monster1 monster2 monster3 monster4 monster5 monster6 monster7
fountain destroy shield altar mine freeze twaterb tlightin tpcloud tunlock tnonmat taxe tdaxe
thammer ttree tdagger tstaff tstick tmummy trat tfireman tvalk tanubis tlyncher'''.split()
TYPE = {n: i for i, n in enumerate(TYPE_NAMES)}


# ---------- disk 2 (custom DOS2 file table) ----------
def disk_table(disk):
    end = struct.unpack('>H', disk[0xC:0xE])[0]
    t = {}
    for p in range(0x10, end, 20):
        name = disk[p:p + 12].decode('latin1').strip().lower()
        t[name] = (p, int.from_bytes(disk[p + 13:p + 16], 'big'), struct.unpack('>I', disk[p + 16:p + 20])[0])
    return t


def disk_file(name, disk=None):
    disk = disk or open(DISK2, 'rb').read()
    _, b, s = disk_table(disk)[name]
    return bytes(disk[b * 512:b * 512 + s])


FREE_BLOCK = 900            # files end at block 843; 1760 blocks per disk


def patch_disk(disk, files):
    """Replace files on the data disk. A file that no longer fits its blocks (up to the next
    file's start) moves to the free area from FREE_BLOCK on."""
    disk = bytearray(disk)
    t = disk_table(disk)
    starts = sorted(b for _, b, _ in t.values())
    free = FREE_BLOCK
    for name, data in files.items():
        p, b, s = t[name]
        nxt = min((x for x in starts if x > b), default=1760)
        if len(data) > (nxt - b) * 512:
            b = free
            free += (len(data) + 511) // 512
            if free > 1760:
                raise ValueError('disk 2 full')
            disk[p + 13:p + 16] = b.to_bytes(3, 'big')
        disk[b * 512:b * 512 + len(data)] = data
        struct.pack_into('>I', disk, p + 16, len(data))
    return bytes(disk)


# ---------- ByteKiller ----------
def bk_decode(data, end, start=0):
    """Decode a stream ending at `end` (trailer: chk, ulen). Returns (bytes, checksum residue)."""
    p = [end - 8]
    chk = [struct.unpack('>I', data[end - 8:end - 4])[0]]

    def lw():
        p[0] -= 4
        if p[0] < start:
            raise ValueError('bytekiller: ran into header')
        v = struct.unpack('>I', data[p[0]:p[0] + 4])[0]; chk[0] ^= v; return v
    st = {'buf': lw()}

    def bit():
        c = st['buf'] & 1; st['buf'] >>= 1
        if st['buf'] == 0:
            v = lw(); c = v & 1; st['buf'] = (v >> 1) | 0x80000000
        return c

    def bits(n):
        v = 0
        for _ in range(n):
            v = (v << 1) | bit()
        return v
    ulen = struct.unpack('>I', data[end - 4:end])[0]
    out = bytearray(ulen); a = ulen
    while a > 0:
        if not bit():
            if not bit():
                for _ in range(bits(3) + 1):
                    a -= 1; out[a] = bits(8)
                continue
            n, off = 2, bits(8)
        else:
            t = bits(2)
            if t == 3:
                for _ in range(bits(8) + 9):
                    a -= 1; out[a] = bits(8)
                continue
            if t == 2:
                n = bits(8) + 1; off = bits(12)
            else:
                n = t + 3; off = bits(9 + t)
        for _ in range(n):
            a -= 1; out[a] = out[a + off]
    return bytes(out), chk[0]


def bk_encode(raw: bytes) -> bytes:
    """ByteKiller stream (no leading length): greedy back-references (110: len 1..256, 12-bit
    offset) plus literal runs. The decoder fills its output from the end."""
    bits = []

    def put(v, n):
        for i in range(n - 1, -1, -1):
            bits.append((v >> i) & 1)
    ulen = len(raw)
    lits = []                                   # pending literals, in emission order

    def flush():
        i = 0
        while i < len(lits):
            n = min(len(lits) - i, 264)
            if n >= 9:
                put(1, 1); put(3, 2); put(n - 9, 8)
            else:
                put(0, 1); put(0, 1); put(n - 1, 3)
            for k in range(n):
                put(lits[i + k], 8)
            i += n
        lits.clear()
    pos = ulen
    while pos > 0:
        best_n, best_off = 0, 0
        for off in range(1, min(4095, ulen - pos + 4095) + 1):
            n = 0
            while n < 256 and pos - n - 1 >= 0 and pos - n - 1 + off < ulen and \
                    raw[pos - n - 1] == raw[pos - n - 1 + off]:
                n += 1
            if n > best_n:
                best_n, best_off = n, off
                if n == 256:
                    break
        if best_n >= 3:
            flush()
            put(1, 1); put(2, 2); put(best_n - 1, 8); put(best_off, 12)
            pos -= best_n
        else:
            lits.append(raw[pos - 1]); pos -= 1
    flush()
    k = len(bits) % 32
    first = 1 << k
    for i in range(k):
        first |= bits[i] << i
    longs = [first]
    for j in range(k, len(bits), 32):
        v = 0
        for i in range(32):
            v |= bits[j + i] << i
        longs.append(v)
    chk = 0
    for v in longs:
        chk ^= v
    out = b''.join(struct.pack('>I', v) for v in reversed(longs)) + struct.pack('>II', chk, ulen)
    dec, res = bk_decode(out, len(out))
    assert dec == raw and res == 0, 'bk_encode self-check failed'
    return out


def bk_file(raw):
    """A .pak file: u32 packed length (whole file) + stream."""
    s = bk_encode(raw)
    return struct.pack('>I', len(s) + 4) + s


# ---------- sprites.pak ----------
def read_pak(d):
    ents = [struct.unpack('>HH', d[4 * i:4 * i + 4]) for i in range(INDEX_ENTRIES)]
    chunks = [d[DATA_BASE + o:DATA_BASE + o + n] for o, n in ents[:LEVEL_CHUNKS]]
    end = max(DATA_BASE + o + n for o, n in ents[:LEVEL_CHUNKS])
    return ents, chunks, d[end:]


def level_records(level, pak=None):
    """Retail object records of a level (1-based), as 48-byte bytes."""
    pak = pak or disk_file('sprites.pak')
    _, chunks, _ = read_pak(pak)
    c = chunks[level - 1]
    n = struct.unpack('>H', c[:2])[0]
    if n == 0:
        return []
    raw, res = bk_decode(c, len(c), 2)
    assert res == 0
    return [raw[REC * i:REC * (i + 1)] for i in range(n)]


def write_pak(orig, level_recs, start=None):
    """level_recs: {level_index (0-based): [48-byte records]}; start: (x, y) cell or None"""
    ents, chunks, tail = read_pak(orig)
    for lv, recs in level_recs.items():
        raw = b''.join(recs)
        chunks[lv] = struct.pack('>H', len(recs)) + (bk_encode(raw) if recs else b'')
    out = bytearray(DATA_BASE)
    new_ents = list(ents)
    off = 0
    for i, c in enumerate(chunks):
        new_ents[i] = (off, len(c))
        out += c
        off += len(c)
        if off & 1:
            out += b'\0'; off += 1
    for i, (o, n) in enumerate(new_ents):
        struct.pack_into('>HH', out, 4 * i, o, n)
    if start:
        out[0x3A], out[0x3B] = start
    out += tail
    if len(out) > len(orig):
        sys.exit(f'sprites.pak {len(out)} bytes is larger than the original {len(orig)}')
    out += b'\0' * (len(orig) - len(out))
    return bytes(out)


# ---------- records ----------
def cell(v):
    return int(round(v * 256))


def rec(base, **f):
    """Copy a record and set fields: x02=…, keys are hex offsets. Words at even offsets that are
    known word fields, or values > 0xFF, are written as u16; force a size with (value, size)."""
    r = bytearray(base)
    for k, v in f.items():
        o = int(k[1:], 16)
        size = None
        if isinstance(v, tuple):
            v, size = v
        if size is None:
            size = 2 if (v > 0xFF or v < 0 or o in (0x00, 0x02, 0x04, 0x0A, 0x10, 0x12, 0x16, 0x18,
                                                    0x1C, 0x1E, 0x20, 0x22, 0x24, 0x26)) else 1
        if size == 2:
            struct.pack_into('>H', r, o, v & 0xFFFF)
        else:
            r[o] = v & 0xFF
    return bytes(r)


def retail_record(type=None, level=None, id=None, nth=0):
    """A retail record to use as a template: by object id, or the nth of a type (name or number),
    optionally on one level (1-based)."""
    levels = [level] if level else range(1, 14)
    pak = disk_file('sprites.pak')
    if isinstance(type, str):
        type = TYPE[type]
    hits = []
    for lv in levels:
        for r in level_records(lv, pak):
            t = struct.unpack('>h', r[:2])[0]
            if t < 0:
                t = ~t
            rid = struct.unpack('>H', r[0x26:0x28])[0]
            if (id is not None and rid == id) or (id is None and t == type):
                hits.append(r)
    if not hits:
        raise KeyError(f'no retail record type={type} level={level} id={id}')
    return hits[nth]


def describe(r):
    t, x, y = struct.unpack('>hHH', r[:6])
    name = TYPE_NAMES[~t if t < 0 else t]
    return f'{name}{" (hidden)" if t < 0 else ""} id {struct.unpack(">H", r[0x26:0x28])[0]} ' \
           f'({x / 256:.2f},{y / 256:.2f}) {r.hex()}'


# ---------- express.pak (gates) ----------
EXPRESS_BASE = 0x1C


def express_levels(data):
    """Raw gate-table bytes per level (14), each ending with its terminator."""
    out = []
    for l in range(14):
        p = start = EXPRESS_BASE + struct.unpack('>H', data[2 * l:2 * l + 2])[0]
        while data[p + 1] != 0xFF:
            p += 0x0E + (data[p + 1] & 7) * 4
        out.append(bytes(data[start:p + 2]))
    return out


def write_express(orig, tables):
    """tables: 14 raw gate tables (with terminators)."""
    out = bytearray(EXPRESS_BASE)
    for l, t in enumerate(tables):
        struct.pack_into('>H', out, 2 * l, len(out) - EXPRESS_BASE)
        out += t
        if len(out) & 1:
            out += b'\0'
    if len(out) > len(orig):
        raise ValueError('express.pak too large')
    return bytes(out) + bytes(orig[len(out):])


# ---------- map ----------
class Level:
    """Level 1 replacement. Map plane A: floor slot 0-3, 0x10 west wall, 0x20 north wall;
    plane B: north wall slot << 4 | west wall slot. The level proper is x 1..w-2, y 0..h-2."""

    def __init__(self, height=34, floor=1, wall=1, blank=True, keep_objects=False, keep_gates=False):
        self.w, self.h = 64, height
        disk = open(DISK2, 'rb').read()
        self.llist = bytearray(disk_file('llist.obj', disk))
        struct.pack_into('>H', self.llist, 2, height)
        self.a = bytearray([floor] * (64 * height))
        self.b = bytearray(64 * height)
        self.wall_slot = wall
        self.objects = list(level_records(1)) if keep_objects else []
        self.express = disk_file('express.pak', disk)
        tables = express_levels(self.express)
        self.gates = tables[0][:-2] if keep_gates else b''
        if not blank:
            raw, _ = bk_decode(disk_file('mmap001.pak', disk), struct.unpack('>I', disk_file('mmap001.pak', disk)[:4])[0], 4)
            n = 64 * self.h
            self.a, self.b = bytearray(raw[:n]), bytearray(raw[n:2 * n])
        else:
            self.room(1, 0, 62, height - 2)       # outer boundary
        self.start = (12, 17) if not blank else (5, 5)

    # walls
    def wall_n(self, x, y, slot=None, on=True):
        i = y * 64 + x
        self.a[i] = (self.a[i] | 0x20) if on else (self.a[i] & ~0x20)
        self.b[i] = (self.b[i] & 0x0F) | ((slot or self.wall_slot) << 4 if on else 0)

    def wall_w(self, x, y, slot=None, on=True):
        i = y * 64 + x
        self.a[i] = (self.a[i] | 0x10) if on else (self.a[i] & ~0x10)
        self.b[i] = (self.b[i] & 0xF0) | ((slot or self.wall_slot) if on else 0)

    def room(self, x0, y0, x1, y1, slot=None):
        """walls around the inclusive cell rectangle"""
        for x in range(x0, x1 + 1):
            self.wall_n(x, y0, slot); self.wall_n(x, y1 + 1, slot)
        for y in range(y0, y1 + 1):
            self.wall_w(x0, y, slot); self.wall_w(x1 + 1, y, slot)

    def floor(self, x, y, slot):
        i = y * 64 + x
        self.a[i] = (self.a[i] & 0xF0) | slot

    def map_bytes(self):
        return bytes(self.a) + bytes(self.b)

    # objects and gates
    def add(self, template, x=None, y=None, visible=None, loose=False, **fields):
        """Add a record (template bytes, or a type name/number for the first retail one).
        visible=True/False stores it shown or hidden (~type); None keeps the template's sign (some
        retail templates are stored hidden). loose=True clears what a template taken from a chest,
        book or hand carries: +0x14 bit 0 (carried: takes and pickers ignore the item) and the
        holder word +0x16. Returns its index in the level list (byte offset = index * 48).
        Note: the first record lands at object index 4 at runtime, which the UI attack path treats
        like a party member: add a filler record first if a case click-attacks it."""
        if isinstance(template, (str, int)):
            template = retail_record(template)
        if x is not None:
            fields['x02'] = cell(x)
        if y is not None:
            fields['x04'] = cell(y)
        fields.setdefault('x1b', (0, 1))
        r = bytearray(rec(template, **fields))
        if visible is not None:
            t = struct.unpack('>h', r[:2])[0]
            if (t >= 0) != visible:
                struct.pack_into('>h', r, 0, ~t)
        if loose:
            r[0x14] &= 0xFE
            struct.pack_into('>H', r, 0x16, 0xFFFF)
        self.objects.append(bytes(r))
        return len(self.objects) - 1

    def find(self, id_):
        """index of the record with global id +0x26"""
        for i, r in enumerate(self.objects):
            if struct.unpack('>H', r[0x26:0x28])[0] == id_:
                return i
        raise KeyError(id_)

    def set(self, id_, **fields):
        """change fields of the record with global id id_"""
        i = self.find(id_)
        self.objects[i] = rec(self.objects[i], **fields)

    def add_exit(self, x, y, level, dest, id_=None):
        """an exit (retail texit template) that sends whoever walks into it to retail level `level`
        (1-based) at dest (x, y) cells. Walk to the exit's own position to use it; all four
        members must go for the game to switch levels. Items carried travel along."""
        if id_ is None:
            used = {struct.unpack('>H', r[0x26:0x28])[0] for r in self.objects}
            id_ = next(i for i in range(0x7E00, 0x7F00) if i not in used)
        return self.add(retail_record(id=10898), x, y, x12=(level - 1, 2), x16=cell(dest[0]),
                        x18=cell(dest[1]), x26=id_)

    @classmethod
    def from_retail(cls, n):
        """Retail level n (1-based) installed as level 1: map, llist record, objects (+0x1B
        cleared, order kept so the gate offsets in the records stay valid) and gate table. Level n's
        own slot is emptied to keep sprites.pak/express.pak within size. lv.start defaults to (5, 5)."""
        disk = open(DISK2, 'rb').read()
        ll = disk_file('llist.obj', disk)
        r = ll[40 * (n - 1):40 * n]
        h = struct.unpack('>H', r[2:4])[0]
        lv = cls(height=h)
        lv.llist[0:40] = r
        m = disk_file(f'mmap{n:03d}.pak', disk)
        raw, _ = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
        k = 64 * h
        lv.a, lv.b = bytearray(raw[:k]), bytearray(raw[k:2 * k])
        lv.objects = [bytes(rr[:0x1B]) + b'\0' + bytes(rr[0x1C:]) for rr in level_records(n)]
        # the level's own teleporters and pits point at slot n (0-based n-1), which is emptied:
        # redirect them to slot 1
        for i, rr in enumerate(lv.objects):
            t = struct.unpack('>h', rr[:2])[0]
            t = ~t if t < 0 else t
            if t in (TYPE['ttele'], TYPE['tpit']) and struct.unpack('>H', rr[0x12:0x14])[0] == n - 1:
                lv.objects[i] = rec(rr, x12=(0, 2))
        lv.gates = express_levels(lv.express)[n - 1][:-2]
        lv.emptied = n
        lv.start = (5, 5)
        return lv

    def gate(self, inputs, target, action, delay=0, revert=0, mode=0, all_inputs=None):
        """Append a gate; inputs = [(source id, self-reset delay)]. Returns its byte offset,
        which input objects store in their output-gate fields. mode: logic.md bits (0x01 revert
        on release, 0x04 all inputs); all_inputs sets/clears 0x04."""
        if all_inputs is not None:
            mode = (mode | 0x04) if all_inputs else (mode & ~0x04)
        off = len(self.gates)
        g = bytes([0, (len(inputs) - 1) & 7, mode, 0])
        for s, d in inputs:
            g += struct.pack('>HH', s, d)
        g += struct.pack('>HHBB', target, action, delay, revert)
        self.gates += g
        return off

    def disk_files(self):
        disk = open(DISK2, 'rb').read()
        tables = express_levels(self.express)
        tables[0] = self.gates + b'\x00\xff'
        recs = {0: self.objects}
        n = getattr(self, 'emptied', None)
        if n and n != 1:                                # a level copied into slot 1 frees its own
            tables[n - 1] = b'\x00\xff'
            recs[n - 1] = []
        pak = write_pak(disk_file('sprites.pak', disk), recs, start=self.start)
        mm = bk_file(self.map_bytes())
        if len(mm) > 3072:
            raise ValueError(f'map {len(mm)} bytes exceeds the 3072-byte slot')
        return {'llist.obj': bytes(self.llist), 'mmap001.pak': mm, 'sprites.pak': pak,
                'express.pak': write_express(self.express, tables)}


if __name__ == '__main__':
    # self-test: round-trip the retail map and level 1 objects
    disk = open(DISK2, 'rb').read()
    m = disk_file('mmap001.pak', disk)
    raw, res = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
    enc = bk_file(raw)
    print(f'map 1: {len(raw)} bytes raw, retail {len(m)}, ours {len(enc)}, residue {res}')
    lv = Level(blank=False, keep_objects=True, keep_gates=True)
    f = lv.disk_files()
    assert f['express.pak'] == disk_file('express.pak', disk), 'express round trip'
    print({k: len(v) for k, v in f.items()})
    for r in level_records(1)[:3]:
        print(describe(r))
