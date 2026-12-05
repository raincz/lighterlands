"""O13: throw an item across a visible teleporter while the take cursor (mode 3) rests on the
teleporter's square: does the hover highlight (+0x14 bit 2, blinked by the take picker $B1A0)
remove the phase-1 pause, or make the item stick?
Retail teleporter 10737's record at (14.5, 13.5), destination (14.5, 17.5) on this level.
The leader stands at (11.5, 13.5) and throws (real command 5) a sword towards (18.5, 13.5).
Throws 1-3: pointer far away (mode 0, control). Throws 4-9: cursor mode 3 (setup poke) with the
pointer on the teleporter's floor point. Every game tick the sword's +0x14 and transit +0x09 are
logged. Setup pokes: the sword put back into the hand before each throw."""
import os, time, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

TX, TY = 14.5, 13.5


def level():
    lv = Level()
    lv.room(8, 10, 22, 20)
    lv.start = (11, 13)
    lv.add(retail_record(id=10737), TX, TY, x12=0, x16=int(TX * 256), x18=int(17.5 * 256), x26=0x7F01)
    lv.add(retail_record(id=12048), 20.5, 19.5, x14=(0, 1), x26=0x7F02)
    return lv


def throw(e, log, n, hover):
    sw = e.find_obj(0x7F02)
    A = ob.oaddr(sw)
    # setup: leader to (11.5, 13.5), sword into the hand
    e.command(0, 0, int(11.5 * 256), int(13.5 * 256))
    e.wait_until(lambda: ob.opos(e, 0) == (11.5, 13.5), timeout=60)
    e.wait_ticks(3)
    ob.give(e, 0, sw)
    e.wait_ticks(2)
    if hover:
        ob.set_mode(e, 3)
        e.mouse_to(*ob.screen_of(e, TX, TY), tol=0)
    else:
        ob.set_mode(e, 0)
        e.mouse_to(300, 20)
    time.sleep(0.2)
    lx, ly = e.r16(ob.oaddr(0) + 2), e.r16(ob.oaddr(0) + 4)
    e.command(5, 0, int(18.5 * 256) - lx, int(13.5 * 256) - ly)
    t0 = e.ticks()
    rows = []
    last = None
    t_phase1 = t_hidden = t_back = None
    while e.ticks() - t0 < 70:
        r = e.rd(A, 0x30)
        tk = e.ticks() - t0
        s14, tr = r[0x14], r[0x09]
        st = (round(struct.unpack('>H', r[2:4])[0] / 256, 3), round(struct.unpack('>H', r[4:6])[0] / 256, 3), r[6], hex(s14), tr,
              hex(e.r32(ob.TARGET)) if hover else '')
        if st != last:
            rows.append((tk,) + st); last = st
        if t_phase1 is None and s14 & 0x80:
            t_phase1 = tk
        if t_hidden is None and s14 & 0x08:
            t_hidden = tk
        if t_hidden is not None and t_back is None and not s14 & 0x08:
            t_back = tk
        time.sleep(0.005)
    res = dict(throw=n, hover=hover, first_bit7_tick=t_phase1, hidden_tick=t_hidden, reappear_tick=t_back,
               end=ob.opos(e, sw), end14=hex(e.r8(A + 0x14)))
    log(res)
    for row in rows:
        log('   ', row)
    ob.set_mode(e, 0)
    return res


def run(e, log):
    out = []
    for n in range(1, 10):
        out.append(throw(e, log, n, hover=n > 3))
        if n == 4:
            e.shot('hover4.png')
    return out
