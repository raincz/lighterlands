#!/usr/bin/env python3
"""Drive retail Amiga Shadoworlds (Krisalis M5) in FS-UAE, headless: the Shadoworlds twin of
amiga_emu.py (same Emu class: X input, screenshots, /proc memory access, debugger, CLI).

    sw_amiga_emu.py launch WORK [--slot N] [--no-warp]
    sw_amiga_emu.py boot WORK            # click through to the first game tick (level 12, new game)
    sw_amiga_emu.py goto WORK LEVEL X Y  # move the party to another level (0-based index) via a transit
    sw_amiga_emu.py run WORK CASE.py [--slot N] [--keep]   # a case: boot, case.run(emu, log), RESULT json
    sw_amiga_emu.py peek/poke/shot/objs/dbg/key/click/mouse/warp/stop WORK ...   (as amiga_emu.py)

Disks: the CDI crack (reference/shadoworlds/amiga/*[cr CDI].adf, disk 1 and 2); the program is
loaded at $1000, so docs/symbols/shadoworlds-amiga.sym addresses are absolute.
"""
import os, sys, time, json, struct, argparse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import amiga_emu
import testmap  # noqa: E402

DISKDIR = os.path.join(ROOT, 'reference/shadoworlds/amiga')
DISKS = {
    'orig': (os.path.join(DISKDIR, 'Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2).adf'),
             os.path.join(DISKDIR, 'Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2).adf')),
    'cdi': (os.path.join(DISKDIR, 'Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[cr CDI].adf'),
            os.path.join(DISKDIR, 'Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2)[cr CDI].adf')),
}
DISKSET = os.environ.get('SW_DISKS', 'orig')
MAIN_BIN = os.path.join(ROOT, 'assets/extract/sw-amiga-prog-c560ce7c/main.bin')

# Shadoworlds globals (docs/symbols/shadoworlds-amiga.sym)
OBJ_TABLE = 0x40FF0
TICKS = 0x3ED22
CUR_LEVEL = 0x3ED32
LEADER_PTR = 0x3ED38
CTRL_BLOCKS = 0x3EA48        # 4 x $B6
CTRL_SIZE = 0xB6
FRAME_COUNT = 0x3C8A2
LEVEL_PALETTE = 0x3D124
EVQ = 0x3E786                # event queue, 48 x 10 bytes
USEQ = 0x3E966               # use queue, 5 x 6 bytes
MOUSE = 0xF92C               # game pointer x, y (words)
CMDQ = 0x3D268               # command queue, 6 x 16 bytes (cmd_process $159E6), layout as SL $33960


