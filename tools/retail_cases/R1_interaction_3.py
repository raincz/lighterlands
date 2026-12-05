"""R1_interaction_3: does the level 10 ambush deliver both keys to a party that survives?

O4 + O4b in one run. The party enters level 10 at (22.5,12.5) (exit from a blank level 1, as O4),
all four stand on plate 11320 (22.5,10.5): teleporter 11334 appears and sends key 11351 (code 9)
and whatever monsters stand on it. Survival is forced with a setup poke: every monster2
(11352-11354) that leaves the sealed pocket (y >= 7) is hidden (type negated) as soon as it is
seen there, so nothing fights the party. Then all four walk (via y 12.5) onto plate 11321
(25.5,10.5): teleporter 11336 should send key 11350 (code 8) and the monsters left on it.
Logged: keys, teleporters, monsters, party HP."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import cell

SPOTS_A = [(22.25, 10.25), (22.75, 10.25), (22.25, 10.75), (22.75, 10.75)]
SPOTS_B = [(25.25, 10.25), (25.75, 10.25), (25.25, 10.75), (25.75, 10.75)]
IDS = dict(plateA=11320, plateB=11321, tele334=11334, tele336=11336, key8=11350, key9=11351,
           mon352=11352, mon353=11353, mon354=11354)


def level():
    lv, _ = OA.exit_level(10, (22.5, 12.5), start=(4, 5))
    return lv


def guard(e, objs, hidden, log):
    """hide monsters that have left the pocket (setup poke)"""
    for k in ('mon352', 'mon353', 'mon354'):
        i = objs[k]
        a = OA.OBJ + 0x30 * i
        t = e.s16(a)
        if t >= 0 and OA.pos(e, i)[1] >= 7 and k not in hidden:
            e.w16(a, ~t)
            hidden[k] = (e.ticks(), OA.pos(e, i))
            log(f'  t{e.ticks()} {k} out of the pocket at {OA.pos(e, i)}: hidden (setup)')


def watch(e, log, objs, ticks, hidden):
    seen = {}
    t0 = e.ticks(); last = None
    while e.ticks() - t0 < ticks:
        t = e.ticks()
        if t == last:
            time.sleep(0.003); continue
        last = t
        guard(e, objs, hidden, log)
        cur = {k: OA.state(e, i) for k, i in objs.items() if not k.startswith('plate')}
        cur['hp'] = tuple(e.r16(OA.OBJ + 0x30 * m + 0x20) for m in range(4))
        for k, v in cur.items():
            if seen.get(k) != v and not (k.startswith('tele') and seen.get(k) and seen[k][0] == v[0]):
                log(f'  t{t} {k}: {v}')
        seen = cur
    return seen


def move_party(e, log, spots, via_y=12.5):
    for m in range(4):
        x, y = spots[m]
        OA.walk_wait(e, m, x, via_y, timeout=40)
    for m in range(4):
        OA.walk_wait(e, m, *spots[m], timeout=40)
    log(f't{e.ticks()} party at ' + ' '.join(str(OA.pos(e, m)) for m in range(4)))


def run(e, log):
    OA.go_through_exit(e, log)
    objs = {k: e.find_obj(v) for k, v in IDS.items()}
    log('objs', objs)
    hidden = {}
    for m in range(4):
        OA.walk(e, m, *SPOTS_A[m])
    log(f'--- t{e.ticks()} all four to plate 11320')
    a = watch(e, log, objs, 300, hidden)
    e.shot('after-A.png')
    log(f'--- t{e.ticks()} to plate 11321')
    move_party(e, log, SPOTS_B)
    b = watch(e, log, objs, 300, hidden)
    e.shot('after-B.png')
    return {'after_A': {k: a[k] for k in ('key8', 'key9', 'hp')}, 'after_B': {k: b[k] for k in ('key8', 'key9', 'hp')},
            'monsters_out': hidden, 'dead_mask': e.dead_mask()}
