"""R3_interaction_3: do the cursor-mode click handlers other than walk act on the button LEVEL
(one command per frame while held) or once per press? (interaction.md, Needs an emulator.)

Code read first (ui_mouse_handler $AAEE -> ui_mode_click_jt $AB9C): every map handler tests the
level bit ui_block+$119 bit 1, none tests the previous-state copy +$11A. What stops a repeat is a
cursor-mode change right after cmd_enqueue:
  take $B17A / use-on $AE96 / cast $AF80 / book rotate $AFFC: mode := 9 (ui_mode_wait_release
  $AD3A, back to the saved mode when the button is up);
  put/throw $B5AA and examine $ACDA: mode := 0 (handler $AD4A is an rts);
  walk $B014 and attack ui_cmd_attack $AF90 (mode 6 with an empty hand, a weapon/torch or a bow):
  no mode change -> one command per frame while held.
Measurement: cmd_enqueue is patched to count its calls and queue nothing (_r3_interaction), the
real pointer is put on a valid target in each mode, and the left button is held 0.6 s, then
clicked for 0.08 s. Real speed (the frame interrupt runs at 50 Hz).
Level: room x 8-17, y 10-16; retail lock 10250 (code 1, north wall) at (12.5, 10.0), its key,
a dagger in hand, a second dagger and a ration on the floor, a FIREBALL scroll."""
import os, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3i', os.path.join(HERE, '_r3_interaction.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)
ob = h.load('ob', '_objects-b.py')
o12 = h.load('o12', 'O12.py')
from testmap import Level, retail_record

WARP = False
LOCK, KEY, DAG, DAG2, FOOD, SCROLL = 0x7F01, 0x7F03, 0x7F04, 0x7F05, 0x7F06, 0x7F07


def level():
    lv = Level()
    lv.room(8, 10, 17, 16)
    lv.start = (12, 12)
    lv.add(retail_record(id=10250), 12.5, 10.0, x22=0xFFFF, x24=0xFFFF, x26=LOCK)
    lv.add(retail_record(id=10433), 9.5, 15.5, x20=(1, 1), x26=KEY)
    lv.add(retail_record('tdagger'), 9.5, 15.5, x14=(0, 1), x16=0xFFFF, x26=DAG)
    lv.add(retail_record('tdagger'), 14.5, 13.5, x14=(0, 1), x16=0xFFFF, x26=DAG2)
    lv.add(retail_record('tfood'), 13.5, 14.5, x14=(0, 1), x16=0xFFFF, x26=FOOD)
    lv.add(retail_record('tscroll'), 9.5, 15.5, x14=(0, 1), x16=0xFFFF, x26=SCROLL,
           x29=(0, 1), x1e=(20, 1), x1f=(50, 1))
    return lv


def set_hand(e, idx):
    """hand slot := idx (or empty); the item itself was given to member 0 (slots 1..3)"""
    c = e.ctrl(0)
    e.w16(c + 8, 0xFFFF if idx is None else 0x30 * idx)


def trial(e, log, name, mode, hand, point, hold):
    set_hand(e, hand)
    ob.set_mode(e, mode)
    if isinstance(point, tuple) and len(point) == 2 and isinstance(point[0], int):
        gx, gy = point
    else:
        gx, gy = ob.screen_of(e, *point)
    e.mouse_to(gx, gy, tol=0)
    time.sleep(0.3)
    tgt = e.r32(h.TARGET)
    h.reset(e)
    t0 = e.ticks(); f0 = e.r8(0x3537D)
    e.button(1, hold=hold)
    time.sleep(0.4)
    r = dict(mode=mode, hold=hold, calls=h.count(e), ticks=e.ticks() - t0,
             target=hex(tgt), mode_after=e.r16(h.CURSOR_MODE), leader=ob.opos(e, 0))
    log(name, r)
    ob.set_mode(e, 0)
    time.sleep(0.2)
    return r


def run(e, log):
    e.set_warp(False)
    lock, key, dag, dag2, food, sc = (e.find_obj(i) for i in (LOCK, KEY, DAG, DAG2, FOOD, SCROLL))
    e.wait_ticks(10)
    ob.give(e, 0, key, slot=1); ob.give(e, 0, sc, slot=2); ob.give(e, 0, dag, slot=3)
    set_hand(e, key)
    e.wait_ticks(3)
    ob.set_mode(e, 6)
    time.sleep(0.2)
    lockpt = o12.find_hover(e, lock, log)
    log('lock picked at pointer', lockpt, 'leader', ob.opos(e, 0))
    h.patch_count(e)
    res = {'leader': ob.opos(e, 0)}
    h.reset(e); time.sleep(1.0)
    res['baseline_1s'] = h.count(e)
    lx, ly = ob.opos(e, 0)
    tests = [
        ('walk', 2, dag, (14.5, 14.5)),
        ('attack_weapon', 6, dag, (14.5, 14.5)),
        ('attack_empty', 6, None, (14.5, 14.5)),
        ('take', 3, None, (14.5, 13.5)),
        ('put', 5, dag, (lx + 0.5, ly + 0.25)),
        ('throw', 5, dag, (16.0, ly)),
        ('use_lock', 6, key, lockpt),
        ('cast', 6, sc, (14.5, 14.5)),
        ('examine', 0xA, None, (13.5, 14.5)),
    ]
    for hold in (0.6, 0.08):
        for name, mode, hand, pt in tests:
            if pt is None:
                continue
            res[f'{name}_{hold}'] = trial(e, log, name, mode, hand, pt, hold)
    h.unpatch(e)
    e.shot('end-hold.png')
    return res
