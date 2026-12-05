"""Shared helpers for the timing checks (T1-T8, E2): the test room, exact tick polling,
spell casting through the command queue, and the emulated-frame clock.

Frame clock: frame_count_c5a4 ($C5A4) is incremented by the frame interrupt every PAL frame and
only cleared by the title music hook ($C63A, while $12B3A is set) and by the level-entry settling
loop ($182B4). In play it free-runs (16-bit), so ticks / frames is the true game rate against the
emulated 50 Hz clock, independent of warp.
"""
import struct, time
from testmap import Level, retail_record, rec, cell

FRAMES = 0xC5A4
FLIPS = 0x3537A          # long, ++ per frame_flip call
TICKS = 0x358CA
CMDQ = 0x33960
OBJ = 0x44E20

MONSTER4 = bytes.fromhex('0022286032200026000000000004d9ca00003e3f1200302d000046060100010000a932053c992fe10100010040000000')

ID_FROZEN, ID_FIGHTER, ID_WALKER = 0x7F01, 0x7F02, 0x7F03
ID_SCROLL = 0x7F10           # + spell number
ID_TORCH, ID_TORCH_WALL, ID_SWORD = 0x7F20, 0x7F21, 0x7F30
SPELLS = dict(FIREBALL=0, LIGHT=1, MINE=3, FREEZE=4, HEAL=5, LIGHTENING=9)


def monster(x, y, hp, id_, home, rng, period=1):
    """M10's harmless monster4, chasing member 0, territory home/range in cells"""
    return rec(MONSTER4, x02=cell(x), x04=cell(y), x07=0x00, x08=6, x10=(period, 1), x11=0,
               x12=(rng[0], 1), x13=(rng[1], 1), x14=(0, 1), x15=0, x16=0xFFFF, x18=(0, 2),
               x1b=0, x1c=0x0100, x1e=(home[0], 1), x1f=(home[1], 1), x20=hp, x22=0, x23=0, x24=0,
               x25=0x99, x26=id_, x28=1, x29=5, x2a=1, x2b=0, x2c=0x40, x2d=0, x2e=hp & 0xFF, x2f=0)


def timing_level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    # monsters start hidden (type stored as ~type) and are switched on by the run when needed
    for id_, x, y in ((ID_FROZEN, 11.5, 21.5), (ID_FIGHTER, 20.5, 21.5), (ID_WALKER, 24.5, 22.5)):
        r = bytearray(monster(x, y, 30000, id_, (9, 11), (18, 13)))
        struct.pack_into('>h', r, 0, ~0x22)
        lv.add(bytes(r))
    scroll = retail_record(id=10245)
    for name, n in SPELLS.items():
        lv.add(scroll, 13.5, 17.5, x29=(n, 1), x1e=(50, 1), x1f=(50, 1), x26=ID_SCROLL + n, x14=(0, 1))   # template sat in a book: +0x14 bit 0 = carried
    torch = retail_record(id=11644)
    lv.add(torch, 13.5, 10.0, x26=ID_TORCH)          # wall torch on the room's north wall
    lv.add(torch, 16.5, 10.0, x26=ID_TORCH_WALL)     # stays on the wall
    lv.add(retail_record(id=12048), 13.5, 17.5, x26=ID_SWORD, x14=(0, 1))
    return lv


class Clock:
    def __init__(self, e):
        self.e = e

    def frames(self):
        return self.e.r16(FRAMES)

    def sample(self):
        d = self.e.rd(FRAMES, 2)
        t = self.e.r32(TICKS)
        return t, struct.unpack('>H', d)[0]

    def rate(self, frames=500, poll=0.01):
        """game ticks per emulated second (50 frames), over `frames` frames"""
        t0, f0 = self.sample()
        while True:
            t1, f1 = self.sample()
            df = (f1 - f0) & 0xFFFF
            if df >= frames:
                return (t1 - t0) * 50.0 / df, t1 - t0, df
            time.sleep(poll)


def watch(e, fn, stop, timeout=600, poll=0.002, log=None, label=''):
    """Poll fn() (a hashable state) as fast as possible; record (tick, state) on every change
    until stop(tick, state, history) is true. Returns the history."""
    hist = []
    last = object()
    t0 = time.time()
    while time.time() - t0 < timeout:
        t = e.ticks()
        s = fn()
        if s != last:
            hist.append((t, s))
            if log:
                log(f'{label} t{t} {s}')
            last = s
        if stop(t, s, hist):
            return hist
        time.sleep(poll)
    raise TimeoutError(label)


def enqueue(e, cmd, member, x, y, l8, lc):
    """raw 16-byte command: word cmd, member, x, y; long +8; long +12"""
    body = struct.pack('>HHHII', member, x & 0xFFFF, y & 0xFFFF, l8 & 0xFFFFFFFF, lc & 0xFFFFFFFF)
    for k in range(6):
        a = CMDQ + 16 * k
        if e.s16(a) < 0:
            e.wr(a + 2, body)
            e.w16(a, cmd)
            return k
    raise RuntimeError('command queue full')


