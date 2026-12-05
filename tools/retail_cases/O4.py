"""O4: level 10 ambush. Party arrives (exit from a blank level 1) at (22.5,12.5), south of plate
11320 (22.5,10.5; 1200-3999). Three members step on, wait; then the fourth. Watch hidden teleporters
11334/11336 in the sealed pocket, monsters 11352-11354 and keys 11350 (code 8) / 11351 (code 9).
No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record, cell

SPOTS = [(22.25, 10.25), (22.75, 10.25), (22.25, 10.75), (22.75, 10.75)]
WATCH = dict(plate=11320, tele334=11334, tele336=11336, key8=11350, key9=11351,
             mon352=11352, mon353=11353, mon354=11354)


def level():
    lv, _ = OA.exit_level(10, (22.5, 12.5), start=(4, 5))
    return lv


def run(e, log):
    OA.go_through_exit(e, log)
    objs = {k: e.find_obj(v) for k, v in WATCH.items()}
    log('objs', objs)
    for m in range(3):
        OA.walk(e, m, *SPOTS[m])
    t3 = e.ticks()
    OA.watch(e, log, objs, 250, extra={'party': lambda: tuple(OA.pos(e, m) for m in range(4))})
    log(f'--- t{e.ticks()} three on the plate since ~t{t3}; now member 3')
    OA.walk(e, 3, *SPOTS[3])
    t4 = e.ticks()
    fin = OA.watch(e, log, objs, 400, extra={'party': lambda: tuple(OA.pos(e, m) for m in range(4)),
                                             'hp': lambda: tuple(e.r16(OA.OBJ + 0x30 * m + 0x20) for m in range(4))})
    e.shot('o4-end.png')
    return {'t_fourth': t4, 'final': {k: fin[k] for k in objs}}
