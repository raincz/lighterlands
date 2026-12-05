"""R4-3: can a Shadoworlds gate re-show a freed record in play (shadoworlds-mechanics.md, "Re-show of
freed records")? The only gates in the SW data that show a killable or consumable target are file 03's
ambush: floor switch tfswitch 10503 at (10.5, 7.5) (weight 80-3999, not drawn) -> gate 38 (pulse lever
10509 if off) -> lever 10509's gates 39/40 show monster4 10504 / 10506 (stored hidden, box (9,1) 2x1).
Unmodified retail data. The party is moved onto the plate (sw_amiga_emu.goto, level index 2), so the two
monsters appear. Monster 10506's HP is poked to 0, then (once its death flash is gone) 10504's (setup pokes; the
deaths are the game's); then every member walks off the plate (east) and back on. Env R4R_LEVER=1:
then member 1 operates lever 10509 (command 3 with the UI's approach point) R4R_PULLS (2) times. Logged every tick: both monster records (type,
position, HP, script, id), the plate and lever +0x14, party HP (held >= 150), and whether ticks stall."""
import os, time, struct

PLATE, LEVER, M1, M2 = 10503, 10509, 10504, 10506
VICTIM = int(os.environ.get('R4R_VICTIM', str(M1)))
OFF = (float(os.environ.get('R4R_OFFX', '13.5')), 7.5)


def rec(e, i):
    r = e.obj(i)
    t, x, y = struct.unpack('>hHH', r[:6])
    return (t, round(x / 256, 2), round(y / 256, 2), struct.unpack('>H', r[0x20:0x22])[0], r[0x1C],
            struct.unpack('>H', r[0x26:0x28])[0], r[0x29])


def run(e, log):
    e.goto(2, 10.5, 7.5, log=log, settle=False)
    e.wait_until(lambda: all(e.find_obj(k) is not None for k in (PLATE, LEVER, M1, M2)), timeout=60, poll=0.02)
    ix = {k: e.find_obj(k) for k in (PLATE, LEVER, M1, M2)}
    log('indices', ix, 'level', e.level())
    vi = ix[VICTIM]
    rows = []
    state = dict(last=None)

    def snap(tag):
        d = {k: rec(e, ix[k]) for k in (M1, M2)}
        d['plate'] = hex(e.r8(e.obj_addr(ix[PLATE]) + 0x14)); d['lever'] = hex(e.r8(e.obj_addr(ix[LEVER]) + 0x14))
        d['m0'] = tuple(round(v, 2) for v in e.pos(e.leader()))
        key = {k: v for k, v in d.items() if k != 'm0'}
        if key != state['last']:
            log(f'  {tag} t{e.ticks()}', d); rows.append((tag, e.ticks(), d)); state['last'] = key
        for m in range(4):
            h = e.r16(e.obj_addr(m) + 0x20)
            if 0 < h < 150:
                e.w16(e.obj_addr(m) + 0x20, 250)
        return d

    def trace(tag, n, stop=None):
        t0 = e.ticks(); last = t0; wall = time.time()
        while e.ticks() - t0 < n:
            if e.ticks() == last:
                if time.time() - wall > 15:
                    log(tag, 'TICKS STALLED at', e.ticks()); e.shot(f'stall-{tag}.png'); return 'stall'
                time.sleep(0.003); continue
            last = e.ticks(); wall = time.time()
            d = snap(tag)
            if stop and stop(d):
                return 'stop'
        return 'ok'
    res = {}
    res['arrive'] = trace('arrive', 80, stop=lambda d: d[M1][0] >= 0 and d[M2][0] >= 0)
    e.wait_ticks(5); e.shot('shown.png')
    res['shown'] = {k: rec(e, ix[k]) for k in (M1, M2)}
    # first kill: R4R_FIRST (default the other monster); its tlightin death flash (monster4 has module
    # +0x37 bit 7) takes the lowest free slot, often the dying record itself, which wipes its id; once
    # the flash is gone that slot is free, so the second death's flash goes there and the victim keeps its id
    first = M2 if VICTIM == M1 else M1
    if os.environ.get('R4R_FIRST', '1') == '1':
        fi = ix[first]
        e.w16(e.obj_addr(fi) + 0x20, 0)
        res['kill_first'] = trace('kill1', 80, stop=lambda d: d[first][0] == -1)
        log('first', first, 'record now', rec(e, fi))
    e.w16(e.obj_addr(vi) + 0x20, 0)
    res['kill'] = trace('kill', 80, stop=lambda d: d[VICTIM][0] == -1 or d[VICTIM][5] == 0xFFFF)
    e.wait_ticks(3)
    res['dead'] = rec(e, vi)
    log('victim', VICTIM, 'record now', res['dead'])
    for m in range(4):                       # every member walks off the plate (east), then back
        e.command(0, m, int((OFF[0] + (m & 1) * 0.5) * 256), int((7.25 + (m >> 1) * 0.5) * 256))
    res['off'] = trace('off', 80)
    res['off_pos'] = [tuple(round(v, 2) for v in e.pos(m)) for m in range(4)]
    log('party off the plate at', res['off_pos'], 'victim', rec(e, vi))
    e.shot('off.png')
    for m in range(4):
        e.command(0, m, int((10.25 + (m & 1) * 0.5) * 256), int((7.25 + (m >> 1) * 0.5) * 256))
    res['back'] = trace('back', 250)
    e.shot('back.png')
    if os.environ.get('R4R_LEVER', '0') == '1':
        # a member operates lever 10509 (operate command 3, as the UI builds it: the member walks there and
        # uses it); twice, 60 ticks apart, to see whether pulling it re-fires its show gates
        li = ix[LEVER]
        ax, ay, ex = e.approach(li)            # Emu.approach: the UI's approach point for a wall object
        log('lever approach', hex(ax), hex(ay), ex)
        for k in range(int(os.environ.get('R4R_PULLS', '2'))):
            e.command(3, 1, ax, ay, li, ex)
            res[f'pull{k}'] = trace(f'pull{k}', 150)
            e.shot(f'pull{k}.png')
    res['victim_end'] = rec(e, vi); res['other_end'] = rec(e, ix[first])
    res['party'] = [tuple(round(v, 2) for v in e.pos(m)) for m in range(4)]
    res['rows'] = rows[-12:]
    return res
