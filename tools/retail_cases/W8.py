"""W8: weapon recharge point used twice. Machine twcharge 11065 on level index 0 (file 01,
east wall at (62.88, 49.5)). Setup pokes on level 11 before the transit: batteries 11240 and
11239 put into the leader's inventory (give) and their charge +0x1E set to 0. On level 0 each is
used on the machine with a real 'use on' command (cmd 4: walk + use request with the hand item).
Logged: battery charge/capacity, the machine's record."""
import time, struct
from _shadoworlds import give, slots, make_leader

MACH, BAT_A, BAT_B = 11065, 11240, 11239


def use_on(e, log, L, mach, item, tag):
    ia, ma = e.obj_addr(item), e.obj_addr(mach)
    before = (e.r8(ia + 0x1E), e.r8(ia + 0x1F), e.obj(mach).hex())
    T = e.ticks()
    e.command(4, L, int(62.4 * 256), int(49.5 * 256), mach)
    hist = []
    last = None
    while e.ticks() - T < 120:
        v = (e.r8(ia + 0x1E), e.obj(mach)[0x0A:0x20].hex(), e.r8(e.obj_addr(L) + 0x1C))
        if v != last:
            hist.append((e.ticks() - T,) + v); last = v
        time.sleep(0.005)
    after = (e.r8(ia + 0x1E), e.r8(ia + 0x1F), e.obj(mach).hex())
    log(f'[{tag}] battery charge {before[0]}/{before[1]} -> {after[0]}/{after[1]}')
    log(f'   machine before {before[2]}')
    log(f'   machine after  {after[2]}')
    for h in hist:
        log('   ', h)
    e.shot(f'{tag}.png')
    return dict(before=before[:2], after=after[:2], machine_before=before[2], machine_after=after[2])


def run(e, log):
    L = e.leader()
    a, b = e.find_obj(BAT_A), e.find_obj(BAT_B)
    give(e, L, a, 0); give(e, L, b, 1)
    for i in (a, b):
        e.w8(e.obj_addr(i) + 0x1E, 0)
    log('slots', slots(e, L))
    e.goto(0, 62.0, 49.5, log=log)
    e.wait_ticks(30)
    make_leader(e, L, log)          # the batteries' holder leads (portrait click)
    L = e.leader()
    m = e.find_obj(MACH)
    a, b = e.find_obj(BAT_A), e.find_obj(BAT_B)
    log('leader', L, 'machine', m, 'batteries', a, b, 'slots', slots(e, L))
    res = {}
    res['first'] = use_on(e, log, L, m, a, 'first')
    # second battery into the hand
    c = e.ctrl(L)
    e.w16(c + 8, 0x30 * b); e.w16(c + 10, 0x30 * a)
    res['second'] = use_on(e, log, L, m, b, 'second')
    # and the first one again after draining it
    e.w8(e.obj_addr(a) + 0x1E, 0)
    e.w16(c + 8, 0x30 * a); e.w16(c + 10, 0x30 * b)
    res['third'] = use_on(e, log, L, m, a, 'third')
    return res
