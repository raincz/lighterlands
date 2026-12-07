#!/usr/bin/env python3
"""Compare the main-screen panels PANEL.py captured with the bake (assets/baked/shadowlands/
ui/panel.json and ui/panel/*.png): each member's 48x60 panel is composed from the baked pieces by
the retail rules (docs/ui.md, The panel's drawing) and the capture's logged state, then compared
pixel by pixel (RGB, the copper palette taken as the ST colours it was set from) with the screen
buffer at the member's zone origin. The better of the two screen buffers counts.

usage: PANEL_compare.py WORK [--save DIR] [--level-palette-icons]
  --save writes expected | screen | diff images per capture and member;
  --level-palette-icons re-colours the hand icon into the level palette (retail's way)

This is also a reference compositor for the game's panel: compose() is the whole drawing order.
The hand box is scored separately: retail draws the icon in the level palette, the bake has the
inventory palette's icons (deviations.md D-V10)."""
import json, os, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BAKE = os.path.join(ROOT, 'assets/baked/shadowlands')
PJ = json.load(open(os.path.join(BAKE, 'ui/panel.json')))
W, H = PJ['size']
# the hand items PANEL.py gives (icon per types.json's rule: sword frame 0, lit torch)
HAND_ICON = {0: 'sprites/tsword/icon_00.png', 1: 'sprites/ttorch/icon_00.png'}
# damage values PANEL.py holds on screen in the 'dmg' capture
LEVEL_ICONS = False
DMG = {'dmg': {0: ('taken', 123), 1: ('dealt', 45)}}


def st_palette(k):
    d = open(os.path.join(ROOT, 'assets/extract/amiga-data-47589f96/palettes.dat'), 'rb').read()
    return [tuple((int.from_bytes(d[32 * k + 2 * i:32 * k + 2 * i + 2], 'big') >> s & 7) * 255 // 7
                  for s in (8, 4, 0)) for i in range(16)]


def level_palette_icon(rel, p):
    """a baked inventory icon (inventory palette, PALETTES.DAT entry 4) re-coloured into level
    palette p, as retail draws it in the hand box"""
    inv, lvl = st_palette(4), st_palette(p)
    im = img(rel)
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a:
                px[x, y] = lvl[inv.index((r, g, b))] + (255,)
    return im


def img(rel, m=None, p=None):
    rel = rel.replace('{m}', str(m)).replace('{p}', str(p))
    return Image.open(os.path.join(BAKE, rel)).convert('RGBA')


def text(canvas, s, x, y, rgb):
    f = PJ['font']
    sheet = img(f['file'])
    cw, ch = f['cell']
    for c in s:
        k = ord(c) - f['first']
        if 0 <= k < f['count']:
            g = sheet.crop((k * cw, 0, k * cw + cw, ch))
            for gy in range(ch):
                for gx in range(cw):
                    if g.getpixel((gx, gy))[3] and 0 <= x + gx < W:
                        canvas.putpixel((x + gx, y + gy), rgb + (255,))
        x += f['advance']


def number(canvas, spec, v, p):
    v = min(v, spec['max'])
    s = f'{v:03}'
    x = spec['text']['x']
    while s and s[0] == '0':
        s = s[1:]; x += spec['zero_skip']
    rgb = tuple(PJ['colours'][str(p)][spec['text']['colour']][0])
    text(canvas, s, x, spec['text']['y'], rgb)


