#!/usr/bin/env python3
"""Run a retail test case (docs/retail-checks.md) in a headless Amiga emulator and report.

usage: retail_harness.py CASE [--seconds N] [--keep]

- Builds the case's SPRITES.PAK with tools/testmap.py and patches it into a copy of
  gamedata/shadowlands/amiga/disk2.adf (DOS2 file table: sprites.pak at block 92).
- Boots FS-UAE (A500, Kickstart from reference/rom/) under Xvfb, clicks through the intros and
  picks "quick start", so the party starts on level 1 among the test objects.
- Finds the Amiga chip RAM inside the emulator process and polls the test objects by id,
  printing their state over time; saves screenshots. Everything runs in a work directory under
  the system temp dir (or --work); nothing is written into the user's files.
Needs: fs-uae, Xvfb, python-xlib, Pillow. Retail files come from gamedata/ and reference/rom/.
"""
import os, sys, time, struct, subprocess, tempfile, argparse, shutil, signal

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import testmap  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument('case')
ap.add_argument('--seconds', type=float, default=60)
ap.add_argument('--work', default=None)
ap.add_argument('--display', default=':98')
ap.add_argument('--keep', action='store_true', help='leave the emulator running')
a = ap.parse_args()

work = a.work or tempfile.mkdtemp(prefix=f'll-retail-{a.case}-')
os.makedirs(os.path.join(work, 'fb'), exist_ok=True)
os.makedirs(os.path.join(work, 'base'), exist_ok=True)
amiga = os.path.join(ROOT, 'gamedata/shadowlands/amiga')
rom = os.path.join(ROOT, 'reference/rom')
rom = os.path.join(rom, sorted(f for f in os.listdir(rom) if f.lower().endswith('.rom'))[0])

# 1. the patched data disk
disk2 = bytearray(open(os.path.join(amiga, 'disk2.adf'), 'rb').read())
end = struct.unpack('>H', disk2[0xC:0xE])[0]
files = {}
for p in range(0x10, end, 20):
    name = disk2[p:p + 12].decode('latin1').strip().lower()
    files[name] = (int.from_bytes(disk2[p + 13:p + 16], 'big'), struct.unpack('>I', disk2[p + 16:p + 20])[0])
blk, size = files['sprites.pak']
orig = bytes(disk2[blk * 512:blk * 512 + size])
pak = testmap.write_pak(orig, {0: testmap.CASES[a.case]})
disk2[blk * 512:blk * 512 + size] = pak
d2 = os.path.join(work, 'disk2.adf')
open(d2, 'wb').write(disk2)

cfg = os.path.join(work, 'sl.fs-uae')
open(cfg, 'w').write(f"""[fs-uae]
amiga_model = A500
kickstart_file = {rom}
floppy_drive_0 = {os.path.join(amiga, 'disk1.adf')}
floppy_drive_1 = {d2}
base_dir = {os.path.join(work, 'base')}
fullscreen = 0
window_width = 768
window_height = 576
automatic_input_grab = 0
initial_input_grab = 0
""")

# 2. emulator under Xvfb
xvfb = subprocess.Popen(['Xvfb', a.display, '-screen', '0', '1024x768x24', '-fbdir',
                         os.path.join(work, 'fb'), '-nolisten', 'tcp'],
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(2)
env = dict(os.environ, DISPLAY=a.display, SDL_AUDIODRIVER='dummy')
uae = subprocess.Popen(['fs-uae', cfg], cwd=work, env=env, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL)

from Xlib import X, display          # noqa: E402
from Xlib.ext import xtest           # noqa: E402
from PIL import Image                # noqa: E402
dpy = display.Display(a.display)


def move(x, y):
    xtest.fake_input(dpy, X.MotionNotify, x=x, y=y); dpy.sync()


def click():
    xtest.fake_input(dpy, X.ButtonPress, 1); dpy.sync(); time.sleep(0.08)
    xtest.fake_input(dpy, X.ButtonRelease, 1); dpy.sync()


def shot(name):
    d = open(os.path.join(work, 'fb', 'Xvfb_screen0'), 'rb').read()
    hs = struct.unpack('>I', d[:4])[0]
    f = struct.unpack('>25I', d[:100])
    w, h, bpl, nc = f[4], f[5], f[12], f[19]
    off = hs + nc * 12
    Image.frombuffer('RGBX', (w, h), d[off:off + bpl * h], 'raw', 'BGRX', bpl, 1) \
        .convert('RGB').save(os.path.join(work, name))


def path(steps):
    """steps of host-pointer positions (the emulator sees relative motion, about 2.2x)"""
    for x, y in steps:
        move(x, y); time.sleep(0.3)


try:
    time.sleep(45); move(512, 384); click()            # crack intro
    time.sleep(20); click()                            # intro animation
    time.sleep(25); click()                            # title
    time.sleep(20)                                     # menu: quick start
    path([(520, 390), (600, 420), (620, 430), (600, 415), (566, 400)]); click()
    time.sleep(40)                                     # "ready to play": ok
    path([(560, 385), (556, 378)])

    # 3. chip RAM: the quickstart party's name at ctrl0 +0x7C, checked against the program
    main = open(os.path.join(ROOT, 'assets/extract/amiga-prog-4c42ea3d/main.bin'), 'rb').read()
    mem = open(f'/proc/{uae.pid}/mem', 'rb', 0)
    base = None
    for line in open(f'/proc/{uae.pid}/maps'):
        lo, hi = (int(x, 16) for x in line.split()[0].split('-'))
        if 'rw' not in line.split()[1] or hi - lo > 64 << 20:
            continue
        try:
            mem.seek(lo); buf = mem.read(hi - lo)
        except OSError:
            continue
        i = buf.find(b'MAGICIAN')
        while i >= 0 and base is None:
            b = lo + i - 0x356BC
            if buf[b - lo + 0x11000:b - lo + 0x11040] == main[0x10000:0x10040]:
                base = b
            i = buf.find(b'MAGICIAN', i + 1)
        if base:
            break
    if base is None:
        sys.exit('chip RAM not found (did the game reach "ready to play"?)')

    def rd(addr, n):
        mem.seek(base + addr); return mem.read(n)

    def objects():
        n = struct.unpack('>H', rd(0x33006, 2))[0] + 1
        t = rd(0x44E20, 0x30 * n)
        return [t[0x30 * i:0x30 * i + 0x30] for i in range(n)]

    ids = {struct.unpack('>H', r[0x26:0x28])[0] for r in testmap.CASES[a.case]}
    click()                                            # enter the game
    t0 = time.time()
    shot('start.png')
    last = None
    while time.time() - t0 < a.seconds:
        line = []
        for r in objects():
            i = struct.unpack('>H', r[0x26:0x28])[0]
            if i in ids:
                typ = struct.unpack('>h', r[0:2])[0]
                x, y = struct.unpack('>HH', r[2:6])
                line.append(f'{i:04x} t{typ:>3} ({x / 256:6.2f},{y / 256:6.2f}) hp{struct.unpack(">H", r[0x20:0x22])[0]:>4} st{r[0x29]} sc{r[0x1c]}')
        s = ' | '.join(line)
        if s != last:
            print(f'{time.time() - t0:6.1f}s  {s}', flush=True)
            last = s
        time.sleep(0.2)
    shot('end.png')
    print(f'work dir: {work}')
finally:
    if not a.keep:
        uae.send_signal(signal.SIGTERM); xvfb.send_signal(signal.SIGTERM)
