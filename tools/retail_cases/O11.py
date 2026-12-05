"""O11: click to take an item that lies behind a table (and, second, behind a column). The leader
(alone) is first walked to the row's west end, then a real command 1 (take, built as ui_mode_take
builds it for a floor item) targets a sword three cells east with the furniture in between.
A third row without furniture is the control."""
import os, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

ROWS = [(11.5, 'ttable'), (14.5, 'tcolumn'), (17.5, None)]


def level():
    lv = Level()
    lv.room(8, 10, 22, 19)
    lv.start = (9, 14)
    sw = retail_record(id=12048)
    for k, (y, furn) in enumerate(ROWS):
        lv.add(sw, 17.5, y, x14=(0, 1), x26=0x7F10 + k)      # the template lies in a chest: clear "carried"
        if furn:
            lv.add(retail_record(furn), 14.5, y, x26=0x7F20 + k)
    return lv


def run(e, log):
    res = []
    for k, (y, furn) in enumerate(ROWS):
        s = e.find_obj(0x7F10 + k)
        e.command(0, 0, int(11.5 * 256), int(y * 256))
        e.wait_ticks(80)
        start = ob.opos(e, 0)
        ob.act(e, 1, 0, s)
        track = []
        t0 = e.ticks()
        while e.ticks() - t0 < 80:
            p = ob.opos(e, 0)
            if not track or track[-1][1] != p:
                track.append((e.ticks() - t0, p))
            e.wait_ticks(1)
        r = dict(row=k, obstacle=furn, start=start, end=ob.opos(e, 0), taken=bool(e.r8(ob.oaddr(s) + 0x14) & 1),
                 hand=ob.hand(e, 0) == s, sword_pos=ob.opos(e, s), member14=hex(e.r8(ob.oaddr(0) + 0x14)),
                 script=e.r8(ob.oaddr(0) + 0x1C), track=track[::3] + track[-1:])
        log(r); res.append(r)
        e.shot(f'row{k}.png')
        # setup: drop the hand empty again for the next row (only the control row takes)
    return res
