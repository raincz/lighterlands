"""O6: level 8 "3 COINS". Member 0 takes three gold coins on a blank level 1; the party arrives at
(60.5,1.5). Member 0 goes to (61.5,0.5) and puts one coin at a time on plate 10905 (62.5,0.5;
exactly 1; the put walks the member onto the plate cell, so it then steps back to (60.5,1.5)),
which shows teleporter 10908 on itself; its destination is plate 10904 (37.5,3.5; 2-3999)
-> doors 10861/10862 (on, delay 1). Watch all of it. No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record, cell

COINS = [0x7F61, 0x7F62, 0x7F63]
WATCH = dict(plate905=10905, tele908=10908, plate904=10904, door861=10861, door862=10862)


def level():
    def extra(lv):
        c = retail_record(id=10090)
        for k, id_ in enumerate(COINS):
            lv.add(c, 3.5 + 0.5 * k, 7.5, x0a=0, x26=id_)
    lv, _ = OA.exit_level(8, (60.5, 1.5), start=(4, 5), extra=extra)
    return lv


def run(e, log):
    for id_ in COINS:
        OA.take(e, 0, e.find_obj(id_), log)
        e.wait_ticks(15)
    log('member 0 slots', OA.slots(e, 0)[:5])
    OA.go_through_exit(e, log)
    objs = {k: e.find_obj(v) for k, v in WATCH.items()}
    coins = {f'coin{k}': e.find_obj(id_) for k, id_ in enumerate(COINS)}
    log('objs', objs, coins)
    ex = {'m0': lambda: OA.pos(e, 0), 'g98': lambda: OA.gate_mode(e, 98), 'g112': lambda: OA.gate_mode(e, 112)}
    res = {}
    for k in range(3):
        OA.walk_wait(e, 0, 61.5, 0.5)
        e.wait_ticks(10)
        log(f'--- t{e.ticks()} put coin {k} (hand {OA.slots(e, 0)[:4]})')
        OA.issue(e, lambda: OA.put(e, 0, 62.5, 0.5), 0, m14=0x42, m15=0)
        OA.watch(e, log, dict(objs, **coins), 40, extra=ex)
        log(f'--- t{e.ticks()} member 0 steps back off the plate')
        OA.walk(e, 0, 60.5, 1.5)
        f = OA.watch(e, log, dict(objs, **coins), 200, extra=ex)
        res[f'after_coin{k}'] = {kk: f[kk] for kk in ('door861', 'door862', 'tele908', 'plate904')}
        e.shot(f'o6-coin{k}.png')
    return res
