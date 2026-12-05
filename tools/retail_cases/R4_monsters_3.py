"""R4-monsters 3: does taking the wall torch that lights a held light-bound monster's patch free it?
Retail level 2 installed as level 1 (testmap.Level.from_retail). Rat $2F23 (box (54,32) 9x15, lit
patch x 59-62, y 39-45 from wall torch 11688 = $2DA8 at (62.88,42.5)) is poked into the patch at
(60.5,44.5), state 3 (as a held rat after its drift, R3_monsters_1). Every other monster is hidden
and parked. The party starts at (53,44), inside the room but outside the box (x >= 54); the room's west door
(tsdoor 11084/11085 at x 52) is locked, so the party can't leave the room.
Phase A (control, R4_A ticks): torch on the wall; the rat should stay in the lit cells.
Phase B: member 0 walks to the torch and takes it from the wall (cmd take); the torch is then put
out by clearing its lit bit +0x15 bit 6 (what the panel-button hold does, party.md; R4_OUT=0 keeps
it lit) and member 0 walks back to R4_RET (default (53.25,44.25)). While any member is inside the box the rat's
scan countdown +0x2A is held at 250 (no scan), so the party's visit doesn't start a chase.
Phase C (R4_C ticks): the rat with the torch gone: cells visited, dark cells, +0x07 bit 6."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _r4_monsters import hide_others, LightTrack
from _monsters import snap, fmt, light_at, LIGHT_DIRTY

RAT = 0x2F23
TORCH = 0x2DA8
A_T = int(os.environ.get('R4_A', 3000))
C_T = int(os.environ.get('R4_C', 8000))
BOX = (54, 32, 9, 15)


def level():
    lv = Level.from_retail(2)
    lv.start = (53, 44)
    return lv


def in_box(x, y):
    return BOX[0] * 256 <= x < (BOX[0] + BOX[2]) * 256 and BOX[1] * 256 <= y < (BOX[1] + BOX[3]) * 256


def run(e, log):
    seed = os.environ.get('R4_SEED')
    if seed:
        e.w32(0x35376, int(seed, 16))
    hidden, parked = hide_others(e, {RAT})
    ri = e.find_obj(RAT)
    ti = e.find_obj(TORCH)
    ra = e.obj_addr(ri)
    e.w16(ra + 2, 60 * 256 + 0x80)
    e.w16(ra + 4, 44 * 256 + 0x80)
    e.w8(ra + 0x29, 3)
    e.w8(ra + 0x28, 4)
    e.w16(LIGHT_DIRTY, 1)
    e.wait_ticks(3)
    log(f'hid {len(hidden)} parked {len(parked)}; rat idx {ri}: {fmt(snap(e, ri))}; torch idx {ti} '
        f'{e.obj(ti).hex()}; party {[e.pos(m) for m in range(4)]} hands {[e.hand(m) for m in range(4)]}')
    out = {}
    lit0 = [[light_at(e, x, y) for x in range(54, 63)] for y in range(32, 47)]
    log('box light before: ' + ' / '.join(''.join('.12#'[v] for v in row) for row in lit0))
    tr = LightTrack(e, log, [RAT])
    # phase A
    while tr.poll() < A_T:
        e.wait_ticks(10)
    out['A'] = tr.summary()
    log('A', out['A'])

    # phase B
    def hold_scan():
        if any(in_box(*struct.unpack('>HH', e.rd(e.obj_addr(m) + 2, 4))) for m in range(4)):
            e.w8(ra + 0x2A, 250)
            return True
        return False

    tB = e.ticks()
    e.issue(lambda: e.walk(0, 61.5, 41.5), 0)
    e.wait_until(lambda: (hold_scan(), abs(e.pos(0)[0] - 61.5) < 0.3 and abs(e.pos(0)[1] - 41.5) < 0.3)[1],
                 timeout=120)
    log(f't{e.ticks()} member 0 at {e.pos(0)}')
    ok = e.issue(lambda: e.take(0, ti), 0)
    e.wait_until(lambda: (hold_scan(), e.hand(0) == ti)[1], timeout=60)
    log(f't{e.ticks()} take issued {ok}; hand0 {e.hand(0)} torch {e.obj(ti).hex()} rat {fmt(snap(e, ri))}')
    out['took'] = e.hand(0) == ti
    if os.environ.get('R4_OUT', '1') == '1':
        ta = e.obj_addr(ti)
        e.w8(ta + 0x15, e.r8(ta + 0x15) & ~0x40)
        e.w16(LIGHT_DIRTY, 1)
    RET = tuple(float(v) for v in os.environ.get('R4_RET', '53.25,44.25').split(','))
    e.issue(lambda: e.walk(0, *RET), 0)
    e.wait_until(lambda: (hold_scan(), not hold_scan())[1], timeout=120)
    e.wait_ticks(20)
    log(f't{e.ticks()} party out {[e.pos(m) for m in range(4)]}; phase B took {e.ticks() - tB} ticks; '
        f'rat {fmt(snap(e, ri))}')
    lit1 = [[light_at(e, x, y) for x in range(54, 63)] for y in range(32, 47)]
    log('box light after: ' + ' / '.join(''.join('.12#'[v] for v in row) for row in lit1))
    out['box_lit_after'] = sum(1 for row in lit1 for v in row if v)
    # phase C
    tr.reset()
    old_patch = {(x, y) for y in range(32, 47) for x in range(54, 63) if lit0[y - 32][x - 54]}
    outside = set()
    while tr.poll() < C_T:
        d = snap(e, ri)
        c = (d['x'] >> 8, d['y'] >> 8)
        if c not in old_patch:
            outside.add(c)
        e.wait_ticks(10)
    out['C'] = tr.summary()
    out['C_cells_outside_old_patch'] = len(outside)
    out['party_end'] = [e.pos(m) for m in range(4)]
    log('C', out['C'], 'outside old patch', len(outside))
    return out
