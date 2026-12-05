"""Helpers for the R3 shadoworlds-mechanics cases. Run a case with
    .venv/bin/python tools/retail_cases/_r3_shadoworlds_mechanics.py CASE.py WORK SLOT [--keep]
(reuses the R1 find_base workaround: SWEmu's MAIN_BIN override is ignored by Emu.find_base)."""
import os, sys, struct, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(HERE)))
from _r1_shadoworlds_mechanics import _patch, hp, near, MONS, SHOTS  # noqa: F401
from _r2_shadoworlds_mechanics import monsters  # noqa: F401

EVQ = 0x3E786
CUR_GATES = 0x3C904


def evq(e, target_id=None):
    """pending event-queue entries (delay, target, action, gate, level)"""
    out = []
    raw = e.rd(EVQ, 480)
    for k in range(48):
        d, t, a, g, l = struct.unpack('>HHHHH', raw[10 * k:10 * k + 10])
        if d == 0xFFFF:
            continue
        if target_id is None or t == target_id:
            out.append((d, t, a, g, l))
    return out


def mrd(e, addr, n):
    """read Amiga memory, chip or slow RAM ($C00000+, e.g. the gate list; Emu.rd maps chip only)"""
    if addr >= 0xC00000:
        from _r1_shadoworlds_mechanics import slow_base
        f = e.mem(); f.seek(slow_base(e) + addr); return f.read(n)
    return e.rd(addr, n)


def mwr(e, addr, data):
    if addr >= 0xC00000:
        from _r1_shadoworlds_mechanics import slow_base
        f = e.mem(); f.seek(slow_base(e) + addr); f.write(bytes(data)); return
    e.wr(addr, data)


def gates(e):
    """walk the current level's gate list (in slow RAM): [(offset, addr, mode, n, target, action)]"""
    base = e.r32(CUR_GATES)
    raw = mrd(e, base, 0x1000)
    out = []; off = 0
    for _ in range(300):
        flags = raw[off + 1]
        if flags & 0x80:
            break
        n = (flags & 7) + 1
        size = 0x0E + 4 * (n - 1)
        tgt, act = struct.unpack('>HH', raw[off + size - 6:off + size - 2])
        out.append((off, base + off, raw[off + 2], n, tgt, act))
        off += size
    return out




def robust_boot(sw):
    """Workaround for boot failures under host load (language click landing before the language
    screen is drawn, leaving 'game did not start ticking' with the language box still up): each
    click is repeated until the picture changes."""
    def boot(self, log=print):
        t0 = time.time()
        sig = lambda: self.shot().crop((0, 0, 768, 440)).resize((32, 20)).tobytes()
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
        if not self.wait_until(lambda: any(sig()), timeout=240, poll=0.5):
            raise RuntimeError('no picture')
        if self.find_base(timeout=180) is None:
            raise RuntimeError('program never appeared in memory')
        def panel():
            im = self.shot().crop((40, 370, 730, 490)).convert('L')
            return sum(1 for v in list(im.getdata()) if v > 40) > 5000
        stable(4, 180)
        for wx, wy, name in ((240, 272, 'language'), (375, 256, 'squad')):
            for k in range(8):
                before = sig()
                self.click_win(wx, wy, hold=0.1 + 0.15 * k)
                if self.wait_until(lambda: sig() != before, timeout=12, poll=0.5):
                    break
            log(f'{time.time() - t0:5.1f}s {name} chosen (tries {k + 1})')
            time.sleep(2); stable(4, 180)
        for _ in range(15):
            self.click_win(368, 222, hold=0.3)
            if self.wait_until(panel, timeout=15, poll=0.5):
                tb = self.ticks()
                if self.wait_until(lambda: self.ticks() - tb > 20, timeout=15):
                    break
        else:
            self.shot('boot-fail.png')
            raise RuntimeError('game did not start ticking (see boot-fail.png)')
        log(f'{time.time() - t0:5.1f}s in game, tick {self.ticks()}, level {self.level()}')
        self.save()
    sw.SWEmu.boot = boot


if __name__ == '__main__':
    sw = _patch(); robust_boot(sw)
    sw.run_case(sys.argv[1], int(sys.argv[3]), sys.argv[2], keep='--keep' in sys.argv)
