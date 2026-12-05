"""M12 (Amiga re-check): the Lyncher's ranged attack. Retail tlyncher record (level 13) placed at
(40.5,17.5) in an open room, already chasing member 0 at (12,17). Changed for safety: attack 0
(fireball damage = attack + 3 = 3) and melee damage class 0; party HP topped up (setup). Expect:
volleys of three tfireb in one tick, the first at speed $40 toward the target member's position at
release, the two others about +-8 degrees off and 0.88x as fast."""
import os, sys, time, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster, Watch, party, fmt, show, snap, Shots

IDS = {0x7F01: 'tlyncher'}


def level():
    lv = Level()
    lv.room(8, 10, 50, 24)
    lv.start = (12, 17)
    tpl = retail_record('tlyncher')
    lv.add(monster(tpl, 40.5, 17.5, 0x7F01, hp=999, terr=(1, 0, 0x3E, 0x3F), f07=0xA6, attack=0,
                   defence=0x5A, dmg=0, aggr=0x99, sight=0x40, state=5, target=0))
    return lv


def run(e, log):
    show(e, IDS)
    w = Watch(e, log, list(IDS), keys=('state', 'tgt', 'face', 'script', 'cool'))
    sh = Shots(e, log)
    t0 = e.ticks()
    pos_at = {}
    while e.ticks() - t0 < 900:
        w.poll()
        n = len(sh.all)
        sh.poll()
        if len(sh.all) > n:
            pos_at[e.ticks()] = party(e)
            if len(sh.all) <= 6:
                e.shot(f'volley-{len(sh.all)}.png')
        for m in range(4):
            if e.r16(e.obj_addr(m) + 0x20) < 15:
                e.w16(e.obj_addr(m) + 0x20, 20)
        time.sleep(0.005)
    # group shots by creation tick
    vol = {}
    for s in sh.all:
        vol.setdefault(s['t0'], []).append(s)
    out = []
    for t, ss in sorted(vol.items()):
        v = []
        for s in ss:
            vx, vy = s['vel']
            v.append(dict(idx=s['idx'], vel=s['vel'], speed=round(math.hypot(vx, vy), 1),
                          angle=round(math.degrees(math.atan2(vy, vx)), 1), start=(s['start'][0] / 256, s['start'][1] / 256),
                          shooter=s['shooter'], dmg=s['dmg']))
        k = min(pos_at, key=lambda q: abs(q - t)) if pos_at else None
        pp = pos_at.get(k) or []
        aim = [round(math.degrees(math.atan2(p['y'] * 256 - ss[0]['start'][1], p['x'] * 256 - ss[0]['start'][0])), 1)
               for p in pp]
        out.append(dict(t=t, n=len(ss), shots=v, angle_to_members=aim))
    return dict(volleys=out[:12], n_volleys=len(out), sizes=[o['n'] for o in out], final=fmt(w.hist[0x7F01][-1][1]))
