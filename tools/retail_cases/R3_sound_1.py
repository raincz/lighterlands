"""R3-sound 1 (Shadoworlds Amiga): what else requests sounds during a burst, and two gunners
sharing the pending gun sound ($1322C countdown, $1322E id, $13230 slot).

Run with tools/retail_cases/_r3_sound.py (sw_amiga_emu run + the main_bin workaround).
Setup as R2-sound 2: level index 0 (file 01), party at (42.5, 20.5); monster4 10136 (no sounds of
its own) with defence 0 and HP held at 999. Guns given by setup pokes (give), hand charges topped up
every poll. Hooks (_r3_sound.install_hooks): every api_ee request with its caller and game tick,
every gun shot (gun_fire_shot $12DAC) with shooter, projectile type and tick.
  A) leader: stock 10943 (frame 1) + barrel 10202 (frame 0): burst, type 68 (as R2-sound 2), 100 ticks
  B) A's gun on the leader + pistol 11252 (tmissile, type 28) on another member, both firing, 300 ticks
  C) stock 10977 (frame 0) + barrel 10978 (frame 0) = tflame (type 67) on one member, the burst gun
     on a lower-index member, the pistol on a higher-index one; flame + burst and flame + pistol
     volleys with the second attack command k = 0..5 ticks after the first, 60 ticks each
  D) tflame on member 0, the burst gun on member 1 (shoots after the tflame within a tick), k = 0..3
Each volley's requests are compared with a model of the code ($131AE gun_sound_tick at the top of
every main-loop pass, then the game tick; a shot flushes a pending sound at $131D8, and schedules
none if the flushed id was $0A; table $12F5A: type 67 -> ($0A, countdown 0), others -> ($09, 3))."""
import time
from _shadoworlds import give, slots
from _r3_sound import install_hooks, sfx_log, shot_log, hooks_intact, CALLERS

MON, PISTOL, BODY, BARREL, BODY0, BARREL0 = 10136, 11252, 10943, 10202, 10977, 10978
TABLE = {67: (0x0A, 0, 0)}           # type -> (id, countdown, slot)
for t in (68, 72):
    TABLE[t] = (0x09, 3, 2)
for t in (69, 70, 71, 73, 74):
    TABLE[t] = (0x09, 3, 0)


def sched(ty):
    return TABLE.get(ty, (0x09, 3, 2))


def model(shots, t0, t1):
    """predicted gun sounds: (tick as the hook logs it, id, slot, kind) for shots in [t0, t1)"""
    by = {}
    for s in shots:
        by.setdefault(s['tick'], []).append(s)
    cd, pend, out = -1, None, []
    for g in range(t0, t1 + 8):
        if cd >= 0:                  # gun_sound_tick, logged with the previous tick's counter
            cd -= 1
            if cd < 0:
                out.append((g - 1, pend[0], pend[1], 'gun_tick'))
        for s in by.get(g, []):
            skip = False
            if cd >= 0:
                out.append((g, pend[0], pend[1], 'gun_flush'))
                cd = -1
                skip = pend[0] == 0x0A
            if not skip:
                i, c, sl = sched(s['type'])
                cd, pend = c, (i, sl)
    return out


def stop(e, m):
    a = e.obj_addr(m)
    e.w16(a + 0x1C, 0); e.w16(a + 0x10, 0); e.w16(a + 0x0A, 0)


def volley(e, log, tag, shooters, mon, n_ticks, delay=0):
    """shooters: members; the 2nd attack command is queued `delay` ticks after the 1st"""
    a = e.obj_addr(mon)
    sfx_log(e); shot_log(e)
    T0 = e.ticks()
    pending = list(shooters)
    nxt = T0
    sh, sf, trace = [], [], []
    last = {}
    while e.ticks() - T0 < n_ticks:
        sh += shot_log(e); sf += sfx_log(e)
        for m in shooters:
            v = (e.r8(e.obj_addr(m) + 0x1C), e.r8(e.ctrl(m) + 0x3A))
            if last.get(m) != v:
                trace.append((e.ticks() - T0, m, v)); last[m] = v
        if pending and e.ticks() >= nxt:
            m = pending.pop(0)
            e.command(6, m, e.r16(a + 2), e.r16(a + 4), mon)
            nxt = e.ticks() + delay
        if e.r16(a + 0x20) < 900:
            e.w16(a + 0x20, 999)
        for m in shooters:
            h = slots(e, m)[0]
            if h >= 0:
                ha = 0x40FF0 + h
                if e.r8(ha + 0x1E) < 20:
                    e.w8(ha + 0x1E, 60)
        time.sleep(0.002)
    T1 = e.ticks()
    for m in shooters:
        stop(e, m)
    e.wait_ticks(10)
    sh += shot_log(e)
    sf += sfx_log(e)
    shots = [s for s in sh if s != 'OVERFLOW']
    reqs = [dict(r, who=CALLERS.get(r['ret'], hex(r['ret']))) for r in sf if r != 'OVERFLOW']
    gun = [(r['tick'], r['id'], r['slot'], r['who']) for r in reqs if r['who'] in ('gun_tick', 'gun_flush')]
    pred = model(shots, T0, T1 + 10)
    other = [(r['tick'] - T0, hex(r['id']), r['slot'], r['who'], r['plays']) for r in reqs
             if r['who'] not in ('gun_tick', 'gun_flush')]
    res = dict(
        shots=[(s['tick'] - T0, s['shooter'], s['type']) for s in shots],
        gun=[(t - T0, hex(i), sl, k) for t, i, sl, k in gun],
        match=[(t, i, sl, k) for t, i, sl, k in gun] == pred,
        pred_only=[(t - T0, hex(i), sl, k) for t, i, sl, k in pred if (t, i, sl, k) not in gun],
        seen_only=[(t - T0, hex(i), sl, k) for t, i, sl, k in gun if (t, i, sl, k) not in pred],
        other=other, overflow=('OVERFLOW' in sh) or ('OVERFLOW' in sf), script_trace=trace[:60])
    log(f'[{tag}]', res)
    return res


