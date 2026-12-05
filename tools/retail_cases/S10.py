"""S10: FIREBALL into an active (visible) teleporter. A retail ttele record made visible (type 20,
+0x14 0, lit as the level-5 visible ones) at (16.5, 13.5) with destination (16.5, 24.5) on this
level. The leader first walks away from the formation (so no member is in the line of fire), then
casts east along y 13.5 (command 8 as the UI builds it). Setup pokes: party HP raised."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    tele = retail_record('ttele', level=5, id=10496)
    lv.add(tele, 16.5, 13.5, x12=0, x14=(0, 1), x16=cell(16.5), x18=cell(24.5), x26=0x7E01)
    lv.add(scroll(0, 0x7F01), 6.5, 8.5)
    lv.add(scroll(0, 0x7F02), 6.5, 9.5)
    return lv


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    log('\n'.join(e.objs()))
    e.command(0, 0, cell(12.5), cell(13.5))
    e.wait_until(lambda: pos(e, 0) == (12.5, 13.5), timeout=30, poll=0.05)
    res = {'caster': pos(e, 0)}
    for k, id_ in enumerate((0x7F01, 0x7F02)):
        sc = e.find_obj(id_)
        give(e, 0, sc)
        t0, w0 = e.ticks(), time.time()
        cast(e, 0, 20.5, 13.5, sc)
        track, ball, last = [], None, None
        while e.ticks() - t0 < 150 and time.time() - w0 < 40:
            b = find_type(e, 17)
            if b:
                ball = b[0]
            if ball is not None:
                r = e.obj(ball)
                st = (struct.unpack('>h', r[:2])[0], pos(e, ball), r[0x09], f'{r[0x14]:02x}', r[0x10])
                if st != last:
                    track.append((e.ticks() - t0,) + st); last = st
                if st[0] == -1:
                    break
            e.wait_until(lambda: True, timeout=0.01, poll=0.003)
        for x in track:
            log(k, x)
        res[f'shot{k}'] = track
        e.shot(f'shot{k}.png')
        e.wait_ticks(30)
    return res
