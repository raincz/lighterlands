"""R1_party_6 (party.md "Torch in a carried chest"): at fuel >= 20 a lit torch inside a carried
chest lights its carrier's cell but its light lags, catching up now and then. What sets
light_dirty ($33070) then?

Setup as P3 (lab level, UI moves the torch into the chest the member holds; the torch is relit by
poke with fuel 36; night poked). Then a UAE memwatch on writes to $33070 ('w 0 33070 2 W') while
member 0 walks east and back; every hit's PC and registers are logged with the tick and the
member's cell.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R1_party_6.py --slot 11 --work DIR
"""
import importlib.util, os, time, re
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('pa', os.path.join(HERE, '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
cell = pa.testmap.cell


def level():
    return pa.lab_level(sign=False, stairs=False, door=False)


def run(e, log):
    res = {}
    e.set_warp(False)
    torch, chest = e.find_obj(pa.TORCH_ID), e.find_obj(pa.CHEST_ID)
    c = e.ctrl(0)
    e.command(1, 0, cell(12.5), cell(10.25), torch, 2)
    e.wait_until(lambda: e.s16(c + 8) == torch * 48, timeout=60)
    e.wait_ticks(10)
    e.command(1, 0, cell(13.5), cell(17.5), chest, 0)
    e.wait_until(lambda: e.s16(c + 8) == chest * 48, timeout=60)
    x, y = pa.portrait_xy(e, 0); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    e.click_at(59 + 6, 30 + 6); time.sleep(0.5)
    e.click_at(168 + 6, 31 + 6); time.sleep(0.5)
    res['chest12'] = e.obj(chest)[0x12:0x14].hex()
    e.mouse_to(160, 100); e.button(3); time.sleep(1)
    a = e.obj_addr(torch)
    e.w8(a + 0x1E, 36); e.w8(a + 0x15, e.r8(a + 0x15) | 0x40)
    pa.make_night(e); e.wait_ticks(10)
    res['torch'] = e.obj(torch).hex(); res['ctrl2a'] = hex(e.r8(c + 0x2A))
    log(res)
    e.command(0, 0, cell(22.5), cell(17.5))
    e.wait_ticks(2)
    out = e.dbg('w 0 33070 2 W')
    log('dbg', out[-300:])
    hits = []
    back_sent = False
    t_end = time.time() + 150
    while time.time() < t_end and len(hits) < 80:
        e.go()
        o = e.wait_break(timeout=30)
        if o is None:
            log('no break'); break
        # the debugger prints the registers; take the PC
        m = re.findall(r'PC[: ]+([0-9A-Fa-f]{6,8})', o)
        pc = m[-1] if m else None
        h = dict(t=e.ticks(), pc=pc, cell=pa.member_cell(e, 0), val=e.r16(0x33070))
        hits.append(h)
        if len(hits) <= 3:
            log(o[-900:])
        log('hit', h)
        if not back_sent and pa.member_cell(e, 0)[0] >= 22:
            e.command(0, 0, cell(13.5), cell(17.5)); back_sent = True
    e.dbg('w 0')
    e.go()
    res['hits'] = hits
    from collections import Counter
    res['pc_counts'] = Counter(h['pc'] for h in hits)
    return res
