"""INVSCREEN: the inventory screen (`$E5AA`, docs/ui.md "Inventory screen"), every drawn state the
bake's pieces cover, captured for the comparison (tools/retail_cases/INVSCREEN_compare.py).
Lab level 1.

Each capture `NAME` writes, in the work dir: NAME.png (window shot, with the pointer),
NAME-screen0.bin / NAME-screen1.bin (the two screen buffers' 4 planes, `$186E8`/`$186EC`
pointers) and a state line in the log (shown member, zone status `$E31E`, scales `$E243`,
mouth `$E314`, the copper palette `$178C4`).

Member 0 holds a chest (content boxes shown), a shield in slot 16, a few items in the pack.
Captures (inventory of member 0 unless said):
  chest        the chest in hand: its six content boxes
  sword        a sword in hand instead (no content boxes; the item line names it)
  force_drain  the FORCE button (the scales, (137, 31)) held with the sword: variant 2
  force_fill   held with a spent scroll in hand: variant 1
  mouth        the mouth's second frame (`$E314` = $80, poked; retail shows it while eating)
  asleep       after a click on the eye (125, 165): the closed eye
  others       member 1 moved 2 cells east (out of giving range: status 3), member 2's cell pointer
               40 cells east (off the leader's sight (status 2, face), member 3 on another level (status 1)
  shown1       member 1 shown (left click on its portrait at the right)
  dead         member 3 killed: the skull
"""
import importlib.util, os, sys, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
from _magic import scroll, give, addr  # noqa: E402
from testmap import retail_record  # noqa: E402

SWORD_ID, SHIELD_ID, FOOD_ID, FLASK_ID, SCROLL_ID, KEY_ID = 0x7F40, 0x7F41, 0x7F42, 0x7F43, 0x7F44, 0x7F45
SHOWN = 0xE312
STATUS = 0xE31E
SCALES = 0xE243
MOUTH = 0xE314
REDRAW = 0x33148          # bit 7 set = drawn; cleared = redraw next iteration ($E748)


def level():
    lv = pa.lab_level(torch=False, chest=True, sign=False, stairs=False, door=False)
    lv.add(retail_record('tsword'), 14.5, 12.5, loose=True, x0a=1, x26=SWORD_ID)
    lv.add(retail_record('shield'), 14.5, 12.6, loose=True, x0a=3, x26=SHIELD_ID)
    lv.add(retail_record('tfood'), 14.5, 12.7, loose=True, x0a=2, x26=FOOD_ID)
    lv.add(retail_record('tflask'), 14.5, 12.8, loose=True, x0a=1, x26=FLASK_ID)
    lv.add(scroll(0, SCROLL_ID, power=1), 14.5, 12.9)
    lv.add(retail_record('tkey'), 14.5, 13.0, loose=True, x0a=3, x26=KEY_ID)
    return lv


def state(e):
    return dict(shown=e.r16(SHOWN), status=list(e.rd(STATUS, 4)), scales=e.r8(SCALES),
                mouth=e.r16(MOUTH), mode=e.r16(0xDE0C),
                palette=[f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)],
                slots=pa.slots(e, e.r16(SHOWN)))


def run(e, log):
    res = {}
    e.set_warp(False)
    e.wait_ticks(5)

    def cap(name, settle=0.8, poke=None):
        t0 = time.time()
        while time.time() - t0 < settle:
            if poke:
                poke()
            time.sleep(0.02)
        bufs = [e.rd(e.r32(p), 4 * 0x1F40) for p in (0x186E8, 0x186EC)]
        st = state(e)
        e.shot(f'{name}.png')
        for k, b in enumerate(bufs):
            open(os.path.join(e.work, f'{name}-screen{k}.bin'), 'wb').write(b)
        res[name] = st
        log('CAPTURE', name, json.dumps(st))

    def redraw():
        e.w8(REDRAW, 0)
        time.sleep(0.4)

    def park():
        e.mouse_to(300, 195, tol=2)     # over the empty bottom right corner of the portrait strip

    # the pack, then the hand: give() pushes the old hand item into the first free slot
    for i in (KEY_ID, SCROLL_ID, FLASK_ID, FOOD_ID, SWORD_ID):
        give(e, 0, e.find_obj(i))
    give(e, 0, e.find_obj(pa.CHEST_ID))
    sh = e.find_obj(SHIELD_ID)
    a = addr(sh)
    e.w8(a + 0x14, e.r8(a + 0x14) | 1); e.w16(a + 0x16, 0); e.wr(a + 2, e.rd(addr(0) + 2, 4))
    e.w16(e.ctrl(0) + 8 + 32, sh * 0x30)
    e.wait_ticks(3)
    x, y = pa.portrait_xy(e, 0)
    e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    park()
    cap('chest')
    # the sword into the hand (the chest goes to the pack)
    give(e, 0, e.find_obj(SWORD_ID))
    redraw()
    cap('sword')
    # FORCE button held: drain the sword (variant 2); FORCE lowered first (70 refuses)
    e.w8(e.ctrl(0) + 0x52, 10)
    e.mouse_to(137 + 16, 31 + 8, tol=0)
    e.button(1, down=True); time.sleep(0.1)
    cap('force_drain', settle=0.4)
    e.button(1, down=False); time.sleep(0.4)
    # a spent scroll in hand: recharge (variant 1)
    sc = e.find_obj(SCROLL_ID)
    e.w8(addr(sc) + 0x1F, 50)               # maximum 50, charge 1: rechargeable
    give(e, 0, sc)
    redraw()
    e.w8(e.ctrl(0) + 0x52, 60)
    e.mouse_to(137 + 16, 31 + 8, tol=0)
    e.button(1, down=True); time.sleep(0.1)
    cap('force_fill', settle=0.3)
    e.button(1, down=False); time.sleep(0.4)
    park()
    redraw()
    # the mouth's second frame
    e.w16(MOUTH, 0x80)
    redraw()
    cap('mouth')
    e.w16(MOUTH, 0)
    redraw()
    # sleep
    e.mouse_to(125 + 8, 165 + 8, tol=0); e.click(1); time.sleep(0.6)
    park()
    cap('asleep')
    e.mouse_to(125 + 8, 165 + 8, tol=0); e.click(1); time.sleep(0.6)
    park()
    # the other members' statuses
    p1 = e.r16(addr(1) + 2)
    c2 = e.ctrl(2)
    p32 = e.r32(c2 + 0x32)
    l3 = e.r8(addr(3) + 0x1B)
    e.w16(addr(1) + 2, p1 + 0x200)
    e.w8(addr(3) + 0x1B, l3 + 1)
    e.w8(REDRAW, 0)
    # the cell pointer is rewritten as the member is processed: held by poking (as PANEL.py)
    cap('others', poke=lambda: (e.w32(c2 + 0x32, p32 + 40), e.w8(REDRAW, 0)))
    e.w16(addr(1) + 2, p1)
    e.w32(c2 + 0x32, p32)
    e.w8(addr(3) + 0x1B, l3)
    redraw()
    # show member 1 (left click on its portrait, zone (265, 49) 54x47)
    e.mouse_to(265 + 27, 49 + 23, tol=0); e.click(1); time.sleep(0.8)
    park()
    cap('shown1')
    # dead member 3
    e.w16(addr(3) + 0x20, 0)
    e.wait_until(lambda: e.dead_mask() & 8, timeout=30)
    e.wait_ticks(15)
    redraw()
    cap('dead')
    return {k: dict(shown=v['shown'], status=v['status'], scales=v['scales'], mouth=v['mouth'])
            for k, v in res.items()}
