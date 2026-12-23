#!/usr/bin/env python3
"""Drive retail Amiga Shadowlands (SKR) in FS-UAE, headless, for docs/retail-checks.md.

An instance lives in a work directory (state.json) and survives between calls, so it can be used
from a case script (library) or step by step from the shell (CLI):

    amiga_emu.py launch WORK [--slot N] [--case tools/retail_cases/X.py] [--no-warp]
    amiga_emu.py boot WORK                 # click through to the game (quick start)
    amiga_emu.py shot WORK out.png         # screenshot (Amiga screen area)
    amiga_emu.py peek WORK ADDR [N]        # hex dump of Amiga memory
    amiga_emu.py poke WORK ADDR HEXBYTES
    amiga_emu.py dbg WORK "f 1fa52" ...    # UAE debugger commands (emulation pauses; 'g' resumes)
    amiga_emu.py objs WORK                 # object table summary
    amiga_emu.py stop WORK

Addresses are Amiga addresses (the SKR program is loaded at $1000, so the symbols in
docs/symbols/shadowlands-amiga-skr.sym are absolute). Memory is read and written through
/proc/PID/mem while the emulator runs. Each slot uses its own X display (:100+slot); pick distinct
slots for parallel runs.
Needs: fs-uae 3.1, Xvfb, the project .venv (python-xlib, Pillow).
"""
import os, sys, time, json, struct, subprocess, signal, argparse, re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import testmap  # noqa: E402

# the Shadowlands SKR disks (reference/ keeps every dump; the emulator runs the SKR pair)
AMIGA = os.path.join(ROOT, 'reference/shadowlands/amiga')
SKR1 = os.path.join(AMIGA, 'Shadowlands (1992)(Domark)[cr SKR](Disk 1 of 2).adf')
SKR2 = os.path.join(AMIGA, 'Shadowlands (1992)(Domark)[cr SKR](Disk 2 of 2).adf')
MAIN_BIN = os.path.join(ROOT, 'assets/extract/amiga-prog-4c42ea3d/main.bin')
ROMDIR = os.path.join(ROOT, 'reference/rom')

# well-known addresses (Amiga SKR)
OBJ_TABLE = 0x44E20          # 48-byte records; 0-3 = party
OBJ_COUNT = 0x33006          # word: highest index in use
CTRL = 0x35640               # persistent ctrl blocks (templates); working ctrl via record +0x16
TICKS = 0x358CA              # game tick counter (incremented by every game tick)
CUR_LEVEL = 0x358DA
LEADER = 0x358DE
UI = 0xDCFA                  # +2 mouse x, +4 mouse y, +$112 cursor mode, +$119/$11A buttons
CMDQ = 0x33960               # command queue, 6 x 16 bytes
MAP_FLAGS = 0x34B4C          # long: map flags plane (light bits 0-1, visible bit 7)
VIEW_ORIGIN = 0x18446        # long: pointer into the map flags at the view origin
LIGHT_DIRTY = 0x33070        # word: light recompute request
GATES = 0x33000              # long: current level's gate list


