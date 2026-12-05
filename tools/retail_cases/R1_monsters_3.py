"""R1-monsters 3: is the first-tick grunt silent after a real exit too?
Test level 1 has an exit at (14.5,17.5) to retail level 2 (dest (2.25,3.125), the level-1 stairs'
destination). Level 2 holds 7 visible monster7 (hurt sound 6), +0x2E = 0 in the data, so each
would grunt with p 1/2 on its first tick if that tick were not muted.
All four members walk into the exit. Logged: sfx counter $28456 and sfx_mute $28458 sampled
continuously, the level switch tick, the settle tick count dat_182ac ($182AC), and every level-2
monster's +0x2E / HP before and after.
Also dumps the party records $44E20..$44EDF (member index at +0x26/+0x27, HP +0x20, script +0x1C)."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, TYPE
from _monsters import SFX_COUNT, SFX_MUTE

CUR_LEVEL = 0x358DA
SETTLE_N = 0x182AC
HURT_TYPES = {TYPE[n] for n in ('monster3', 'monster4', 'monster7', 'tmummy', 'tfireman', 'tvalk', 'tanubis',
                                'tlyncher', 'monster5')}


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
        t = struct.unpack('>h', r[:2])[0]
        if t in HURT_TYPES:
            out.append(dict(i=i, type=t, hp=struct.unpack('>H', r[0x20:0x22])[0], e2=r[0x2E], lvl=r[0x1B],
                            id=struct.unpack('>H', r[0x26:0x28])[0]))
    return out


def run(e, log):
    dump = e.rd(0x44E20, 0xC0)
    party = []
    for m in range(4):
        r = dump[m * 0x30:(m + 1) * 0x30]
        log(f'member {m}: {r.hex()}')
        party.append(dict(type=struct.unpack('>h', r[:2])[0], x26=struct.unpack('>H', r[0x26:0x28])[0],
                          x27=r[0x27], hp=struct.unpack('>H', r[0x20:0x22])[0], x1c=struct.unpack('>H', r[0x1C:0x1E])[0]))
    lvl0 = e.r16(CUR_LEVEL)
    for m in range(4):
        e.issue(lambda m=m: e.walk(m, 14.5, 17.5), m)
    samples = []
    t_sw = None
    t0 = time.time()
    last = None
    while time.time() - t0 < 90:
        v = (e.ticks(), e.r16(CUR_LEVEL), e.r16(SFX_COUNT), e.r8(SFX_MUTE), e.r16(SETTLE_N))
        if last is None or v[1:] != last[1:]:
            samples.append(v); log('tick %d level %d sfx %d mute %d settle %d' % v)
        last = v
        if v[1] != lvl0 and t_sw is None:
            t_sw = v[0]
        if t_sw is not None and v[3] == 0 and v[0] - t_sw > 5:
            break
        time.sleep(0.002)
    if t_sw is None:
        e.shot('r1m3_no_switch.png')
        return dict(party=party, error='no level switch', samples=samples)
    first = monsters(e)
    log('after settle', first)
    sfx_a = e.r16(SFX_COUNT); ta = e.ticks()
    e.wait_ticks(40)
    sfx_b = e.r16(SFX_COUNT)
    later = monsters(e)
    e.shot('r1m3_level2.png')
    return dict(party=party, samples=samples, t_switch=t_sw, monsters_after_settle=first,
                sfx_40_ticks_after=(ta, sfx_a, sfx_b), monsters_later=later)
