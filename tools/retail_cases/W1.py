"""W1: Shadoworlds hub (level 3, file 04) elevator to level 2: pull brick 10583 from inside the
elevator and watch door 10582 (tnsdoor, gate 'off' delay 16, revert-on-release) and teleporters
10584/10585 (show, delay 24) tick by tick until the party jumps.
Setup: party moved into the elevator (62, 3.5) with sw_amiga_emu.goto; the pull is a real operate."""
import time, struct

BRICK, DOOR, TELES = 10583, 10582, (10584, 10585)


def run(e, log):
    e.goto(3, 62.0, 3.5, log=log)
    e.wait_ticks(40)
    e.shot('elevator.png')
    b, d = e.find_obj(BRICK), e.find_obj(DOOR)
    ts = [e.find_obj(t) for t in TELES]
    log('door before', e.obj(d).hex())
    e.set_warp(False)
    brick0 = e.obj(b)[0x0A:0x16]
    e.command(3, e.leader(), int(62.5 * 256), int(3.5 * 256), b)
    while e.obj(b)[0x0A:0x16] == brick0:
        time.sleep(0.002)
    T = e.ticks()
    log(f'pull at t{T}')
    last, hist, shots = None, [], 0
    while e.level() == 3 and e.ticks() - T < 80:
        r = e.obj(d)
        v = (r[0:2].hex(), r[0x0a:0x0c].hex(), r[0x14:0x16].hex(), r[0x1c:0x1e].hex(),
             [e.s16(e.obj_addr(t)) for t in ts])
        if v != last:
            log(f'T+{e.ticks() - T}: door type {v[0]} frame {v[1]} flags {v[2]} +1c {v[3]} teles {v[4]}')
            hist.append((e.ticks() - T, v))
            last = v
            if shots < 12:
                e.shot(f'T{e.ticks() - T:03}.png'); shots += 1
        time.sleep(0.003)
    log(f'level now {e.level()} at T+{e.ticks() - T}')
    return dict(history=[(t, v[1], v[2], v[4]) for t, v in hist], jumped_at=e.ticks() - T, level=e.level())