def cast(e, member, scroll_idx, x, y, target_idx=None):
    """command 8 exactly as ui_attack_or_cast ($AF54) builds it: +8 scroll record, +C target"""
    tgt = 0xFFFFFFFF if target_idx is None else OBJ + 0x30 * target_idx
    return enqueue(e, 8, member, x, y, OBJ + 0x30 * scroll_idx, tgt)


def take(e, member, idx):
    r = e.obj(idx)
    x, y = struct.unpack('>HH', r[2:6])
    return enqueue(e, 1, member, x, y, OBJ + 0x30 * idx, 0)


def hand(e, member):
    return e.s16(e.ctrl(member) + 8)


def wait_idle(e, member, timeout=60):
    """member script +0x1C back to 0 and no walking bit"""
    a = OBJ + 0x30 * member
    return e.wait_until(lambda: e.r16(a + 0x1C) == 0 and not (e.r8(a + 0x14) & 2), timeout=timeout)


def activate(e, id_, territory=None, period=None, hp=None):
    """switch a hidden test monster on (setup poke): type = ~stored type"""
    i = next(i for i in range(e.nobj()) if e.r16(OBJ + 0x30 * i + 0x26) == id_)
    a = OBJ + 0x30 * i
    if e.s16(a) < 0:
        e.w16(a, ~e.s16(a))
    if territory:
        (hx, hy), (rx, ry) = territory
        e.w8(a + 0x1E, hx); e.w8(a + 0x1F, hy); e.w8(a + 0x12, rx); e.w8(a + 0x13, ry)
    if period is not None:
        e.w8(a + 0x10, period); e.w8(a + 0x11, 0)
    if hp is not None:
        e.w16(a + 0x20, hp)
    return i


def deactivate(e, i):
    a = OBJ + 0x30 * i
    if e.s16(a) >= 0:
        e.w16(a, ~e.s16(a))


def retry_cmd(e, member, fn, ok, tries=300):
    """commands for a busy member are dropped: resend until ok() holds"""
    for _ in range(tries):
        fn()
        e.wait_ticks(1)
        if ok():
            return True
    return False


def walk_to(e, member, x, y, timeout=60):
    a = OBJ + 0x30 * member
    retry_cmd(e, member, lambda: e.command(0, member, cell(x), cell(y)), lambda: e.r8(a + 0x14) & 2)
    return wait_idle(e, member, timeout)


def drop_hand(e, member):
    """put the hand item down at the member's feet until the hand is empty (command 2)"""
    a = OBJ + 0x30 * member
    for _ in range(20):
        if hand(e, member) < 0:
            return True
        x, y = struct.unpack('>HH', e.rd(a + 2, 4))
        k = enqueue(e, 2, member, x, y, 0, 0)
        e.wr(CMDQ + 16 * k + 2, struct.pack('>HHHHHH', member, x, y, 0, x, y))  # cmd_put: flags, put point
        e.wait_until(lambda: e.r8(a + 0x1C) >= 2, timeout=5)
        wait_idle(e, member)
    return hand(e, member) < 0


def take_item(e, member, idx, wall_north=False):
    """command 1 as ui_mode_take ($B09A) builds it (north-wall item: y + $60, flags 2)"""
    r = e.obj(idx)
    x, y = struct.unpack('>HH', r[2:6])
    if wall_north:
        fn = lambda: enqueue(e, 1, member, x, y + 0x60, OBJ + 0x30 * idx, 0x00020000)
    else:
        fn = lambda: enqueue(e, 1, member, x, y, OBJ + 0x30 * idx, 0)
    for _ in range(5):
        retry_cmd(e, member, fn, lambda: e.r8(OBJ + 0x30 * member + 0x14) & 0x10)
        if e.wait_until(lambda: hand(e, member) == idx * 0x30, timeout=20):
            wait_idle(e, member)
            return True
    return False


def host_series(e, secs, poll=0.002):
    """(host seconds, tick, scroll counter $12898) samples; at normal speed (warp off) the host
    clock runs at the emulated 50 Hz (checked: frame_count_c5a4 advances 50.0/s)"""
    out = []
    t0 = time.time()
    while time.time() - t0 < secs:
        out.append((time.time() - t0, e.ticks(), e.r16(0x12898)))
        time.sleep(poll)
    return out


def scroll_spans(s):
    """[(start s, end s, ticks during)] for each view scroll in a host_series"""
    spans, cur = [], None
    for t, k, sc in s:
        if sc and cur is None:
            cur = (t, k)
        elif not sc and cur is not None:
            spans.append((round(cur[0], 2), round(t - cur[0], 2), k - cur[1]))
            cur = None
    return spans
