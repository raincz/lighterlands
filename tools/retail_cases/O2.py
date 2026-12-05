"""O2: throw items over a pit and at stairs.
Blank level 1, no pokes. Lane A (y 10.5): pit at (8.5,10.5) whose destination is (20.5,20.5).
Lane B (y 14.5): stairs (retail level-1 stairs record, destination untouched) at (9.5,14.5).
Lane C (y 17.5): nothing (control flight length). Member 1 (warrior) throws rations from x 5.5
toward x 12.5 in each lane; a fourth ration is thrown to land right on the pit (target 8.5)."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import Level, retail_record, cell

FOOD = [0x7F31, 0x7F32, 0x7F33, 0x7F34]


def level():
    lv = Level()
    lv.room(2, 8, 16, 20)
    lv.start = (4, 12)
    lv.add(retail_record('tpit'), 8.5, 10.5, x12=0, x16=cell(20.5), x18=cell(20.5), x26=0x7F30)
    lv.add(retail_record('tstairs'), 9.5, 14.5, x26=0x7F35)
    food = retail_record('tfood')
    for k, id_ in enumerate(FOOD):
        lv.add(food, 3.5 + k * 0.25, 12.5, x26=id_)
    return lv


def throw_lane(e, log, food_id, y, tx):
    i = e.find_obj(food_id)
    OA.take(e, 1, i, log)
    OA.walk_wait(e, 1, 5.5, y)
    e.wait_ticks(5)
    log(f't{e.ticks()} member 1 at {OA.pos(e, 1)} throws obj {i} toward ({tx},{y})')
    OA.throw(e, 1, tx, y)
    h = OA.track_flight(e, i, log)
    return {'final': h[-1][1:3] if h else None, 'type': h[-1][5] if h else None,
            'max_x': max(p[1] for p in h) if h else None}


def run(e, log):
    res = {}
    for m, (x, y) in zip((0, 2, 3), ((14.5, 19.5), (15.5, 19.5), (15.5, 18.5))):
        OA.walk(e, m, x, y)                 # out of the flight paths
    e.wait_ticks(80)
    log('party', [OA.pos(e, m) for m in range(4)])
    res['pit'] = throw_lane(e, log, FOOD[0], 10.5, 12.5)
    res['stairs'] = throw_lane(e, log, FOOD[1], 14.5, 12.5)
    res['control'] = throw_lane(e, log, FOOD[2], 17.5, 12.5)
    res['onto_pit'] = throw_lane(e, log, FOOD[3], 10.5, 8.5)
    e.wait_ticks(30)
    i = e.find_obj(FOOD[3])
    res['onto_pit_after30'] = OA.pos(e, i)
    e.shot('o2-end.png')
    return res
