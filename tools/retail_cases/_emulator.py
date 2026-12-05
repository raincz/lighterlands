"""Shared helpers for the emulator-only retail checks (E-series)."""
import struct

RNG = 0x35376
RNG_IMAGE = 0xDFF0BFF0


def lfsr_step(x):
    """$1862E: x <<= 1; eor $1D872B41 if no carry out"""
    c = x & 0x80000000
    x = (x << 1) & 0xFFFFFFFF
    if not c:
        x ^= 0x1D872B41
    return x


def lfsr_distance(start, target, limit=20_000_000):
    """number of LFSR steps from start to target (None if not within limit)"""
    x, n = start, 0
    while n < limit:
        if x == target:
            return n
        c = x & 0x80000000
        x = (x << 1) & 0xFFFFFFFF
        if not c:
            x ^= 0x1D872B41
        n += 1
    return None


def tracker(e, start):
    """returns a function giving the cumulative number of LFSR draws since `start` state,
    tracking forward incrementally"""
    st = {'x': start, 'n': 0}

    def f():
        cur = e.r32(RNG)
        d = lfsr_distance(st['x'], cur, limit=2_000_000)
        if d is None:
            return None
        st['x'] = cur; st['n'] += d
        return st['n']
    return f


def take(e, member, idx, timeout_ticks=150):
    """Queue command 1 (take) on object index idx as the UI builds it for a floor item
    ($B09A: x = obj.x - $60, y = obj.y, target = record); wait until it is in the member's hand
    (ctrl +8 = record offset). Returns True on success."""
    import struct, time
    a = e.obj_addr(idx)
    x, y = struct.unpack('>HH', e.rd(a + 2, 4))
    e.command(1, member, x - 0x60, y, target=idx)
    t0 = e.ticks()
    while e.ticks() - t0 < timeout_ticks:
        if e.s16(e.ctrl(member) + 8) == idx * 0x30:
            return True
        time.sleep(0.01)
    return e.s16(e.ctrl(member) + 8) == idx * 0x30
