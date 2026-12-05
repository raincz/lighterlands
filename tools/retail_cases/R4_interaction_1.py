"""R4_interaction_1 (interaction.md, Needs an emulator): with the attack button held, does the leader
re-target to whatever is under the moving pointer, and is anything restarted between swings?

Code read first: ui_cmd_attack ($AF90) builds command 6 on every frame the button is down, with the
target = ui_target_object ($B19A) at that frame (the picker runs in the frame interrupt), or -1 over
empty floor. cmd_process ($13492) frees the queue slot first and runs the command only if the
member's script byte +0x1C < 2 (idle or walking), so commands arriving during a swing are dropped.
cmd_attack ($136FA) writes the new target into ctrl +0/+2/+4 and sets +0x15 bit 4; cmd_attack_melee
($13736) clears +0x10 and writes +0x1C = $0100 unless the script is already 1. The swing end
($10810) writes +0x1C = 0 and sets +0x14 bit 1, so between swings the script is 0 and the held
command just starts script 1 a little earlier.

Lab: open level, filler ration as object 4 (so the monsters are index >= 5), two monster1 with small
territories (A (12,15)+(3,1) holding the leader: full melee; B (12,18)+(1,1)), HP 250, attack/defence 0, idle (A east of the leader, B south). Fists.
  HOLD: press on A, hold 6 s; move the pointer onto B while still held, hold 6 s; move it onto empty
        floor, hold 3 s; release, watch 4 s.
  CLICK (control): click on A, watch 6 s; move the pointer onto B (no click), watch 6 s.
Logged per change: leader ctrl +4 (target object), script +0x1C, +0x15, position, HP of A and B.
"""
import os, time, importlib.util
from testmap import Level, retail_record
HERE = os.path.dirname(os.path.abspath(__file__))
def _load(n, f):
    s = importlib.util.spec_from_file_location(n, os.path.join(HERE, f)); m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m); return m
mg = _load('mg', '_magic.py')
cb = _load('cb', '_combat.py')

WARP = False
A_ID, B_ID = 0x7E01, 0x7E02
A_XY, B_XY = (14.5, 15.5), (12.5, 18.5)


def level():
    lv = Level()
    lv.start = (12, 15)
    lv.add(retail_record('tfood'), 30.5, 30.5, loose=True, visible=True, x26=0x7F20)   # object 4
    lv.add(cb.monster(retail_record('monster1'), *A_XY, 250, A_ID, box=(12, 15, 3, 1)))
    lv.add(cb.monster(retail_record('monster1'), *B_XY, 250, B_ID, box=(12, 18, 1, 1)))
    return lv


def watch(e, secs, a, b, names):
    la = e.obj_addr(0)
    rows, last = [], None
    t0, k0 = time.time(), e.ticks()
    while time.time() - t0 < secs:
        tgt = e.r32(e.ctrl(0) + 4)
        tn = names.get(tgt, hex(tgt))
        pt = e.r32(0xB19A)
        s = (tn, e.r8(la + 0x1C), hex(e.r8(la + 0x15)), e.pos(0),
             e.r16(e.obj_addr(a) + 0x20), e.r16(e.obj_addr(b) + 0x20),
             names.get(pt, hex(pt)), e.r8(0xDCFA + 0x119) & 2, e.r16(0xDCFA + 0x112), e.pos(a), e.pos(b))
        if s != last:
            rows.append((e.ticks() - k0,) + s); last = s
        time.sleep(0.004)
    return rows


def summary(rows, k_from=0):
    sw = []
    prev = None
    for r in rows:
        if r[2] == 0x12 and prev != 0x12:
            sw.append((r[0], r[1]))
        prev = r[2]
    return sw


def aim(e, idx):
    e.mouse_to(*e.screen_of(*e.pos(idx)), tol=0)


def aim_watch(e, pt, secs, a, b, names):
    """move the pointer to game point pt in a thread while watching"""
    import threading
    th = threading.Thread(target=lambda: e.mouse_to(*pt, tol=0))
    th.start()
    w = watch(e, secs, a, b, names)
    th.join()
    return w


def run(e, log):
    res = {}
    e.wait_ticks(10)
    mg.tough(e, 250)
    a, b = e.find_obj(A_ID), e.find_obj(B_ID)
    names = {e.obj_addr(a): 'A', e.obj_addr(b): 'B', 0xFFFFFFFF: '-1'}
    log('A', a, e.pos(a), 'B', b, e.pos(b), 'leader', e.pos(0))
    e.set_mode(6)
    # ---- HOLD ----
    aim(e, a); time.sleep(0.3)
    log('pointer target before press', hex(e.r32(0xB19A)))
    e.button(1, down=True)
    w1 = watch(e, 6.0, a, b, names)
    log('B at', e.pos(b), 'screen', e.screen_of(*e.pos(b)), 'pointer', e.mouse())
    w2 = aim_watch(e, e.screen_of(*e.pos(b)), 8.0, a, b, names)
    log('pointer', e.mouse())
    lx, ly = e.pos(0)
    w3 = aim_watch(e, e.screen_of(lx - 2.0, ly - 2.0), 4.0, a, b, names)
    e.button(1, down=False)
    w4 = watch(e, 4.0, a, b, names)
    for tag, w in (('hold_A', w1), ('hold_moved_to_B', w2), ('hold_moved_to_floor', w3), ('released', w4)):
        log(tag)
        for r in w:
            log('   ', r)
        res[tag] = dict(first=w[:3], last=w[-2:], swings=summary(w),
                        targets=sorted({r[1] for r in w}))
    e.shot('r4i1-hold.png')
    # reset: stop the order by walking away, re-arm the monsters' HP, let things settle
    mg.tough(e, 250)
    e.set_mode(2)
    e.issue(lambda: e.walk(0, 10.5, 12.5), 0)
    e.wait_ticks(40)
    for m in (a, b):
        e.w16(e.obj_addr(m) + 0x20, 250)
    # ---- CLICK control ----
    e.set_mode(6)
    aim(e, a); time.sleep(0.3)
    e.click()
    c1 = watch(e, 6.0, a, b, names)
    c2 = aim_watch(e, e.screen_of(*e.pos(b)), 6.0, a, b, names)
    for tag, w in (('click_A', c1), ('click_then_pointer_on_B', c2)):
        log(tag)
        for r in w:
            log('   ', r)
        res[tag] = dict(first=w[:3], last=w[-2:], swings=summary(w), targets=sorted({r[1] for r in w}))
    e.shot('r4i1-click.png')
    return res