class SWEmu(amiga_emu.Emu):
    @classmethod
    def launch(cls, work, slot=0, files=None, warp=True, disk2=None, disks=None):
        DISK1, DISK2 = DISKS[disks or DISKSET]
        d2 = disk2 or open(DISK2, 'rb').read()
        if files:
            d2 = testmap.patch_disk(d2, files) if hasattr(testmap, 'patch_disk') else d2
        super().launch(work, slot, None, warp, disk2=d2, disk1=DISK1, main_bin=MAIN_BIN)
        return cls(work)

    # ---------- boot ----------
    def mouse(self):
        """the game's pointer (words at $F92C/$F92E); window pixel ~ (2*x + 60, 2*y + 84)"""
        return self.s16(MOUSE), self.s16(MOUSE + 2)

    def mouse_to(self, gx, gy, tol=0, tries=40):
        """closed loop on the game's own pointer: host motion maps ~1:1"""
        for _ in range(tries):
            mx, my = self.mouse()
            dx, dy = gx - mx, gy - my
            if abs(dx) <= tol and abs(dy) <= tol:
                return True
            px, py = self.st.get('px', 512), self.st.get('py', 384)
            nx, ny = px + dx, py + dy
            if not (40 < nx < 984 and 40 < ny < 728):     # recentre the host pointer
                self._motion(512, 384); time.sleep(0.1)
                self._motion(512, 384); time.sleep(0.1)
                continue
            self._motion(nx, ny); time.sleep(0.12)
        return False

    def point(self, wx, wy):
        """move the pointer to a spot given in screenshot (window) pixels"""
        return self.mouse_to(round((wx - 60) / 2), round((wy - 84) / 2), tol=1)

    def click_win(self, wx, wy, b=1, hold=0.08):
        ok = self.point(wx, wy)
        self.click(b, hold)
        return ok

    def boot(self, log=print):
        """power-on -> language 1 (English) -> 2 (default squad) -> OK -> first game tick (level 11)"""
        t0 = time.time()
        def sig():
            return self.shot().resize((32, 24)).tobytes()
        def stable(min_t, max_t):
            last, since, t1 = None, time.time(), time.time()
            while time.time() - t1 < max_t:
                v = sig()
                if v != last:
                    last, since = v, time.time()
                elif time.time() - since > min_t and any(v):
                    return True
                time.sleep(0.3)
            return False
        if not self.wait_until(lambda: any(sig()), timeout=180, poll=0.5):
            raise RuntimeError('no picture')
        if self.find_base(timeout=120) is None:
            raise RuntimeError('program never appeared in memory')
        stable(3, 120)
        self.shot('boot-lang.png')
        self.click_win(240, 272)
        log(f'{time.time() - t0:5.1f}s language chosen')
        time.sleep(2); stable(3, 120)
        self.shot('boot-menu.png')
        self.click_win(375, 256)
        log(f'{time.time() - t0:5.1f}s default squad')
        time.sleep(2); stable(3, 120)
        self.shot('boot-ready.png')
        # the tick counter creeps a few ticks behind the "Ready" box: wait for it to run on
        def panel():          # the portraits panel is drawn: we are in the game
            im = self.shot().crop((40, 370, 730, 490)).convert('L')
            return sum(1 for v in im.getdata() if v > 40) > 5000
        for _ in range(10):
            self.click_win(368, 222)
            if self.wait_until(panel, timeout=10, poll=0.5):
                t_before = self.ticks()
                if self.wait_until(lambda: self.ticks() - t_before > 20, timeout=10):
                    break
        else:
            raise RuntimeError('game did not start ticking (see boot-ready.png)')
        log(f'{time.time() - t0:5.1f}s in game, tick {self.ticks()}, level {self.level()}')
        self.save()

    # ---------- game state ----------
    def ticks(self):
        return self.r32(TICKS)

    def level(self):
        return self.r16(CUR_LEVEL)

    def obj_addr(self, i):
        return OBJ_TABLE + 0x30 * i

    def obj(self, i):
        return self.rd(OBJ_TABLE + 0x30 * i, 0x30)

    def nobj(self, n=400):
        return n

    def ctrl(self, member):
        return self.r32(self.obj_addr(member) + 0x16)

    def all_objs(self, n=400):
        t = self.rd(OBJ_TABLE, 0x30 * n)
        out = []
        for i in range(n):
            r = t[0x30 * i:0x30 * i + 0x30]
            ty = struct.unpack('>h', r[:2])[0]
            if ty == -1 or r == b'\0' * 0x30:
                continue
            out.append((i, r))
        return out

    def find_obj(self, id_, n=400):
        for i, r in self.all_objs(n):
            if struct.unpack('>H', r[0x26:0x28])[0] == id_:
                return i
        return None

    def leader(self):
        return (self.r32(LEADER_PTR) - OBJ_TABLE) // 0x30

    def pos(self, i):
        x, y = struct.unpack('>HH', self.rd(self.obj_addr(i) + 2, 4))
        return x / 256, y / 256

    def command(self, cmd, member=None, x=0, y=0, target=None, extra=0):
        """Queue a party command (0 walk, 1 take, 2 put, 3 operate, 4 use on, 5 throw, 6 attack,
        7 examine/consume); x/y in 1/256 cell; target = object index. Dropped if the member is busy
        (script >= 2, or firing without ctrl+0x3A bit 2)."""
        member = self.leader() if member is None else member
        tgt = 0xFFFFFFFF if target is None else OBJ_TABLE + 0x30 * target
        body = struct.pack('>HHHIH', member, x & 0xFFFF, y & 0xFFFF, tgt, extra & 0xFFFF) + b'\0\0'
        for k in range(6):
            a = CMDQ + 16 * k
            if self.s16(a) < 0:
                self.wr(a + 2, body)
                self.w16(a, cmd)
                return k
        raise RuntimeError('command queue full')

    def event(self, target_id, action, delay=0, level=None, gate=0):
        """Queue an event as a gate would (event_queue $3E786: delay, target id, action, source
        gate, level); action 2 hide, 3 show, 4 on, 5 off, 0/1 toggle."""
        level = self.level() if level is None else level
        for k in range(48):
            a = EVQ + 10 * k
            if self.r16(a) == 0xFFFF:
                self.wr(a + 2, struct.pack('>HHHH', target_id, action, gate, level))
                self.w16(a, delay)
                return k
        raise RuntimeError('event queue full')

    def use(self, target, item=-1):
        """Queue a use request (use_queue $3E966, 5 x 6 bytes: object offset, item offset or -1),
        exactly what a member's operate/use arrival does; the target's own tick reacts."""
        for k in range(5):
            a = USEQ + 6 * k
            if self.s16(a) < 0:
                self.w16(a + 2, item if item < 0 else 0x30 * item)
                self.w16(a, 0x30 * target)
                return k
        raise RuntimeError('use queue full')

    def walk(self, x, y, member=None):
        return self.command(0, member, int(x * 256), int(y * 256))

    def goto(self, level, x, y, tele=None, log=print, timeout=60, settle=True):
        """Move the party to (level, x, y) through a real transit: a teleporter of the current
        level (default: the first hidden one) is retargeted (+0x12 level, +0x16/+0x18 position),
        shown under the party's cell and the leader walks onto it. Followers follow onto it."""
        L = self.leader()
        lx, ly = self.pos(L)
        cx, cy = int(lx) + 0.5, int(ly) + 0.5
        if tele is None:
            for i, r in self.all_objs():
                if struct.unpack('>h', r[:2])[0] == ~20:
                    tele = i
                    break
        a = self.obj_addr(tele)
        self.w16(a + 2, int(cx * 256)); self.w16(a + 4, int(cy * 256))
        self.w16(a + 0x12, level)
        self.w16(a + 0x16, int(x * 256)); self.w16(a + 0x18, int(y * 256))
        lv0 = self.level()
        for attempt in range(3):                   # rarely the first show doesn't catch the party
            self.w16(a, ~20 & 0xFFFF)              # hidden again, so the show is a real show
            self.event(self.r16(a + 0x26), 3)      # a real gate-style show: wakes the triggers
            if self.wait_until(lambda: self.level() == level, timeout=timeout / 3):
                break
            log(f'goto: attempt {attempt + 1} did not change the level; retrying')
        ok = self.level() == level
        # wait until every living member has arrived
        self.wait_until(lambda: all(self.r16(OBJ_TABLE + 0x30 * m) == 0 and self.pos(m)[0] > 0
                                    and abs(self.pos(m)[0] - x) < 3 and abs(self.pos(m)[1] - y) < 3
                                    for m in range(4)), timeout=timeout)
        if ok and settle:               # the level is loaded once the ticks run on
            t = self.ticks()
            self.wait_until(lambda: self.ticks() - t >= 3, timeout=timeout)
        log(f'goto level {lv0} -> {self.level()} ok={ok}; party at ' +
            ', '.join(f'({self.pos(m)[0]:.2f},{self.pos(m)[1]:.2f})' for m in range(4)))
        return ok

    def objs(self):
        names = sw_type_names()
        out = []
        for i, r in self.all_objs():
            t = struct.unpack('>h', r[:2])[0]
            tt = ~t if t < 0 else t
            name = 'tplayer' if i < 4 else names.get(tt, str(tt))
            x, y = struct.unpack('>HH', r[2:6])
            out.append(f'{i:3} {name:9}{"*" if t < 0 else " "} id {struct.unpack(">H", r[0x26:0x28])[0]:5} '
                       f'({x / 256:6.2f},{y / 256:6.2f}) lv{r[0x1b]} hp{struct.unpack(">H", r[0x20:0x22])[0]} '
                       f'{r.hex()}')
        return out


