#!/usr/bin/env python3
# NOTE: uses the superseded projection (map x down-right). The original is ((x+y)*16, (y-x)*8);
# use `ll-client --shot` for previews.
"""Hypothesis renderer: level map + objects. usage: render_objs.py LEVEL OUT.png [crop x0 y0 x1 y1]
Needs reference/shadowlands/dos and an exploration extract in assets/extract/:
    cargo import extract --out assets/extract reference/shadowlands/amiga/*SKR*.adf"""
import sys, struct, json, os
sys.path.insert(0, os.path.dirname(__file__))
import rendermap as R, unice, unhuf, stimg
dos = 'reference/shadowlands/dos'; n = int(sys.argv[1]); out = sys.argv[2]
L = R.level(dos, n)
m = unice.unice(open(f'{dos}/GRA/MMAP{n:03}.CRU', 'rb').read())
W, H = L['w'], L['h']; A, B = m[:W*H], m[W*H:2*W*H]
fh = open(f'{dos}/GRA/FLOORSC.HUF', 'rb').read(); wh = open(f'{dos}/GRA/WALLSC.HUF', 'rb').read()
def img(d, i, w):
    px = []
    for b in unhuf.decode(d, i): px += [b >> 4, b & 15]
    return px, w, len(px)//w
floors = {i: img(fh, i, 32) for i in set(L['floors'])}; walls = {i: img(wh, i, 16) for i in set(L['walls'])}
d0 = open('assets/extract/amiga-prog-4c42ea3d/main.bin', 'rb').read()
names = [d0[0x2f7a+12*i:0x2f7a+12*i+12].decode().strip('\0 ') for i in range(61)]
mods = {}
recs = [bytes.fromhex(h) for h in json.load(open(f'assets/baked/shadowlands/objects/{n:02}.json'))['records']] if n <= 13 else []
SW, SH = (W+H)*16+64, (W+H)*8+128; ox, oy = H*16+16, 96
cv = bytearray([16]*(SW*SH))
def blit(t, sx, sy, mirror=False):
    px, w, h = t[0], t[1], t[2]
    for y in range(h):
        for x in range(w):
            v = px[y*w+(w-1-x if mirror else x)]
            if v and 0 <= sx+x < SW and 0 <= sy+y < SH: cv[(sy+y)*SW+sx+x] = v
objs = {}
for r in recs:
    t = struct.unpack('>h', r[:2])[0]
    if t <= 0: continue
    x, y = struct.unpack('>HH', r[2:6]); fr = struct.unpack('>H', r[10:12])[0]
    objs.setdefault((x >> 8)+(y >> 8), []).append((t, x, y, fr))
for s in range(W+H):
    for yy in range(H):
        xx = s-yy
        if not 0 <= xx < W: continue
        a, b = A[yy*W+xx], B[yy*W+xx]; sx, sy = ox+(xx-yy)*16, oy+(xx+yy)*8
        blit(floors[L['floors'][a & 15]], sx, sy)
        if a & 0x10: blit(walls[L['walls'][b & 15]], sx, sy-32, True)
        if a & 0x20: blit(walls[L['walls'][b >> 4]], sx+16, sy-32)
    for (t, x, y, fr) in sorted(objs.get(s, []), key=lambda o: o[1]+o[2]):
        nm = names[t-1]
        if nm not in mods: mods[nm] = R.module_frames('assets/extract/amiga-data-47589f96/'+nm)
        F = mods[nm]
        f = F[min(fr, len(F)-1)] if F else None
        if not f: continue
        px, w, h, xo, yo = f
        sx = ox+16+((x-y)*16)//256; sy = oy+((x+y)*8)//256
        blit(f, sx+xo, sy-h+yo)
pal = stimg.palette(open(f'{dos}/GRA/PALETTES.DAT', 'rb').read(), off=32*L['extra'][0])+[(30, 0, 30)]
if len(sys.argv) > 3:
    x0, y0, x1, y1 = map(int, sys.argv[3:7])
    c = bytearray()
    for y in range(y0, y1): c += cv[y*SW+x0:y*SW+x1]
    stimg.write_png(out, x1-x0, y1-y0, c, pal, 2)
else:
    stimg.write_png(out, SW, SH, cv, pal, 1)
