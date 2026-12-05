"""O8: a wrong key on a lock, then the right one; a silver coin in a gold-only slot, then gold.
Blank level 1, no pokes. Lock (retail 10052 record, code 1, gates cut) at (6.875,5.5) on a wall at
x 7; slot (retail 10070 record set to 1 gold / 0 silver / 0 copper, gates cut) at (6.875,7.5).
Keys code 2 (wrong) and code 1 (right, retail 10053), a silver and a gold coin on the floor.
Member 0 takes each item and uses it with command 4 built as the UI builds it ($AE6E)."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import Level, retail_record

IDS = dict(lock=0x7F50, slot=0x7F51, key_wrong=0x7F52, key_right=0x7F53, silver=0x7F54, gold=0x7F55)


def level():
    lv = Level()
    lv.room(2, 2, 12, 10)
    lv.wall_w(7, 5); lv.wall_w(7, 7)
    lv.start = (4, 6)
    lock = retail_record(id=10052)
    lv.add(lock, 6.875, 5.5, x12=0xFFFF, x1e=0xFFFF, x22=0xFFFF, x24=0xFFFF, x20=(1, 1), x26=IDS['lock'])
    slot = retail_record(id=10070)
    lv.add(slot, 6.875, 7.5, x12=0xFFFF, x1e=0xFFFF, x22=0xFFFF, x24=0xFFFF, x1a=(1, 1),
           x20=(0, 1), x21=(0, 1), x26=IDS['slot'])
    key = retail_record(id=10053)
    lv.add(key, 3.5, 8.5, x20=(2, 1), x0a=2, x26=IDS['key_wrong'])
    lv.add(key, 4.0, 8.5, x20=(1, 1), x26=IDS['key_right'])
    coin = retail_record(id=10090)
    lv.add(coin, 4.5, 8.5, x0a=1, x26=IDS['silver'])
    lv.add(coin, 5.0, 8.5, x0a=0, x26=IDS['gold'])
    return lv


def attempt(e, log, item, target):
    i, t = e.find_obj(IDS[item]), e.find_obj(IDS[target])
    OA.take(e, 0, i, log)
    e.wait_ticks(20)
    log(f't{e.ticks()} use {item} (obj {i}, +0x20 {e.r8(OA.OBJ + 0x30 * i + 0x20)}, frame '
        f'{e.r16(OA.OBJ + 0x30 * i + 0x0A)}) on {target} (obj {t}); hand {OA.slots(e, 0)[:4]}')
    log('accepted', OA.issue(e, lambda: OA.use_on_cmd(e, 0, t), 0, m15=0x05))
    fin = OA.watch(e, log, {item: i, target: t, 'member0': 0}, 120,
                   extra={'hand': lambda: tuple(OA.slots(e, 0)[:4]),
                          'target_counters': lambda: e.rd(OA.OBJ + 0x30 * t + 0x1A, 8).hex()})
    return {'item_state': fin[item], 'target_state': fin[target], 'hand': fin['hand'],
            'item_in_inventory': i in OA.slots(e, 0), 'counters': fin['target_counters']}


def run(e, log):
    res = {}
    for item, target in (('key_wrong', 'lock'), ('key_right', 'lock'), ('silver', 'slot'), ('gold', 'slot')):
        res[f'{item}->{target}'] = attempt(e, log, item, target)
    e.shot('o8-end.png')
    return res
