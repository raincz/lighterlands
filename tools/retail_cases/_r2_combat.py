"""Helpers for the R2 combat cases: a per-tick trace of one attacking member and one monster.
Records, each game tick on which something changed: member x/y, script word +0x1C, facing +0x08,
tick period word +0x10, ctrl walk target +0/+2, combat XP; monster x/y, state +0x29, script, facing."""
import time, struct


def trace(e, m, mi, n_ticks, poll=0.002):
    a = e.obj_addr(m); b = e.obj_addr(mi)
    rows = []
    last = None
    t0 = e.ticks()
    while e.ticks() - t0 < n_ticks:
        t = e.ticks()
        c = e.ctrl(m)
        mx, my = struct.unpack('>HH', e.rd(a + 2, 4))
        v = dict(mx=mx, my=my, scr=e.r16(a + 0x1C), fac=e.r8(a + 8), per=e.r16(a + 0x10),
                 tx=e.r16(c), ty=e.r16(c + 2), xp=e.r16(c + 0x36),
                 ox=e.r16(b + 2), oy=e.r16(b + 4), ost=e.r8(b + 0x29), oscr=e.r16(b + 0x1C),
                 ofac=e.r8(b + 8), ohp=e.r16(b + 0x20))
        if v != last:
            rows.append((t, v)); last = v
        time.sleep(poll)
    return rows


def blows(rows):
    """blow ticks (XP rose by >= 20) and, between consecutive blows, the walk ticks (script 1)
    with the facing at each, so a cut swing's re-arrival can be counted."""
    out = []
    prev = None
    cur = None
    for t, v in rows:
        if prev is not None and v['xp'] != prev['xp'] and ((v['xp'] - prev['xp']) & 0xFFFF) >= 20:
            if cur is not None:
                out.append(cur)
            cur = dict(t=t, dxp=(v['xp'] - prev['xp']) & 0xFFFF, walk=[])
        if cur is not None and (v['scr'] >> 8) == 1 and (prev is None or v['scr'] != prev['scr']):
            cur['walk'].append((t, hex(v['scr']), v['fac'], hex(v['mx']), hex(v['my']), hex(v['tx']), hex(v['ty'])))
        prev = v
    if cur is not None:
        out.append(cur)
    for i in range(len(out) - 1):
        out[i]['gap'] = out[i + 1]['t'] - out[i]['t']
    return out


def fmt(rows, limit=200):
    s = []
    for t, v in rows[:limit]:
        s.append(f"t{t} m=({v['mx']:#x},{v['my']:#x}) scr={v['scr']:#06x} fac={v['fac']} per={v['per']:#x} "
                 f"tgt=({v['tx']:#x},{v['ty']:#x}) xp={v['xp']} | o=({v['ox']:#x},{v['oy']:#x}) st={v['ost']} "
                 f"oscr={v['oscr']:#x} ofac={v['ofac']} hp={v['ohp']}")
    return s