class Emu:
    def __init__(self, work):
        self.work = os.path.abspath(work)
        self.st = json.load(open(os.path.join(self.work, 'state.json')))
        self.display = self.st['display']
        self._dpy = None
        self._mem = None
        self.base = self.st.get('base')

    # ---------- lifecycle ----------
    @classmethod
    def launch(cls, work, slot=0, files=None, warp=True, disk2=None, disk1=None, main_bin=None,
               swap=(), save_disk=False, extra_cfg=''):
        """Start Xvfb + FS-UAE with disk 2 patched with `files` ({name: bytes}).
        The emulator always boots in warp; `warp` is the speed boot() leaves it at.
        disk1/disk2: other images (bytes for disk2, path for disk1); main_bin: the program image used
        to find memory (Shadoworlds etc.); swap: extra floppy paths for the swap list.
        save_disk: a blank writable save disk (WORK/save.adf) in the swap list, with a writable copy
        of disk 1; host F6 puts the save disk in DF0, F7 puts disk 1 back (the game's save/load asks
        for it). extra_cfg: lines appended to the FS-UAE config (e.g. 'chip_memory = 512')."""
        work = os.path.abspath(work)
        old = os.path.join(work, 'state.json')
        if os.path.exists(old):
            pid = json.load(open(old)).get('uae')
            if pid and os.path.exists(f'/proc/{pid}'):
                raise RuntimeError(f'{work} belongs to a running emulator (pid {pid}); stop it or use another dir')
        os.makedirs(os.path.join(work, 'fb'), exist_ok=True)
        os.makedirs(os.path.join(work, 'base'), exist_ok=True)
        d2 = disk2 or open(SKR2, 'rb').read()
        if files:
            d2 = testmap.patch_disk(d2, files)
        open(os.path.join(work, 'disk2.adf'), 'wb').write(d2)
        d1 = disk1 or SKR1
        swap = list(swap)
        media = 'writable_floppy_images = 0\n'
        if save_disk:
            save = os.path.join(work, 'save.adf')
            open(save, 'wb').write(bytes(901120))
            own = os.path.join(work, 'disk1.adf')
            open(own, 'wb').write(open(d1, 'rb').read())
            d1 = own
            swap = [d1, save] + swap
            media = ('writable_floppy_images = 1\n'
                     'keyboard_key_f6 = action_drive_0_insert_floppy_1\n'
                     'keyboard_key_f7 = action_drive_0_insert_floppy_0\n')
        rom = os.path.join(ROMDIR, sorted(f for f in os.listdir(ROMDIR) if f.lower().endswith('.rom'))[0])
        display = f':{100 + slot}'
        cfg = os.path.join(work, 'sl.fs-uae')
        open(cfg, 'w').write(f"""[fs-uae]
amiga_model = A500
kickstart_file = {rom}
floppy_drive_0 = {d1}
floppy_drive_1 = {os.path.join(work, 'disk2.adf')}
base_dir = {os.path.join(work, 'base')}
fullscreen = 0
window_width = 768
window_height = 576
automatic_input_grab = 0
initial_input_grab = 0
floppy_drive_speed = 0
warp_mode = 1
console_debugger = 1
""" + media + ''.join(f'floppy_image_{i} = {p}\n' for i, p in enumerate(swap)) + extra_cfg)
        lock = f'/tmp/.X{100 + slot}-lock'
        if os.path.exists(lock):
            raise RuntimeError(f'display {display} in use (slot {slot}); stop it or pick another slot')
        xvfb = subprocess.Popen(['Xvfb', display, '-screen', '0', '1024x768x24', '-fbdir',
                                 os.path.join(work, 'fb'), '-nolisten', 'tcp'],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        time.sleep(1.5)
        fifo = os.path.join(work, 'dbg.in')
        if not os.path.exists(fifo):
            os.mkfifo(fifo)
        # holder keeps the fifo open for writing, so the debugger never sees EOF
        holder = subprocess.Popen(['sh', '-c', f'exec sleep 1000000 > "{fifo}"'], start_new_session=True)
        env = dict(os.environ, DISPLAY=display, SDL_AUDIODRIVER='dummy')
        uae = subprocess.Popen(f'exec fs-uae "{cfg}" < "{fifo}" > "{work}/uae.out" 2>&1', shell=True,
                               cwd=work, env=env, start_new_session=True)
        st = dict(display=display, slot=slot, xvfb=xvfb.pid, uae=uae.pid, holder=holder.pid,
                  warp=True, warp_after_boot=warp, t_launch=time.time(),
                  main_bin=main_bin or MAIN_BIN)
        json.dump(st, open(os.path.join(work, 'state.json'), 'w'))
        return cls(work)

    def save(self):
        self.st['base'] = self.base
        json.dump(self.st, open(os.path.join(self.work, 'state.json'), 'w'))

    def alive(self):
        return os.path.exists(f'/proc/{self.st["uae"]}')

    def stop(self):
        """terminate the emulator, the fifo holder and Xvfb (SIGKILL if SIGTERM doesn't do it)"""
        for sig in (signal.SIGTERM, signal.SIGKILL):
            for k in ('uae', 'holder', 'xvfb'):
                try:
                    os.killpg(self.st[k], sig)
                except (ProcessLookupError, PermissionError):
                    pass
            t0 = time.time()
            while time.time() - t0 < 3 and any(os.path.exists(f'/proc/{self.st[k]}') for k in ('uae', 'xvfb')):
                time.sleep(0.1)
            if not any(os.path.exists(f'/proc/{self.st[k]}') for k in ('uae', 'xvfb')):
                break
        lock = f'/tmp/.X{100 + self.st["slot"]}-lock'
        if os.path.exists(lock) and not os.path.exists(f'/proc/{self.st["xvfb"]}'):
            try:
                os.remove(lock)
            except OSError:
                pass

    # ---------- X input ----------
    @property
    def dpy(self):
        if self._dpy is None:
            from Xlib import display
            self._dpy = display.Display(self.display)
        return self._dpy

    def _motion(self, x, y):
        from Xlib import X
        from Xlib.ext import xtest
        xtest.fake_input(self.dpy, X.MotionNotify, x=int(x), y=int(y)); self.dpy.sync()
        self.st['px'], self.st['py'] = int(x), int(y)

    def host_pointer(self):
        p = self.dpy.screen().root.query_pointer()
        return p.root_x, p.root_y

    def button(self, b=1, down=None, hold=0.08):
        from Xlib import X
        from Xlib.ext import xtest
        if down is None:
            xtest.fake_input(self.dpy, X.ButtonPress, b); self.dpy.sync(); time.sleep(hold)
            xtest.fake_input(self.dpy, X.ButtonRelease, b); self.dpy.sync()
        else:
            xtest.fake_input(self.dpy, X.ButtonPress if down else X.ButtonRelease, b); self.dpy.sync()

    def click(self, b=1, hold=0.08):
        self.button(b, hold=hold)

    def key(self, combo, hold=0.1):
        """combo like 'F12+w', 'F1', 'h', 'Escape', 'Help' (X keysym names)"""
        from Xlib import X, XK
        from Xlib.ext import xtest
        alias = {'Help': 'End'}                 # FS-UAE maps the Amiga Help key to host End
        codes = [self.dpy.keysym_to_keycode(XK.string_to_keysym(alias.get(k, k))) for k in combo.split('+')]
        for c in codes:
            xtest.fake_input(self.dpy, X.KeyPress, c); self.dpy.sync(); time.sleep(0.05)
        time.sleep(hold)
        for c in reversed(codes):
            xtest.fake_input(self.dpy, X.KeyRelease, c); self.dpy.sync(); time.sleep(0.05)

    def path(self, steps, pause=0.3):
        """host-pointer positions (the emulator sees relative motion, about 2.2x)"""
        for x, y in steps:
            self._motion(x, y); time.sleep(pause)

    def set_warp(self, on):
        if bool(self.st.get('warp')) != bool(on):
            self.key('F12+w')
            self.st['warp'] = bool(on)
            self.save()

    # ---------- screen ----------
    def shot(self, out=None, full=False):
        """Screenshot as a PIL image (cropped to the emulator window unless full); saved if out."""
        from PIL import Image
        d = open(os.path.join(self.work, 'fb', 'Xvfb_screen0'), 'rb').read()
        hs = struct.unpack('>I', d[:4])[0]
        f = struct.unpack('>25I', d[:100])
        w, h, bpl, nc = f[4], f[5], f[12], f[19]
        off = hs + nc * 12
        im = Image.frombuffer('RGBX', (w, h), d[off:off + bpl * h], 'raw', 'BGRX', bpl, 1).convert('RGB')
        if not full:
            im = im.crop(self.window_box())
        if out:
            im.save(out if os.path.isabs(out) else os.path.join(self.work, out))
        return im

    def window_box(self):
        """the FS-UAE window on the X screen: 768x576, centred on the 1024x768 Xvfb screen"""
        if 'win' not in self.st:
            root = self.dpy.screen().root
            box = None
            def walk(w, ox, oy, depth=0):
                nonlocal box
                for c in w.query_tree().children:
                    g = c.get_geometry()
                    if (g.width, g.height) == (768, 576) and box is None:
                        box = (ox + g.x, oy + g.y)
                    if depth < 3:
                        walk(c, ox + g.x, oy + g.y, depth + 1)
            walk(root, 0, 0)
            if box is None:
                return (128, 96, 896, 672)          # not mapped yet: don't cache
            self.st['win'] = [box[0], box[1], box[0] + 768, box[1] + 576]
            self.save()
        return tuple(self.st['win'])

    # ---------- memory ----------
    def mem(self):
        if self._mem is None:
            self._mem = open(f'/proc/{self.st["uae"]}/mem', 'r+b', 0)
        return self._mem

    def find_base(self, timeout=0):
        """Locate Amiga address 0 in the emulator process: the SKR program image at $1000."""
        main = open(self.st.get('main_bin') or MAIN_BIN, 'rb').read()
        sig = main[0x10000:0x10040]
        t0 = time.time()
        while True:
            mem = self.mem()
            for line in open(f'/proc/{self.st["uae"]}/maps'):
                parts = line.split()
                lo, hi = (int(x, 16) for x in parts[0].split('-'))
                if 'rw' not in parts[1] or hi - lo > 64 << 20 or hi - lo < 0x80000:
                    continue
                try:
                    mem.seek(lo); buf = mem.read(hi - lo)
                except OSError:
                    continue
                i = buf.find(sig)
                while i >= 0:
                    b = lo + i - 0x11000
                    if b >= lo and buf[b - lo + 0x1000:b - lo + 0x1040] == main[:0x40]:
                        self.base = b; self.save()
                        return b
                    i = buf.find(sig, i + 1)
            if time.time() - t0 > timeout:
                return None
            time.sleep(1)

    SLOW_OFFSET = 0x100010       # host offset of slow RAM ($C00000) from chip RAM in FS-UAE 3.1
                                 # (checked against debugger dumps in the session-6 Shadoworlds runs)

    def host(self, addr):
        """host address of Amiga address addr: chip RAM, or slow RAM at $C00000-$C7FFFF"""
        if self.base is None and self.find_base() is None:
            raise RuntimeError('program not in memory yet')
        if 0xC00000 <= addr < 0xD80000:
            return self.base + self.SLOW_OFFSET + (addr - 0xC00000)
        return self.base + addr

    def rd(self, addr, n):
        m = self.mem(); m.seek(self.host(addr)); return m.read(n)

    def wr(self, addr, data):
        m = self.mem(); m.seek(self.host(addr)); m.write(bytes(data))

    def r8(self, a): return self.rd(a, 1)[0]
    def r16(self, a): return struct.unpack('>H', self.rd(a, 2))[0]
    def s16(self, a): return struct.unpack('>h', self.rd(a, 2))[0]
    def r32(self, a): return struct.unpack('>I', self.rd(a, 4))[0]
    def w8(self, a, v): self.wr(a, bytes([v & 0xFF]))
    def w16(self, a, v): self.wr(a, struct.pack('>H', v & 0xFFFF))
    def w32(self, a, v): self.wr(a, struct.pack('>I', v & 0xFFFFFFFF))

    # ---------- game state ----------
    def ticks(self):
        return self.r32(TICKS)

    def nobj(self):
        return self.r16(OBJ_COUNT) + 1

    def obj(self, i):
        return self.rd(OBJ_TABLE + 0x30 * i, 0x30)

    def obj_addr(self, i):
        return OBJ_TABLE + 0x30 * i

    def find_obj(self, id_):
        """index of the object with global id +0x26 (or None)"""
        n = self.nobj()
        t = self.rd(OBJ_TABLE, 0x30 * n)
        for i in range(n):
            if struct.unpack('>H', t[0x30 * i + 0x26:0x30 * i + 0x28])[0] == id_:
                return i
        return None

    def ctrl(self, member):
        """working ctrl-block address of a party member (record +0x16)"""
        return self.r32(self.obj_addr(member) + 0x16)

    def objs(self):
        n = self.nobj()
        out = []
        for i in range(n):
            r = self.obj(i)
            t = struct.unpack('>h', r[:2])[0]
            if t == -1:
                continue
            name = 'tplayer' if i < 4 else testmap.TYPE_NAMES[~t if t < 0 else t] if -62 <= t <= 61 else str(t)
            x, y = struct.unpack('>HH', r[2:6])
            out.append(f'{i:3} {name:9}{"*" if t < 0 else " "} id {struct.unpack(">H", r[0x26:0x28])[0]:5} '
                       f'({x / 256:6.2f},{y / 256:6.2f}) lv{r[0x1b]} hp{struct.unpack(">H", r[0x20:0x22])[0]} '
                       f'{r.hex()}')
        return out

    def wait_ticks(self, n, timeout=600, stall=15):
        """wait until the game tick counter has advanced by n. Raises TimeoutError after `timeout`
        s, or after `stall` s without any tick (game over, a modal box, the debugger, a crash)."""
        t0, s = time.time(), self.ticks()
        last, t_last = s, t0
        while True:
            t = self.ticks()
            if t - s >= n:
                return t
            now = time.time()
            if t != last:
                last, t_last = t, now
            elif now - t_last > stall:
                raise TimeoutError(f'game ticks stalled at {t} for {stall}s (game over, a modal box, '
                                   f'the debugger or a crash; ticks == 0 after a Guru)')
            if now - t0 > timeout:
                raise TimeoutError(f'{n} ticks did not pass in {timeout}s')
            time.sleep(0.002)

    def wait_until(self, pred, timeout=120, poll=0.05):
        t0 = time.time()
        while time.time() - t0 < timeout:
            v = pred()
            if v:
                return v
            time.sleep(poll)
        return None

    def command(self, cmd, member=None, x=0, y=0, target=None, extra=0):
        """Queue a party command (party.md "Commands"): word cmd, word member, word x, word y,
        long target record (+8), word extra (+C). Right for 0 walk (x/y = map point, 1/256 cell),
        1 take / 3 operate / 4 use-on / 6 attack (x/y = approach point, target, extra = wall side;
        use take()/operate()/use_on()/attack()) and 7 examine. NOT for 2 put, 5 throw (x/y relative)
        or 8 cast (two longs): use put(), throw(), cast(). The game drops a busy member's command
        (see issue())."""
        member = self.r16(LEADER) if member is None else member
        tgt = 0xFFFFFFFF if target is None else OBJ_TABLE + 0x30 * target
        return self.enqueue(cmd, struct.pack('>HHHIH', member, x & 0xFFFF, y & 0xFFFF, tgt,
                                             extra & 0xFFFF))

    def enqueue(self, cmd, body):
        """write a raw command (body = the 14 bytes after the command word) into a free queue entry"""
        body = bytes(body).ljust(14, b'\0')[:14]
        t0 = time.time()
        while True:
            for k in range(6):
                a = CMDQ + 16 * k
                if self.s16(a) < 0:
                    self.wr(a + 2, body)
                    self.w16(a, cmd)
                    return k
            if time.time() - t0 > 3:                # the game drains one entry per tick
                raise RuntimeError('command queue full')
            time.sleep(0.01)

    # ---------- game actions (built as the UI builds them; verified in the retail-check runs) ----------
    def pos(self, i):
        """position in cells (floats)"""
        x, y = struct.unpack('>HH', self.rd(self.obj_addr(i) + 2, 4))
        return x / 256, y / 256

    def approach(self, idx, wall=None):
        """x, y, extra of a take/operate/use-on/attack command for object idx (ui_mode_take $B09A,
        $AE6E): a floor object -> its position, extra 0; a wall-mounted object (record +0x15 bit 3
        or module +0x24 bit 3) -> $60 in front of the face ($C0 if module +0x36 bit 1), extra 2 for
        a north face (y low byte 0), 1 for a west face."""
        a = self.obj_addr(idx)
        x, y = self.r16(a + 2), self.r16(a + 4)
        mod = self.r32(a + 0x0C)
        if wall is None:
            wall = bool(self.r8(a + 0x15) & 8) or bool(self.r8(mod + 0x24) & 8)
        if not wall:
            return x, y, 0
        d = 0xC0 if self.r8(mod + 0x36) & 2 else 0x60
        if y & 0xFF == 0:
            return x, y + d, 2
        return x - d, y, 1

    def take(self, member, idx, wall=None):
        """command 1 (or 3 if the module says operate: module +0x36 bit 2), as the take cursor"""
        x, y, ex = self.approach(idx, wall)
        cmd = 3 if self.r8(self.r32(self.obj_addr(idx) + 0x0C) + 0x36) & 4 else 1
        return self.command(cmd, member, x, y, idx, ex)

    def operate(self, member, idx, wall=None):
        x, y, ex = self.approach(idx, wall)
        return self.command(3, member, x, y, idx, ex)

    def use_on(self, member, idx, wall=None):
        """command 4: use the hand item on idx (lock, slot, altar, fountain)"""
        x, y, ex = self.approach(idx, wall)
        return self.command(4, member, x, y, idx, ex)

    def attack(self, member, idx):
        x, y = struct.unpack('>HH', self.rd(self.obj_addr(idx) + 2, 4))
        return self.command(6, member, x, y, idx)

    def walk(self, member, x, y):
        """command 0 to a map point in cells"""
        return self.command(0, member, int(round(x * 256)), int(round(y * 256)))

    def throw(self, member, tx, ty):
        """command 5: x/y are the DELTA from the thrower to the target point ($B5C8, $135BA)"""
        a = self.obj_addr(member)
        return self.command(5, member, int(round(tx * 256)) - self.r16(a + 2),
                            int(round(ty * 256)) - self.r16(a + 4))

    def put(self, member, x, y):
        """command 2 for a floor point ($B570): walk point, height flags 0, put point"""
        cx, cy = int(round(x * 256)), int(round(y * 256))
        return self.enqueue(2, struct.pack('>HHHHHH', member, cx, cy, 0, cx, cy))

    def cast(self, member, scroll_idx, x, y, target=None):
        """command 8 as ui_attack_or_cast ($AF54): +8 scroll record, +C target record (-1 none);
        x/y = map point in cells. The UI refuses spells above the caster's level; this doesn't."""
        tgt = 0xFFFFFFFF if target is None else self.obj_addr(target)
        return self.enqueue(8, struct.pack('>HHHII', member, int(round(x * 256)), int(round(y * 256)),
                                           self.obj_addr(scroll_idx), tgt))

    def idle(self, member):
        """cmd_process accepts a command only while the member's script (+0x1C) is < 2"""
        return self.r8(self.obj_addr(member) + 0x1C) < 2

    def issue(self, fn, member, *args, tries=15, m14=0x12, m15=0x7F, timeout=60):
        """Queue a command once the member is idle, and repeat until it is taken up (+0x14
        walking/take bits or +0x15 action bits newly set, the script changes, or the hand item
        changes, as for a throw): cmd_process silently drops commands for a busy member.
        Call as issue(lambda: e.walk(m, x, y), m) or issue(e.walk, m, x, y)."""
        if args:
            f0 = fn
            fn = lambda: f0(member, *args)
        a = self.obj_addr(member)
        for _ in range(tries):
            if not self.wait_until(lambda: self.idle(member), timeout=timeout, poll=0.005):
                return False
            b14, b15, scr = self.r8(a + 0x14) & m14, self.r8(a + 0x15) & m15, self.r16(a + 0x1C)
            hand = self.hand(member)
            fn()
            for _ in range(6):
                self.wait_ticks(1)
                if (self.r8(a + 0x14) & m14 & ~b14) or (self.r8(a + 0x15) & m15 & ~b15) \
                        or self.r16(a + 0x1C) != scr or self.hand(member) != hand:
                    return True
        return False

    def slots(self, member):
        """17 inventory slots (0 = hand, 16 = shield) as object indices or None (slot words are
        object-table byte offsets)"""
        return [None if v < 0 else v // 0x30 for v in struct.unpack('>17h', self.rd(self.ctrl(member) + 8, 34))]

    def hand(self, member):
        return self.slots(member)[0]

    def give(self, member, idx, slot=0):
        """setup poke: put object idx in a member's slot as party_pickup ($13B96) does (+0x14 bit 0
        carried, +0x16 holder offset, position = holder); a displaced item goes to the first free
        slot. Weight and light flags are not recomputed."""
        c, a = self.ctrl(member), self.obj_addr(idx)
        self.w8(a + 0x14, self.r8(a + 0x14) | 1)
        self.w16(a + 0x16, 0x30 * member)
        self.wr(a + 2, self.rd(self.obj_addr(member) + 2, 4))
        old = self.s16(c + 8 + 2 * slot)
        if old >= 0:
            for s in range(1, 16):
                if self.s16(c + 8 + 2 * s) < 0:
                    self.w16(c + 8 + 2 * s, old)
                    break
        self.w16(c + 8 + 2 * slot, 0x30 * idx)

    def show(self, ids, on=True):
        """make hidden objects (type ~t) appear, as a gate's show does (or hide them, on=False);
        ids are global ids (+0x26). Sets light_dirty."""
        for id_ in ids:
            a = self.obj_addr(self.find_obj(id_))
            t = self.s16(a)
            if (t < 0) == on:
                self.w16(a, ~t)
        self.w16(LIGHT_DIRTY, 1)

    def set_mode(self, m):
        """cursor mode (party.md: 2 walk, 3 take, 5 put/throw, 6 attack/use/cast, $A examine)"""
        self.w16(UI + 0x112, m)

    def map_cell(self, x, y):
        """map-flags byte of a cell: bits 0-1 light (0 dark, 1 dim, 2 bright), bits 2-3/6-7 walls"""
        return self.r8(self.r32(MAP_FLAGS) + y * 64 + x)

    def visible(self, x, y):
        """cell visibility for clicks: bit 7 of the map-slots plane (map flags + word $34B58),
        set by visibility_flood $C3A4 and tested by the click handlers ($AD80)"""
        return bool(self.r8(self.r32(MAP_FLAGS) + self.r16(0x34B58) + y * 64 + x) & 0x80)

    def light_at(self, x, y):
        return self.map_cell(x, y) & 3

    def screen_of(self, x, y):
        """game pointer position of floor point (x, y) in cells (inverse of pick_floor_point at
        floor height; view origin = *$18446 - *$34B4C)"""
        d = self.r32(VIEW_ORIGIN) - self.r32(MAP_FLAGS)
        u, v = x - d % 64, y - d // 64
        return int(round(16 * (u + v) - 16)), int(round(8 * (v - u)))

    def click_map(self, x, y, b=1):
        return self.click_at(*self.screen_of(x, y), b=b)

    def gate_mode(self, off):
        """runtime mode byte of the current level's gate at byte offset off ($33000 points at the list)"""
        return self.r8(self.r32(GATES) + off + 2)

    def dead_mask(self):
        return self.r8(0x358DD)

    # ---------- mouse in the game (closed loop on the game's own pointer) ----------
    def mouse(self):
        return self.s16(UI + 2), self.s16(UI + 4)

    def mouse_to(self, gx, gy, tol=0, tries=30):
        """Move the game pointer to (gx, gy) in the game's pointer coordinates (ui_block +2/+4).
        Host motion maps about 1:1 while the host pointer is inside the FS-UAE window."""
        x0, y0, x1, y1 = self.window_box()
        for _ in range(tries):
            mx, my = self.mouse()
            dx, dy = gx - mx, gy - my
            if abs(dx) <= tol and abs(dy) <= tol:
                return True
            px, py = self.host_pointer()
            nx = min(max(px + dx, x0 + 2), x1 - 3)
            ny = min(max(py + dy, y0 + 2), y1 - 3)
            if (nx, ny) == (px, py):              # pinned at the window edge: recentre and retry
                self._motion((x0 + x1) // 2, (y0 + y1) // 2); time.sleep(0.15)
                continue
            self._motion(nx, ny); time.sleep(0.1)
        return False

    def click_at(self, gx, gy, b=1, hold=0.08):
        ok = self.mouse_to(gx, gy, tol=1)
        self.click(b, hold)
        return ok

    # ---------- debugger ----------
    def dbg(self, *cmds, timeout=5.0):
        """Enter the UAE debugger if needed (emulation pauses), run commands, return their output.
        Send 'g' to resume. Output is read from uae.out. Quirks of this FS-UAE build (session 6):
        'f ADDR' TOGGLES a breakpoint ('fd' does not delete it: use bp()/bp_clear()); a break reports
        the PC one instruction past ADDR; 't N' steps one instruction whatever N; 'fc N' waits N
        colour clocks; entering with F12+d takes effect at a frame boundary."""
        out = os.path.join(self.work, 'uae.out')
        if not self.st.get('in_dbg'):
            pos = os.path.getsize(out)
            self.key('F12+d')
            self._wait_prompt(out, pos, timeout)
            self.st['in_dbg'] = True
        res = []
        for c in cmds:
            pos = os.path.getsize(out)
            with open(os.path.join(self.work, 'dbg.in'), 'w') as f:
                f.write(c + '\n')
            if c.strip() in ('g', 'x') or c.startswith('g '):
                self.st['in_dbg'] = False
                time.sleep(0.2)
                continue
            res.append(self._wait_prompt(out, pos, timeout))
        self.save()
        return '\n'.join(res)

    def _wait_prompt(self, out, pos, timeout):
        t0 = time.time()
        while time.time() - t0 < timeout:
            with open(out, 'rb') as f:
                f.seek(pos); s = f.read().decode('latin1')
            if s.rstrip().endswith('>'):
                return s
            time.sleep(0.05)
        return s

    def wait_break(self, timeout=60):
        """After setting breakpoints/watchpoints and 'g': wait until the debugger stops again.
        Returns the debugger output since resuming (registers etc.) or None on timeout."""
        out = os.path.join(self.work, 'uae.out')
        pos = self.st.get('dbg_pos', os.path.getsize(out))
        t0 = time.time()
        while time.time() - t0 < timeout:
            with open(out, 'rb') as f:
                f.seek(pos); s = f.read().decode('latin1')
            if s.rstrip().endswith('>') and ('Breakpoint' in s or 'Memwatch' in s or 'PC' in s):
                self.st['in_dbg'] = True; self.save()
                return s
            time.sleep(0.05)
        return None

    def bp(self, *addrs):
        """set breakpoints (tracked, so they can be cleared: 'f ADDR' toggles)"""
        cur = set(self.st.get('bps', []))
        for a in addrs:
            if a not in cur:
                self.dbg(f'f {a:x}'); cur.add(a)
        self.st['bps'] = sorted(cur); self.save()

    def bp_clear(self, *addrs):
        """remove the given breakpoints (all tracked ones if none given)"""
        cur = set(self.st.get('bps', []))
        for a in (addrs or list(cur)):
            if a in cur:
                self.dbg(f'f {a:x}'); cur.discard(a)
        self.st['bps'] = sorted(cur); self.save()

    def go(self):
        """resume from the debugger, remembering where its output continues (for wait_break)"""
        self.st['dbg_pos'] = os.path.getsize(os.path.join(self.work, 'uae.out'))
        self.dbg('g')

    # ---------- boot ----------
    def boot(self, log=print):
        """From power-on to the first game tick of a quick-start game (party on level 1).
        Works in warp mode; leaves warp as it was at launch... then switches it off (game speed)."""
        t0 = time.time()
        def screen_sig():
            im = self.shot().resize((32, 24))
            return im.tobytes()
        # crack intro: wait until the program text is on screen (non-black for a while)
        def stable_screen(min_t, max_t):
            last, since = None, time.time()
            t1 = time.time()
            while time.time() - t1 < max_t:
                s = screen_sig()
                if s != last:
                    last, since = s, time.time()
                elif time.time() - since > min_t and any(s):
                    return True
                time.sleep(0.3)
            return False
        # crack intro (animated): wait for a non-black screen, then click until the program loads
        if not self.wait_until(lambda: any(screen_sig()), timeout=180, poll=0.5):
            raise RuntimeError('no picture')
        time.sleep(2); self._motion(512, 384)
        for _ in range(40):
            time.sleep(0.3); self.click()
            if self.find_base(timeout=3) is not None:
                break
        else:
            raise RuntimeError('program never appeared in memory')
        log(f'{time.time() - t0:5.1f}s crack intro passed')
        log(f'{time.time() - t0:5.1f}s program at host {self.base:#x}')
        # intro animation and title: click until the menu (quick start) appears
        stable_screen(2, 60); self.click(); log(f'{time.time() - t0:5.1f}s intro clicked')
        stable_screen(2, 60); self.click(); log(f'{time.time() - t0:5.1f}s title clicked')
        stable_screen(2, 60)
        self.shot('boot-menu.png')
        self.path([(520, 390), (600, 420), (620, 430), (600, 415), (566, 400)]); self.click()
        log(f'{time.time() - t0:5.1f}s quick start clicked')
        stable_screen(2, 120)
        self.shot('boot-ready.png')
        self.path([(560, 385), (556, 378)])
        t_before = self.ticks()
        self.click()
        if not self.wait_until(lambda: self.ticks() != t_before, timeout=60):
            raise RuntimeError('game did not start ticking (see boot-ready.png)')
        log(f'{time.time() - t0:5.1f}s in game, tick {self.ticks()}')
        if not self.st.get('warp_after_boot', True):
            self.set_warp(False)
        self.save()


def load_case(path):
    """A case module: defines `level()` -> testmap.Level (or files dict) and `run(emu, log)`."""
    import importlib.util
    spec = importlib.util.spec_from_file_location('case', path)
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
    return m


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('cmd')
    ap.add_argument('work')
    ap.add_argument('args', nargs='*')
    ap.add_argument('--slot', type=int, default=0)
    ap.add_argument('--case')
    ap.add_argument('--no-warp', action='store_true')
    a = ap.parse_args()
    if a.cmd == 'launch':
        files = None
        if a.case:
            m = load_case(a.case)
            lv = m.level()
            files = lv.disk_files() if hasattr(lv, 'disk_files') else lv
        e = Emu.launch(a.work, a.slot, files, warp=not a.no_warp)
        print(f'launched {e.display} pid {e.st["uae"]} in {e.work}')
        return
    e = Emu(a.work)
    if a.cmd == 'boot':
        e.boot()
    elif a.cmd == 'shot':
        e.shot(a.args[0] if a.args else 'shot.png')
    elif a.cmd == 'peek':
        addr = int(a.args[0], 16); n = int(a.args[1], 0) if len(a.args) > 1 else 64
        d = e.rd(addr, n)
        for i in range(0, n, 16):
            print(f'{addr + i:06X}  {d[i:i + 16].hex(" ")}')
    elif a.cmd == 'poke':
        e.wr(int(a.args[0], 16), bytes.fromhex(a.args[1]))
    elif a.cmd == 'dbg':
        print(e.dbg(*a.args))
    elif a.cmd == 'objs':
        print('\n'.join(e.objs()))
    elif a.cmd == 'key':
        e.key(a.args[0])
    elif a.cmd == 'click':
        if a.args:
            print(e.click_at(int(a.args[0]), int(a.args[1]), b=int(a.args[2]) if len(a.args) > 2 else 1))
        else:
            e.click()
    elif a.cmd == 'mouse':
        print(e.mouse())
    elif a.cmd == 'warp':
        e.set_warp(a.args[0] in ('1', 'on'))
    elif a.cmd == 'stop':
        e.stop()
    else:
        sys.exit(f'unknown command {a.cmd}')


if __name__ == '__main__':
    main()
