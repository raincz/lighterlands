"""R2-monsters 3: is the light-rule bypass rate the same in pursuit (state 6) as in chase (state 5)?
M1's setup: dungeon palette, a loose floor torch (fuel 99, so it stays at light $24) at (16.5,17.5),
lighting x 13..19 on row 17 (x 19 dim); x 20 is dark. A light-bound Anubis (+0x07 = $24: wants
light, light-sensitive; no ranged bit), harmless, whole-level box.
Each trial puts the Anubis at x 19 + $F0 (the last lit sub-cell position), y 17.5, facing east, so
its next step lands in dark cell 20: exactly one bypass attempt. Fields are written with the tick
countdown held (_r2_monsters.place).
  MODE=pursue: a wall along the north edge of row 15 hides the party (start (28,12)), so line of
               sight fails; the trial state is 6 (pursue), +0x28 = $80.
  MODE=chase:  no wall, party at (28,17) in the dark in plain sight; trial state 5 (chase).
Outcome: escape = the monster stands in cell 20 (state still 6 / 5); refusal = state 3 in cell 19.
Between trials the monster is put back at (17.5,17.5) in state 3 (+0x28 1) for a random 2..17
game ticks, so its own decision draws advance the RNG (an escaped chaser draws nothing; without this
the RNG stood still and every later trial replayed the escape) and trials sample varied phases. Logs the RNG low byte $35379 seen just after each outcome."""
import os, sys, time, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
from _monsters import monster, snap, fmt, show, light_at
from _r2_monsters import place

ID = 0x7F01
MODE = os.environ.get('R2_MODE', 'pursue')
N = int(os.environ.get('R2_N', 300))


def level():
    lv = Level()
    lv.llist[36:40] = b'\0\0\0\0'
    lv.room(8, 10, 34, 24)
    if MODE == 'pursue':
        for x in range(8, 35):
            lv.wall_n(x, 15)
        lv.start = (28, 12)
    else:
        lv.start = (28, 17)
    lv.add(retail_record('ttorch'), 16.5, 17.5, x26=0x7F05, x1e=(99, 1), x1f=(99, 1))
    lv.add(monster('tanubis', 17.5, 17.5, ID, hp=200, f07=0x24, state=3, c28=1, scan=1))
    return lv


def run(e, log):
    for y in range(13, 23):
        log(f'light row {y}: ' + ''.join('.12#'[light_at(e, x, y)] for x in range(8, 35)))
    edge = max(x for x in range(8, 35) if light_at(e, x, 17) != 0)
    log('last lit cell on row 17:', edge, 'light', light_at(e, edge, 17), 'next', light_at(e, edge + 1, 17))
    show(e, [ID])
    i = e.find_obj(ID)
    a = e.obj_addr(i)
    rnd = random.Random(int(os.environ.get('R2_SEED', 1)))
    st = 6 if MODE == 'pursue' else 5
    esc = ref = other = 0
    outcomes = []
    t0 = e.ticks()
    for k in range(N):
        place(e, i, x=edge * 256 + 0xF0, y=cell(17.5), face=2, f07=0x24, per=1, script=0x0100,
              state=st, c28=0x80, tgt=0, cool=0)
        ts = e.ticks()
        res = None
        while e.ticks() - ts < 40:
            d = snap(e, i)
            if (d['x'] >> 8) > edge:
                res = 'E'; break
            if d['state'] != st:
                res = 'R' if d['state'] == 3 else f"S{d['state']}"; break
            time.sleep(0.002)
        rb = e.r8(0x35379)
        if res == 'E':
            esc += 1
        elif res == 'R':
            ref += 1
        else:
            other += 1
            log(f'trial {k}: outcome {res} {fmt(d)}')
        outcomes.append(res or 'T')
        if k % 50 == 0:
            ti = e.find_obj(0x7F05)
            log(f'trial {k} {res} t{e.ticks()} row17 ' + ''.join('.12#'[light_at(e, x, 17)] for x in range(8, 35)) +
                f' torch {e.obj(ti)[:0x30].hex()} rat {fmt(snap(e, i))}')
        if light_at(e, edge, 17) == 0 or light_at(e, edge + 1, 17) != 0:
            time.sleep(0.05)
            if light_at(e, edge, 17) == 0 or light_at(e, edge + 1, 17) != 0:
                log('LIGHT CHANGED', light_at(e, edge, 17), light_at(e, edge + 1, 17)); break
        # let it look / wander a little (fresh RNG phase), then the next trial
        # (an escaped monster in chase draws nothing, so without this the RNG would stand still and
        # every later trial would replay the escape)
        place(e, i, x=cell(17.5), y=cell(17.5), state=3, c28=1, scan=40)
        e.wait_ticks(rnd.randrange(2, 18))
    n = esc + ref
    log(f'{MODE}: {esc} escapes / {n} attempts ({other} other) in {e.ticks() - t0} ticks')
    log(''.join(outcomes))
    return dict(mode=MODE, escapes=esc, refusals=ref, other=other, attempts=n,
                rate=round(esc / n, 4) if n else None, seq=''.join(outcomes), ticks=e.ticks() - t0)
