"""S8: WATERBALL vs FIREBALL on a fire monster (tfireman). Setup pokes: caster magic level 4,
party HP raised; the fireman is a retail record kept on its cell (territory 1x1, aggression 0,
sight 1) with HP 900. Alternating casts (commands as the UI builds them), each scroll recharged
between casts (setup). Each ball's last flight position and the monster's HP drop are recorded.
Expected at L 4, p 50: fireball 84, waterball 54 (no element modifier)."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(penned(retail_record('tfireman'), 17.5, 12.5, 900, 0x7E01))
    lv.add(scroll(0, 0x7F01), 6.5, 8.5)
    lv.add(scroll(7, 0x7F02), 6.5, 9.5)
    return lv


def shoot(e, log, sc, mon, ball_type):
    e.w8(addr(sc) + 0x1E, 50)
    give(e, 0, sc)
    h0 = hp(e, mon)
    mp = pos(e, mon)
    t0 = e.ticks(); w0 = time.time()
    cast(e, 0, *mp, sc)
    last, ball = None, None
    while e.ticks() - t0 < 90 and time.time() - w0 < 30:
        b = find_type(e, ball_type)
        if b:
            ball = b[0]
            last = (pos(e, ball), e.obj(ball)[0x10:0x12].hex())
        if hp(e, mon) != h0:
            e.wait_ticks(3)
            break
        e.wait_until(lambda: True, timeout=0.01, poll=0.003)
    d = h0 - hp(e, mon)
    r = dict(power=None, dmg=d, ball_last=last, monster=pos(e, mon), monster_at_cast=mp)
    log(r)
    return r


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    log('\n'.join(e.objs()))
    mon = e.find_obj(0x7E01)
    # the leader walks away from the formation first, so no member is in the line of fire
    e.command(0, 0, cell(12.5), cell(12.5))
    e.wait_until(lambda: pos(e, 0) == (12.5, 12.5), timeout=30, poll=0.05)
    res_pos = pos(e, 0)
    fb, wb = e.find_obj(0x7F01), e.find_obj(0x7F02)
    res = {'module_+25': None, 'fire': [], 'water': [], 'caster_pos': res_pos}
    mod = e.r32(addr(mon) + 0x0C)
    res['module_+25'] = f'{e.r8(mod + 0x25):02x}'
    for k in range(3):
        res['fire'].append(shoot(e, log, fb, mon, 17)); e.wait_ticks(30)
        res['water'].append(shoot(e, log, wb, mon, 44)); e.wait_ticks(30)
    e.shot('end.png')
    return res
