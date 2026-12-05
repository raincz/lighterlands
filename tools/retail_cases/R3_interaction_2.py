"""R3_interaction_2: does a lit torch frozen by a hidden teleporter (+0x14 bit 7) stop burning, even
while carried? (interaction.md, Needs an emulator.)

Code read first: the object loop skips the module tick of any record with +0x14 bit 7 ($FAAC), and
torch burning is in the torch's own tick (ttorch+$112, party.md). Carried objects are otherwise
ticked. Nothing but a teleporter clears bit 7 (R2_interaction_1/2).

Run: R2_interaction_1's stuck procedure with a lit 99-fuel torch instead of the sword. A second lit
99-fuel torch is given to member 1 as the control. Fuel (+0x1E), lit bit (+0x15 bit 6), +0x14 and
height are logged for both: 600 ticks while the stuck torch hangs in the air, then 600 ticks after the
leader has taken it (carried in the hand), then the stuck torch is released (put on the teleporter
square + show) and logged 400 more ticks."""
import os, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3i', os.path.join(HERE, '_r3_interaction.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)
m1 = h.load('r2i1', 'R2_interaction_1.py')
r1, ob, snap = m1.r1, m1.ob, m1.snap
from testmap import Level, retail_record

TORCH, CTRL = 0x7F05, 0x7F06


def level():
    lv = Level()
    lv.room(8, 10, 22, 20)
    lv.start = (11, 13)
    lv.add(retail_record(id=10737), r1.TX, r1.TY, x12=0, x16=int(r1.TX * 256), x18=int(17.5 * 256),
           x26=r1.TID)
    lv.add(retail_record('ttorch'), 20.5, 19.5, x26=TORCH, x1e=(99, 1), x1f=(99, 1))
    lv.add(retail_record('ttorch'), 19.5, 19.5, x26=CTRL, x1e=(99, 1), x1f=(99, 1))
    return lv


def st(e, i):
    a = ob.oaddr(i)
    r = e.obj(i)
    return dict(fuel=r[0x1E], lit=bool(r[0x15] & 0x40), f14=hex(r[0x14]), h=r[6],
                pos=ob.opos(e, i), frame=r[0x0A])


def log_fuel(e, log, tor, ctl, n, tag):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        a, b = st(e, tor), st(e, ctl)
        key = (a['fuel'], a['lit'], a['f14'], a['h'], b['fuel'], b['lit'])
        if key != last:
            last = key
            row = (e.ticks() - t0, a, b['fuel'], b['lit'])
            rows.append(row)
            log(f'  [{tag}] +{row[0]}', a, 'ctrl fuel', b['fuel'], 'lit', b['lit'])
        time.sleep(0.01)
    return rows


def run(e, log):
    e.set_warp(False)
    tele, tor, ctl = e.find_obj(r1.TID), e.find_obj(TORCH), e.find_obj(CTRL)
    TA = ob.oaddr(tele)
    log('torch', st(e, tor), 'ctrl', st(e, ctl))
    res = {'stuck_attempt': m1.get_stuck(e, log, tele, tor)}
    if res['stuck_attempt'] is None:
        return res
    ob.set_mode(e, 0)
    e.mouse_to(300, 20)
    time.sleep(0.2)
    e.give(1, ctl)
    e.wait_ticks(5)
    res['stuck'] = st(e, tor); res['ctrl0'] = st(e, ctl)
    log('stuck', res['stuck'], 'ctrl', res['ctrl0'], 'tele', e.s16(TA))
    e.shot('stuck.png')
    e.set_warp(True)
    res['air'] = log_fuel(e, log, tor, ctl, 600, 'air')
    e.set_warp(False)
    e.issue(lambda: e.take(0, tor), 0)
    e.wait_until(lambda: e.hand(0) == tor, timeout=20)
    e.wait_ticks(5)
    res['taken'] = st(e, tor)
    log('taken', res['taken'], 'hand', e.hand(0))
    e.set_warp(True)
    res['carried'] = log_fuel(e, log, tor, ctl, 600, 'carried')
    e.set_warp(False)
    res['light_at_leader'] = e.light_at(*[int(v) for v in ob.opos(e, 0)])
    # release
    e.issue(lambda: e.put(0, 14.5, 13.5), 0)
    e.wait_ticks(30)
    e.issue(lambda: e.walk(0, 10.5, 13.5), 0)
    e.wait_until(lambda: ob.opos(e, 0) == (10.5, 13.5), timeout=60)
    e.wait_ticks(5)
    r1.add_event(e, r1.TID, 3)
    e.wait_ticks(40)
    res['released'] = st(e, tor)
    log('released', res['released'])
    e.set_warp(True)
    res['after'] = log_fuel(e, log, tor, ctl, 400, 'after')
    e.set_warp(False)
    e.shot('final.png')
    return res
