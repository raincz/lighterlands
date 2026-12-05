"""O14: hold a sword (not a container) and click where a chest's six content boxes would be in the
inventory screen. inv_take_item ($EDA6, zone index >= $18) reads the HAND item's words
+0x12 +0x18 +0x1C +0x20 +0x22 +0x24 ($EECE) as object offsets, so the question is whether the
content zones (24-29 of the zone table $12D38, entries at $12D98) are live with a non-container.
Setup pokes: a sword (12048's record; its +0x18 is 0, i.e. "object offset 0" = member 0) in member 0's
hand; an empty chest (12491's record, contents cleared) in slot 1 for the control.
The inventory is opened with a real right click on member 0's portrait; the zones are clicked
with the real pointer. Warp is switched off for the mouse work."""
import os, time, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

INV_MODE = 0xE238
CUR_ITEM = 0xEDA2
ZONE24 = 0x12D98
ZONES = [(0xA8, 0x1F), (0xBB, 0x1F), (0xCE, 0x1F), (0xA8, 0x30), (0xBB, 0x30), (0xCE, 0x30)]
OFFS = [0x12, 0x18, 0x1C, 0x20, 0x22, 0x24]


def level():
    lv = Level()
    lv.room(8, 10, 17, 16)
    lv.start = (12, 12)
    lv.add(retail_record(id=12048), 14.5, 14.5, x14=(0, 1), x26=0x7F01)
    lv.add(retail_record(id=12491), 15.5, 14.5, x00=2, x12=0xFFFF, x14=(0, 1), x18=0xFFFF, x1c=0xFFFF,
           x20=0xFFFF, x22=0xFFFF, x24=0xFFFF, x26=0x7F02)
    return lv


def run(e, log):
    e.set_warp(False)
    sw, ch = e.find_obj(0x7F01), e.find_obj(0x7F02)
    A = ob.oaddr(sw)
    ob.give(e, 0, sw)
    ob.give(e, 0, ch, slot=1)
    e.wait_ticks(3)
    st = lambda: dict(inv_mode=e.r16(INV_MODE), cursor_item=hex(e.r32(CUR_ITEM)), hand=ob.hand(e, 0),
                      sword_words=[hex(e.r16(A + o)) for o in OFFS], zone24_x=hex(e.r16(ZONE24)),
                      member0=e.obj(0)[:8].hex())
    e.mouse_to(25, 165, tol=1); time.sleep(0.3)
    e.click(3); time.sleep(1.5)
    log('inventory open: cursor mode', e.r16(ob.CURSOR_MODE), st())
    e.shot('inv-sword.png')
    res = {'sword': []}
    for k, (zx, zy) in enumerate(ZONES):
        e.mouse_to(zx + 8, zy + 8, tol=0); time.sleep(0.3)
        e.click(hold=0.2); time.sleep(0.8)
        s = st(); s['zone'] = 24 + k
        log(s); res['sword'].append(s)
    e.shot('inv-sword-after.png')
    # control: the shown member's hand becomes the chest via a real ring rotation would also
    # rotate; instead click the hand slot (lift sword), click slot 1 (swap: chest on cursor ...)
    # -> simpler: close, swap slots 0/1 by poke, reopen.
    e.mouse_to(25, 165, tol=1); e.click(3); time.sleep(1.5)
    c = e.ctrl(0)
    a, b = e.r16(c + 8), e.r16(c + 10)
    e.w16(c + 8, b); e.w16(c + 10, a)
    e.mouse_to(25, 165, tol=1); time.sleep(0.3)
    e.click(3); time.sleep(1.5)
    res['chest'] = st()
    log('chest in hand', res['chest'])
    e.shot('inv-chest.png')
    return res
