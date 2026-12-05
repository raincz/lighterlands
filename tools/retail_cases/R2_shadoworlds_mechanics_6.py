"""R2-6: R2-2's pointer sweep with the pod-room door 10598 really open. In R2-2 the gate-style "on"
event left the door at frame 0 (closed). Here the wall lever 10628 at (27.875, 21.5) is used through
the use queue (as a member's operate arrival does; R1-7: its gate 9 opens the door after 16 ticks).
Then: door record, the visible set, and the examine-mode pointer sweep of the whole view
(cells reached by ctrl +0xA6 against visible bits). Afterwards the leader is walked 2 cells south
(to (27.5, 21.5)) and the sweep repeated."""
from R2_shadoworlds_mechanics_2 import sweep, CMODE, HEAD


def run(e, log):
    e.goto(4, 27.5, 19.5, log=log)
    e.wait_ticks(10)
    L = e.leader()
    e.click_win(*HEAD)
    e.wait_ticks(5)
    if e.r16(CMODE) != 0xA:
        e.w16(CMODE, 0xA); log('poked cursor mode $A')
    lever, door = e.find_obj(10628), e.find_obj(10598)
    log('door before', e.obj(door).hex())
    e.use(lever)
    e.wait_ticks(60)
    log('lever', e.obj(lever).hex(), 'door after', e.obj(door).hex())
    res = {'open': sweep(e, L, log, 'door open (lever)')}
    e.shot('c6-open.png')
    e.walk(27.5, 21.5, L)
    e.wait_ticks(40)
    log('leader at', e.pos(L), 'door', e.obj(door).hex())
    res['near'] = sweep(e, L, log, 'leader at (27.5, 21.5)')
    e.shot('c6-near.png')
    return {k: {kk: vv for kk, vv in v.items() if kk != 'reached'} for k, v in res.items()}