def compose(m, st, p, name, cap):
    """member m's panel as RGBA, the retail drawing order ($11FE8)"""
    mem = st['members'][m]
    dead = st['dead'] >> m & 1
    unav = st['unavail'] >> m & 1
    away = st['away'] >> m & 1
    if dead:
        c = img(PJ['images']['dead'], m, p)
    elif st['leader'] == m:
        c = img(PJ['images']['body'], m, p)
        for b in PJ['buttons']:
            if st['highlight'] >> b['highlight_bit'] & 1:
                part = next(q for q in PJ['parts'] if q['name'] == b['part'])
                c.alpha_composite(img(part['file'], p=p), (part['x'], part['y']))
    elif not unav:
        c = img(PJ['images']['body'], m, p)
    elif away:
        c = img(PJ['images']['away'], m, p)
    else:
        c = img(PJ['images']['face'], m, p)
    cols = PJ['colours'][str(p)]
    n = PJ['name']
    for y in range(n['y'], n['y'] + n['h']):
        for x in range(n['x'], n['x'] + n['w']):
            c.putpixel((x, y), tuple(cols['clear'][0]) + (255,))
    text(c, name, n['x'], n['y'], tuple(cols['member'][m]))
    dmg = DMG.get(cap, {})
    if not dead:
        if not unav:
            if mem['b2a'] & 1:
                c.alpha_composite(img(PJ['images']['light'], p=p), (PJ['light_icon']['x'], PJ['light_icon']['y']))
            if mem['hand'] >= 0 and m in HAND_ICON:
                icon = level_palette_icon(HAND_ICON[m], p) if LEVEL_ICONS else img(HAND_ICON[m])
                c.alpha_composite(icon, (PJ['hand_icon']['x'], PJ['hand_icon']['y']))
        for kind in ('taken', 'dealt'):
            if dmg.get(m, (None,))[0] == kind and (kind == 'taken' or not unav):
                spec = PJ['damage_' + kind]
                c.alpha_composite(img(PJ['images']['badge_' + kind], p=p), (spec['badge']['x'], spec['badge']['y']))
                number(c, spec, dmg[m][1], p)
        hp, hpmax = mem['hp'], mem['hpmax']
        if hp:
            bar = PJ['hp_bar']
            ln = max(1, min(hp, hpmax) * bar['w'] // hpmax)
            for x in range(bar['x'], bar['x'] + ln):
                c.putpixel((x, bar['y']), tuple(cols['member'][m]) + (255,))
    return c


def screen(path, pal):
    d = open(path, 'rb').read()
    im = Image.new('RGB', (320, 200))
    px = im.load()
    for y in range(200):
        rows = [d[p * 0x1F40 + y * 40:p * 0x1F40 + y * 40 + 40] for p in range(4)]
        for x in range(320):
            b = 0x80 >> (x & 7)
            i = sum(1 << p for p in range(4) if rows[p][x >> 3] & b)
            px[x, y] = pal[i]
    return im


def main():
    global LEVEL_ICONS
    LEVEL_ICONS = '--level-palette-icons' in sys.argv
    work = sys.argv[1]
    save = sys.argv[sys.argv.index('--save') + 1] if '--save' in sys.argv else None
    if save:
        os.makedirs(save, exist_ok=True)
    caps = {}
    for line in open(os.path.join(work, 'log.txt')):
        if line.startswith('CAPTURE '):
            _, name, js = line.split(' ', 2)
            caps[name] = json.loads(js)
    p = json.load(open(os.path.join(BAKE, 'levels/01.json')))['palette']
    tot = [0, 0]
    for cap, st in caps.items():
        pal = [tuple((int(c, 16) >> s & 15) // 2 * 255 // 7 for s in (8, 4, 0)) for c in st['palette']]
        best = None
        for k in (0, 1):
            scr = screen(os.path.join(work, f'{cap}-screen{k}.bin'), pal)
            res = []
            for m in range(4):
                ox, oy = st['zones'][m][:2]
                exp = compose(m, st, p, st['members'][m]['name'], cap)
                got = scr.crop((ox, oy, ox + W, oy + H))
                hb = PJ['hand_icon']
                same = box_same = box_n = 0
                diff = Image.new('RGB', (W, H))
                for y in range(H):
                    for x in range(W):
                        e = exp.getpixel((x, y))[:3]
                        g = got.getpixel((x, y))
                        ok = e == g
                        in_box = (st['members'][m]['hand'] >= 0 and hb['x'] <= x < hb['x'] + hb['w']
                                  and hb['y'] <= y < hb['y'] + hb['h'])
                        if in_box:
                            box_n += 1; box_same += ok
                        else:
                            same += ok
                        diff.putpixel((x, y), (0, 0, 0) if ok else (255, 0, 255))
                res.append((m, same, W * H - box_n, box_same, box_n, exp, got, diff))
            score = sum(r[1] for r in res)
            if best is None or score > best[0]:
                best = (score, k, res)
        _, k, res = best
        line = []
        for m, same, n, bs, bn, exp, got, diff in res:
            tot[0] += same; tot[1] += n
            s = f'm{m} {100 * same / n:6.2f}%'
            if bn:
                s += f' (hand box {bs}/{bn})'
            line.append(s)
            if save:
                row = Image.new('RGB', (W * 3 + 8, H), (40, 40, 40))
                row.paste(exp.convert('RGB'), (0, 0)); row.paste(got, (W + 4, 0)); row.paste(diff, (2 * W + 8, 0))
                row.resize((row.width * 4, H * 4), Image.NEAREST).save(os.path.join(save, f'{cap}-m{m}.png'))
        print(f'{cap:10} buffer {k}: ' + ', '.join(line))
    print(f'total {tot[0]}/{tot[1]} = {100 * tot[0] / tot[1]:.3f}% (hand boxes excluded)')


if __name__ == "__main__":
    main()
