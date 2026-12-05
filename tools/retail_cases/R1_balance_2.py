"""R1_balance_2: do rats hurt the party, how much and how often?
A retail rat record (trat nth=1: period 1, attack 0, damage class 0, aggression 0, HP 30) three
cells east of the quick-start party in a closed room. Phase A (quick-start FORCE 70): log every
rat state/script change and every member HP/FORCE change. Phase B: all FORCE poked to 0 and HP to
200, to see the raw bites on HP. A bite = the rat's script word +0x1C becoming $02xx (state 7)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record

WARP = False
NA = 2400
NB = 2400


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('trat', nth=1), 15.5, 17.5, x26=0x7F02)
    return lv


def snap(e, ri):
    ra = e.obj_addr(ri)
    m = []
    for n in range(4):
        c = e.ctrl(n)
        m.append((e.r16(e.obj_addr(n) + 0x20), e.r8(c + 0x52)))
    return dict(rat_state=e.r8(ra + 0x29), rat_scr=e.r16(ra + 0x1C), rat_tgt=e.r8(ra + 0x2B),
                rat_cd=e.r8(ra + 0x28), rat_xy=(e.r16(ra + 2), e.r16(ra + 4)), members=m)


def phase(e, log, ri, n, tag):
    t0 = e.ticks()
    prev = snap(e, ri)
    log(tag, 'start', prev)
    bites, bite_ticks, hp_loss, force_loss, per_bite = 0, [], 0, 0, []
    pending = None
    first_state7 = None
    while e.ticks() - t0 < n:
        s = snap(e, ri)
        t = e.ticks() - t0
        if s['rat_state'] == 7 and first_state7 is None:
            first_state7 = t
        if (s['rat_scr'] >> 8) == 2 and (prev['rat_scr'] >> 8) != 2:
            if pending is not None:
                per_bite.append(pending)
            bites += 1; bite_ticks.append(t); pending = 0
        for k, ((h0, f0), (h1, f1)) in enumerate(zip(prev['members'], s['members'])):
            if h1 < h0: hp_loss += h0 - h1
            if f1 < f0: force_loss += f0 - f1
            if (h1, f1) != (h0, f0):
                if pending is not None:
                    pending += max(0, h0 - h1) + max(0, f0 - f1)
                log(f't{t} m{k} hp {h0}->{h1} force {f0}->{f1}')
        if (s['rat_state'], s['rat_scr'] >> 8) != (prev['rat_state'], prev['rat_scr'] >> 8):
            log(f"t{t} rat state {s['rat_state']} scr {s['rat_scr']:#06x} tgt {s['rat_tgt']} xy {s['rat_xy']}")
        prev = s
        time.sleep(0.003)
    if pending is not None:
        per_bite.append(pending)
    gaps = [b - a for a, b in zip(bite_ticks, bite_ticks[1:])]
    r = dict(ticks=e.ticks() - t0, bites=bites, first_state7=first_state7, hp_loss=hp_loss,
             force_loss=force_loss, per_bite=per_bite, gaps=gaps, end=snap(e, ri))
    log(tag, r)
    return r


def run(e, log):
    ri = e.find_obj(0x7F02)
    res = {'A': phase(e, log, ri, NA, 'A')}
    e.shot('r1b2_A.png')
    for n in range(4):
        e.w8(e.ctrl(n) + 0x52, 0)
        e.w16(e.obj_addr(n) + 0x20, 200)
    res['B'] = phase(e, log, ri, NB, 'B')
    e.shot('r1b2_B.png')
    return res
