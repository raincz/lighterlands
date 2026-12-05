"""R2_interaction_1: taking a thrown item stuck frozen on a hidden teleporter (interaction.md, Needs an emulator).

A stuck item (+0x14 bit 7 with bit 2 clear, its teleporter hidden, its thrown slot live but skipped by
thrown_items_tick $D984) is produced exactly as R1_interaction_2 does (phase-1 breakpoint at ttele+$14E,
a hide event injected in the same iteration, take-cursor blink at x 14.625). Then, with real commands:
  1. the leader takes it (command 1, as the take cursor builds it);
  2. throws it again east (command 5);
  3. takes it again if it can, and puts it down (command 2) one cell west;
  4. the teleporter is shown (real show event, wakes every trigger), and the leader throws the item across
     it again from the west.
Per step: the item's position/height/+0x14/carried, and the 8 thrown slots ($358E6, 14 bytes: timer, vx,
vy, object, thrower). Code read beforehand: party_pickup $13B96, party_put_down $13CA2 and cmd_throw
$135BA never touch +0x14 bit 7 nor call thrown_item_cancel $DB10; thrown_item_start $DACA claims a new
slot without looking for an old one."""
import os, time, struct, importlib.util
HERE = os.path.dirname(__file__)


def _load(name, fn):
    s = importlib.util.spec_from_file_location(name, os.path.join(HERE, fn))
    m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
    return m


r1 = _load('r1i2', 'R1_interaction_2.py')
ob = r1.ob
SLOTS = 0x358E6

level = r1.level


