#!/usr/bin/env python3
"""Pack-Ice decruncher.
  'Ice!' (older Pack-Ice, used by Shadowlands DOS): 32-bit bit buffer, offset bias one higher than 2.4.
  'ICE!' (Pack-Ice 2.4): 8-bit bit buffer.  (2.4 path is untested here — no samples.)
usage: unice.py IN OUT"""
import struct, sys

class Bits:
    def __init__(s, data, end, w):
        s.d, s.p, s.w = data, end, w
        s.top = 8 * w - 1; s.mask = (1 << (8 * w)) - 1
        s.b = s.word()
    def word(s):
        s.p -= s.w; return int.from_bytes(s.d[s.p:s.p + s.w], 'big')
    def bit(s):
        c = (s.b >> s.top) & 1; s.b = (s.b << 1) & s.mask
        if s.b: return c
        nb = s.word()
        c2 = (nb >> s.top) & 1; s.b = ((nb << 1) | c) & s.mask
        return c2
    def bits(s, n):
        v = 0
        for _ in range(n): v = (v << 1) | s.bit()
        return v
    def byte(s):
        s.p -= 1; return s.d[s.p]

# literal run length: (all-ones value, bits, add)
DIREKT = [(0x7fff, 15, 269), (0xff, 8, 14), (7, 3, 7), (3, 2, 4), (3, 2, 1)]
# match-length selector -> (extra bits, base) ; length = base + 2
LENGTH = {3: (0, 0), 2: (0, 1), 1: (1, 2), 0: (2, 4), -1: (10, 8)}
VARIANT = {  # offset tables: short (2-byte) match small/large, then long-offset classes
    b'Ice!': dict(w=4, s2=(6, 0), b2=(9, 0x40), offs={1: (8, 0x20), 0: (5, 0), -1: (12, 0x120)}),
    b'ICE!': dict(w=1, s2=(6, -1), b2=(9, 0x3f), offs={1: (8, 0x1f), 0: (5, -1), -1: (12, 0x11f)}),
}

def unice(data):
    magic, plen, ulen = struct.unpack('>4sII', data[:12])
    V = VARIANT[magic]
    br = Bits(data, plen, V['w'])
    out = bytearray(ulen); a6 = ulen
    while True:
        if br.bit():                                   # literal run
            n = 0
            if br.bit():
                for i in range(4, -1, -1):
                    mx, nb, add = DIREKT[i]
                    n = br.bits(nb)
                    if n != mx or i == 0: break
                n += add
            for _ in range(n + 1):
                a6 -= 1; out[a6] = br.byte()
        if a6 <= 0: break
        sel = 3                                        # match
        while sel >= 0 and br.bit(): sel -= 1
        nb, base = LENGTH[sel]
        d4 = base + (br.bits(nb) if nb else 0)
        if d4 == 0:
            nb, add = V['b2'] if br.bit() else V['s2']
            off = br.bits(nb) + add
        else:
            e = 1
            while e >= 0 and br.bit(): e -= 1
            nb, add = V['offs'][e]
            off = br.bits(nb) + add
            if off < 0: off -= d4
        src = a6 + 2 + d4 + off
        for _ in range(d4 + 2):
            src -= 1; a6 -= 1; out[a6] = out[src]
        # no end test here: like the 68k routine, always go back to read the literal flag first
    if br.bit():                                       # picture mode: undo bitplane transposition
        picture(out, len(out))
    return bytes(out)

def picture(buf, end, groups=4000):
    """Ice picture mode: last 32000 bytes, groups of 4 words, bits redistributed across planes."""
    a3 = end
    for _ in range(groups):
        d = [0, 0, 0, 0]
        for _ in range(4):
            a3 -= 2; w = struct.unpack('>H', buf[a3:a3 + 2])[0]
            for _ in range(4):
                for k in range(4):
                    d[k] = ((d[k] << 1) | (w >> 15)) & 0xffff; w = (w << 1) & 0xffff
        buf[a3:a3 + 8] = struct.pack('>4H', *d)

if __name__ == '__main__':
    o = unice(open(sys.argv[1], 'rb').read())
    open(sys.argv[2], 'wb').write(o)
    print(len(o), 'bytes')
