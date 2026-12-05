"""R3_shadoworlds_1: the retail cutaway rule (shadoworlds.md, Open: "Cutaway rule in code").

Code read (SW Amiga listing): $E2FE fills the per-view-cell cut mask $3D128 with $FF, then (leader's cell
among the first 200 view cells) $E432 clears bit 5 (north edge) / bit 4 (east edge = west wall of x+1) in a
6x6 block from the leader toward the viewer (rows y..y+5, columns x..x-5; no north edges in row y, no east
edges in column x), only where the diamond bitmap $E0EE (in view coordinates) has a 0 bit; $E382 and $E3DA
extend it along open corridors north (east edges of columns x-1..x-6) and east (north edges of rows
y+1..y+6). $E580 copies the mask into the map's runtime bits 5/4 for edges that hold a wall (bits 7/6).

This case reimplements that rule in Python and compares it with the runtime map bits at several spots:
level index 11 (file 12, start), and level index 4 (file 05) spots from R2_shadoworlds_2.
It also logs the level palette word ($3D124) and the cut sprite pointers ($B946/$B94E) and screenshots."""
import struct, time

MAPF = 0x3E42C          # pointer to the runtime map flags plane (64 wide)
VX, VY = 0x55B8, 0x55BA  # view origin cell (bytes)
SHAPE = 0xE0EE           # 23 longs: the cut diamond
LEADER_PTR = 0x3ED38


def s8(v):
    return v - 256 if v >= 128 else v


_SLOW = {}


def slow_offset(e):
    """The map planes live in slow RAM ($C00000), which Emu.rd (chip RAM at base) doesn't map. Find where the
    emulator keeps it: search the host region around chip RAM for the current level's wall-texture plane
    (raw Amiga mmapNNN.pak, second half) and check that the flags plane before it matches the wall bits.
    Returns k such that Amiga $C00000 + o is at Emu address k + o."""
    if 'k' in _SLOW:
        return _SLOW['k']
    import os
    lv = e.level()
    raw = open(os.path.join(os.path.dirname(__file__), '../../assets/extract/sw-amiga-data-39bf8b2b',
                            f'mmap{lv + 1:03d}.pak'), 'rb').read()
    n = len(raw) // 2
    pa, pb = raw[:n], raw[n:]
    start, end = e.r32(MAPF), e.r32(MAPF + 4)          # flags plane start/end ($C00000, +n)
    m = e.mem()
    for line in open(f'/proc/{e.st["uae"]}/maps'):
        lo, hi = (int(x, 16) for x in line.split()[0].split('-'))
        if not lo <= e.base < hi:
            continue
        m.seek(lo); buf = m.read(hi - lo)
        i = buf.find(pb)
        while i >= 0:
            # plane B follows the flags plane and the floor plane: flags at k .. k+n
            k = lo + i - e.base - 2 * n
            f = e.rd(k, n)
            if all(((pa[j] >> 4) & 3) == ((f[j] >> 6) & 3) for j in range(n)):
                _SLOW['k'] = k - (start - 0xC00000)
                return _SLOW['k']
            i = buf.find(pb, i + 1)
    raise RuntimeError('slow RAM map planes not found')


def snapshot(e):
    base = e.r32(MAPF) - 0xC00000 + slow_offset(e)
    lead = e.r32(LEADER_PTR)
    lx, ly = e.r8(lead + 2), e.r8(lead + 4)
    vx, vy = s8(e.r8(VX)), s8(e.r8(VY))
    flags = e.rd(base, 64 * 64)
    shape = [struct.unpack('>I', e.rd(SHAPE + 4 * i, 4))[0] for i in range(23)]
    return dict(base=base, lx=lx, ly=ly, vx=vx, vy=vy, flags=flags, shape=shape)


