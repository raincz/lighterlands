#!/usr/bin/env python3
"""END.DAT ending animation (XOR-delta, transcribed from Amiga main $16152).
usage: endanim.py END.DAT OUTDIR"""
import struct, sys, os
sys.path.insert(0, os.path.dirname(__file__)); import stimg

def frames(e):
    n = struct.unpack('>H', e[6:8])[0]
    offs = [struct.unpack('>I', e[0x80+4*i:0x84+4*i])[0] for i in range(n)]
    return offs

def play(e):
    planes = [bytearray(40*200 + 8) for _ in range(4)]
    out = []
    for off in frames(e):
        h = e[off:off+0x80]
        pal = [struct.unpack('>H', h[4+2*i:6+2*i])[0] for i in range(16)]
        x, y, w, hh = struct.unpack('>HHHH', h[0x36:0x3e])
        cols = (w + 15) >> 4
        shift = 15 - (x & 15) if False else (15 - (x & 15)) ^ 0  # as in $1631C (eori #$f)
        base = (x >> 4) * 2 + y * 40
        p = off + 0x80
        plane = col = row = 0
        def put(word):
            nonlocal plane, col, row
            v = word << shift
            a = base + col * 2 + row * 40
            cur = int.from_bytes(planes[plane][a:a+4], 'big') ^ v
            planes[plane][a:a+4] = (cur & 0xffffffff).to_bytes(4, 'big')
            row += 1
            if row == hh:
                row = 0; col += 1
                if col == cols:
                    col = 0; plane += 1
        if cols and hh:
            while plane < 4:
                n = struct.unpack('>H', e[p:p+2])[0]; p += 2
                if n & 0x8000:
                    for _ in range(n & 0x7fff):
                        put(struct.unpack('>H', e[p:p+2])[0]); p += 2
                        if plane >= 4: break
                else:
                    wv = struct.unpack('>H', e[p:p+2])[0]; p += 2
                    for _ in range(n):
                        put(wv)
                        if plane >= 4: break
        # compose: shift==15 means data is stored 1 px left of the long boundary -> read back at the same offset
        px = bytearray(320*200)
        for yy in range(200):
            for pl in range(4):
                row_ = planes[pl][yy*40:yy*40+42]
                for xx in range(320):
                    bit = (row_[(xx+1) >> 3] >> (7 - ((xx+1) & 7))) & 1 if True else 0
                    px[yy*320+xx] |= bit << pl
        out.append((px, pal, (x, y, w, hh)))
    return out

if __name__ == '__main__':
    e = open(sys.argv[1], 'rb').read(); od = sys.argv[2]; os.makedirs(od, exist_ok=True)
    fr = play(e)
    for i, (px, pal, r) in enumerate(fr):
        if i % 8 == 0 or i == len(fr)-1:
            stimg.write_png(f'{od}/end_{i:02}.png', 320, 200, px, [stimg.st_color(c) for c in pal], 1)
    print(len(fr), 'frames', [f[2] for f in fr[:6]])
