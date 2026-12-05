"""Shared helpers for the combat retail checks (C1-C12): monster records, field tracing, setup pokes.

Party record = object 0..3 (emu.obj_addr(n)); working ctrl block = emu.ctrl(n).
Hand slot ctrl+0x08 holds the item's byte offset in the object table (index*48), negative = empty.
"""
import struct, time
from testmap import rec, cell

MONSTER4 = bytes.fromhex('0022286032200026000000000004d9ca00003e3f1200302d000046060100010000a932053c992fe10100010040000000')
MONSTER7 = bytes.fromhex('002526e02d600000000000000005018e010040400000ffff0f9f460201000000001e000000002b520100010010000000')

LEADER_NUM = 0x358DE
LEADER_REC = 0x358E0
DEAD_MASK = 0x358DD


def monster(tpl, x, y, hp, id_, state=3, target=0, defence=0, dmg_class=0, attack=0, scan=0xFF,
            box=None, period=1):
    """A monster record. Default: idle (state 3 look, scan counter 255 so it won't notice the party
    on its own for a long time), whole-level territory, defence/attack 0, damage class 0 (0..2).
    box = (x0, y0, w, h) territory in cells, default whole level."""
    bx = box or (0, 0, 0x40, 0x40)
    return rec(tpl, x02=cell(x), x04=cell(y), x07=0x00, x08=6, x10=(period, 1), x11=0,
               x12=(bx[2], 1), x13=(bx[3], 1), x14=(0, 1), x15=0, x16=0xFFFF, x18=(0, 2),
               x1b=0, x1c=0x0100, x1e=(bx[0], 1), x1f=(bx[1], 1), x20=hp, x22=(defence, 1),
               x23=(dmg_class, 1), x24=(attack, 1), x25=0x99,
               x26=id_, x28=1, x29=state, x2a=scan, x2b=target, x2c=0x40, x2d=0, x2e=hp & 0xFF, x2f=0)


class Tracer:
    """Poll memory fields and log every change with the game tick."""

    def __init__(self, e, log, fields):
        """fields: list of (name, addr_fn or addr, size, signed)"""
        self.e, self.log, self.fields = e, log, fields
        self.last = {}
        self.rows = []

    def val(self, f):
        name, a, size, signed = f
        a = a() if callable(a) else a
        b = self.e.rd(a, size)
        fmt = {1: 'b', 2: 'h', 4: 'i'}[size]
        return struct.unpack('>' + (fmt if signed else fmt.upper()), b)[0]

    def poll(self):
        t = self.e.ticks()
        cur = {}
        for f in self.fields:
            try:
                cur[f[0]] = self.val(f)
            except Exception as ex:          # noqa: BLE001
                cur[f[0]] = None
        ch = {k: v for k, v in cur.items() if self.last.get(k, '?') != v}
        if ch:
            self.log(f't{t} ' + ' '.join(f'{k}={v:#x}' if isinstance(v, int) and v > 9 else f'{k}={v}'
                                       for k, v in ch.items()))
            self.rows.append((t, ch))
        self.last = cur
        return cur

    def run(self, n_ticks, until=None, poll=0.002):
        t0 = self.e.ticks()
        while self.e.ticks() - t0 < n_ticks:
            cur = self.poll()
            if until and until(cur):
                return cur
            time.sleep(poll)
        return self.last


def member_fields(e, n, extra=()):
    a = e.obj_addr(n)
    c = lambda: e.ctrl(n)
    f = [(f'm{n}.x', a + 2, 2, False), (f'm{n}.y', a + 4, 2, False), (f'm{n}.scr', a + 0x1C, 2, False),
         (f'm{n}.per', a + 0x10, 2, False), (f'm{n}.hp', a + 0x20, 2, False)]
    for name, off, size in extra:
        f.append((f'm{n}.{name}', (lambda off=off: e.ctrl(n) + off), size, False))
    return f


def obj_fields(e, idx, name, offs):
    a = e.obj_addr(idx)
    return [(f'{name}.{k}', a + o, s, False) for k, o, s in offs]


def hand(e, n):
    return e.s16(e.ctrl(n) + 8)


def put_in_hand(e, n, idx):
    """Setup poke: put object idx into member n's hand (ctrl slot 0), position it on the member.
    Prefer the real take command (cmd 1) where possible."""
    e.w16(e.ctrl(n) + 8, idx * 0x30)


def take(e, n, idx, log=print, timeout_ticks=400):
    """Real take command (cmd 1) for member n on object idx; waits until it is in the hand."""
    r = e.obj(idx)
    x, y = struct.unpack('>HH', r[2:6])
    e.command(1, n, x, y, idx)
    t0 = e.ticks()
    while e.ticks() - t0 < timeout_ticks:
        if hand(e, n) == idx * 0x30:
            log(f't{e.ticks()} member {n} holds object {idx}')
            return True
        time.sleep(0.02)
    log(f'take failed: hand {hand(e, n)}')
    return False


def pos(e, idx):
    r = e.obj(idx)
    return struct.unpack('>HH', r[2:6])
