"""R2-monsters 2: the boxed, light-bound rats (+0x07 = $26, period 2): bite cadence, and does the
light rule keep them away from a party standing in the dark?
Dungeon palette; a loose floor torch at (16.5,17.5) with fuel 99 (light $24 for the whole run)
lights x 13..19 on row 17 (x 19 dim, x 20 dark). The retail rat record $2F23 (level 2: +0x07 $26,
period 2, +0x25 0, sight $10, HP 30, attack 0, damage class 0), its box widened to the room
(corner (8,10), 27 x 15) so the party is inside it; it starts at (17.5,17.5) in the light in its
retail initial state (state 0, +0x28 1, +0x2A 1).
  PHASE=lit:  party start (16,17), in the light: bite cadence (expect 45 game ticks).
  PHASE=edge: party start (20,17), the first dark cell next to the lit (dim) cell 19.
  PHASE=deep: party start (22,17), two cells into the dark.
Logged: every bite (script 2 entry) with the rat's cell and that cell's light, every entry of the
rat into a dark cell, +0x07 bit 6, member HP/FORCE changes. FORCE is topped up to 70 now and then."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
from _monsters import snap, fmt, light_at
from _r1_monsters import PartyMonWatch

RAT = 0x7F02
PHASE = os.environ.get('R2_PHASE', 'lit')
TICKS = int(os.environ.get('R2_T', 6000))
START = dict(lit=(16, 17), edge=(20, 17), deep=(22, 17))[PHASE]


def level():
    lv = Level()
    lv.llist[36:40] = b'\0\0\0\0'
    lv.room(8, 10, 34, 24)
    lv.start = START
    lv.add(retail_record('ttorch'), 16.5, 17.5, x26=0x7F05, x1e=(99, 1), x1f=(99, 1))
    r = retail_record(id=0x2f23)
    lv.add(r, 17.5, 17.5, x26=RAT, x16=(0xFFFF, 2), x1e=(8, 1), x1f=(10, 1), x12=(27, 1), x13=(15, 1),
           visible=True)
    return lv


def run(e, log):
    for y in range(13, 23):
        log(f'light row {y}: ' + ''.join('.12#'[light_at(e, x, y)] for x in range(8, 35)))
    log('party', [(e.pos(m), e.r16(e.obj_addr(m) + 0x20)) for m in range(4)])
    i = e.find_obj(RAT)
    log('rat', fmt(snap(e, i)), e.obj(i).hex())
    seed = os.environ.get('R2_SEED')               # another LFSR state ($35376) for another stream
    if seed:
        e.w32(0x35376, int(seed, 16))
    w = PartyMonWatch(e, log, [RAT], quiet=True)
    refusals = []      # chase (5) -> look (3) edges, with the cell and the RNG low byte
    t0 = e.ticks()
    bites = []
    dark_entries = []
    states = {}
    last_dark = False
    last_scr = None
    first_chase = None
    nchase = 0
    prev_state = None
    while e.ticks() - t0 < TICKS:
        w.poll()
        d = snap(e, i)
        t = e.ticks() - t0
        c = (d['x'] >> 8, d['y'] >> 8)
        L = light_at(e, *c)
        if prev_state == 5 and d['state'] == 3:
            refusals.append((t, c, L, e.r8(0x35379) & 7))
            log(f't+{t} chase -> look at {c} light {L} ({d["x"] / 256:.3f},{d["y"] / 256:.3f})')
        if d['state'] == 5 and prev_state != 5:
            nchase += 1
            if first_chase is None:
                first_chase = t
        prev_state = d['state']
        states[d['state']] = states.get(d['state'], 0) + 1
        if L == 0 and not last_dark:
            dark_entries.append((t, c, d['state'], d['f07']))
            log(f't+{t} rat enters dark cell {c}: {fmt(d)}')
        last_dark = L == 0
        if d['script'] == 2 and last_scr != 2:
            near = min(range(4), key=lambda m: max(abs(e.pos(m)[0] - d['x'] / 256), abs(e.pos(m)[1] - d['y'] / 256)))
            bites.append((t, c, L, d['f07'], d['tgt'], round(d['x'] / 256, 3), round(d['y'] / 256, 3)))
            log(f't+{t} BITE start from {c} light {L} f07 {d["f07"]:02x} tgt {d["tgt"]} at '
                f'({d["x"] / 256:.3f},{d["y"] / 256:.3f}) member pos {e.pos(d["tgt"])}')
        last_scr = d['script']
        if t % 500 < 3:
            for m in range(4):
                e.w8(e.ctrl(m) + 0x52, 70)
        time.sleep(0.003)
    e.shot(f'r2m2_{PHASE}.png')
    gaps = [bites[k][0] - bites[k - 1][0] for k in range(1, len(bites))]
    hits = [ev for ev in w.events if ev[1] == 'member']
    log('bites', len(bites), 'gaps', gaps)
    return dict(phase=PHASE, ticks=TICKS, first_chase=first_chase, chase_entries=nchase, bites=bites[:60],
                nbites=len(bites), gaps=gaps[:60], dark_entries=dark_entries[:40], refusals=refusals[:80], nrefusals=len(refusals), member_changes=len(hits),
                party_end=[(e.pos(m), e.r16(e.obj_addr(m) + 0x20)) for m in range(4)])
