"""Helpers for the R1 shadoworlds-mechanics cases (Shadoworlds; run with tools/sw_amiga_emu.py run)."""
import struct, math, time, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "tools"))

MONS = {31, 32, 33, 34, 35, 36, 37, 56, 57, 58, 59, 60, 61, 79, 80}
SHOTS = {28, 67, 68, 69, 70, 71, 72, 73, 74}


def hp(e, m):
    return e.r16(e.obj_addr(m) + 0x20)


def near(e, x, y, rad=3.0, types=None):
    out = []
    for i, r in e.all_objs():
        t = struct.unpack('>h', r[:2])[0]
        if i < 4 or t < 0 or (types and t not in types):
            continue
        ox, oy = struct.unpack('>HH', r[2:6]); ox /= 256; oy /= 256
        d = math.hypot(ox - x, oy - y)
        if d <= rad:
            out.append(dict(i=i, t=t, id=struct.unpack('>H', r[0x26:0x28])[0], x=round(ox, 2), y=round(oy, 2),
                            d=round(d, 2), st=r[0x29], tg=r[0x2B], hp=struct.unpack('>H', r[0x20:0x22])[0],
                            sc=r[0x1C], raw=r.hex()))
    return out


def hp_watch(e, log, n_ticks, keep=None, rad=3.0, on_tick=None, maxlog=80):
    """log every party HP drop with the monsters/projectiles near the hurt member"""
    T = e.ticks()
    last = [hp(e, m) for m in range(4)]
    events = []
    while e.ticks() - T < n_ticks:
        now = [hp(e, m) for m in range(4)]
        for m in range(4):
            if now[m] != last[m]:
                x, y = e.pos(m)
                nb = near(e, x, y, rad)
                ev = dict(t=e.ticks() - T, m=m, hp=(last[m], now[m]), pos=(round(x, 2), round(y, 2)),
                          near=[(n['t'], n['id'], n['d'], n['st'], n['sc']) for n in nb])
                events.append(ev)
                if len(events) <= maxlog:
                    log('  hp', ev)
        last = now
        if keep:
            for m in range(4):
                if 0 < hp(e, m) < keep:
                    e.w16(e.obj_addr(m) + 0x20, 250); last[m] = 250
        if on_tick:
            on_tick(e.ticks() - T)
        if all(hp(e, m) == 0 for m in range(4)):
            log('  all dead at', e.ticks() - T); break
        time.sleep(0.004)
    return events


def _patch():
    """Workaround: amiga_emu.Emu.find_base now reads self.st['main_bin'] (set at launch to the SL
    image), so SWEmu's MAIN_BIN override no longer takes effect and boot fails with 'program never
    appeared in memory'. Force the Shadoworlds image here."""
    import sw_amiga_emu as sw
    orig = sw.SWEmu.find_base

    def find_base(self, timeout=0):
        self.st['main_bin'] = sw.MAIN_BIN
        return orig(self, timeout)
    sw.SWEmu.find_base = find_base
    return sw


if __name__ == '__main__':
    # usage: _r1_shadoworlds_mechanics.py CASE.py WORK SLOT
    sw = _patch()
    sw.run_case(sys.argv[1], int(sys.argv[3]), sys.argv[2], keep='--keep' in sys.argv)


SLOW_OFS = {}


def slow_base(e):
    """Host offset of Amiga slow RAM $C00000 (the SW map planes live there: [$3E42C] = $C00000).
    Emu.rd only maps chip RAM; the slow RAM block sits after it in the FS-UAE process. Found by
    matching a UAE-debugger dump of $C00F00 against base + 0x100010 (seen in R1), else a scan."""
    import re
    if e.work in SLOW_OFS:
        return SLOW_OFS[e.work]
    out = e.dbg('m c00000 128'); e.dbg('g')
    data = bytearray()
    for l in out.splitlines():
        m = re.match(r'^00C0([0-9A-F]{4}) ((?:[0-9A-F]{4} ){8})', l)
        if m:
            data += bytes.fromhex(m.group(2).replace(' ', ''))
    f = e.mem()
    f.seek(e.base + 0x100010)
    if f.read(len(data)) == bytes(data):
        SLOW_OFS[e.work] = e.base + 0x100010 - 0xC00000
        return SLOW_OFS[e.work]
    raise RuntimeError('slow RAM not at base + 0x100010')


def slow_r8(e, addr):
    f = e.mem(); f.seek(slow_base(e) + addr); return f.read(1)[0]


def light(e, x, y):
    """light bits (0 dark, 1 dim, 2 bright) of map cell (x, y): plane [$3E42C] + row table $3C9B8"""
    return slow_r8(e, e.r32(0x3E42C) + e.r16(0x3C9B8 + 2 * y) + x) & 3
