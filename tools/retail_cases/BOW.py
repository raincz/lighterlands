"""BOW: what the party's bow volley shows, tick by tick (combat.md, Party animation scripts; the
bow script $11). Setup as C10: a retail bow (15/15 charges... raised to 60 here), a still monster4
(AI period $60, 999 HP). Member 0 takes the bow and attacks (real cmd 6). Every game tick the
member's facing (+0x08), frame (+0x0A), script/entry (+0x1C/+0x1D) and tick period/countdown
(+0x10/+0x11) are logged on change, with the arrows (tmissile) appearing. The monster is moved
from due east to north-east (east quarter, diagonal facing) and then south-west of the member,
so the volley re-aims (`party_bow_reaim` `$1074A`) at a diagonal and at another quarter. A
screen shot is taken at the first bow pose of each leg (bow-<leg>.png)."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, take, pos


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(retail_record('tbow'), 13.5, 17.5, x26=0x7F01, x14=(0, 1), x15=(0, 1), x1e=(60, 1), x1f=(60, 1))
    lv.add(monster(MONSTER4, 20.5, 17.5, 999, 0x7F02, period=0x60, box=(18, 12, 8, 10)))
    return lv


def missiles(e):
    out = set()
    n = e.nobj()
    t = e.rd(e.obj_addr(0), 0x30 * n)
    for i in range(4, n):
        if struct.unpack('>h', t[0x30 * i:0x30 * i + 2])[0] == 28:
            out.add(i)
    return out


def run(e, log):
    bi, mi = e.find_obj(0x7F01), e.find_obj(0x7F02)
    ok = take(e, 0, bi, log)
    e.command(0, 0, 0xD80, 0x1180)
    e.wait_ticks(40)
    e.set_warp(False)
    a0, ma = e.obj_addr(0), e.obj_addr(mi)
    mx, my = pos(e, mi)
    log(f't{e.ticks()} member at {pos(e, 0)} monster at {(mx, my)}; attack')
    e.command(6, 0, mx, my, mi)
    t0 = e.ticks()
    rows = []
    last = None
    seen = set()
    legs = [(0, 'east', None), (110, 'northeast', (0x1580, 0x0D80)), (220, 'southwest', (0x0980, 0x1580))]
    li = 0
    shot_leg = set()
    while e.ticks() - t0 < 330:
        t = e.ticks() - t0
        if li < len(legs) and t >= legs[li][0]:
            if legs[li][2]:
                e.w16(ma + 2, legs[li][2][0]); e.w16(ma + 4, legs[li][2][1])
                log(f't+{t} monster moved to {legs[li][2]} ({legs[li][1]})')
            li += 1
        r = e.rd(a0, 0x30)
        st = (r[8], struct.unpack('>H', r[0xA:0xC])[0], r[0x1C], r[0x1D], r[0x10], r[0x11])
        if st != last:
            rows.append((t,) + st)
            log(f't+{t:3} facing {st[0]} frame {st[1]:3} (${st[1]:02x}) script ${st[2]:02x} entry {st[3]:2} period {st[4]} count {st[5]}')
            last = st
            leg = legs[li - 1][1]
            if st[1] in (0x49, 0x4C, 0x4F, 0x52) and leg not in shot_leg:
                shot_leg.add(leg)
                e.shot(f'bow-{leg}.png')
        m = missiles(e)
        for i in sorted(m - seen):
            log(f't+{t:3} arrow {i}')
        seen |= m
        time.sleep(0.002)
    return {'took': ok, 'rows': rows}
