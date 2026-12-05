"""O7: level 8 "STAND THE SACRIFICE HERE": plate 10912 (60.5,10.5; exactly 360) shows exits 10911
(gate 140) and 10935 (gate 210, revert on release). Member 1 takes a coin on a blank level 1; the
party arrives at (59.5,12.5). Member 1 (carrying the coin) steps on, then off; then member 0 (empty
inventory) steps on, then off. No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record, cell

WATCH = dict(plate=10912, exit911=10911, exit935=10935)


def level():
    def extra(lv):
        lv.add(retail_record(id=10090), 4.5, 7.5, x0a=0, x26=0x7F71)
    lv, _ = OA.exit_level(8, (59.5, 12.5), start=(4, 5), extra=extra)
    return lv


def run(e, log):
    OA.take(e, 1, e.find_obj(0x7F71), log)
    e.wait_ticks(15)
    log('slots', [OA.slots(e, m)[:2] for m in range(4)])
    OA.go_through_exit(e, log)
    objs = {k: e.find_obj(v) for k, v in WATCH.items()}
    ex = {'g140': lambda: OA.gate_mode(e, 140), 'g210': lambda: OA.gate_mode(e, 210),
          'party': lambda: tuple(OA.pos(e, m) for m in range(2))}
    res = {}
    for m, label in ((1, 'with_coin'), (0, 'empty')):
        log(f'--- t{e.ticks()} member {m} ({label}, slots {OA.slots(e, m)[:3]}) steps on')
        OA.walk(e, m, 60.5, 10.5)
        f = OA.watch(e, log, objs, 150, extra=ex)
        res[label + '_on'] = {k: f[k] for k in list(objs) + ['g140', 'g210']}
        e.shot(f'o7-{label}.png')
        OA.walk(e, m, 59.5, 12.5)
        f = OA.watch(e, log, objs, 100, extra=ex)
        res[label + '_off'] = {k: f[k] for k in list(objs) + ['g140', 'g210']}
    return res
