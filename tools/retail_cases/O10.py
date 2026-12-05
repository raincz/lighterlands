"""O10: restore a worn item at an altar, then try a second. Retail altar 10478 (level 5, north wall,
charges +0x12 = 1) in a walled room; two retail swords (12048 copies) worn to condition 10.
Setup pokes: each sword put into the leader's hand in turn. The use is a real command 4."""
import os, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record


def level():
    lv = Level()
    lv.room(8, 10, 16, 16)
    lv.start = (12, 13)
    lv.add(retail_record(id=10478), 12.5, 10.0, x26=0x7F01)
    sw = retail_record(id=12048)
    lv.add(sw, 14.5, 15.5, x1e=(10, 1), x26=0x7F02)
    lv.add(sw, 15.5, 15.5, x1e=(10, 1), x26=0x7F03)
    return lv


def run(e, log):
    altar = e.find_obj(0x7F01)
    swords = [e.find_obj(0x7F02), e.find_obj(0x7F03)]
    A = ob.oaddr(altar)
    alt = lambda: dict(charges=e.r16(A + 0x12), frame=e.r16(A + 0x0A), s14=hex(e.r8(A + 0x14)))
    log('altar', e.obj(altar).hex(), alt())
    res = []
    e.shot('before.png')
    for n, s in enumerate(swords, 1):
        ob.give(e, 0, s)
        e.wait_ticks(2)
        before = (e.r8(ob.oaddr(s) + 0x1E), e.r8(ob.oaddr(s) + 0x1F))
        ob.act(e, 4, 0, altar)
        e.wait_ticks(60)
        st = dict(sword=n, cond_before=before, cond_after=(e.r8(ob.oaddr(s) + 0x1E), e.r8(ob.oaddr(s) + 0x1F)),
                  altar=alt(), leader=ob.opos(e, 0), hand=ob.hand(e, 0))
        log(st); res.append(st)
        e.shot(f'after-sword{n}.png')
        # move the used sword out of the hand into slot 1 (setup) so the next one is the hand item
        c = e.ctrl(0)
        e.w16(c + 8 + 2 * n, e.r16(c + 8)); e.w16(c + 8, 0xFFFF)
    return res
