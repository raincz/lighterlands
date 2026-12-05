"""O5: level 9 brick bug. Party arrives at (31.5,20.5); all four step onto plate 11299 (32.5,22.5;
1320-3999) -> gate 412 pulses brick 11271 -> its gates destroy walls 11269/11270/11273/11274.
Then all step off, then on again. Watch the brick, the walls, and the runtime mode bytes of gate
412 (plate->brick) and gate 426 (the next gate in the list). No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record, cell

SPOTS = [(32.25, 22.25), (32.75, 22.25), (32.25, 22.75), (32.75, 22.75)]
OFF = [(31.25, 19.25), (31.75, 19.25), (31.25, 19.75), (31.75, 19.75)]
WATCH = dict(plate=11299, brick=11271, w269=11269, w270=11270, w273=11273, w274=11274)


def level():
    lv, _ = OA.exit_level(9, (31.5, 20.5), start=(4, 5))
    return lv


def run(e, log):
    OA.go_through_exit(e, log)
    objs = {k: e.find_obj(v) for k, v in WATCH.items()}
    log('objs', objs)
    gx = {'g412': lambda: OA.gate_mode(e, 412), 'g426': lambda: OA.gate_mode(e, 426),
          'g286': lambda: OA.gate_mode(e, 286), 'g328': lambda: OA.gate_mode(e, 328)}
    res = {}
    for rnd in (1, 2):
        log(f'--- round {rnd}: on the plate, t{e.ticks()}')
        for m in range(4):
            OA.walk(e, m, *SPOTS[m])
        f = OA.watch(e, log, objs, 250, extra=gx)
        res[f'on{rnd}'] = {k: f[k] for k in list(objs) + list(gx)}
        log(f'--- round {rnd}: off the plate, t{e.ticks()}')
        for m in range(4):
            OA.walk(e, m, *OFF[m])
        f = OA.watch(e, log, objs, 150, extra=gx)
        res[f'off{rnd}'] = {k: f[k] for k in list(objs) + list(gx)}
    e.shot('o5-end.png')
    return res
