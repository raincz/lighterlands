#!/usr/bin/env python3
"""Compare the members' world sprites FORM.py captured with the bake's per-member frames
(assets/baked/shadowlands/sprites/tplayer/F_00.mM.pP.png; objects.md, The party's sprite).

For each capture (row-F: the four members in a row at facing F, frame 0) the screen buffer is
decoded with the copper palette (taken as the ST colours it was set from), the bake's palette P
is the one whose colours match it, and each member's frame is placed where the plain frame
(F_00.pP.png, colour 15 untinted) matches the screen best outside its colour-15 pixels (the four
best non-overlapping places, left to right on screen = members 0..3: FORM.py lines them up along
+x). Then the member's own baked frame is scored there: the share of its opaque pixels whose RGB
equals the screen's. The untinted frame and the other members' frames are scored at the same
place for contrast. The better of the two screen buffers counts.

usage: FORM_compare.py WORK [--save DIR]"""
import json, os, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BAKE = os.path.join(ROOT, 'assets/baked/shadowlands')


def st_palette(k):
    d = open(os.path.join(ROOT, 'assets/extract/amiga-data-47589f96/palettes.dat'), 'rb').read()
    return [tuple((int.from_bytes(d[32 * k + 2 * i:32 * k + 2 * i + 2], 'big') >> s & 7) * 255 // 7
                  for s in (8, 4, 0)) for i in range(16)]


def screen(path, pal):
    """the 4-plane buffer as rows of RGB tuples"""
    d = open(path, 'rb').read()
    out = []
    for y in range(200):
        rows = [d[p * 0x1F40 + y * 40:p * 0x1F40 + y * 40 + 40] for p in range(4)]
        out.append([pal[sum(1 << p for p in range(4) if rows[p][x >> 3] & (0x80 >> (x & 7)))]
                    for x in range(320)])
    return out


class Frame:
    def __init__(self, rel):
        im = Image.open(os.path.join(BAKE, rel)).convert('RGBA')
        self.w, self.h = im.size
        px = im.load()
        self.px = [(x, y, px[x, y][:3]) for y in range(self.h) for x in range(self.w) if px[x, y][3]]


def load(rel):
    return Frame(rel) if os.path.exists(os.path.join(BAKE, rel)) else None


def score(scr, fr, x, y, keep=lambda c: True, stop=None, at=None):
    """(equal, counted) over the frame's opaque pixels whose colour passes `keep` (and, given
    `at`, that lie at those frame points); with `stop`, give up after that many mismatches"""
    if x < 0 or y < 0 or y + fr.h > len(scr) or x + fr.w > len(scr[0]):
        return 0, 1
    eq = n = bad = 0
    for dx, dy, c in fr.px:
        if not keep(c) or (at is not None and (dx, dy) not in at):
            continue
        n += 1
        if scr[y + dy][x + dx] == c:
            eq += 1
        else:
            bad += 1
            if stop is not None and bad > stop:
                return eq, n
    return eq, n


def main():
    work = sys.argv[1]
    save = sys.argv[sys.argv.index('--save') + 1] if '--save' in sys.argv else None
    if save:
        os.makedirs(save, exist_ok=True)
    caps = {}
    for line in open(os.path.join(work, 'log.txt')):
        if line.startswith('CAPTURE '):
            _, name, js = line.split(' ', 2)
            caps[name] = json.loads(js)
    total = [0, 0]
    for name, st in caps.items():
        # the copper colour as the 3-bit ST colour it came from
        cop = [tuple((int(c, 16) >> s & 0xF) >> 1 for s in (8, 4, 0)) for c in st['palette']]
        pal = [tuple(v * 255 // 7 for v in c) for c in cop]
        p = next(k for k in range(8) if st_palette(k) == pal)
        facing = st['members'][0]['f']
        plain = load(f'sprites/tplayer/{facing}_00.p{p}.png')
        c15rgb = st_palette(p)[15]
        not15 = lambda c: c != c15rgb
        at15 = {(dx, dy) for dx, dy, c in plain.px if c == c15rgb}
        best = None
        for k in range(2):
            scr = screen(os.path.join(work, f'{name}-screen{k}.bin'), pal)
            # candidate places: the plain frame outside its colour-15 pixels
            h, w = plain.h, plain.w
            n_not15 = sum(1 for *_, c in plain.px if c != c15rgb)
            cands = []
            for y in range(0, 200 - h):
                for x in range(0, 320 - w):
                    s, n = score(scr, plain, x, y, not15, stop=n_not15 // 5)
                    if s > 0.8 * n:
                        cands.append((s, x, y))
            cands.sort(reverse=True)
            places = []
            for s, x, y in cands:
                if all(abs(x - px) >= w or abs(y - py) >= h for _, px, py in places):
                    places.append((s, x, y))
                if len(places) == 4:
                    break
            places.sort(key=lambda t: t[1])
            res = []
            for m, (_, x, y) in enumerate(places):
                own = load(f'sprites/tplayer/{facing}_00.m{m}.p{p}.png')
                row = dict(member=m, at=(x, y), plain=score(scr, plain, x, y))
                if own is not None:
                    row['own'] = score(scr, own, x, y)
                    row['own_c15'] = score(scr, own, x, y, at=at15)
                    row['others'] = {o: score(scr, load(f'sprites/tplayer/{facing}_00.m{o}.p{p}.png'), x, y)[0]
                                     for o in range(4) if o != m}
                res.append(row)
            tot = sum(r.get('own', r['plain'])[0] for r in res)
            if best is None or tot > best[0]:
                best = (tot, k, res, scr)
        _, k, res, scr = best
        print(f'{name}: palette {p}, facing {facing}, screen buffer {k}')
        for r in res:
            s, n = r.get('own', (0, 0))
            print(f'  member {r["member"]} at {r["at"]}: plain {r["plain"][0]}/{r["plain"][1]}'
                  + (f', own {s}/{n} = {100 * s / max(n, 1):.1f} %, colour-15 pixels {r["own_c15"][0]}/{r["own_c15"][1]},'
                     f' other members\' frames {r["others"]}' if 'own' in r else ''))
            if 'own' in r:
                total[0] += s; total[1] += n
        if save:
            im = Image.new('RGB', (320, 200))
            im.putdata([c for row in scr for c in row])
            im.save(os.path.join(save, f'{name}-screen.png'))
    if total[1]:
        print(f'all: {total[0]}/{total[1]} = {100 * total[0] / total[1]:.2f} %')


if __name__ == '__main__':
    main()
