"""S3: HEAL on a member during its death animation. Setup pokes: caster (member 0) magic level 4
(HEAL needs 4), caster HP raised, scrolls recharged between trials; victims get FORCE 0 and
pending damage (ctrl +0x44) so the real damage -> HP 0 -> death script 3 path runs.
Trial 0 measures the HEAL release time on a living, hurt member (3). Trials 1-2 kill members 1
and 2 at chosen ticks after the HEAL is queued (as the UI builds it, target = the victim), so
the release lands inside the ~10-tick death animation."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.add(scroll(5, 0x7F01), 9.5, 9.5)       # HEAL
    lv.add(scroll(0, 0x7F02), 9.5, 10.5)      # carried by victim 1: is the inventory dropped?
    return lv


def state(e, m):
    r = e.obj(m)
    return (struct.unpack('>h', r[:2])[0], struct.unpack('>H', r[0x20:0x22])[0], r[0x1C], r[0x1D])


def kill(e, m, dmg=60):
    e.w8(e.ctrl(m) + 0x52, 0)
    e.w16(e.ctrl(m) + 0x44, dmg)


def follow(e, log, m, t0, n, tag, sc, kill_at=None):
    hist, last, killed = [], None, False
    while e.ticks() - t0 < n:
        if kill_at is not None and not killed and e.ticks() - t0 >= kill_at:
            kill(e, m); killed = e.ticks() - t0
        s = state(e, m) + (e.r8(addr(0) + 0x1C), e.r8(addr(sc) + 0x1E))
        if s != last:
            hist.append((e.ticks() - t0, s))
            log(tag, e.ticks() - t0, 'victim type/hp/script/step, caster script, scroll power', s)
            last = s
        time_ok = e.wait_until(lambda: True, timeout=0.01, poll=0.002)
    return hist, killed


def run(e, log):
    e.wait_ticks(5)
    tough(e, members=[0])
    set_magic(e, 0, 4)
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    item = e.find_obj(0x7F02)
    give(e, 1, item)
    xp1 = e.r16(e.ctrl(1) + 0x36), e.r16(e.ctrl(1) + 0x38)
    res = {}
    # trial 0: release time on a living member
    e.w16(addr(3) + 0x20, 3)
    t0 = e.ticks()
    cast(e, 0, 12.75, 17.75, sc, target_idx=3)
    h, _ = follow(e, log, 3, t0, 40, 'T0', sc)
    res['T0_living'] = h
    rel = next((t for t, s in h if s[1] > 3), None)
    res['heal_release_tick'] = rel
    for k, (m, lead) in enumerate(((1, 6), (2, 3))):
        e.wait_ticks(20)
        e.w8(addr(sc) + 0x1E, 50)              # recharge (setup)
        t0 = e.ticks()
        cast(e, 0, *pos(e, m), sc, target_idx=m)
        h, killed = follow(e, log, m, t0, 60, f'T{k + 1}', sc, kill_at=(rel or 24) - lead)
        res[f'T{k + 1}_member{m}'] = dict(killed_at=killed, hist=h, end=state(e, m))
        e.shot(f'T{k + 1}.png')
    res['victim1_item'] = dict(hand=hand(e, 1), item_pos=pos(e, item), carried=bool(e.r8(addr(item) + 0x14) & 1),
                               victim_pos=pos(e, 1))
    res['victim1_force_str'] = (e.r8(e.ctrl(1) + 0x52), e.r8(e.ctrl(1) + 0x3C), e.r8(e.ctrl(1) + 0x4C))
    res['victim1_xp_before_after'] = (xp1, (e.r16(e.ctrl(1) + 0x36), e.r16(e.ctrl(1) + 0x38)))
    res['dead_mask'] = e.r8(0x358DD)
    res['bones'] = [(i, pos(e, i)) for i in find_type(e, 12)]
    return res
