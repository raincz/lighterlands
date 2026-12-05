"""R4_movement_1: is a plate's press/release on level re-entry, and the gate it drives, visible/audible?
(movement.md "Needs an emulator", round 4, Q1; also Q2's party-record weight.)

Code: level_enter ($17F8C) -> sub_38f6 (objects_setup_level: every plate's INIT sets +0x07 bit 7)
-> ... -> level_settle_ticks ($182AE): sets sfx_mute ($28458), then runs settle_tick ($182DE:
game_tick_objects, ..., use_queue_run $2D70 -> events_run_due + gates_evaluate $2D9C) without
drawing until 50 frames have passed. So the re-weigh, the gate pass and a delay-0 action all run
inside the muted, undrawn settle; a delayed action (delay x 8 ticks) can land after it.

Level 1 (test), room x 2..34, y 8..24, start (4, 9):
 A  plate 100..200 at (12.5,12.5) under a penned monster1 (152) -> pressed at load. Gate GA
    (revert-on-release, show) -> hidden ration IA at (9.5,12.5) shown. Monster killed by HP poke:
    plate stays stale-pressed, IA stays shown. Expect on re-entry: plate releases, IA hidden.
 E  teleporter (22.5,22.5) carrying a ration to plate E (1..3) at (27.5,14.5); it arrives after the
    plate's load weigh, so E stays released. Gate GE (mode 0, show, delay 0) -> IE at (30.5,14.5).
    Expect on re-entry: E pressed, IE shown inside the settle.
 F  same with a teleporter at (22.5,18.5) -> plate F at (27.5,20.5); gate GF (mode 0, show,
    delay 6 = 48 ticks) -> IF at (30.5,20.5). Expect: F pressed in the settle, IF shown after it.
Party leaves by an exit (4.5,20.5) to retail level 2 and returns by level 2's stairs 10032
(destination poked to (4.5,16.5)). A background sampler logs level, sfx_mute, sfx count, ticks,
the three plates, the three indicators' types and the gates' mode bytes on every change.
"""
import importlib.util, os, sys, time
_s = importlib.util.spec_from_file_location('r4m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r4_movement.py'))
r4m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r4m)
OA, oaddr = r4m.OA, r4m.oaddr
from testmap import Level, retail_record, cell, TYPE
from _monsters import monster

PA, PE, PF = 0x7F10, 0x7F14, 0x7F15
IA, IE, IF = 0x7F40, 0x7F44, 0x7F45
MON = 0x7F01
FE, FF = 0x7F34, 0x7F35
TE, TF = 0x7F23, 0x7F24
EXIT = 0x7F50
L2_STAIRS = 10032
G = {}


def level():
    lv = Level()
    lv.room(2, 8, 34, 24)
    lv.start = (4, 9)
    plate = retail_record(id=10933)
    food = retail_record('tfood')
    hidden_food = (~TYPE['tfood']) & 0xFFFF
    G['A'] = lv.gate([(PA, 0)], target=IA, action=3, mode=1)
    G['E'] = lv.gate([(PE, 0)], target=IE, action=3, mode=0)
    G['F'] = lv.gate([(PF, 0)], target=IF, action=3, mode=0, delay=6)

    def P(x, y, id_, lo, hi, g):
        lv.add(plate, x, y, x26=id_, x16=lo, x18=hi, x22=g, x24=0xFFFF, x07=(0x80, 1), x14=(0, 1))
    P(12.5, 12.5, PA, 100, 200, G['A'])
    lv.add(monster('monster1', 12.5, 12.5, MON, hp=200, state=3, c28=250, scan=250, terr=(12, 12, 1, 1),
                   hidden=False, period=1))
    P(27.5, 14.5, PE, 1, 3, G['E'])
    P(27.5, 20.5, PF, 1, 3, G['F'])
    tele = retail_record('ttele', level=5, id=10496)
    lv.add(tele, 22.5, 22.5, x12=0, x14=(0, 1), x16=cell(27.5), x18=cell(14.5), x26=TE, visible=True)
    lv.add(food, 22.5, 22.5, x26=FE, loose=True, visible=True)
    lv.add(tele, 22.5, 18.5, x12=0, x14=(0, 1), x16=cell(27.5), x18=cell(20.5), x26=TF, visible=True)
    lv.add(food, 22.5, 18.5, x26=FF, loose=True, visible=True)
    for id_, x, y in ((IA, 9.5, 12.5), (IE, 30.5, 14.5), (IF, 30.5, 20.5)):
        lv.add(food, x, y, x00=hidden_food, x26=id_, loose=True)
    lv.add_exit(4.5, 20.5, 2, (2.25, 3.125), id_=EXIT)
    return lv


