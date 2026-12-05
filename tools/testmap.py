#!/usr/bin/env python3
"""Build test-case data files for retail Shadowlands (DOS or Amiga data: same object format).

Replaces level 1's object list in SPRITES.PAK with a hand-made set of records, so a new game
(quickstart) drops the party straight into a test. See docs/retail-checks.md for the case IDs.

usage: testmap.py CASE SPRITES.PAK OUTDIR        (CASE: one of the names in CASES)

The output contains retail data derived from the user's own files: keep it out of git (assets/).
ByteKiller streams are written store-only (literal blocks), which the game decodes like any other.
"""
import struct, sys, os

INDEX_ENTRIES = 18          # u16 offset, u16 length per entry; offsets relative to INDEX_ENTRIES*4
DATA_BASE = INDEX_ENTRIES * 4
LEVEL_CHUNKS = 14           # 13 levels + the empty 14th; entries 14..17 are other data (14: start cell)
REC = 48


# ---------- ByteKiller store-only encoder (inverse of ll_formats::bytekiller::decode_stream) ----------
def bk_store(raw: bytes) -> bytes:
    bits = []                                   # in decode order

    def put(v, n):                              # MSB first, as Bits::bits reads
        for i in range(n - 1, -1, -1):
            bits.append((v >> i) & 1)

    pos = len(raw)
    while pos > 0:                              # the decoder fills the output from the end
        n = min(pos, 264)
        if n >= 9:
            put(1, 1); put(3, 2); put(n - 9, 8)
        else:
            put(0, 1); put(0, 1); put(n - 1, 3)
        for k in range(n):
            put(raw[pos - 1 - k], 8)
        pos -= n
    k = len(bits) % 32
    first = 1 << k                              # k bits then the marker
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
    # read order: first long at end-12, then downwards
    body = b''.join(struct.pack('>I', v) for v in reversed(longs))
    return body + struct.pack('>II', chk, len(raw))


# ---------- SPRITES.PAK container ----------
def read_chunks(d):
    ents = [struct.unpack('>HH', d[4 * i:4 * i + 4]) for i in range(INDEX_ENTRIES)]
    chunks = [d[DATA_BASE + o:DATA_BASE + o + n] for o, n in ents[:LEVEL_CHUNKS]]
    end = max(DATA_BASE + o + n for o, n in ents[:LEVEL_CHUNKS])
    return ents, chunks, d[end:]


def write_pak(orig, level_records):
    """level_records: {level_index (0-based): [48-byte records]}"""
    ents, chunks, tail = read_chunks(orig)
    for lv, recs in level_records.items():
        raw = b''.join(recs)
        chunks[lv] = struct.pack('>H', len(recs)) + (bk_store(raw) if recs else b'')
    out = bytearray(DATA_BASE)
    off = 0
    new_ents = list(ents)
    for i, c in enumerate(chunks):
        new_ents[i] = (off, len(c))
        out += c
        off += len(c)
        if off & 1:                             # keep chunks word aligned
            out += b'\0'; off += 1
    for i, (o, n) in enumerate(new_ents):
        struct.pack_into('>HH', out, 4 * i, o, n)
    out += tail
    if len(out) > len(orig):
        sys.exit(f'result {len(out)} bytes is larger than the original {len(orig)}')
    out += b'\0' * (len(orig) - len(out))       # same file size as the original
    return bytes(out)


# ---------- record helpers ----------
def cell(v):
    return int(round(v * 256))


def rec(template_hex, **f):
    r = bytearray(bytes.fromhex(template_hex))
    w16 = lambda o, v: struct.pack_into('>H', r, o, v & 0xFFFF)
    for k, v in f.items():
        o = int(k[1:], 16)
        if isinstance(v, tuple):                # (value, size)
            if v[1] == 2: w16(o, v[0])
            else: r[o] = v[0] & 0xFF
        elif v > 0xFF or k in ('x02', 'x04', 'x12', 'x16', 'x18', 'x1c', 'x20', 'x26'):
            w16(o, v)
        else:
            r[o] = v
    return bytes(r)


# templates (raw records from the retail object lists; positions etc. are overwritten)
PIT = '0017328029800080000000000004ee0e00000002000006603ac000010000323200000000000027650000000000000000'
MONSTER4 = '0022286032200026000000000004d9ca00003e3f1200302d000046060100010000a932053c992fe10100010040000000'
MONSTER7 = '002526e02d600000000000000005018e010040400000ffff0f9f460201000000001e000000002b520100010010000000'


def monster(tpl, x, y, hp, id_):
    """Harmless, not light-bound, not ranged, already chasing member 0, whole-level territory."""
    return rec(tpl, x02=cell(x), x04=cell(y), x07=0x00, x08=6, x10=(1, 1), x11=0,
               x12=(0x40, 1), x13=(0x40, 1), x14=(0, 1), x15=0, x16=0xFFFF, x18=(0, 2),
               x1b=0, x1c=0x0100, x1e=0, x1f=0, x20=hp, x22=0, x23=0, x24=0, x25=0x99,
               x26=id_, x28=1, x29=5, x2a=1, x2b=0, x2c=0x40, x2d=0, x2e=hp & 0xFF, x2f=0)


def pit(x, y, dx, dy, id_):
    return rec(PIT, x02=cell(x), x04=cell(y), x12=0, x16=cell(dx), x18=cell(dy), x1b=0, x26=id_)


CASES = {
    # M10: big monster (monster4, ignored by pits) and small monster (monster7) walk over a pit each.
    'M10': [
        monster(MONSTER4, 23.0, 14.5, 50, 0x7F01),
        monster(MONSTER7, 23.5, 20.5, 30, 0x7F02),
        pit(17.5, 14.5, 21.5, 14.5, 0x7F03),
        pit(17.5, 20.5, 21.5, 20.5, 0x7F04),
    ],
}

if __name__ == '__main__':
    case, src, outdir = sys.argv[1:4]
    orig = open(src, 'rb').read()
    data = write_pak(orig, {0: CASES[case]})
    os.makedirs(outdir, exist_ok=True)
    out = os.path.join(outdir, os.path.basename(src))
    open(out, 'wb').write(data)
    print(f'{case}: wrote {out} ({len(data)} bytes, level 1 = {len(CASES[case])} objects)')
