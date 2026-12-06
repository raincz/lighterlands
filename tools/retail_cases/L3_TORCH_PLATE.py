"""Level 3: does wall torch 11843 (52.875, 26.5; weight 13) press plate 10207 (52.5, 26.5;
weight 4..3999) at level entry, opening door 10205? The tfswitch scan (+$138-$1A6) has no
wall-mounted skip, so code reading says yes (phase 4c review). Retail level 3 as level 1, the
party far away at (22, 49); read the three records after the settle and 100 ticks later."""
from testmap import Level


def level():
    lv = Level.from_retail(3)
    lv.start = (22, 49)
    return lv


def state(e):
    out = {}
    for name, i in (('plate', 10207), ('door', 10205), ('torch', 11843)):
        a = e.obj_addr(e.find_obj(i))
        out[name] = {'frame': e.r16(a + 0x0A), 'b14': hex(e.r8(a + 0x14)), 'b15': hex(e.r8(a + 0x15)),
                     'height': e.r16(a + 0x06), 'weight': e.r8(a + 0x1A)}
    return out


def run(e, log):
    e.wait_ticks(5)
    s0 = state(e)
    log('after settle', s0)
    e.wait_ticks(100)
    s1 = state(e)
    log('100 ticks later', s1)
    e.shot('l3.png')
    return {'settle': s0, 'later': s1}
