"""R2-logic helper: drive DOS Shadowlands (reference/shadowlands/dos) in DOSBox 0.74 under Xvfb.

    d = Dos.launch(work, slot, files={'GRA/SPRITES.PAK': bytes, ...})   # copies the game, patches files
    d.shot('x.png'); d.click_at(x, y); d.key('Return'); d.ram() -> bytes of guest memory (1 MiB+)
    d.stop()

Guest memory is read through /proc/PID/mem: the largest anonymous rw mapping that contains the
MAIN.EXE code bytes is DOSBox's MemBase (linear address 0 = MemBase). Screenshots are taken from
the Xvfb frame buffer (the whole 1024x768 screen; DOSBox windowed at 640x400 output)."""
import os, sys, time, json, struct, shutil, subprocess, signal

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DOS = os.path.join(ROOT, 'reference/shadowlands/dos')


class Dos:
    def __init__(self, work, st):
        self.work, self.st = work, st
        self._dpy = None
        self.base = None

    @classmethod
    def launch(cls, work, slot, files=None, cycles='3000', exe='SHADOW.EXE'):
        work = os.path.abspath(work)
        os.makedirs(os.path.join(work, 'fb'), exist_ok=True)
        game = os.path.join(work, 'c', 'SL')
        if os.path.exists(game):
            shutil.rmtree(game)
        shutil.copytree(DOS, game)
        for name, data in (files or {}).items():
            open(os.path.join(game, name), 'wb').write(data)
        conf = os.path.join(work, 'dosbox.conf')
        open(conf, 'w').write(f"""[sdl]
fullscreen=false
output=surface
windowresolution=original
autolock=false
[dosbox]
machine=svga_s3
memsize=16
[render]
frameskip=0
aspect=false
scaler=normal3x
[cpu]
core=normal
cycles={cycles}
[mixer]
nosound=true
[sblaster]
sbtype=none
[speaker]
pcspeaker=false
[midi]
mpu401=none
[autoexec]
mount c {os.path.join(work, 'c')}
c:
cd SL
{exe}
""")
        display = f':{100 + slot}'
        lock = f'/tmp/.X{100 + slot}-lock'
        if os.path.exists(lock):
            raise RuntimeError(f'display {display} in use')
        xvfb = subprocess.Popen(['Xvfb', display, '-screen', '0', '1024x768x24', '-fbdir',
                                 os.path.join(work, 'fb'), '-nolisten', 'tcp'],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        time.sleep(1.5)
        env = dict(os.environ, DISPLAY=display, SDL_AUDIODRIVER='dummy')
        box = subprocess.Popen(['dosbox', '-conf', conf, '-noconsole'], cwd=work, env=env,
                               stdout=open(os.path.join(work, 'dosbox.out'), 'w'), stderr=subprocess.STDOUT,
                               start_new_session=True)
        st = dict(display=display, slot=slot, xvfb=xvfb.pid, box=box.pid)
        json.dump(st, open(os.path.join(work, 'state.json'), 'w'))
        return cls(work, st)

    def stop(self):
        for sig in (signal.SIGTERM, signal.SIGKILL):
            for k in ('box', 'xvfb'):
                try:
                    os.killpg(self.st[k], sig)
                except (ProcessLookupError, PermissionError):
                    pass
            time.sleep(1)
        lock = f'/tmp/.X{100 + self.st["slot"]}-lock'
        if os.path.exists(lock) and not os.path.exists(f'/proc/{self.st["xvfb"]}'):
            try:
                os.remove(lock)
            except OSError:
                pass

    # ---- X ----
    @property
    def dpy(self):
        if self._dpy is None:
            from Xlib import display
            self._dpy = display.Display(self.st['display'])
        return self._dpy

    def shot(self, out=None):
        from PIL import Image
        d = open(os.path.join(self.work, 'fb', 'Xvfb_screen0'), 'rb').read()
        hs = struct.unpack('>I', d[:4])[0]
        f = struct.unpack('>25I', d[:100])
        w, h, bpl, nc = f[4], f[5], f[12], f[19]
        off = hs + nc * 12
        im = Image.frombuffer('RGBX', (w, h), d[off:off + bpl * h], 'raw', 'BGRX', bpl, 1).convert('RGB')
        w = self.window()
        if w:
            im = im.crop((w[0], w[1], w[0] + w[2], w[1] + w[3]))
        if out:
            im.save(out if os.path.isabs(out) else os.path.join(self.work, out))
        return im

    def window(self):
        root = self.dpy.screen().root
        best = None
        def walk(w, ox, oy, depth=0):
            nonlocal best
            for c in w.query_tree().children:
                g = c.get_geometry()
                if g.width >= 320 and g.width < 1024 and best is None and c.get_attributes().map_state:
                    best = (ox + g.x, oy + g.y, g.width, g.height)
                if depth < 3:
                    walk(c, ox + g.x, oy + g.y, depth + 1)
        walk(root, 0, 0)
        return best

    def focus(self):
        from Xlib import X
        root = self.dpy.screen().root
        for c in root.query_tree().children:
            if c.get_attributes().map_state:
                c.set_input_focus(X.RevertToParent, X.CurrentTime)
        self.dpy.sync()

    def move(self, x, y):
        from Xlib import X
        from Xlib.ext import xtest
        xtest.fake_input(self.dpy, X.MotionNotify, x=int(x), y=int(y)); self.dpy.sync()

    def click_at(self, x, y, b=1, hold=0.1):
        """x, y in window pixels"""
        from Xlib import X
        from Xlib.ext import xtest
        wx, wy, _, _ = self.window()
        self.move(wx + x, wy + y); time.sleep(0.15)
        xtest.fake_input(self.dpy, X.ButtonPress, b); self.dpy.sync(); time.sleep(hold)
        xtest.fake_input(self.dpy, X.ButtonRelease, b); self.dpy.sync()

    def key(self, name, hold=0.1):
        from Xlib import X, XK
        from Xlib.ext import xtest
        self.focus()
        c = self.dpy.keysym_to_keycode(XK.string_to_keysym(name))
        xtest.fake_input(self.dpy, X.KeyPress, c); self.dpy.sync(); time.sleep(hold)
        xtest.fake_input(self.dpy, X.KeyRelease, c); self.dpy.sync()

    # ---- memory ----
    def maps(self):
        out = []
        for line in open(f'/proc/{self.pid()}/maps'):
            p = line.split()
            a, b = (int(x, 16) for x in p[0].split('-'))
            if p[1].startswith('rw') and len(p) < 6:
                out.append((a, b))
        return out

    def pid(self):
        # dosbox is the session leader of its own group
        return self.st['box']

    def find_base(self, sig):
        """MemBase: the anonymous mapping where `sig` (bytes known to sit at linear address
        `sig_lin`) occurs; returns host address of linear 0 candidates."""
        f = open(f'/proc/{self.pid()}/mem', 'rb', 0)
        hits = []
        for a, b in self.maps():
            if b - a < 0x100000:
                continue
            try:
                f.seek(a); d = f.read(b - a)
            except OSError:
                continue
            i = d.find(sig)
            while i >= 0:
                hits.append((a, i))
                i = d.find(sig, i + 1)
        return hits

    def read(self, host, n):
        f = open(f'/proc/{self.pid()}/mem', 'rb', 0)
        f.seek(host)
        return f.read(n)


def attach(work):
    work = os.path.abspath(work)
    return Dos(work, json.load(open(os.path.join(work, 'state.json'))))


def _mouse_to(self, x, y, f=None, settle=0.25):
    """put the game cursor at (x, y) in 320x200 game pixels: DOSBox sees relative motion only, so
    home it at (0, 0) with a full-window sweep up-left, then move by (x, y) / f host pixels."""
    fx, fy = f or (0.5, 1.0)          # game pixels per host pixel of motion (measured)
    wx, wy, w, h = self.window()
    for _ in range(2):
        self.move(wx + w - 2, wy + h - 2); time.sleep(settle)
        self.move(wx + 1, wy + 1); time.sleep(settle)
    self.move(wx + 1 + x / fx, wy + 1 + y / fy); time.sleep(settle)


def _click_game(self, x, y, b=1, hold=0.12):
    from Xlib import X
    from Xlib.ext import xtest
    self.mouse_to(x, y)
    xtest.fake_input(self.dpy, X.ButtonPress, b); self.dpy.sync(); time.sleep(hold)
    xtest.fake_input(self.dpy, X.ButtonRelease, b); self.dpy.sync()


Dos.mouse_to = _mouse_to
Dos.click_game = _click_game
