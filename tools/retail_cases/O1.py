"""O1: throw an item across a visible teleporter: level 6 pair 10737 (18.5,11.5) -> (2.5,11.375)
and 10738 (1.5,11.5) -> (17.625,11.375). Party arrives through an exit at (15.5,11.5) inside the
corridor; member 1 throws a ration (taken on level 1) east toward (18.9,11.5). No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record, cell


def level():
    def extra(lv):
        lv.add(retail_record('tfood'), 4.5, 6.5, x26=0x7F40)
    lv, _ = OA.exit_level(6, (15.5, 11.5), start=(4, 5), extra=extra)
    return lv


def run(e, log):
    OA.take(e, 1, e.find_obj(0x7F40), log)
    OA.go_through_exit(e, log)
    tp = e.find_obj(10737)
    log('teleporter', e.objs()[tp] if False else OA.pos(e, tp), 'type', e.s16(OA.OBJ + 0x30 * tp))
    for m in (0, 2, 3):
        OA.walk(e, m, 13.5, 11.5)           # behind the thrower
    e.wait_ticks(40)
    OA.walk_wait(e, 1, 16.0, 11.5)
    log('party', [OA.pos(e, m) for m in range(4)])
    e.wait_ticks(5)
    i = OA.slots(e, 1)[0]
    log(f't{e.ticks()} member 1 at {OA.pos(e, 1)} throws obj {i} toward (18.9,11.5)')
    OA.throw(e, 1, 18.9, 11.5)
    h = OA.track_flight(e, i, log, max_ticks=300)
    e.shot('o1-end.png')
    return {'hist': [(t, x, y, hgt) for t, x, y, hgt, f, ty in h]}
