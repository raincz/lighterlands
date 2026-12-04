#!/usr/bin/env python3
"""Render ST-interleaved data as a strip of width W, wrapped into columns of `colh` rows.
usage: strip.py FILE W COLH OUT [offset] [ice]"""
import sys, os
sys.path.insert(0, os.path.dirname(__file__))
import stimg, unice
f, W, colh, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
off = int(sys.argv[5], 0) if len(sys.argv) > 5 else 0
d = open(f, 'rb').read()
if d[:4] == b'Ice!': d = unice.unice(d)
d = d[off:]
rows = len(d) // (W // 2)
px = stimg.interleaved(d, W, rows)
ncol = (rows + colh - 1) // colh
CW = W + 4
canvas = bytearray([16] * (CW * ncol * colh))
for r in range(rows):
    c, y = divmod(r, colh)
    canvas[y*CW*ncol + c*CW: y*CW*ncol + c*CW + W] = px[r*W:(r+1)*W]
pal = stimg.palette(open(os.path.join(os.path.dirname(__file__), '../reference/shadowlands/dos/GRA/PALETTES.DAT'), 'rb').read()) + [(60, 0, 60)]
stimg.write_png(out, CW*ncol, colh, canvas, pal, 3)
