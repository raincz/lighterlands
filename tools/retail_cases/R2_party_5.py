"""R2_party_5 (party.md open list, "Dead leader (DOS)"): in DOS MAIN.EXE, does control pass to
another member when the leader dies? The static read found no writer of the leader number
DS:4818 on the death path (`$5E88` -> `$5FE4`); the bones code `0x6B92-0x6C0D` mirrors the
Amiga's party_make_bones.

DOSBox 0.74 (the R2-logic harness tools/retail_cases/_r2_logic.py: Dos.launch, guest RAM via
/proc/PID/mem), cycles 3000. 'V' for VGA, clicks through the intro, then "2) quick start" is
clicked with a slow relative mouse glide (DOSBox's mouse is relative: about 2.25 host px per game
px in x, 1.0 in y, from the top-left corner). DS is found by scanning paragraphs for
[4818] = 0, [481A] = $61BA and four type-0 records at DS:61BA. Then member 0's HP (DS:61BA+$20) is
poked to 0, and DS:4818 / 481A, the dead mask DS:4817, the away mask DS:4800, the inventory
member DS:CE20 and each record's type, HP, script (+1C) and +14/+15 are logged on every change for
25 s; then the floor is clicked and the positions are watched for 6 s. Control: before the poke, a
floor click with the leader alive (the leader should walk).

    .venv/bin/python tools/retail_cases/R2_party_5.py --slot 11 --work DIR
"""
import importlib.util, os, sys, time, json, struct, argparse
from PIL import ImageChops
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('rl', os.path.join(HERE, '_r2_logic.py'))
rl = importlib.util.module_from_spec(_s); _s.loader.exec_module(rl)

CODE = bytes.fromhex('c70618480000c7061a48ba61')     # MAIN.EXE image 0x8D10: leader init
KX, KY = 2.25, 1.0


class Mouse:
    def __init__(self, d):
        self.d = d
        self.wx, self.wy, self.ww, self.wh = d.window()

    def glide(self, x0, y0, x1, y1, step=3):
        n = max(abs(x1 - x0), abs(y1 - y0)) // step + 1
        for k in range(n + 1):
            self.d.move(self.wx + x0 + (x1 - x0) * k // n, self.wy + y0 + (y1 - y0) * k // n)
            time.sleep(0.012)

    def goto(self, gx, gy):
        self.glide(self.ww - 10, self.wh - 10, 2, 2, 40); time.sleep(0.2)
        self.glide(2, 2, 2 + int(KX * gx), 2 + int(KY * gy)); time.sleep(0.3)

    def click(self, b=1):
        from Xlib import X
        from Xlib.ext import xtest
        xtest.fake_input(self.d.dpy, X.ButtonPress, b); self.d.dpy.sync(); time.sleep(0.12)
        xtest.fake_input(self.d.dpy, X.ButtonRelease, b); self.d.dpy.sync()


def find_ds(d):
    a, i = d.find_base(CODE)[0]
    f = open(f'/proc/{d.pid()}/mem', 'rb', 0); f.seek(a); m = f.read(0x110000)
    for B in range(0, 0x100000 - 0x10000, 16):
        if struct.unpack('<H', m[B + 0x481A:B + 0x481C])[0] == 0x61BA and m[B + 0x4818:B + 0x481A] == b'\0\0':
            ty = [struct.unpack('<h', m[B + 0x61BA + 0x30 * k:B + 0x61BA + 0x30 * k + 2])[0] for k in range(4)]
            if ty == [0, 0, 0, 0]:
                return a + B, i - 0x8D10, B
    return None


def find_ds_safe(d):
    """True once the party records hold a position (in the game)"""
    try:
        host, _, _ = find_ds(d)
        return struct.unpack('<H', d.read(host + 0x61BA + 2, 2))[0] != 0
    except Exception:
        return False


def run(d, log):
    res = {}
    time.sleep(6); d.key('v'); time.sleep(25)
    for _ in range(4):
        d.click_at(100, 100); time.sleep(3)
    d.shot('menu.png')
    mo = Mouse(d)
    mo.goto(151, 120); time.sleep(1)
    for _ in range(5):                      # a click is sometimes not taken: retry until the menu goes
        ref = d.shot(); mo.click(); time.sleep(3)
        if ImageChops.difference(ref, d.shot()).getbbox() and not find_ds_safe(d):
            pass
        if find_ds_safe(d):
            break
    time.sleep(12)
    d.shot('ingame.png')
    host, img_lin, ds_lin = find_ds(d)
    res['image_linear'], res['ds_linear'] = hex(img_lin), hex(ds_lin)
    rd = lambda off, n: d.read(host + off, n)

    def w16(off, v):
        f = open(f'/proc/{d.pid()}/mem', 'r+b', 0); f.seek(host + off); f.write(struct.pack('<H', v)); f.close()

    def state():
        rec = [rd(0x61BA + 0x30 * k, 0x30) for k in range(4)]
        return dict(leader=struct.unpack('<H', rd(0x4818, 2))[0], ptr=hex(struct.unpack('<H', rd(0x481A, 2))[0]),
                    dead=hex(rd(0x4817, 1)[0]), away=hex(rd(0x4800, 1)[0]),
                    inv=hex(struct.unpack('<H', rd(0xCE20, 2))[0]),
                    m=[(struct.unpack('<h', r[0:2])[0], struct.unpack('<H', r[0x20:0x22])[0], r[0x1C],
                        hex(r[0x14]), hex(r[0x15]), struct.unpack('<HH', r[2:6])) for r in rec])
    res['before'] = state(); log('before', res['before'])
    # control: a floor click with the leader alive
    mo.goto(110, 70); mo.click(); time.sleep(4)
    res['control_after_floor_click'] = state(); log('control', res['control_after_floor_click'])
    time.sleep(2)
    w16(0x61BA + 0x20, 0)
    t0, last, ev = time.time(), None, []
    while time.time() - t0 < 25:
        s = state(); k = json.dumps(s)
        if k != last:
            ev.append((round(time.time() - t0, 2), s)); log(ev[-1]); last = k
        time.sleep(0.01)
    res['after_death'] = ev
    d.shot('dead.png')
    mo.goto(200, 60)
    before = state(); mo.click()
    t0, ev = time.time(), []
    while time.time() - t0 < 6:
        s = state()
        if json.dumps(s) != json.dumps(before):
            ev.append((round(time.time() - t0, 2), s)); before = s
        time.sleep(0.02)
    res['after_floor_click'] = ev
    res['final'] = state(); log('final', res['final'])
    d.shot('clicked.png')
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    d = rl.Dos.launch(a.work, a.slot)
    res = None
    try:
        res = run(d, log)
    except Exception:
        import traceback; log(traceback.format_exc()); res = {'error': traceback.format_exc().splitlines()[-1]}
    finally:
        d.stop()
    log('RESULT ' + json.dumps(res, default=str))
