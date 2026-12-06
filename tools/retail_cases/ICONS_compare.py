#!/usr/bin/env python3
"""Compare the inventory icons ICONS.py captured (WORK/icons-screen0.bin and icons-screen1.bin,
the two screen buffers' planes) with the bake's (assets/baked/shadowlands/sprites/<type>/
icon_NN.png), by colour index through the inventory palette (PALETTES.DAT entry 4, which the
run logged as the copper palette). The buffer showing the inventory is the one whose slots match
best.

usage: ICONS_compare.py WORK
Per inventory slot (positions `inv_slot_positions` $12D38): the item, the icon the bake's rule
gives, and the number of its opaque pixels that differ on screen (0 = identical)."""
import json, os, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BAKE = os.path.join(ROOT, 'assets/baked/shadowlands')
SLOTS = [(0x8c, 0x30), (0x3b, 0x1e), (0x28, 0x1e), (0x15, 0x1e), (0x15, 0x2f), (0x28, 0x2f),
         (0x3b, 0x2f), (0x4e, 0x2f), (0x4e, 0x40), (0x3b, 0x40), (0x28, 0x40), (0x15, 0x40),
         (0x15, 0x51), (0x28, 0x51), (0x3b, 0x51), (0x4e, 0x51)]
# what the bake's rules give for the case's items (types.json `icon`)
EXPECT = {'chest (open)': ('tchest', 1), 'scroll FIREBALL': ('tscroll', 3),
          'scroll FREEZE': ('tscroll', 0), 'scroll LIGHT spent': ('tscroll', 0),
          'torch lit': ('ttorch', 0), 'torch unlit': ('ttorch', 2), 'food 2': ('tfood', 2),
          'flask 1': ('tflask', 1), 'shield 3': ('shield', 3),
          **{f'sword {f}': ('tsword', f) for f in range(4)},
          **{f'key {f}': ('tkey', f) for f in (0, 3, 7)}}


def screen(path):
    d = open(path, 'rb').read()
    px = [[0] * 320 for _ in range(200)]
    for y in range(200):
        for p in range(4):
            row = d[p * 0x1F40 + y * 40:p * 0x1F40 + y * 40 + 40]
            for x in range(320):
                if row[x >> 3] & (0x80 >> (x & 7)):
                    px[y][x] |= 1 << p
    return px


def baked(name, k, pal):
    """the baked icon as colour indices (None: transparent), matched through the palette"""
    im = Image.open(os.path.join(BAKE, 'sprites', name, f'icon_{k:02}.png')).convert('RGBA')
    st = {c: i for i, c in enumerate(pal) if i}
    out = []
    for y in range(16):
        row = []
        for x in range(16):
            r, g, b, a = im.getpixel((x, y))
            row.append(None if a < 128 else st[tuple(round(v * 7 / 255) for v in (r, g, b))])
        out.append(row)
    return out


def compare(px, slots, pal):
    rows = []
    for s, label in slots.items():
        x0, y0 = SLOTS[s]
        name, k = EXPECT[label]
        ic = baked(name, k, pal)
        cells = [(ic[y][x], px[y0 + y][x0 + x]) for y in range(16) for x in range(16)]
        diff = sum(1 for i, v in cells if i is not None and i != v)
        opaque = sum(1 for i, _ in cells if i is not None)
        rows.append((s, label, f'{name}/icon_{k:02}', diff, opaque))
    return rows


def main():
    work = sys.argv[1]
    res = json.loads(open(os.path.join(work, 'log.txt')).read().split('RESULT ', 1)[1])
    pal = [tuple((int(c, 16) >> s & 15) // 2 for s in (8, 4, 0)) for c in res['palette']]
    # slot -> label: the case added the lab chest, then ITEMS in order, so table indices rise
    # in that order
    labels = ['chest (open)'] + list(res['items'])
    idx = sorted(v // 48 for v in res['slots'] if v >= 0)
    slots = {s: labels[idx.index(v // 48)] for s, v in enumerate(res['slots'][:16]) if v >= 0}
    best = min((compare(screen(os.path.join(work, f'icons-screen{b}.bin')), slots, pal) for b in (0, 1)),
               key=lambda rows: sum(r[3] for r in rows))
    for s, label, icon, diff, opaque in best:
        print(f'slot {s:2} {label:20} {icon}: {diff} of {opaque} pixels differ')
    print('total differing pixels', sum(r[3] for r in best))


main()