_NAMES = None


def sw_type_names():
    global _NAMES
    if _NAMES is None:
        m = open(MAIN_BIN, 'rb').read()
        _NAMES = {}
        for t in range(1, 82):
            o = 0x4914 - 0x1000 + 12 * (t - 1)
            _NAMES[t] = m[o:o + 12].split(b'\0')[0].decode('latin1').strip()
    return _NAMES


def run_case(case, slot, work, keep=False, warp=None):
    sys.path.insert(0, os.path.dirname(os.path.abspath(case)))
    """Like retail_run.py for Shadoworlds: launch, boot, case.run(emu, log), print RESULT json."""
    import traceback
    m = amiga_emu.load_case(case)
    name = os.path.splitext(os.path.basename(case))[0]
    os.makedirs(work, exist_ok=True)
    warp = getattr(m, 'WARP', True) if warp is None else warp
    e = SWEmu.launch(work, slot, warp=warp, disks=getattr(m, 'DISKS', None))
    logf = open(os.path.join(work, 'log.txt'), 'w')
    def log(*x):
        t = ' '.join(str(v) for v in x)
        print(t, flush=True); logf.write(t + '\n'); logf.flush()
    log(f'case {name}, work {e.work}, display {e.display}')
    res = None
    try:
        e.boot(log=log)
        e.shot('start.png')
        res = m.run(e, log)
        e.shot('end.png')
    except Exception:
        log(traceback.format_exc())
        try:
            e.shot('error.png')
        except Exception:
            pass
        res = {'error': traceback.format_exc().splitlines()[-1]}
    finally:
        if not keep:
            e.stop()
    log('RESULT ' + json.dumps(res))
    return res


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('cmd')
    ap.add_argument('work')
    ap.add_argument('args', nargs='*')
    ap.add_argument('--slot', type=int, default=0)
    ap.add_argument('--no-warp', action='store_true')
    ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    if a.cmd == 'run':                   # run CASE.py WORK
        run_case(a.args[0], a.slot, a.work, a.keep, False if a.no_warp else None)
        return
    if a.cmd == 'launch':
        e = SWEmu.launch(a.work, a.slot, warp=not a.no_warp)
        print(f'launched {e.display} pid {e.st["uae"]} in {e.work}')
        return
    e = SWEmu(a.work)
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
    elif a.cmd == 'move':
        e._motion(int(a.args[0]), int(a.args[1]))
    elif a.cmd == 'mouse':
        print(e.mouse())
    elif a.cmd == 'base':
        print(e.find_base())
    elif a.cmd == 'goto':
        e.goto(int(a.args[0]), float(a.args[1]), float(a.args[2]))
    elif a.cmd == 'walk':
        e.walk(float(a.args[0]), float(a.args[1]))
    elif a.cmd == 'cmd':
        e.command(*[int(v, 0) for v in a.args])
    elif a.cmd == 'ticks':
        print(e.ticks(), 'level', e.level(), 'leader', e.leader())
    elif a.cmd == 'warp':
        e.set_warp(a.args[0] in ('1', 'on'))
    elif a.cmd == 'stop':
        e.stop()
    else:
        sys.exit(f'unknown command {a.cmd}')


if __name__ == '__main__':
    main()
