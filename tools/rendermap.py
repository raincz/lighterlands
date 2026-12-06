#!/usr/bin/env python3
# NOTE: uses the superseded projection (map x down-right). The original is ((x+y)*16, (y-x)*8);
# use `ll-editor --shot` for previews.
"""Hypothesis renderer: isometric preview of a level from DOS data. usage: rendermap.py DOSDIR LEVEL OUT.png [pal]"""
import sys, struct, os
sys.path.insert(0, os.path.dirname(__file__))
import unice, unhuf, stimg

def level(dos, n):
    ll = open(f'{dos}/GRA/LLIST.OBJ', 'rb').read()[40*(n-1):40*n]
    w, h = struct.unpack('>HH', ll[:4])
    return dict(w=w, h=h, floors=list(ll[4:20]), walls=list(ll[20:36]), extra=struct.unpack('>HH', ll[36:40]))

def main(dos, n, out, paln=0):
    L = level(dos, n)
    m = unice.unice(open(f'{dos}/GRA/MMAP{n:03}.CRU', 'rb').read())
    W, H = L['w'], L['h']
    A, B = m[:W*H], m[W*H:2*W*H]
    fh = open(f'{dos}/GRA/FLOORSC.HUF', 'rb').read(); wh = open(f'{dos}/GRA/WALLSC.HUF', 'rb').read()
    def img(d, i, w):
        t = unhuf.decode(d, i); px = []
        for b in t: px += [b >> 4, b & 15]
        return px, w, len(px)//w
    floors = {i: img(fh, i, 32) for i in set(L['floors'])}
    walls = {i: img(wh, i, 16) for i in set(L['walls'])}
    SW, SH = (W+H)*16 + 32, (W+H)*8 + 64
    ox, oy = H*16, 48
    canvas = bytearray([0]*(SW*SH)); TR = 16
    canvas = bytearray([TR]*(SW*SH))
    def blit(t, sx, sy, mirror=False, key0=True):
        px, w, h = t
        for y in range(h):
            for x in range(w):
                v = px[y*w + (w-1-x if mirror else x)]
                if key0 and v == 0: continue
                X, Y = sx+x, sy+y
                if 0 <= X < SW and 0 <= Y < SH: canvas[Y*SW+X] = v
    for s in range(W+H):
        for y in range(H):
            x = s - y
            if not 0 <= x < W: continue
            a, b = A[y*W+x], B[y*W+x]
            sx, sy = ox + (x-y)*16, oy + (x+y)*8
            if a & 15 or True:
                blit(floors[L['floors'][a & 15]], sx, sy)
            if a & 0x10:   # west edge: from top vertex to left vertex, mirrored face
                blit(walls[L['walls'][b & 15]], sx, sy-32, mirror=True)
            if a & 0x20:   # north edge: top vertex to right vertex
                blit(walls[L['walls'][b >> 4]], sx+16, sy-32)
    pal = stimg.palette(open(f'{dos}/GRA/PALETTES.DAT', 'rb').read(), off=32*paln) + [(30, 0, 30)]
    stimg.write_png(out, SW, SH, canvas, pal, 1)
    print(L)

if __name__ == '__main__':
    main(sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 0)

# ---- objects overlay (hypothesis) ----
import json
MOD = None
def module_frames(path):
    d = open(path, 'rb').read()
    W16 = struct.unpack('>%dH' % 0x22, d[:0x44])
    hdr = W16[5]; W = 32 if W16[0x22//2] == 4 else 16
    directional = W16[0x24//2] & 0x8000
    base = 0x44
    if directional:
        dirs = struct.unpack('>4H', d[0x44:0x4c]); base = 0x44 + dirs[0]
    n = struct.unpack('>H', d[0x30:0x32])[0] if not directional else (dirs[1]-dirs[0])//8 or 1
    fr = []
    for i in range(n):
        if base + 8*i + 8 > len(d): break
        off, xo, yo, h = struct.unpack('>HhhH', d[base+8*i:base+8+8*i])
        b = hdr + off; bpr = W//8
        if off == 0xffff or h > 150 or b + h*4*bpr > len(d): fr.append(None); continue
        px = []
        for y in range(h):
            row = [0]*W
            for p in range(4):
                v = int.from_bytes(d[b+(y*4+p)*bpr:b+(y*4+p+1)*bpr], 'big')
                for x in range(W): row[x] |= ((v >> (W-1-x)) & 1) << p
            px += row
        fr.append((px, W, h, xo, yo))
    return fr
