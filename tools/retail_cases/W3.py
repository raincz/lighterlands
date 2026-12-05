"""W3: a ranged monster's approach. Level index 0 (file 01): android tanubis 10195 (+0x07 bit 7,
territory x 50-62, y 46-50, attack 40) in the room x 40-62, y 47-52. The party is moved into the
territory at (52.5, 48.5) (sw_amiga_emu.goto) and stands still. Setup pokes: party HP held at
>= 150 (+0x20) so nobody dies. Logged every tick: the monster's position, AI state +0x29,
countdown +0x28, its projectiles (new objects of shot types), and its distance to the party.
Control: the same with the monster's +0x07 bit 7 cleared (a melee-only chaser)."""
import time, struct, math

MON = 10195
PROJ = {28, 67, 70, 72}


def watch(e, log, m, n, tag):
    a = e.obj_addr(m)
    T = e.ticks()
    seen = {(i, struct.unpack('>h', r[:2])[0]) for i, r in e.all_objs()}
    steps, shots, states, hist = 0, [], {}, []
    lastpos, lastt, last_st = None, None, None
    while e.ticks() - T < n:
        for k in range(4):
            if 0 < e.r16(e.obj_addr(k) + 0x20) < 150:
                e.w16(e.obj_addr(k) + 0x20, 250)
        t = e.ticks() - T
        if t != lastt:
            r = e.obj(m)
            pos = struct.unpack('>HH', r[2:6])
            st = r[0x29]
            states[st] = states.get(st, 0) + 1
            if lastpos and pos != lastpos:
                steps += 1
            if st != last_st:
                hist.append((t, st, round(pos[0] / 256, 2), round(pos[1] / 256, 2)))
                last_st = st
            lastpos, lastt = pos, t
        now = {(i, struct.unpack('>h', rr[:2])[0]) for i, rr in e.all_objs()}
        for k in now - seen:
            if k[1] in PROJ:
                shots.append((t, k[1]))
        seen |= now
        time.sleep(0.003)
    px = sum(e.pos(k)[0] for k in range(4)) / 4
    py = sum(e.pos(k)[1] for k in range(4)) / 4
    mx, my = e.pos(m)
    log(f'[{tag}] {n} ticks: steps {steps}, states {states}, shots {len(shots)} {shots[:20]}')
    log(f'[{tag}] final monster ({mx:.2f},{my:.2f}) party ({px:.2f},{py:.2f}) dist {math.hypot(mx - px, my - py):.2f}')
    for h in hist[:80]:
        log('   ', h)
    e.shot(f'{tag}.png')
    return dict(steps=steps, states=states, shots=len(shots), shot_ticks=[s[0] for s in shots][:40],
                end_dist=round(math.hypot(mx - px, my - py), 2), state_changes=hist[:60])


def run(e, log):
    e.goto(0, 52.5, 48.5, log=log)
    m = e.find_obj(MON)
    a = e.obj_addr(m)
    log('monster', e.obj(m).hex(), 'party', [e.pos(k) for k in range(4)])
    res = {'ranged': watch(e, log, m, 600, 'ranged')}
    # control: reset the monster to its start, clear 'may fire'
    e.w16(a + 2, int(59.625 * 256)); e.w16(a + 4, int(47.625 * 256))
    e.w8(a + 7, e.r8(a + 7) & 0x7F)
    res['melee_control'] = watch(e, log, m, 600, 'control')
    return res