def slots(e):
    out = []
    for k in range(8):
        t, vx, vy, o, th = struct.unpack('>hhhII', e.rd(SLOTS + 14 * k, 14))
        if t >= 0:
            out.append((k, t, vx, vy, (o - 0x44E20) // 0x30 if o >= 0x44E20 else hex(o)))
    return out


def snap(e, sw):
    a = ob.oaddr(sw)
    r = e.obj(sw)
    return dict(t=e.ticks(), pos=(r[2] + r[3] / 256, r[4] + r[5] / 256), h=r[6], f14=hex(r[0x14]),
                f15=hex(r[0x15]), holder=struct.unpack('>h', r[0x16:0x18])[0], hand0=e.hand(0),
                slots=slots(e))


def watch(e, log, sw, n, tag):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        s = snap(e, sw)
        key = {k: v for k, v in s.items() if k != 't'}
        if key != last:
            rows.append(s); last = key
            log(f'  [{tag}] +{s["t"] - t0}', s)
        time.sleep(0.004)
    return rows


def get_stuck(e, log, tele, sw):
    """R1_interaction_2.attempt without its release part (it releases only if hidden+frozen after
    200 ticks, which we want to keep). Patched: stop before the 200-tick wait."""
    TA = ob.oaddr(tele)
    for n in range(1, 16):
        # replicate attempt() but return as soon as the outcome is known
        if e.s16(TA) < 0:
            e.w16(TA, ~e.s16(TA))
        e.w8(TA + 7, e.r8(TA + 7) & 0xFE)
        e.command(0, 0, int(11.5 * 256), int(13.5 * 256))
        e.wait_until(lambda: ob.opos(e, 0) == (11.5, 13.5), timeout=60)
        e.wait_ticks(3)
        ob.give(e, 0, sw)
        e.w8(ob.oaddr(sw) + 0x14, e.r8(ob.oaddr(sw) + 0x14) & ~0x84 & 0xFF | 1)
        e.wait_ticks(2)
        ob.set_mode(e, 3)
        e.mouse_to(*ob.screen_of(e, r1.CX, r1.TY), tol=0)
        time.sleep(0.2)
        bp = e.r32(TA + 0x0C) + 0x14E
        e.dbg(f'f {bp:x}')
        e.go()
        lx, ly = e.r16(ob.oaddr(0) + 2), e.r16(ob.oaddr(0) + 4)
        e.command(5, 0, int(18.5 * 256) - lx, int(13.5 * 256) - ly)
        s = e.wait_break(timeout=25)
        if s is None:
            e.dbg(f'f {bp:x}'); e.go()
            e.wait_ticks(40)
            ob.set_mode(e, 0)
            log(f'attempt {n}: no phase-1 break')
            continue
        P = e.r8(r1.FLIP)
        r1.add_event(e, r1.TID, 2)
        e.dbg(f'f {bp:x}'); e.go()
        e.wait_ticks(30)
        hidden = e.s16(TA) < 0
        frozen = bool(e.r8(ob.oaddr(sw) + 0x14) & 0x80)
        log(f'attempt {n}: flip {P:#x}; tele hidden {hidden}; frozen {frozen}', snap(e, sw))
        if hidden and frozen:
            return n
        ob.set_mode(e, 0)
        e.wait_ticks(30)
    return None


def run(e, log):
    e.set_warp(False)
    tele, sw = e.find_obj(r1.TID), e.find_obj(r1.SID)
    TA = ob.oaddr(tele)
    res = {}
    n = get_stuck(e, log, tele, sw)
    res['stuck_attempt'] = n
    if n is None:
        return res
    ob.set_mode(e, 0)
    e.mouse_to(300, 20)
    time.sleep(0.2)
    e.wait_ticks(20)
    res['stuck'] = snap(e, sw)
    log('stuck:', res['stuck'], 'leader', ob.opos(e, 0))
    e.shot('stuck.png')

    # 1. take it
    ok = e.issue(lambda: e.take(0, sw), 0)
    res['take_issued'] = ok
    res['take_rows'] = watch(e, log, sw, 50, 'take')
    res['after_take'] = snap(e, sw)
    res['leader_after_take'] = ob.opos(e, 0)
    e.shot('taken.png')

    # 2. throw it again east
    if e.hand(0) == sw:
        ok = e.issue(lambda: e.throw(0, 18.5, 13.5), 0, m14=0x12)
        res['throw_issued'] = ok
        res['throw_rows'] = watch(e, log, sw, 80, 'throw')
        res['after_throw'] = snap(e, sw)
        res['leader_after_throw'] = ob.opos(e, 0)
        e.shot('rethrown.png')

    # 3. take again if possible, put down one cell west
    if e.hand(0) != sw and not (e.r8(ob.oaddr(sw) + 0x14) & 1):
        ok = e.issue(lambda: e.take(0, sw), 0)
        res['take2_issued'] = ok
        res['take2_rows'] = watch(e, log, sw, 50, 'take2')
    if e.hand(0) == sw:
        lx, ly = ob.opos(e, 0)
        ok = e.issue(lambda: e.put(0, lx - 0.5, ly), 0)
        res['put_issued'] = ok
        res['put_rows'] = watch(e, log, sw, 50, 'put')
        res['after_put'] = snap(e, sw)
        e.shot('put.png')

    # 4. show the teleporter and throw across it again
    r1.add_event(e, r1.TID, 3)
    e.wait_ticks(5)
    res['tele_after_show'] = (e.s16(TA), hex(e.r8(TA + 7)))
    log('tele after show', res['tele_after_show'], snap(e, sw))
    res['after_show_rows'] = watch(e, log, sw, 30, 'show')
    if not (e.r8(ob.oaddr(sw) + 0x14) & 1):
        ok = e.issue(lambda: e.take(0, sw), 0)
        res['take3_rows'] = watch(e, log, sw, 50, 'take3')
    if e.hand(0) == sw:
        e.issue(lambda: e.walk(0, 11.5, 13.5), 0)
        e.wait_until(lambda: ob.opos(e, 0) == (11.5, 13.5), timeout=60)
        e.wait_ticks(3)
        ok = e.issue(lambda: e.throw(0, 18.5, 13.5), 0)
        res['throw3_rows'] = watch(e, log, sw, 100, 'throw3')
        res['final'] = snap(e, sw)
        e.shot('final.png')
    return res
