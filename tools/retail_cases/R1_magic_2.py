"""R1_magic_2: click-to-release timing of real mouse clicks, and POISON CLOUD timing
(docs/magic.md "Click to release", "POISON CLOUD timing"). Runs at normal speed (WARP=False).

Level: a walled field x 4..30, y 6..28, party at (12,17). Setup pokes: magic level 4 for member 0
(the leader), party HP raised, scrolls put in the leader's hand (give()), scroll power refilled.
For each spell a real click is made in the view in cursor mode 6 (what panel button 3 selects):
the pointer is placed first, then the button is pressed. A 1 ms poll records, in game ticks:
  t_press    tick read just before the button-down event is sent
  t_queue    first tick at which a command 8 is in the queue ($33960)
  t_take     first tick at which it has left the queue
  t_script   first tick at which the leader's script (+0x1C) is the cast script
  t_effect   first tick at which the effect exists (spell object shown, or HEAL: target HP up)
Then the same spells as injected commands (e.cast) for comparison, POISON CLOUD included."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa

WARP = False
SP = {'FIREBALL': (0, 0x7F01, T_FIREB), 'MINE': (3, 0x7F02, T_MINE), 'LIGHTENING': (9, 0x7F03, T_LIGHTIN),
      'POISON CLOUD': (10, 0x7F04, T_PCLOUD), 'HEAL': (5, 0x7F05, None), 'FREEZE': (4, 0x7F06, T_FREEZE)}


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    for k, (sp, id_, _) in enumerate(SP.values()):
        lv.add(scroll(sp, id_), 6.5, 8.5 + k)
    return lv


def queued(e):
    q = e.rd(CMDQ, 96)
    return any(struct.unpack('>h', q[16 * k:16 * k + 2])[0] == 8 for k in range(6))


def effect_count(e, t):
    return len([i for i in find_type(e, t) if typ(e, i) == t])


def measure(e, name, start, target_hp=None, limit=60):
    """start() issues the cast; returns tick marks relative to the tick read just before start()"""
    sp, id_, t = SP[name]
    n0 = effect_count(e, t) if t is not None else None
    h0 = hp(e, target_hp) if target_hp is not None else None
    marks = {}
    t0 = e.ticks()
    start()
    while e.ticks() - t0 < limit:
        tk = e.ticks()
        if 'queue' not in marks and queued(e):
            marks['queue'] = tk
        if 'queue' in marks and 'take' not in marks and not queued(e):
            marks['take'] = tk
        if 'script' not in marks and e.r8(addr(0) + 0x1C) in (0x0C, 0x0D, 0x0E, 0x0F):
            marks['script'] = tk
        if 'effect' not in marks:
            if (t is not None and effect_count(e, t) > n0) or (h0 is not None and hp(e, target_hp) > h0):
                marks['effect'] = tk
        if 'effect' in marks and 'take' in marks and 'script' in marks:
            break
        time.sleep(0.001)
    return {k: v - t0 for k, v in marks.items()}


def prep(e, name):
    sc = e.find_obj(SP[name][1])
    e.wait_until(lambda: e.idle(0), timeout=30, poll=0.01)
    give(e, 0, sc)
    e.w8(addr(sc) + 0x1E, 50)
    return sc


def real_click(e, x, y):
    e.set_mode(6)
    e.mouse_to(*e.screen_of(x, y), tol=0)
    return lambda: e.click()


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    lx, ly = pos(e, 0)
    res = {'leader': (lx, ly)}
    targets = {'FIREBALL': (lx + 4, ly), 'MINE': (lx + 3, ly + 2), 'LIGHTENING': (lx + 4, ly - 2),
               'POISON CLOUD': (lx + 3, ly - 3), 'FREEZE': (lx + 3, ly)}
    for rep in range(3):
        for name in ('FIREBALL', 'MINE', 'LIGHTENING', 'POISON CLOUD', 'HEAL'):
            prep(e, name)
            if name == 'HEAL':
                e.w16(addr(1) + 0x20, 100)
                go = real_click(e, *pos(e, 1))
                m = measure(e, name, go, target_hp=1)
            else:
                go = real_click(e, *targets[name])
                m = measure(e, name, go)
            m['pick'] = floor_click(e)
            res.setdefault('click_' + name, []).append(m)
            log('click', name, m)
            e.wait_ticks(45)
    for rep in range(2):
        for name in ('FIREBALL', 'MINE', 'POISON CLOUD', 'HEAL', 'FREEZE'):
            sc = prep(e, name)
            if name == 'HEAL':
                e.w16(addr(1) + 0x20, 100)
                m = measure(e, name, lambda: cast(e, 0, *pos(e, 1), sc, target_idx=1), target_hp=1)
            else:
                m = measure(e, name, lambda: cast(e, 0, *targets[name], sc))
            res.setdefault('cmd_' + name, []).append(m)
            log('cmd', name, m)
            e.wait_ticks(45)
    # POISON CLOUD script end step: script history of the leader after an injected cast
    sc = prep(e, 'POISON CLOUD')
    hist, last = [], None
    t0 = e.ticks()
    cast(e, 0, *targets['POISON CLOUD'], sc)
    while e.ticks() - t0 < 40:
        s = (e.r8(addr(0) + 0x1C), e.r8(addr(0) + 0x1D), e.r8(addr(0) + 0x08), queued(e),
             effect_count(e, T_PCLOUD))
        if s != last:
            hist.append((e.ticks() - t0,) + s); last = s
        time.sleep(0.001)
    res['pcloud_trace_t_script_step_face_queued_clouds'] = hist
    log('pcloud trace', hist)
    e.shot('end.png')
    return res
