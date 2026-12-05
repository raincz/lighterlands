"""S6: POISON CLOUD on undead (tmummy, monster7, tlyncher), a control monster (monster1) and next to
the party. Setup pokes: caster magic level 4 (POISON CLOUD needs 4 -> decay 2), party HP raised.
Monsters are retail records kept on their cells (territory 1x1, aggression 0) with HP 200."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *

MON = [('tmummy', 0x7E01, 20.5, 11.5), ('monster7', 0x7E02, 20.5, 15.5), ('tlyncher', 0x7E03, 20.5, 19.5),
       ('monster1', 0x7E04, 20.5, 23.5)]


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    for name, id_, x, y in MON:
        lv.add(penned(retail_record(name), x, y, 200, id_))
    for k in range(5):
        lv.add(scroll(10, 0x7F01 + k), 6.5, 8.5 + k)
    return lv


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    log('\n'.join(e.objs()))
    mons = {name: e.find_obj(id_) for name, id_, *_ in MON}
    res = {'start': {n: (pos(e, i), hp(e, i)) for n, i in mons.items()}}
    for k, (name, id_, x, y) in enumerate(MON):
        sc = e.find_obj(0x7F01 + k)
        give(e, 0, sc)
        i = mons[name]
        cast(e, 0, *pos(e, i), sc)
        e.wait_ticks(35)
    e.shot('clouds.png')
    clouds = find_type(e, 46)
    log('clouds', [(c, pos(e, c), e.r16(addr(c) + 0x1E), e.r8(addr(c) + 0x25)) for c in clouds])
    hist = {n: [] for n in mons}
    cl = {}
    expo = {n: 0 for n in mons}
    t0 = e.ticks()
    while e.ticks() - t0 < 600:
        cs = find_type(e, 46)
        for c in cs:
            cl[c] = (pos(e, c), e.r16(addr(c) + 0x1E))
        for n, i in mons.items():          # samples with a settled, live cloud within +-$C0 (strict)
            mp = pos(e, i)
            if any(abs(pos(e, c)[0] - mp[0]) < 0.75 and abs(pos(e, c)[1] - mp[1]) < 0.75
                   and 0 < e.r16(addr(c) + 0x1E) < 300 for c in cs):
                expo[n] += 1
        for n, i in mons.items():
            v = (hp(e, i), pos(e, i))
            if not hist[n] or hist[n][-1][1:] != v:
                hist[n].append((e.ticks() - t0,) + v)
        if e.ticks() - t0 > 60 and not find_type(e, 46):
            break
        e.wait_ticks(3)
    for n in mons:
        log(n, hist[n][:3], '...', hist[n][-3:])
    res['clouds_settled'] = cl
    res['exposed_samples'] = expo
    res['dist'] = {n: [(round(abs(p[0] - pos(e, i)[0]), 2), round(abs(p[1] - pos(e, i)[1]), 2))
                       for p, _ in cl.values()] for n, i in mons.items()}
    log('clouds', cl)
    res['monsters'] = {n: dict(hp_end=hp(e, mons[n]), changes=len(hist[n]) - 1, first=hist[n][:4],
                               last=hist[n][-1]) for n in mons}
    # party: a cloud one cell south of the party (front row within 0.75 cell of it)
    sc = e.find_obj(0x7F05)
    give(e, 0, sc)
    tough(e)
    hp0 = [hp(e, m) for m in range(4)]
    f0 = [e.r8(e.ctrl(m) + 0x52) for m in range(4)]
    cast(e, 0, 12.5, 18.5, sc)
    e.wait_ticks(40)
    c = find_type(e, 46)
    res['party_cloud'] = [(x, pos(e, x)) for x in c]
    t0 = e.ticks()
    while e.ticks() - t0 < 500 and find_type(e, 46):
        e.wait_ticks(10)
    res['party_hp'] = (hp0, [hp(e, m) for m in range(4)])
    res['party_force'] = (f0, [e.r8(e.ctrl(m) + 0x52) for m in range(4)])
    res['party_pos'] = [pos(e, m) for m in range(4)]
    e.shot('party_cloud.png')
    return res
