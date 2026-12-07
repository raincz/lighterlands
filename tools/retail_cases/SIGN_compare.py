#!/usr/bin/env python3
"""Compare the sign messages SIGN.py captured with (1) a box composed from the bake
(assets/baked/shadowlands/ui/message.json + ui/font_small.png) by retail's rules (docs/ui.md,
Messages; the Python twin of ll_render::ui::compose_sign), by palette index, and (2) our own
render of it (a game or editor --shot with the message up, centred at a whole scale), by RGB
(the retail capture's indices through the level's ST palette, as the bake converts them).

usage: SIGN_compare.py WORK [--ours CAPTURE=PNG[:SCALE]]... [--save DIR]
  e.g. --ours msg10014=ed-10014.png:2  (ll-editor --level 1 --read 10014 --shot ed-10014.png)

The box is cut from the screen buffer at the place the game logged ($1E28: x, y, w, h)."""
import json, os, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BAKE = os.path.join(ROOT, 'assets/baked/shadowlands')
MJ = json.load(open(os.path.join(BAKE, 'ui/message.json')))
TEXT = json.load(open(os.path.join(BAKE, 'text.json')))
PALETTE = 1                  # level 1
FACE, INK, LIGHT, BOTTOM, RIGHT = 10, 7, 6, 5, 4


def st_palette(k):
    d = open(os.path.join(ROOT, 'assets/extract/amiga-data-47589f96/palettes.dat'), 'rb').read()
    return [tuple((int.from_bytes(d[32 * k + 2 * i:32 * k + 2 * i + 2], 'big') >> s & 7) * 255 // 7
                  for s in (8, 4, 0)) for i in range(16)]


def planes(path):
    """a screen buffer (4 planes of 40x200 bytes) as 320x200 colour indices"""
    b = open(path, 'rb').read()
    out = [[0] * 320 for _ in range(200)]
    for y in range(200):
        for x in range(320):
            byte, bit = y * 40 + x // 8, 7 - x % 8
            out[y][x] = sum(((b[p * 0x1F40 + byte] >> bit) & 1) << p for p in range(4))
    return out


def compose(lines):
    """the box by retail's rules ($1CD0, $25CE), in palette indices; returns (w, h, rows)"""
    f = MJ['font']
    sheet = Image.open(os.path.join(BAKE, f['file'])).convert('RGBA')
    cw, ch = f['cell']
    adv = f['advance']
    lw = lambda l: len(l) * adv
    maxw = max(lw(l) for l in lines)
    bw, bh = maxw + 3, ch * len(lines) + 2
    w, h = bw + 2, bh + 3
    img = [[None] * w for _ in range(h)]
    for y in range(1, bh + 2):
        for x in range(1, bw + 1):
            img[y][x] = FACE
    for k, l in enumerate(lines):
        x = (bw - lw(l)) // 2 if k == 0 else 2 + max(0, (bw - lw(l)) // 2 - 1)
        x, y = 1 + x, 1 + 2 + ch * k
        for c in l:
            g = ord(c) - f['first']
            if 0 <= g < f['count']:
                for gy in range(ch):
                    for gx in range(cw):
                        if sheet.getpixel((g * cw + gx, gy))[3] > 127 and x + gx < w:
                            img[y + gy][x + gx] = INK
            x += adv
    for x in range(w):
        img[0][x] = LIGHT
        img[h - 1][x] = BOTTOM
    for y in range(h - 1):
        img[y][0] = LIGHT
        img[y][w - 1] = RIGHT
    return w, h, img


def main():
    a = sys.argv[1:]
    work = a[0]
    ours, save = {}, None
    i = 1
    while i < len(a):
        if a[i] == '--ours':
            k, v = a[i + 1].split('=')
            p, _, s = v.partition(':')
            ours[k] = (p, int(s or 2)); i += 2
        elif a[i] == '--save':
            save = a[i + 1]; i += 2
        else:
            raise SystemExit(__doc__)
    log = {}
    for line in open(os.path.join(work, 'log.txt')):
        if line.startswith('CAPTURE '):
            _, name, js = line.rstrip('\n').split(' ', 2)
            log[name] = json.loads(js)
    ids = {'msg10014': 10014, 'msg12068': 12068, 'click-2': 12068}
    pal = st_palette(PALETTE)
    # the bake's colours are the ST palette's: check
    c = MJ['colours'][str(PALETTE)]
    for name, idx in (('face', FACE), ('ink', INK), ('light', LIGHT), ('bottom', BOTTOM),
                      ('right', RIGHT)):
        assert tuple(c[name]) == pal[idx], (name, c[name], pal[idx])
    for name, sid in ids.items():
        if name not in log:
            continue
        x0, y0, bw, bh = log[name]['box']
        lines = TEXT[str(sid)]
        w, h, exp = compose(lines)
        assert (w, h) == (bw + 2, bh + 3), ((w, h), (bw, bh))
        best = None
        for k in (0, 1):
            scr = planes(os.path.join(work, f'{name}-screen{k}.bin'))
            got = [[scr[y0 - 1 + y][x0 - 1 + x] for x in range(w)] for y in range(h)]
            same = sum(got[y][x] == exp[y][x] for y in range(h) for x in range(w))
            if best is None or same > best[0]:
                best = (same, k, got)
        same, k, got = best
        print(f'{name} ({sid}, {len(lines)} lines): box {w}x{h} at ({x0 - 1},{y0 - 1}); '
              f'bake+rules vs retail: {same}/{w * h} = {100 * same / (w * h):.2f} % (buffer {k})')
        if save:
            os.makedirs(save, exist_ok=True)
            def im(rows, rgb=False):
                o = Image.new('RGB', (w, h))
                for y in range(h):
                    for x in range(w):
                        v = rows[y][x]
                        o.putpixel((x, y), v if rgb else pal[v] if v is not None else (255, 0, 255))
                return o.resize((w * 4, h * 4), Image.NEAREST)
            im(got).save(os.path.join(save, f'{name}-retail.png'))
            im(exp).save(os.path.join(save, f'{name}-rules.png'))
        if name in ours:
            p, s = ours[name]
            shot = Image.open(p).convert('RGB')
            W, H = shot.size
            ox, oy = (W - w * s) // 2, (H - h * s) // 2
            o = [[shot.getpixel((ox + x * s, oy + y * s)) for x in range(w)] for y in range(h)]
            # every screen pixel of a retail pixel is the same (a whole scale)
            flat = all(shot.getpixel((ox + x * s + dx, oy + y * s + dy)) == o[y][x]
                       for y in range(h) for x in range(w) for dx in range(s) for dy in range(s))
            same = sum(o[y][x] == pal[got[y][x]] for y in range(h) for x in range(w))
            print(f'  ours ({os.path.basename(p)}, {s}X, crisp {flat}) vs retail: {same}/{w * h} = '
                  f'{100 * same / (w * h):.2f} %')
            if save:
                im(o, rgb=True).save(os.path.join(save, f'{name}-ours.png'))


main()
