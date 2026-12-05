"""W2: first-tick aggro of harmless free roamers. The party enters a level (a real transit from
level 11 through a retargeted teleporter, sw_amiga_emu.goto) and stands still; every monster on
the level is logged (AI state +0x29, target +0x2B, +0x2E vs HP, position, distance to the party)
for 600 ticks.
Levels: index 4 (file 05, jungle; 9 monster6 free roamers) and index 1 (file 02; 4 tvalk)."""
import struct, time, math

MONS = {31, 32, 33, 34, 35, 36, 37, 56, 57, 58, 59, 60, 61, 79, 80}


def snapshot(e):
    out = {}
    px = [e.pos(m) for m in range(4)]
    cx = sum(p[0] for p in px) / 4; cy = sum(p[1] for p in px) / 4
    for i, r in e.all_objs():
        t = struct.unpack('>h', r[:2])[0]
        if i < 4 or t not in MONS:
            continue
        x, y = struct.unpack('>HH', r[2:6]); x /= 256; y /= 256
        hp = struct.unpack('>H', r[0x20:0x22])[0]
        out[struct.unpack('>H', r[0x26:0x28])[0]] = dict(
            t=t, x=round(x, 2), y=round(y, 2), d=round(math.hypot(x - cx, y - cy), 2), st=r[0x29],
            tg=r[0x2B], h2e=r[0x2E], hp=hp, terr=(r[0x1e], r[0x1f], r[0x12], r[0x13]))
    return out


def watch(e, log, n_ticks, tag):
    e.wait_until(lambda: snapshot(e), timeout=60, poll=0.01)    # objects of the new level loaded
    T = e.ticks()
    first = snapshot(e)
    log(f'[{tag}] t{T} level {e.level()} party ' + ' '.join(f'({e.pos(m)[0]:.2f},{e.pos(m)[1]:.2f})' for m in range(4)))
    for k, v in first.items():
        log(f'  {k} {v}')
    hist = {k: [(0, v['d'], v['st'])] for k, v in first.items()}
    last = {k: v['st'] for k, v in first.items()}
    nshot = 0
    while e.ticks() - T < n_ticks:
        s = snapshot(e)
        for k, v in s.items():
            if k in hist and (v['st'] != last.get(k)):
                log(f'  t+{e.ticks() - T} {k} state {last.get(k)}->{v["st"]} d={v["d"]} tg={v["tg"]} h2e={v["h2e"]:02x} hp={v["hp"]}')
                last[k] = v['st']
            if k in hist and e.ticks() - T >= len(hist[k]) * 50:
                hist[k].append((e.ticks() - T, v['d'], v['st']))
        if e.ticks() - T > nshot * 150:
            e.shot(f'{tag}-{nshot}.png'); nshot += 1
        time.sleep(0.02)
    return {k: [h[1] for h in v] for k, v in hist.items()}


def run(e, log):
    res = {}
    e.goto(4, 27.5, 5.75, log=log, settle=False)
    res['level4'] = watch(e, log, 600, 'L4')
    e.goto(1, 62.0, 28.5, log=log, settle=False)
    res['level1'] = watch(e, log, 600, 'L1')
    return res
