#!/usr/bin/env python3
"""Directional module sprites: usage monspr.py MODULE OUT [bankmode]"""
import struct, sys, os
sys.path.insert(0, os.path.dirname(__file__)); import stimg
d = open(sys.argv[1], 'rb').read(); out = sys.argv[2]
W16 = struct.unpack('>%dH' % 0x22, d[:0x44])
fsz, hdr = W16[4], W16[5]
W = 32 if W16[0x22//2] == 4 else 16
dirs = struct.unpack('>4H', d[0x44:0x4c])
banks = [W16[8], W16[10], W16[12], W16[14]]
print('dirs', dirs, 'banks', [hex(b) for b in banks], 'W', W)
rows = []
for k in range(4):
    end = dirs[k+1] if k < 3 else min(x for x in dirs if x > dirs[k]) if any(x > dirs[k] for x in dirs) else dirs[k] + (dirs[1]-dirs[0])
    n = (dirs[1]-dirs[0]) // 8 if dirs[1] > dirs[0] else (dirs[2]-dirs[1]) // 8
    imgs = []
    for i in range(n):
        off, xo, yo, h = struct.unpack('>HhhH', d[0x44+dirs[k]+8*i:0x4c+dirs[k]+8*i])
        b = hdr + banks[k] + off; bpr = W // 8
        if off == 0xffff or b + h*4*bpr > len(d) or h > 120: imgs.append(None); continue
        px = bytearray(W*h)
        for y in range(h):
            for p in range(4):
                v = int.from_bytes(d[b+(y*4+p)*bpr:b+(y*4+p+1)*bpr], 'big')
                for x in range(W): px[y*W+x] |= ((v >> (W-1-x)) & 1) << p
        imgs.append((px, W, h))
    rows.append(imgs)
H = max((i[2] for r in rows for i in r if i), default=8) + 4
N = max(len(r) for r in rows)
CW = N*(W+4)
canvas = bytearray([16]*(CW*H*4))
for k, r in enumerate(rows):
    for i, im in enumerate(r):
        if not im: continue
        px, w, h = im
        for y in range(h):
            for x in range(w):
                if px[y*w+x]: canvas[(k*H+H-h+y-2)*CW + i*(W+4)+x] = px[y*w+x]
pal = stimg.palette(open(os.path.join(os.path.dirname(__file__), '../reference/shadowlands/dos/GRA/PALETTES.DAT'), 'rb').read()) + [(60, 0, 60)]
stimg.write_png(out, CW, H*4, canvas, pal, 3)
