"""Compare the baked inventory screen art (assets/baked/shadowlands/ui/inventory*) with the
emulator's screen buffers from tools/retail_cases/INVSCREEN.py.

usage: .venv/bin/python tools/retail_cases/INVSCREEN_compare.py WORK [--out DIR]

For each capture the screen is composed from the baked pieces alone, as retail's redraw
(`$F362`) places them: the background, the slot frames (the portrait hand and shield boxes only
for members in giving range, status 4), the ring arrows (status >= 3), the buttons in the
captured state (scales `$E243`, eye asleep, mouth `$E314`). Compared in RGB (palette entry 4)
with the capture, two numbers:
  pieces   every opaque pixel of a placed piece (slot boxes holding an item, which draws over
           the frame, excluded)
  screen   the whole screen outside what the bake doesn't cover: item icons, text, bars, the
           formation markers' cells, the shown member's frame lines, the name bars, and
           portraits drawn for statuses 0-2 (skull, away emblem, face)
--out writes NAME-comp.png and NAME-diff.png (differences in red) per capture.
"""
import json, os, sys, argparse
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BAKE = os.path.join(ROOT, 'assets/baked/shadowlands')
CAPS = ['chest', 'sword', 'force_drain', 'force_fill', 'mouth', 'asleep', 'others', 'shown1', 'dead']

ap = argparse.ArgumentParser()
ap.add_argument('work')
ap.add_argument('--out')
a = ap.parse_args()

J = json.load(open(os.path.join(BAKE, 'ui/inventory.json')))
PAL = [tuple(c) for c in J['palette_rgb']]
IMG = {k: Image.open(os.path.join(BAKE, v['file'])).convert('RGBA') for k, v in J['images'].items()}
state = {}
for line in open(os.path.join(a.work, 'log.txt')):
    if line.startswith('CAPTURE '):
        _, name, js = line.split(' ', 2)
        state[name] = json.loads(js)


def planar(buf):
    px = [0] * 64000
    for p in range(4):
        b = buf[p * 8000:(p + 1) * 8000]
        for i in range(64000):
            if b[i >> 3] >> (7 - (i & 7)) & 1:
                px[i] |= 1 << p
    return px


def compose(st):
    scr = IMG['background'].copy()
    owned = set()                         # pixels a placed piece set

    def put(name, x, y, skip=False):
        im = IMG[name]
        scr.paste(im, (x, y), im)
        if skip:
            return
        for yy in range(im.height):
            for xx in range(im.width):
                if im.getpixel((xx, yy))[3]:
                    owned.add((x + xx, y + yy))

    slots = st['slots']
    boxes = [(tuple(J['hand']), slots[0] >= 0)] + [(tuple(p), slots[k + 1] >= 0)
                                                  for k, p in enumerate(J['pack'])]
    for (x, y), full in boxes:
        put('slot_frame', x, y, skip=full)
    for m, p in enumerate(J['portraits']):
        if st['status'][m] == 4:
            put('slot_frame_portrait', *p['hand'], skip=True)     # may hold an item
            put('slot_frame_portrait', *p['shield'], skip=True)
    if slots[0] >= 0 and st.get('hand_container'):
        for x, y in J['container']:
            put('slot_frame', x, y, skip=True)
    for m, p in enumerate(J['portraits']):
        if st['status'][m] >= 3:
            put('ring_forward', *p['ring'][0])
            put('ring_back', *p['ring'][1])
    b = {x['name']: x for x in J['buttons']}
    put(['force', 'force_fill', 'force_drain'][st['scales']], *b['force']['at'])
    put('sleep_asleep' if st.get('asleep') else 'sleep', *b['sleep']['at'])
    put('mouth_eating' if st['mouth'] & 0x80 else 'mouth', *b['mouth']['at'])
    put('disk', *b['disk']['at'])
    return scr, owned


def dynamic_mask(st, name):
    m = set()

    def rect(x, y, w, h):
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                m.add((xx, yy))
    slots = st['slots']
    boxes = [tuple(J['hand'])] + [tuple(p) for p in J['pack']]
    for k, (x, y) in enumerate(boxes):
        if slots[k] >= 0:
            rect(x, y, 16, 16)
    for x, y in J['container']:
        rect(x, y, 16, 16)                # a chest's contents
    rect(123, 69, 115, 20)                # the item lines
    rect(14, 101, 103, 13)                # total weight
    rect(123, 101, 115, 30)               # stats
    rect(129, 134, 103, 18)               # bars and their labels
    rect(17, 123, 92, 6)                  # preset labels
    rect(9, 131, 100, 44)                 # formation markers
    rect(14, 182, 96, 6)                  # the member's name
    rect(206, 165, 31, 18)                # SAVE/LOAD GAME
    for k, p in enumerate(J['portraits']):
        x, y, w, h = p['frame']
        rect(x, y, w, 1); rect(x, y + h - 1, w, 1); rect(x, y, 1, h); rect(x + w - 1, y, 1, h)
        rect(p['name'][0] - 1, p['name'][1] - 1, 49, 7)
        rect(*p['hand'], 16, 16); rect(*p['shield'], 16, 16)
        if st['status'][k] < 3:
            rect(246, p['zone'][1], 74, 49)
    return m


DBG = os.environ.get("DBG")
tot = {'pieces': [0, 0], 'screen': [0, 0]}
for name in CAPS:
    if name not in state:
        continue
    st = dict(state[name])
    st['asleep'] = name == 'asleep'
    st['hand_container'] = name == 'chest'
    bufs = [planar(open(os.path.join(a.work, f'{name}-screen{k}.bin'), 'rb').read()) for k in (0, 1)]
    comp, owned = compose(st)
    cp = comp.load()
    best = None
    for px in bufs:
        ok = sum(1 for (x, y) in owned if cp[x, y][:3] == PAL[px[y * 320 + x]])
        if best is None or ok > best[0]:
            best = (ok, px)
    ok, cap = best
    mask = dynamic_mask(st, name)
    sn = so = 0
    diff = Image.new('RGB', (320, 200))
    dp = diff.load()
    for y in range(200):
        for x in range(320):
            c = PAL[cap[y * 320 + x]]
            same = cp[x, y][:3] == c
            if (x, y) not in mask:
                sn += 1
                so += same
                if DBG and not same:
                    print('  diff', x, y, cp[x, y][:3], c)
            dp[x, y] = (c[0] // 3, c[1] // 3, c[2] // 3) if same else (255, 0, 0)
    tot['pieces'][0] += ok; tot['pieces'][1] += len(owned)
    tot['screen'][0] += so; tot['screen'][1] += sn
    print(f'{name:12s} pieces {ok}/{len(owned)} = {100 * ok / len(owned):.2f}%   '
          f'screen {so}/{sn} = {100 * so / sn:.2f}%')
    if a.out:
        os.makedirs(a.out, exist_ok=True)
        comp.resize((640, 400), Image.NEAREST).save(os.path.join(a.out, f'{name}-comp.png'))
        diff.resize((640, 400), Image.NEAREST).save(os.path.join(a.out, f'{name}-diff.png'))
for k, (o, n) in tot.items():
    print(f'total {k}: {o}/{n} = {100 * o / n:.3f}%')