def run(e, log):
    res = {}
    e.wait_ticks(60)
    ix = {k: e.find_obj(v) for k, v in dict(PA=PA, PE=PE, PF=PF, IA=IA, IE=IE, IF=IF, mon=MON, FE=FE, FF=FF).items()}
    log('indices', ix, 'gates', G)
    ga = e.r32(r4m.GATES)
    IDS = dict(PA=PA, PE=PE, PF=PF, IA=IA, IE=IE, IF=IF, FE=FE, FF=FF)

    def st():
        j = {k: e.find_obj(v) for k, v in IDS.items()}
        return dict(plates={k: r4m.plate(e, j[k]) for k in ('PA', 'PE', 'PF')},
                    ind={k: e.s16(oaddr(j[k])) for k in ('IA', 'IE', 'IF')},
                    gmode={k: hex(e.r8(e.r32(r4m.GATES) + G[k] + 2)) for k in G},
                    food={k: OA.pos(e, j[k]) for k in ('FE', 'FF')})
    res['party_1A'] = [e.r8(oaddr(m) + 0x1A) for m in range(4)]
    res['mon_1A'] = e.r8(oaddr(ix['mon']) + 0x1A)
    res['load'] = st()
    log('after load', res['load'], 'party +1A', res['party_1A'], 'mon +1A', res['mon_1A'])
    e.w16(oaddr(ix['mon']) + 0x20, 0)
    e.wait_ticks(200)
    res['A_dead'] = dict(st(), mon_type=e.s16(oaddr(ix['mon'])), mon_1A=e.r8(oaddr(ix['mon']) + 0x1A))
    log('after kill', res['A_dead'])
    e.shot('before_leave.png')
    ok = OA.go_through_exit(e, log, ex_xy=(4.5, 20.5))
    res['left'] = dict(ok=bool(ok), level=e.r16(r4m.CUR_LEVEL))
    if not ok:
        e.shot('no_exit.png'); return res
    e.wait_ticks(30)
    st_ = e.find_obj(L2_STAIRS)
    sa = oaddr(st_)
    e.w16(sa + 0x16, cell(4.5)); e.w16(sa + 0x18, cell(16.5))
    probes = dict(lvl=(r4m.CUR_LEVEL, 2), mute=(r4m.SFX_MUTE, 1), sfx=(r4m.SFX_COUNT, 2), tick=(r4m.TICKS, 4),
                  pa14=lambda s: s.by_id(PA, 0x14, 1), pe14=lambda s: s.by_id(PE, 0x14, 1),
                  pf14=lambda s: s.by_id(PF, 0x14, 1), pa15=lambda s: s.by_id(PA, 0x15, 1),
                  ia=lambda s: s.by_id(IA, 0, 2), ie=lambda s: s.by_id(IE, 0, 2), if_=lambda s: s.by_id(IF, 0, 2),
                  fey=lambda s: s.by_id(FE, 4, 2), ffy=lambda s: s.by_id(FF, 4, 2),
                  gA=(ga + G['A'] + 2, 1), gE=(ga + G['E'] + 2, 1), gF=(ga + G['F'] + 2, 1))
    e.set_warp(os.environ.get('R4M1_WARP') == '1')      # default: real A500 speed for the return
    smp = r4m.Sampler(e, probes).start()
    ok = OA.go_through_exit(e, log, ex_xy=(1.5, 0.5))
    e.wait_until(lambda: e.r8(r4m.SFX_MUTE) == 0, timeout=60)
    log(f't{e.ticks()} sfx_mute clear')
    e.wait_ticks(80)
    rows = smp.stop()
    log('sampler error', getattr(smp, 'err', None))
    e.set_warp(True)
    res['back'] = dict(ok=bool(ok), level=e.r16(r4m.CUR_LEVEL))
    lvl_away = rows[0][1] if rows else None
    t_entry = next((r[0] for r in rows if r[1] != lvl_away), None)
    prev = None
    for r in rows:
        if t_entry and r[0] < t_entry - 0.5:
            continue
        key = r[1:4] + r[5:]
        if key == prev:
            continue
        prev = key
        log(f'  {(r[0] - (t_entry or r[0])) * 1000:+8.1f}ms {smp.fmt(r)}')
    res['rows_after_entry'] = [smp.fmt(r) for r in rows if t_entry and r[0] >= t_entry]
    res['after'] = st()
    log('after re-entry', res['after'])
    res['party_1A_after'] = [e.r8(oaddr(m) + 0x1A) for m in range(4)]
    log('party +1A after re-entry', res['party_1A_after'])
    e.shot('reentry.png')
    return res
