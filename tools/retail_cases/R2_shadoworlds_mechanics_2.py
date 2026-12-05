"""R2-2: can the leader's beam target (ctrl +0xA6/+0xA8) be put on a cell the leader can't see?
cursor_examine $C3A8 and cursor_attack_use $C534 convert the pointer to a map cell (sub_e666) and
call beam_set_target $DE30 only if bit 7 of the cell's map_slots byte (light plane + [$3E438],
`btst #7,(a0,d7.w)` at $C3E0/$C576) is set: the visibility set (party.md).
Setup: the party is moved (real transit) to file 05's corridor at (27.5, 19.5), north of the closed
pod-room door 10598 (edge at y 23.0, x 27) and pod 11101 (cell (28, 23)). The cursor is put into
examine mode by a short click on the panel figure's head (verified at $FA3C; poke fallback). The
real pointer then sweeps the whole map view (game pointer grid, step 6 px); after each move the
leader's +0xA6 cell is recorded. The cells reached are compared with the visible bits (map_slots
bit 7). Then the door is opened by its gate event (action 4) and the sweep repeated."""
import time
from _r2_shadoworlds_mechanics import hp
from _r1_shadoworlds_mechanics import slow_r8

CMODE = 0xFA3C
HEAD = (395, 385)


def vis(e, x, y):
    a = e.r32(0x3E42C) + e.r16(0x3C9B8 + 2 * y) + x + e.r16(0x3E438)
    return bool(slow_r8(e, a) & 0x80)


def visible_set(e, cx, cy, r=9):
    return {(x, y) for y in range(max(0, cy - r), cy + r + 1) for x in range(max(0, cx - r), cx + r + 1)
            if vis(e, x, y)}


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


def sweep(e, L, log, tag):
    c = e.ctrl(L)
    cells = {}
    for gy in range(4, 142, 6):
        for gx in range(0, 332, 6):
            keep(e)
            if not e.mouse_to(gx, gy, tol=2, tries=15):
                continue
            t = e.ticks()
            e.wait_until(lambda: e.ticks() - t >= 2, timeout=5, poll=0.01)
            a6 = (e.r8(c + 0xA6), e.r8(c + 0xA8))
            cells.setdefault(a6, (gx, gy))
    lx, ly = (int(v) for v in e.pos(L))
    vs = visible_set(e, lx, ly)
    reached = set(cells)
    log(f'[{tag}] leader cell {(lx, ly)} cursor mode {e.r16(CMODE)}; cells reached {len(reached)}; visible {len(vs)}')
    log(f'  reached but not visible: {sorted(reached - vs)}')
    log(f'  visible but not reached: {sorted(vs - reached)}')
    rows = []
    for y in range(ly - 8, ly + 9):
        rows.append(''.join(('R' if (x, y) in reached else 'v') if (x, y) in vs else ('r' if (x, y) in reached else '.')
                            for x in range(lx - 8, lx + 9)))
    for r in rows:
        log('   ', r)
    return dict(reached=sorted(reached), not_visible=sorted(reached - vs), vis_count=len(vs),
                pod_cell_reached=(28, 23) in reached, pod_cell_visible=(28, 23) in vs, grid=rows)


def run(e, log):
    e.goto(4, 27.5, 19.5, log=log)
    e.wait_ticks(10)
    L = e.leader()
    e.click_win(*HEAD)
    e.wait_ticks(5)
    log('cursor mode after head click', e.r16(CMODE))
    if e.r16(CMODE) != 0xA:
        e.w16(CMODE, 0xA); log('poked cursor mode $A')
    res = {'closed': sweep(e, L, log, 'door closed')}
    e.shot('c2-closed.png')
    e.event(10598, 4)
    e.wait_ticks(40)
    d = e.obj(e.find_obj(10598))
    log('door record', d.hex())
    res['open'] = sweep(e, L, log, 'door open')
    e.shot('c2-open.png')
    return res
