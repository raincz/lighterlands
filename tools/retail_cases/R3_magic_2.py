"""R3_magic_2: do the free-roaming level-6 monsters use teleporter 10698 (to level 7) in play?
(docs/magic.md "Needs an emulator": level-6 roamers and teleporter 10698.)

Level: retail level 6 installed as level 1 (Level.from_retail(6)); its teleporter 10698 at (32.5,1.5)
keeps its destination (level 7, (33.625,32.375)), so a monster it takes gets +0x1B = 6.
Setup: the party starts at the level-5 stairs' arrival cell (34,58) and is walled into that cell
(four map edge walls), so no monster sees or chases it; the rest of level 6 is untouched.
The game then runs in warp for up to TICKS game ticks. Every ~25 ticks every creature's position,
+0x1B and HP is sampled; logged: any +0x1B change, any position jump > 2 cells in one sample (a
teleporter), the closest approach of each free roamer (+0x14 = 0) to 10698, and visits to the
teleporter cell. Run 1 (40000 ticks) had level 6's own teleporters still pointing at
retail slot 6 (a from_retail pitfall), so 6 roamers vanished there; they are re-pointed to level 1 now. Also peeks $24-$27 (the byte an unset module pointer makes the area effect read)."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r3_magic import *  # noqa
from testmap import TYPE

TICKS = int(os.environ.get("R3M2_TICKS", 80000))
WALL_S = 1500
TELE = (32.5, 1.5)
CREATURES = {TYPE[n] for n in ('monster1', 'monster2', 'monster3', 'monster4', 'monster5', 'monster6',
                               'monster7', 'tmummy', 'trat', 'tfireman', 'tvalk', 'tanubis', 'tlyncher')}


def level():
    lv = Level.from_retail(6)
    lv.start = (34, 58)
    lv.wall_n(34, 58); lv.wall_n(34, 59); lv.wall_w(34, 58); lv.wall_w(35, 58)
    # harness fix: from_retail keeps the absolute destination level of level 6's own teleporters
    # and pits (+0x12 = 5), which would now send to the emptied slot 6; point them at level 1.
    for i, r in enumerate(lv.objects):
        t = struct.unpack('>h', r[:2])[0]
        if (t if t >= 0 else ~t) in (TYPE['ttele'], TYPE['tpit']) and struct.unpack('>H', r[0x12:0x14])[0] == 5:
            lv.objects[i] = rec(r, x12=0)
    return lv


def creatures(e):
    n = e.nobj()
    t = e.rd(OBJ, 0x30 * n)
    out = {}
    for i in range(4, n):
        r = t[0x30 * i:0x30 * i + 0x30]
        ty = struct.unpack('>h', r[:2])[0]
        if ty in CREATURES:
            x, y = struct.unpack('>HH', r[2:6])
            out[struct.unpack('>H', r[0x26:0x28])[0]] = (ty, x / 256, y / 256, r[0x1B], struct.unpack('>H', r[0x20:0x22])[0],
                                                         r[0x14])
    return out


def run(e, log):
    res = dict(low_bytes_24_27=e.rd(0x24, 4).hex())
    t_start, w0 = e.ticks(), time.time()
    first = creatures(e)
    res['creatures_at_start'] = {k: v for k, v in first.items()}
    roam = [k for k, v in first.items() if v[5] == 0]
    res['free_roamers'] = roam
    closest = {k: (99.0, None) for k in roam}
    on_tele = {}
    events = []
    prev = first
    samples = 0
    while e.ticks() - t_start < TICKS and time.time() - w0 < WALL_S:
        e.wait_ticks(25)
        cur = creatures(e)
        tk = e.ticks() - t_start
        samples += 1
        for k, v in cur.items():
            p = prev.get(k)
            if p is None:
                continue
            if v[3] != p[3] or abs(v[1] - p[1]) + abs(v[2] - p[2]) > 2:
                events.append((tk, k, p, v)); log('event', tk, k, p, v)
            if k in closest:
                d = max(abs(v[1] - TELE[0]), abs(v[2] - TELE[1]))
                if d < closest[k][0]:
                    closest[k] = (round(d, 2), tk)
                if int(v[1]) == 32 and int(v[2]) == 1:
                    on_tele.setdefault(k, []).append(tk)
        for k in prev:
            if k not in cur:
                events.append((tk, k, prev[k], None)); log('gone', tk, k, prev[k])
        prev = cur
        if samples % 200 == 0:
            log('t', tk, 'wall', round(time.time() - w0), 'closest', sorted(closest.items(), key=lambda kv: kv[1][0])[:5])
    res['ticks_run'] = e.ticks() - t_start
    res['wall_s'] = round(time.time() - w0)
    res['events'] = events
    res['closest_to_10698'] = closest
    res['on_tele_cell'] = on_tele
    res['creatures_at_end'] = prev
    e.shot('end.png')
    return res
