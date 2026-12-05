"""R2_party_2 (party.md open list, "Floor clicks during a scroll"): the frame interrupt keeps
running the UI handler $AAEE during a view scroll. Does a floor click made then queue a walk
command, and is the clicked point picked against the old or the new view origin ($18446)?

Retail level 1 after quick start, normal speed. The walk cursor (mode 2) is set, the pointer is
parked on floor point P (east of the leader, on the path of E2's scrolling walk), the leader is
sent east to (22.5, 12.5); as soon as the scroll counter $12898 turns non-zero the pointer is
clicked (trials at scroll counter 6, 3, 1, 6, 4). The command queue, the scroll counter, the view origin and the tick counter are polled
until well after the scroll. The queued x/y is compared with the map point under the pointer
for the old and the new origin.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R2_party_2.py --slot 11 --work DIR
"""
import os, time, importlib.util
from testmap import cell
_s = importlib.util.spec_from_file_location('r2', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_party.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)


def level():
    return None


def map_point(e, origin, gx, gy):
    """inverse of Emu.screen_of for a given origin pointer"""
    d = origin - e.r32(0x34B4C)
    s, t = (gx + 16) / 16, gy / 8
    u, v = (s - t) / 2, (s + t) / 2
    return round(u + d % 64, 3), round(v + d // 64, 3)


def trial(e, log, dx, dy, tag, at=6):
    res = {}
    L = e.r16(r2.r1.LEADER)
    lx, ly = e.pos(L)
    P = (int(lx) + dx + 0.5, int(ly) + dy + 0.5)
    o0 = e.r32(r2.VIEW_ORIGIN)
    gx, gy = e.screen_of(*P)
    e.set_mode(2)
    e.mouse_to(gx, gy, tol=0)
    m = e.mouse()
    res.update(leader=L, leader_pos=(lx, ly), P=P, screen=(gx, gy), mouse=m, origin0=hex(o0),
               P_under_old=map_point(e, o0, *m), mode=e.r16(0xDCFA + 0x112))
    e.command(0, L, cell(lx + 8), cell(ly))
    if not e.wait_until(lambda: e.r16(r2.SCROLL) != 0, timeout=30, poll=0.002):
        res['error'] = 'no scroll'
        return res
    t_s = e.ticks()
    e.wait_until(lambda: 0 < e.r16(r2.SCROLL) <= at, timeout=5, poll=0.002)
    oc = e.r32(r2.VIEW_ORIGIN)
    Pc = map_point(e, oc, *m)
    res.update(click_at_counter=e.r16(r2.SCROLL), origin_at_click=hex(oc), P_under_click_origin=Pc,
               cell_flags_at_click=hex(e.map_cell(int(Pc[0]), int(Pc[1]))),
               recentre_flag=e.r8(0x33004))
    q_before = r2.cmdq(e)
    e.click()
    samples = []
    t0 = time.time()
    while time.time() - t0 < 4.0:
        samples.append((round(time.time() - t0, 3), e.ticks() - t_s, e.r16(r2.SCROLL),
                        hex(e.r32(r2.VIEW_ORIGIN)), tuple(q for q in r2.cmdq(e) if q[0] >= 0)))
        time.sleep(0.01)
    # compress: keep changes only
    comp = [samples[0]] + [s for p, s in zip(samples, samples[1:]) if s[1:] != p[1:]]
    o1 = e.r32(r2.VIEW_ORIGIN)
    res.update(q_before=[q for q in q_before if q[0] >= 0], timeline=comp, origin1=hex(o1),
               P_under_new=map_point(e, o1, *m))
    queued = [s[4] for s in samples if s[4]]
    res['first_queued'] = queued[0] if queued else None
    if queued and queued[0]:
        cmd, mem, x, y = queued[0][0]
        res['queued_point'] = (x / 256, y / 256)
    e.wait_ticks(40)
    res['leader_after'] = e.pos(L)
    e.shot(f'r2p2-{tag}.png')
    log(tag, res)
    return res


def run(e, log):
    res = {}
    e.wait_ticks(20)
    e.set_warp(False); time.sleep(1)
    for tag, at in (('A', 6), ('B', 3), ('C', 1), ('D', 6), ('E', 4)):
        res[tag] = trial(e, log, 1, 1, tag, at)
        e.wait_ticks(30)
    e.set_warp(True)
    return res
