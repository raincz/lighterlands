"""C12: resurrect a member at an altar. Where does it appear?
Setup: retail altar record (id 10478, north-wall type) placed on the north wall of the room at
(14.5, 10.0). Member 1's HP poked to 0 (death runs untouched, bones appear). Member 0 (leader)
takes the bones (real take, cmd 1), then uses them on the altar (real cmd 4 as the UI builds it
for a north-wall altar: point (x, y + $C0), extra 2). Traced: member 1 type/position, the bones,
member 0, the altar's charges."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import Tracer, take, hand, pos


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (13, 15)
    lv.add(retail_record(id=10478), 14.5, 10.0, x26=0x7F01)
    return lv


def run(e, log):
    e.set_warp(False)
    al = e.find_obj(0x7F01)
    log(f'altar idx {al} at {pos(e, al)}, charges {e.r16(e.obj_addr(al) + 0x12)}')
    e.w16(e.obj_addr(1) + 0x20, 0)                     # setup: member 1 dies
    e.wait_ticks(80)
    bones = None
    for i in range(4, e.nobj()):
        r = e.obj(i)
        if struct.unpack('>h', r[:2])[0] == 12:
            bones = i
            log(f'bones idx {i} at {pos(e, i)}, +0x22 {r[0x22:0x24].hex()} rec {r.hex()}')
    e.shot('c12_dead.png')
    ok = take(e, 0, bones, log, timeout_ticks=600)
    e.wait_ticks(10)
    f = [('m1.type', e.obj_addr(1), 2, True), ('m1.x', e.obj_addr(1) + 2, 2, False), ('m1.y', e.obj_addr(1) + 4, 2, False),
         ('m1.hp', e.obj_addr(1) + 0x20, 2, False), ('m1.scr', e.obj_addr(1) + 0x1C, 2, False),
         ('b.type', e.obj_addr(bones), 2, True), ('b.x', e.obj_addr(bones) + 2, 2, False), ('b.y', e.obj_addr(bones) + 4, 2, False),
         ('m0.x', e.obj_addr(0) + 2, 2, False), ('m0.y', e.obj_addr(0) + 4, 2, False), ('m0.scr', e.obj_addr(0) + 0x1C, 2, False),
         ('altar.ch', e.obj_addr(al) + 0x12, 2, False), ('altar.fr', e.obj_addr(al) + 0x0A, 2, False),
         ('hand0', e.ctrl(0) + 8, 2, True), ('dead', 0x358DD, 1, False)]
    tr = Tracer(e, log, f)
    tr.poll()
    ax, ay = pos(e, al)
    log(f't{e.ticks()} use bones on altar')
    e.command(4, 0, ax, ay + 0xC0, al, extra=2)
    tr.run(400, until=lambda c: c.get('m1.type') == 0 and c.get('m1.scr') == 0)
    tr.run(30)
    e.shot('c12_revived.png')
    res = {'took_bones': ok, 'm1': pos(e, 1), 'm0': pos(e, 0), 'altar': (ax, ay),
           'm1_hp': e.r16(e.obj_addr(1) + 0x20), 'm1_type': e.s16(e.obj_addr(1)),
           'altar_charges': e.r16(e.obj_addr(al) + 0x12), 'force1': e.r8(e.ctrl(1) + 0x52)}
    res['m1_cell'] = (res['m1'][0] >> 8, res['m1'][1] >> 8)
    res['m0_cell'] = (res['m0'][0] >> 8, res['m0'][1] >> 8)
    return res
