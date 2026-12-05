"""M10 (confirmed): monster4 ignores pits, monster7 falls. Reference case for the harness:
a walled room built from scratch, two monsters, two pits."""
import struct
from testmap import Level, retail_record, rec, cell

MONSTER4 = bytes.fromhex('0022286032200026000000000004d9ca00003e3f1200302d000046060100010000a932053c992fe10100010040000000')
MONSTER7 = bytes.fromhex('002526e02d600000000000000005018e010040400000ffff0f9f460201000000001e000000002b520100010010000000')


def monster(tpl, x, y, hp, id_):
    """harmless, not light-bound, not ranged, already chasing member 0, whole-level territory"""
    return rec(tpl, x02=cell(x), x04=cell(y), x07=0x00, x08=6, x10=(1, 1), x11=0,
               x12=(0x40, 1), x13=(0x40, 1), x14=(0, 1), x15=0, x16=0xFFFF, x18=(0, 2),
               x1b=0, x1c=0x0100, x1e=0, x1f=0, x20=hp, x22=0, x23=0, x24=0, x25=0x99,
               x26=id_, x28=1, x29=5, x2a=1, x2b=0, x2c=0x40, x2d=0, x2e=hp & 0xFF, x2f=0)


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)               # a closed field
    lv.start = (12, 17)
    lv.add(monster(MONSTER4, 23.0, 14.5, 50, 0x7F01))
    lv.add(monster(MONSTER7, 23.5, 20.5, 30, 0x7F02))
    pit = retail_record('tpit')
    lv.add(pit, 17.5, 14.5, x12=0, x16=cell(21.5), x18=cell(14.5), x1b=0, x26=0x7F03)
    lv.add(pit, 17.5, 20.5, x12=0, x16=cell(21.5), x18=cell(20.5), x1b=0, x26=0x7F04)
    return lv


def run(e, log):
    seen = {}
    for _ in range(300):
        e.wait_ticks(5)
        for id_ in (0x7F01, 0x7F02):
            i = e.find_obj(id_)
            r = e.obj(i) if i is not None else None
            st = (struct.unpack('>hHHH', r[:6] + r[0x20:0x22]) if r else None)
            if seen.get(id_) != st:
                log(f't{e.ticks()} {id_:04x} type/x/y/hp {st}')
                seen[id_] = st
    e.shot('walls.png')
    return {'monster4': str(seen.get(0x7F01)), 'monster7': str(seen.get(0x7F02))}
