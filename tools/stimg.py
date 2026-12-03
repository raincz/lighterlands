#!/usr/bin/env python3
"""Helpers: Atari-ST word-interleaved planar -> indexed pixels; tiny PNG writer; ST/Amiga 12-bit palettes."""
import struct, zlib

def st_color(w, bits=3):
    if bits == 3:   # ST: 0..7 per channel (STE bit-3 ignored)
        return tuple(((w >> s) & 7) * 255 // 7 for s in (8, 4, 0))
    return tuple(((w >> s) & 15) * 17 for s in (8, 4, 0))

def palette(buf, *, off=0, n=16, bits=3):
    """Keyword-only on purpose: palette(buf[32:], 16) once silently meant off=16."""
    return [st_color(struct.unpack('>H', buf[off+2*i:off+2*i+2])[0], bits) for i in range(n)]

def interleaved(buf, w, h, planes=4, off=0):
    """ST layout: per 16 pixels, `planes` consecutive words."""
    px = bytearray(w * h)
    words_per_line = (w // 16) * planes
    for y in range(h):
        for g in range(w // 16):
            base = off + (y * words_per_line + g * planes) * 2
            ws = struct.unpack('>%dH' % planes, buf[base:base + 2 * planes])
            for b in range(16):
                v = 0
                for p in range(planes): v |= ((ws[p] >> (15 - b)) & 1) << p
                px[y * w + g * 16 + b] = v
    return px

def write_png(path, w, h, px, pal, scale=1):
    pal = list(pal) + [(255, 0, 255)] * (256 - len(pal))
    rows = b''
    for y in range(h):
        line = bytes(c for c in px[y*w:(y+1)*w] for _ in range(scale))
        rows += (b'\0' + line) * scale
    W, H = w * scale, h * scale
    def chunk(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 3, 0, 0, 0))
    png += chunk(b'PLTE', b''.join(bytes(c) for c in pal)) + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b'')
    open(path, 'wb').write(png)
