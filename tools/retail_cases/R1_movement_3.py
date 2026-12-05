"""R1_movement_3: what a slot-7 thrown item does when $3595C has bits 1 and 4 set.

R1_movement_1 showed that the creation screen's hair button writes the member-0 portrait at
$35958 directly, and one stock hair style makes $3595C = $3F (bits 1 and 4 set). Here that value
is poked (setup poke standing in for the hair choice) into a quick-start game, and E6's lanes are
rerun: A = member 0 from an ordinary slot over a pit (control), B = member 1 from slot 7 over a
pit (slots 0-6 filled with a frozen dummy, as in E6), C = member 2 from slot 7 over a teleporter
(slots 0-6 again filled). Expect: B stops 0xC0 short of the pit's centre (pit box 0x80 + flight
box 0x40) and lands there; C stops short of the teleporter (0x40 + 0x40 = 0x80).

Result (2026-12-05, slot 16, checks/R1-movement/c3b): A (slot 0) flew over its pit to y 21.25.
B (slot 7) stopped at y 23.25, $C0 short of the pit centre, and landed there. C (slot 7) stopped at
y 23.0, $80 short of the teleporter, and landed there, not teleported."""
import os, sys, struct, time, importlib.util
from testmap import Level, retail_record, cell, TYPE
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('E6', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'E6.py'))
E6 = importlib.util.module_from_spec(_s); _s.loader.exec_module(E6)
from _emulator import take
_s = importlib.util.spec_from_file_location('r1m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_movement.py'))
r1m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1m)

LANES = E6.LANES
PIT_Y = E6.PIT_Y


def level():
    lv = Level()
    lv.room(6, 6, 24, 26)
    lv.start = (12, 24)
    for k, x in enumerate(LANES[:2]):
        lv.add(retail_record('tpit'), x, PIT_Y, x12=(0, 2), x16=cell(20.5), x18=cell(10.5), x26=0x7F01 + k)
    lv.add(retail_record('ttele'), LANES[2], PIT_Y, x00=TYPE['ttele'], x12=(0, 2), x14=(0x08, 1),
           x16=cell(21.5), x18=cell(12.5), x26=0x7F03)
    d = retail_record('tdagger')
    for k, x in enumerate((11.5, 12.5, 13.5)):
        lv.add(d, x, 25.5, x14=(0, 1), x16=0xFFFF, x26=0x7F10 + k)
    lv.add(retail_record('tcoin'), 22.5, 24.5, x14=(0x80, 1), x16=0xFFFF, x26=0x7F05)
    return lv


def fill(e, on):
    coin = e.obj_addr(e.find_obj(0x7F05))
    for k in range(7):
        if on:
            e.wr(E6.SLOTS + 14 * k, struct.pack('>hhhII', 0x10, 0, 0, coin, e.obj_addr(0)))
        else:
            e.w16(E6.SLOTS + 14 * k, 0xFFFF)


def run(e, log):
    e.w8(0x3595C, 0x3F)
    log('$35958..', e.rd(0x35958, 8).hex())
    tele = e.find_obj(0x7F03)
    log('tele record', e.obj(tele).hex())
    items = [e.find_obj(0x7F10 + k) for k in range(3)]
    for m in range(3):
        log('take', m, take(e, m, items[m]))
    for m in range(3):
        e.command(0, m, cell(LANES[m]), cell(24.5))
    e.command(0, 3, cell(17.5), cell(25.5))
    e.wait_ticks(60)
    OA = r1m.load('_objects-a')
    for m in range(3):
        OA.walk_wait(e, m, LANES[m], 24.5)
    log('members', [(e.r16(e.obj_addr(m) + 2) / 256, e.r16(e.obj_addr(m) + 4) / 256) for m in range(4)])
    e.set_warp(False)
    res = {'3595C': hex(e.r8(0x3595C))}
    E6.throw(e, 0, LANES[0], 19.0)
    res['A_slot0_pit'] = E6.follow(e, log, items[0], 'A')
    fill(e, True)
    E6.throw(e, 1, LANES[1], 19.0)
    res['B_slot7_pit'] = E6.follow(e, log, items[1], 'B')
    fill(e, False)
    fill(e, True)
    E6.throw(e, 2, LANES[2], 19.0)
    res['C_slot7_tele'] = E6.follow(e, log, items[2], 'C')
    fill(e, False)
    e.shot('r1m3.png')
    return {k: (v[-1] if isinstance(v, list) and v else v) for k, v in res.items()} | {'tracks': res}