def run(e, log):
    res = {}
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    install_hooks(e, log)
    L = e.leader()
    others = [m for m in range(4) if m != L]
    m = e.find_obj(MON)
    ma = e.obj_addr(m)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    ids = {k: e.find_obj(k) for k in (BODY, BARREL, PISTOL, BODY0, BARREL0)}
    log('leader', L, 'others', others, 'monster', m, 'items', ids)
    lvl = lambda k: e.rd(e.ctrl(k), 0x60).hex()
    # A: burst alone
    give(e, L, ids[BODY], 0); give(e, L, ids[BARREL], 1)
    e.wait_ticks(5)
    ctrl0 = lvl(L)
    res['A'] = volley(e, log, 'A burst alone', [L], m, 100)
    res['A_ctrl_changed'] = [(i, ctrl0[2 * i:2 * i + 2], lvl(L)[2 * i:2 * i + 2]) for i in range(0x60)
                             if ctrl0[2 * i:2 * i + 2] != lvl(L)[2 * i:2 * i + 2]]
    log('A ctrl bytes changed (offset, before, after)', res['A_ctrl_changed'])
    # B: burst (leader) + pistol (another member)
    P = others[0]
    give(e, P, ids[PISTOL], 0)
    e.wait_ticks(5)
    res['B'] = volley(e, log, 'B burst+pistol', [L, P], m, 300, delay=2)
    # C: tflame on others[1]; burst on the lower-index member others[0] (pistol moved to others[2])
    F, B0, P2 = others[1], others[0], others[2]
    for k in range(17):
        e.w16(e.ctrl(L) + 8 + 2 * k, 0xFFFF)
        e.w16(e.ctrl(P) + 8 + 2 * k, 0xFFFF)
    give(e, B0, ids[BODY], 0); give(e, B0, ids[BARREL], 1)
    give(e, P2, ids[PISTOL], 0)
    give(e, F, ids[BODY0], 0); give(e, F, ids[BARREL0], 1)
    e.wait_ticks(5)
    log('C roles: tflame', F, 'burst', B0, 'pistol', P2, 'hands', [slots(e, k)[:2] for k in range(4)])
    res['C'] = {}
    for k in range(6):
        res['C'][f'flame+burst d{k}'] = volley(e, log, f'C tflame({F})+burst({B0}) delay {k}', [F, B0], m, 60, delay=k)
        e.wait_ticks(10)
        res['C'][f'flame+pistol d{k}'] = volley(e, log, f'C tflame({F})+pistol({P2}) delay {k}', [F, P2], m, 60, delay=k)
        e.wait_ticks(10)
    # D: tflame on the lowest-index member, burst on a higher one (same-tick shot after a tflame shot)
    for k in range(4):
        for j in range(17):
            e.w16(e.ctrl(k) + 8 + 2 * j, 0xFFFF)
    F2, B2 = 0, 1
    give(e, F2, ids[BODY0], 0); give(e, F2, ids[BARREL0], 1)
    give(e, B2, ids[BODY], 0); give(e, B2, ids[BARREL], 1)
    e.wait_ticks(5)
    log('D roles: tflame', F2, 'burst', B2, 'hands', [slots(e, k)[:2] for k in range(4)])
    res['D'] = {}
    for k in range(4):
        res['D'][f'd{k}'] = volley(e, log, f'D tflame({F2})+burst({B2}) delay {k}', [F2, B2], m, 60, delay=k)
        e.wait_ticks(10)
    res['hooks_intact'] = hooks_intact(e)
    log('hooks intact', res['hooks_intact'])
    e.shot('end-c.png')
    return res
