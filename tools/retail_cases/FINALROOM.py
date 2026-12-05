"""Does the final room (level 13, x 41-47, y 27-33) 'light up' when the party enters with light?
Retail level 13 as level 1, night (setup poke of the day phase), monsters hidden. The room's light
grid (map flags bits 0-1) is read with the party outside, inside without light, inside with a
lit torch. Positions are set by poke (the doors are shut), then light_dirty is raised as a member's
cell change would."""
import struct
from testmap import Level, retail_record, TYPE

ROOM = [(x, y) for y in range(26, 35) for x in range(38, 49)]


def level():
    lv = Level.from_retail(13)
    lv.start = (37, 30)
    lv.add('ttorch', 36.5, 31.5, visible=True, loose=True, x26=0x7F01)   # a loose torch to carry
    return lv


def grid(e):
    rows = []
    for y in range(26, 35):
        rows.append(f'{y:2} ' + ''.join('.:#'[e.light_at(x, y)] if e.light_at(x, y) < 3 else '?' for x in range(38, 49)))
    return '\n'.join(rows)


def counts(e):
    c = [0, 0, 0, 0]
    for x, y in ROOM:
        if 41 <= x <= 47 and 27 <= y <= 33:
            c[e.light_at(x, y)] += 1
    return c


def night(e):
    e.w16(0x358C8, 3); e.w16(0x358CE, 16000); e.w16(0x33070, 1); e.wait_ticks(3)


def put_party(e, x, y):
    for k in range(4):
        e.wr(e.obj_addr(k) + 2, struct.pack('>HH', int((x + 0.25 * (k % 2)) * 256), int((y + 0.25 * (k // 2)) * 256)))
    e.w16(0x33070, 1); e.wait_ticks(4)


def run(e, log):
    mons = {TYPE[n] for n in ('monster1', 'monster4', 'tlyncher')}
    for i in range(4, e.nobj()):
        t = e.s16(e.obj_addr(i))
        if t in mons:
            e.w16(e.obj_addr(i), ~t)
    res = {}
    for phase in ('day', 'night'):
        if phase == 'night':
            night(e)
        put_party(e, 37.25, 30.25)
        log(f'{phase}, outside, room cells dark/dim/bright {counts(e)}\n{grid(e)}')
        e.shot(f'{phase}-outside.png'); res[f'{phase}_outside'] = counts(e)
    put_party(e, 43.25, 30.25)
    log(f'night, inside, no light {counts(e)}\n{grid(e)}'); e.shot('night-inside-dark.png')
    res['night_inside_dark'] = counts(e)
    t = e.find_obj(0x7F01)
    e.w8(e.obj_addr(t) + 0x15, e.r8(e.obj_addr(t) + 0x15) | 0x40); e.w8(e.obj_addr(t) + 0x23, 36)
    e.give(0, t); e.w16(0x33070, 1); e.wait_ticks(4)
    log(f'night, inside, lit torch {counts(e)}\n{grid(e)}'); e.shot('night-inside-torch.png')
    res['night_inside_torch'] = counts(e)
    return res
