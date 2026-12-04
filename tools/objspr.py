#!/usr/bin/env python3
"""Hypothesis decoder for sprite frames in type modules (.obj Amiga BE).
Header: u16[4]? ; u16 filesize @8 ; u16 hdrsize @10 ; ... ; u16 nframes @0x30 ; frames @0x44: {u16 off, s16 xoff, u16 wlongs?, u16 h}
Pixel rows: per row, `planes` longwords (32 px each)."""
import struct, sys, os
sys.path.insert(0, os.path.dirname(__file__))
import stimg

def frames(d):
    hdr = struct.unpack('>H', d[10:12])[0]
    n = struct.unpack('>H', d[0x30:0x32])[0]
    out = []
    for i in range(n):
        off, xo, w, h = struct.unpack('>HhHH', d[0x44+8*i:0x4c+8*i])
        out.append((off, xo, w, h))
    return hdr, out

def decode(d, hdr, f, width=32, planes=4):
    off, xo, w, h = f
    base = hdr + off
    px = bytearray(width*h)
    bpr = width // 8
    for y in range(h):
        for p in range(planes):
            row = d[base + (y*planes + p)*bpr: base + (y*planes + p + 1)*bpr]
            v = int.from_bytes(row, 'big')
            for x in range(width):
                px[y*width+x] |= ((v >> (width-1-x)) & 1) << p
    return px, width, h

if __name__ == '__main__':
    d = open(sys.argv[1], 'rb').read(); out = sys.argv[2]; paln = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    hdr, fr = frames(d)
    print('hdr', hex(hdr), 'frames', fr)
    imgs = [decode(d, hdr, f) for f in fr]
    H = max(i[2] for i in imgs); W = sum(i[1]+4 for i in imgs)
    canvas = bytearray([16]*(W*H)); x0 = 0
    for px, w, h in imgs:
        for y in range(h):
            for x in range(w):
                v = px[y*w+x]
                if v: canvas[(H-h+y)*W + x0 + x] = v
        x0 += w + 4
    pal = stimg.palette(open(os.path.join(os.path.dirname(__file__), '../reference/shadowlands/dos/GRA/PALETTES.DAT'), 'rb').read(), off=32*paln) + [(60, 0, 60)]
    stimg.write_png(out, W, H, canvas, pal, 4)
