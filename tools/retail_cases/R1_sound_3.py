"""R1-sound 3: is a monster's first-tick grunt also silent after a real exit (not the quick start)?

Test level 1 has an exit at (14.5,17.5) to retail level 2, arriving at (2.25,3.125). Retail level 2
holds visible monster7s whose stored +0x2E is 0 (first-tick hurt sound with p 1/2, monsters.md).
A UAE breakpoint on $28462 (sfx_request's 'rts' taken while sfx_mute is set) catches every
request dropped by the mute; each hit logs the effect id / slot from the stack (a7+6 / a7+4),
the tick and sfx_play_count. All four members walk into the exit. After the switch the level-2
monsters' +0x2E (now = HP low byte once their first tick has run) and the play count are read."""
import os, sys, time, struct, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, TYPE
import _r1_sound as rs

CUR_LEVEL = 0x358DA
REG = re.compile(r'([DA][0-7]) ([0-9A-F]{8})')
HURT = {TYPE['monster7']}


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add_exit(14.5, 17.5, 2, (2.25, 3.125))
    return lv


def monsters(e):
    out = []
    for i in range(4, e.nobj()):
        r = e.obj(i)
        if struct.unpack('>h', r[:2])[0] in HURT:
            out.append(dict(i=i, id=struct.unpack('>H', r[0x26:0x28])[0], hp=struct.unpack('>H', r[0x20:0x22])[0],
                            e2=r[0x2E], lvl=r[0x1B]))
    return out


def run(e, log):
    lvl0 = e.r16(CUR_LEVEL)
    c0 = e.r16(rs.SFX_PLAY_COUNT)
    for m in range(4):
        e.issue(lambda m=m: e.walk(m, 14.5, 17.5), m)
    log('walk issued, tick', e.ticks(), 'count', c0)
    out = e.dbg('f 28462')
    log('dbg', out[-200:])
    hits = []
    for k in range(40):
        e.go()
        s = e.wait_break(timeout=25)
        if s is None:
            log('no further break'); break
        rg = dict(REG.findall(s))
        a7 = int(rg.get('A7', '0'), 16)
        slot, eid = struct.unpack('>HH', e.rd(a7 + 4, 4))
        h = dict(id=hex(eid), slot=slot, tick=e.ticks(), level=e.r16(CUR_LEVEL), mute=e.r8(rs.SFX_MUTE),
                 count=e.r16(rs.SFX_PLAY_COUNT), settle_n=e.r16(0x182AC))
        hits.append(h); log(h)
    # left in the debugger (see E5: resuming after wait_break is unreliable); try anyway
    try:
        e.dbg('f 28462')   # toggles the breakpoint off in UAE
        e.go()
        time.sleep(1.0)
    except Exception as ex:
        log('resume failed', ex)
    t = e.ticks(); time.sleep(1.0)
    running = e.ticks() != t
    mons = monsters(e) if running else None
    log('running', running, 'level', e.r16(CUR_LEVEL), 'count', e.r16(rs.SFX_PLAY_COUNT), 'monsters', mons)
    return dict(level_before=lvl0, level_after=e.r16(CUR_LEVEL), count_before=c0,
                count_after=e.r16(rs.SFX_PLAY_COUNT), muted_requests=hits, monsters=mons)
