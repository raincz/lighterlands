"""R4_shadoworlds_1: does Shadowlands (Amiga SKR) use the same leader-relative cut rule as Shadoworlds $E2FE?
(shadoworlds.md, Open: "Shadowlands cut rule".)

Code read (SKR listing): sub_c6fc (called from $1811A, $18212, $18254) is the same routine as SW $E2FE:
fills the cut mask $33820 with $FF, looks for the leader's cell among the first $111 (273) view cells
(SW: 200), then $C830 (6x6 block), $C780 (north corridor), $C7D8 (east corridor) and $C97E (sync into map
bits 5/4 for 315 view cells, SW: 242). The diamond is $C540, 25 longs (SW $E0EE: 23 longs); the column
bound is bit 29 (SW 27). Cut walls are drawn by $A598/$A5B0 (full pass) and $A554/$A574 (incremental) as
a fixed 16x8 two-pixel diagonal ($21AB0 north, $21A70 west) blitted by $4E88 (planes 0,1,3 set, 2 cleared
= colour 11); no palette-dependent choice.

The case builds a lattice level (every cell walled N and W, except an open corridor north of the start
cell and one east of it), reimplements the rule with the SKR constants and compares it with the runtime
map bits (only edges whose view-cell sync bit $2803C 7/6 is set count; the rest are never drawn).

Result (2026-12-06, slot 26, assets/analysis/skr/checks/R4-shadoworlds/c1): leader (20,16), view origin
(21,5): 102 predicted edges (6x6 block + north corridor E edges x=14..19 rows 12..15 + east corridor N edges
x=21..23 rows 17..22) are all cut, missing [], and no other cut bit lies on any of the 580 synced edges.
Screenshot cut-start.png: the cut walls are orange (170,68,0) diagonal base lines, no wireframe."""
import struct, time

MAPF = 0x34B4C           # long: runtime map flags plane (chip RAM)
VX, VY = 0x4AC6, 0x4AC8  # view origin cell (bytes)
SHAPE = 0xC540           # 25 longs
NROWS, COLB = 25, 29
LEADER_PTR = 0x358E0
START = (20, 16)


def s8(v):
    return v - 256 if v >= 128 else v


def level():
    import testmap
    lv = testmap.Level(height=34)
    sx, sy = START
    for y in range(2, 31):
        for x in range(4, 44):
            lv.wall_n(x, y)
            lv.wall_w(x, y)
    for y in range(sy - 3, sy + 1):        # open corridor north of the start cell
        lv.wall_n(sx, y, on=False)
    for x in range(sx + 1, sx + 4):        # open corridor east of the start cell
        lv.wall_w(x, sy, on=False)
    lv.start = START
    return lv


def snapshot(e):
    base = e.r32(MAPF)
    lead = e.r32(LEADER_PTR)
    lx, ly = e.r8(lead + 2), e.r8(lead + 4)
    vx, vy = s8(e.r8(VX)), s8(e.r8(VY))
    flags = e.rd(base, 64 * 34)
    shape = [struct.unpack('>I', e.rd(SHAPE + 4 * i, 4))[0] for i in range(NROWS)]
    # view cells as $C97E walks them: a4 = *$18446, a4 += word $27DB6[i]; sync bits $2803C[i] (7 N, 6 W)
    a4 = e.r32(0x18446)
    deltas = struct.unpack('>315h', e.rd(0x27DB6, 630))
    sync = e.rd(0x2803C, 315)
    synced = set()
    for i in range(315):
        a4 += deltas[i]
        o = a4 - base
        if not 0 <= o < 64 * 34:
            continue
        x, y = o % 64, o // 64
        if sync[i] & 0x80:
            synced.add(('N', x, y))
        if sync[i] & 0x40:
            synced.add(('E', x, y))         # bit 6 tests $1(a4): west wall of x+1 = east edge of x
    return dict(lx=lx, ly=ly, vx=vx, vy=vy, flags=flags, shape=shape, synced=synced)


def predict(s):
    f, sh = s['flags'], s['shape']
    lx, ly = s['lx'], s['ly']
    F = lambda x, y: f[y * 64 + x] if 0 <= x < 64 and 0 <= y < 34 else 0
    cut = set()
    d0 = 14 - (lx - s['vx'])
    r0 = ly - s['vy']
    row = r0
    for i in range(6):                     # $C830
        if not (0 <= row < NROWS):
            break
        b = d0
        for j in range(6):
            if not (sh[row] >> b) & 1:
                if i:
                    cut.add(('N', lx - j, ly + i))
                if j:
                    cut.add(('E', lx - j, ly + i))
            b += 1
            if b == COLB:
                break
        row += 1
        if row == NROWS:
            break
    cy, row = ly, r0                       # $C780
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
            if b == COLB:
                break
    cx, b0 = lx, d0                        # $C7D8
    for k in range(6):
        b0 -= 1
        if b0 < 0 or F(cx + 1, ly) & 0x40:
            break
        cx += 1
        row = r0 + 1
        for j in range(6):
            if row >= NROWS or (sh[row] >> b0) & 1:
                break
            cut.add(('N', cx, ly + 1 + j))
            row += 1
            if row == NROWS:
                break
    return cut


def actual(s, rad=12):
    f = s['flags']
    out, walls = set(), set()
    for y in range(max(0, s['ly'] - rad), min(34, s['ly'] + rad)):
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
    r = dict(leader=(s['lx'], s['ly']), view=(s['vx'], s['vy']), n_actual=len(act),
             predicted_on_walls=sorted(predw),
             missing=sorted(predw - act), extra_n=len(act - predw),
             extra_synced=sorted((act - predw) & s['synced']), n_synced=len(s['synced']),
             pred_not_synced=sorted(predw - s['synced']),
             sprite_21a70=e.rd(0x21A70, 64).hex(), sprite_21ab0=e.rd(0x21AB0, 64).hex())
    e.shot(f'cut-{tag}.png')
    log(tag, r)
    return r


def run(e, log):
    e.set_warp(False)
    res = {'start': check(e, log, 'start')}
    return res
