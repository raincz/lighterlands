#!/usr/bin/env python3
"""ByteKiller-style decruncher for Shadowlands '.pak' files.
Layout: u32 packed_len (whole file) | ... stream ... | u32 bitbuf0 | u32 checksum? | u32 unpacked_len
usage: unbk.py IN OUT"""
import struct, sys

class BK:
    def __init__(s, d, end):
        s.d, s.p = d, end
        s.chk = 0
    def lw(s):
        s.p -= 4; v = struct.unpack('>I', s.d[s.p:s.p+4])[0]; s.chk ^= v; return v
    def start(s):
        s.buf = s.lw()
    def bit(s):
        c = s.buf & 1; s.buf >>= 1
        if s.buf == 0:                       # refill: new long, roxr with X=1 inserts the sentinel
            v = s.lw(); c = v & 1; s.buf = (v >> 1) | 0x80000000
        return c
    def bits(s, n):
        v = 0
        for _ in range(n): v = (v << 1) | s.bit()
        return v

def unbk(data, plen=None, ulen=None, chk=None, layout='len_chk_buf'):
    plen = plen if plen is not None else struct.unpack('>I', data[:4])[0]
    end = plen
    ulen = struct.unpack('>I', data[end-4:end])[0]
    chk = struct.unpack('>I', data[end-8:end-4])[0]
    r = BK(data, end - 8); r.chk = chk
    r.start()
    out = bytearray(ulen); a1 = ulen
    while a1 > 0:
        if not r.bit():
            if not r.bit():               # 00: literal run, 3-bit count
                n = r.bits(3) + 1
                for _ in range(n): a1 -= 1; out[a1] = r.bits(8)
                continue
            n, off = 2, r.bits(8)         # 01: 2-byte copy, 8-bit offset
        else:
            t = r.bits(2)
            if t == 3:                    # 111: literal run, 8-bit count + 9
                n = r.bits(8) + 9
                for _ in range(n): a1 -= 1; out[a1] = r.bits(8)
                continue
            if t == 2:                    # 110: 8-bit length, 12-bit offset
                n = r.bits(8) + 1; off = r.bits(12)
            else:                         # 100/101: length 3/4, 9/10-bit offset
                n = t + 3; off = r.bits(9 + t)
        for _ in range(n):
            a1 -= 1; out[a1] = out[a1 + off]
    return bytes(out), r.chk

if __name__ == '__main__':
    o, c = unbk(open(sys.argv[1], 'rb').read())
    open(sys.argv[2], 'wb').write(o)
    print(len(o), 'bytes, checksum residue', hex(c))