def predict(s):
    """set of ('N', x, y) / ('E', x, y) edges the rule cuts (E = east edge of cell x, i.e. west wall of x+1)"""
    f, sh = s['flags'], s['shape']
    lx, ly = s['lx'], s['ly']
    F = lambda x, y: f[y * 64 + x] if 0 <= x < 64 and 0 <= y < 64 else 0
    cut = set()
    d0 = 14 - (lx - s['vx'])
    r0 = ly - s['vy']
    # $E432
    row = r0
    for i in range(6):
        if not (0 <= row < 23):
            break
        b = d0
        for j in range(6):
            if not (sh[row] >> b) & 1:
                if i:
                    cut.add(('N', lx - j, ly + i))
                if j:
                    cut.add(('E', lx - j, ly + i))
            b += 1
            if b == 27:
                break
        row += 1
        if row == 23:
            break
    # $E382: north along an open corridor, east edges of columns x-1..x-6
    cy, row = ly, r0
    for k in range(6):
        row -= 1
        if row < 0 or F(lx, cy) & 0x80:
            break
        cy -= 1
        b = d0 + 1
        for j in range(6):
            if (sh[row] >> b) & 1:
                break
            cut.add(('E', lx - 1 - j, cy))
            b += 1
            if b == 27:
                break
    # $E3DA: east along an open corridor, north edges of rows y+1..y+6
    cx, b0 = lx, d0
    for k in range(6):
        b0 -= 1
        if b0 < 0 or F(cx + 1, ly) & 0x40:
            break
        cx += 1
        row = r0 + 1
        for j in range(6):
            if row >= 23 or (sh[row] >> b0) & 1:
                break
            cut.add(('N', cx, ly + 1 + j))
            row += 1
            if row == 23:
                break
    return cut


def actual(s, rad=9):
    f = s['flags']
    out, walls = set(), set()
    for y in range(max(0, s['ly'] - rad), min(64, s['ly'] + rad)):
        for x in range(max(0, s['lx'] - rad), min(63, s['lx'] + rad)):
            v = f[y * 64 + x]
            if v & 0x80:
                walls.add(('N', x, y))
                if not v & 0x20:
                    out.add(('N', x, y))
            w = f[y * 64 + x + 1]
            if w & 0x40:
                walls.add(('E', x, y))
                if not w & 0x10:
                    out.add(('E', x, y))
    return out, walls


def check(e, log, tag):
    t = e.ticks()
    e.wait_until(lambda: e.ticks() - t >= 6, timeout=40)
    time.sleep(1)
    s = snapshot(e)
    pred = predict(s)
    act, walls = actual(s)
    predw = {c for c in pred if c in walls}
    r = dict(level=e.level(), leader=(s['lx'], s['ly']), view=(s['vx'], s['vy']),
             palette=e.r16(0x3D124), cut_sprites=(hex(e.r32(0xB946)), hex(e.r32(0xB94E))),
             actual=sorted(act), predicted_on_walls=sorted(predw),
             missing=sorted(predw - act), extra=sorted(act - predw))
    e.shot(f'cut-{tag}.png')
    log(tag, r)
    return r


def run(e, log):
    res = {}
    e.set_warp(False)
    res['l12-start'] = check(e, log, 'l12-start')
    L = e.leader()
    lx, ly = e.pos(L)
    for k, (dx, dy) in enumerate([(3, 0)]):
        x, y = lx + dx, ly + dy
        e.walk(x, y, L)
        e.wait_until(lambda: abs(e.pos(L)[0] - x) < 0.6 and abs(e.pos(L)[1] - y) < 0.6, timeout=60)
        res[f'l12-{k}'] = check(e, log, f'l12-{k}')
    for k, (x, y) in enumerate([(48.5, 12.5), (48.5, 15.5), (46.5, 16.5), (44.5, 14.5)]):
        if k == 0:
            e.goto(4, x, y, log=log)
        else:
            e.walk(x, y, L)
            e.wait_until(lambda: abs(e.pos(L)[0] - x) < 0.6 and abs(e.pos(L)[1] - y) < 0.6, timeout=90)
        res[f'l5-{k}'] = check(e, log, f'l5-{k}')
    return res
