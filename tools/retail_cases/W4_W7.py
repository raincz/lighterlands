"""W4 + W7: the head lamp. Setup: on level 11 the charged battery 11240 is put into the leader's
inventory slot 2 (give), and after the transit that member is made leader again (portrait click); the party is moved to level index 4 (file 05), pod room x 25-29,
y 23-39, at (27.5, 25.5) (sw_amiga_emu.goto). Pod 11101 is at (28.75, 23.75), pod 11098 at
(27.75, 28.75).
The lamp is switched on for real: the mouse button held on the panel figure's head (panel button
6, handler $C084 -> $C0CC after > 30 interrupt calls). W7: the beam target ctrl +0xA6 and the beam
point +0xA2 are logged while the mouse moves in examine mode ($A, the head), attack mode (6, left
arm), walk mode (2, right arm), and while the leader walks. W4: the mouse is put on the pod's
cell in examine mode and the pod record and any new type-58 object are logged per tick."""
import time, struct
from _shadoworlds import give, make_leader

BAT = 11240
PODS = (11101, 11098, 11099, 11100)
HEAD, LARM, RARM = (395, 385), (370, 405), (412, 420)


def beam(e, L):
    c = e.ctrl(L)
    a2 = e.rd(c + 0xA2, 4); a6 = e.rd(c + 0xA6, 4)
    return (a2[0] + a2[1] / 256, a2[2] + a2[3] / 256), (a6[0] + a6[1] / 256, a6[2] + a6[3] / 256)


def lamp(e, L):
    return bool(e.r8(e.ctrl(L) + 0x2A) & 0x80)


def scan_mouse(e, log, L, tag, pts):
    out = []
    for (wx, wy) in pts:
        e.point(wx, wy)
        e.wait_ticks(4)
        b2, b6 = beam(e, L)
        out.append(((wx, wy), b6, b2))
    log(f'[{tag}] mode {e.r16(0xFA3C)}: (screen pt, target a6 cell, beam a2 cell) ' + ' '.join(f'{p}->{t}/{b}' for p, t, b in out))
    return out


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 25.5, log=log)
    e.wait_ticks(30)
    make_leader(e, L, log)          # the battery's holder leads (portrait click)
    L = e.leader()
    res = {}
    log('lamp before', lamp(e, L), 'beam', beam(e, L), 'mode', e.r16(0xFA3C))
    # hold the head button
    e.point(*HEAD)
    e.button(1, down=True); time.sleep(2.0); e.button(1, down=False)
    e.wait_ticks(5)
    res['lamp_after_hold'] = lamp(e, L)
    log('lamp after holding the head button', lamp(e, L), 'beam', beam(e, L), 'mode', e.r16(0xFA3C))
    e.shot('lamp-on.png')
    grid = [(x, y) for y in (150, 200, 250, 300) for x in (200, 300, 400, 500, 600)]
    res['mode_after_hold'] = scan_mouse(e, log, L, 'after hold', grid)
    e.click_win(*HEAD); e.wait_ticks(5)
    res['examine'] = scan_mouse(e, log, L, 'examine (head)', grid)
    e.click_win(*LARM); e.wait_ticks(5)
    res['attack'] = scan_mouse(e, log, L, 'attack (left arm)', grid)
    e.click_win(*RARM); e.wait_ticks(5)
    res['walk'] = scan_mouse(e, log, L, 'walk (right arm)', grid)
    # walking leader
    e.walk(27.5, 34.5, L)
    tr = []
    T = e.ticks()
    while e.ticks() - T < 80:
        tr.append((e.ticks() - T, tuple(round(v, 2) for v in e.pos(L)), beam(e, L)))
        time.sleep(0.05)
    log('[walking] (tick, pos, (beam, target))', tr[::4])
    res['walking'] = tr[::4]
    e.shot('walked.png')
    e.walk(27.5, 25.5, L); e.wait_ticks(80)
    # W4: find a screen point whose examine-mode target is a pod cell
    e.click_win(*HEAD); e.wait_ticks(5)
    pods = {p: e.find_obj(p) for p in PODS}
    cells = {p: tuple(int(v) for v in e.pos(i)) for p, i in pods.items()}
    log('pods', {p: (i, cells[p], e.obj(i).hex()) for p, i in pods.items()})
    target = None
    for wy in range(120, 340, 8):
        for wx in range(80, 700, 10):
            e.point(wx, wy)
            time.sleep(0.03)
            b2, b6 = beam(e, L)
            c = (int(b6[0]), int(b6[1]))
            for p, cc in cells.items():
                if c == cc:
                    target = (p, wx, wy)
                    break
            if target:
                break
        if target:
            break
    log('pointer on pod', target, 'beam', beam(e, L))
    if not target:
        return res
    p = pods[target[0]]
    T = e.ticks()
    trace, last, alien = [], None, None
    while e.ticks() - T < 300:
        r = e.obj(p)
        v = (r[0:2].hex(), r[0x0A:0x0C].hex(), r[0x10:0x16].hex(), r[0x1C:0x20].hex(), r[0x28:0x30].hex(), lamp(e, L))
        if v != last:
            trace.append((e.ticks() - T,) + v); last = v
        if alien is None:
            for i, rr in e.all_objs():
                if struct.unpack('>h', rr[:2])[0] == 58:
                    alien = (e.ticks() - T, i, rr.hex())
                    e.shot('alien.png')
        time.sleep(0.003)
    for t in trace[:50]:
        log('   pod', t)
    log('alien', alien)
    res['pod'] = dict(pod=target[0], trace=trace[:50], alien=alien)
    if alien:
        i = alien[1]
        sh = []
        T = e.ticks()
        seen = {k: rr[:2] for k, rr in e.all_objs()}
        while e.ticks() - T < 600:
            for k, rr in e.all_objs():
                t = struct.unpack('>h', rr[:2])[0]
                if t in (28, 67, 70, 72) and seen.get(k) != rr[:2]:
                    sh.append((e.ticks() - T, t))
                seen[k] = rr[:2]
            for k in range(4):
                if 0 < e.r16(e.obj_addr(k) + 0x20) < 150:
                    e.w16(e.obj_addr(k) + 0x20, 250)
            time.sleep(0.005)
        ra = e.obj(i)
        log('alien after 600 ticks', ra.hex(), 'shots seen', sh)
        res['alien_shots'] = sh
        res['alien_rec'] = ra.hex()
        e.shot('alien-later.png')
    return res
