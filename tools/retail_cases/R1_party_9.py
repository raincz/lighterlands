"""R1_party_9 (party.md "Torch in a carried chest", follow-up to R1_party_6): with light_dirty
left at a clean 0 (the _party-a make_night() poke writes $FFFF there, which makes light_update
$180EA recompute the light every tick for up to 65535 ticks), does the lit patch of a torch inside
a carried chest move only when the view scrolls (the scroll routine calls light_reset/light_sources
directly at $129AC/$129B0)? Setup as P3/R1_party_6; then light_dirty := 1 (one recompute) and
member 0 walks east and back while (tick, member cell, bright-cell centre, scroll counter $12898)
is logged on every change.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R1_party_9.py --slot 11 --work DIR
"""
import importlib.util, os, time
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('pa', os.path.join(HERE, '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
_s = importlib.util.spec_from_file_location('r6', os.path.join(HERE, 'R1_party_6.py'))
r6 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r6)
cell = pa.testmap.cell
level = r6.level


def centre(e):
    g = pa.light_grid(e, 0, 0, 40, 30)
    b = [(x, y) for y in range(31) for x in range(41) if g[y][x] == 2]
    return (round(sum(x for x, y in b) / len(b), 1), round(sum(y for x, y in b) / len(b), 1)) if b else None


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
    e.mouse_to(160, 100); e.button(3); time.sleep(1)
    a = e.obj_addr(torch)
    e.w8(a + 0x1E, 36); e.w8(a + 0x15, e.r8(a + 0x15) | 0x40)
    e.w16(pa.DAY_PHASE, 3); e.w16(pa.PHASE_CD, 30000)
    e.w16(pa.LIGHT_DIRTY, 1)
    e.wait_ticks(5)
    res['dirty_after_setup'] = e.r16(pa.LIGHT_DIRTY)
    hist, last = [], None
    for tx in (22.5, 13.5):
        e.command(0, 0, cell(tx), cell(17.5))
        t0 = e.ticks()
        while e.ticks() - t0 < 130:
            ce = centre(e)
            if ce is None:
                continue
            s = (pa.member_cell(e, 0)[0], ce, e.r16(0x12898), e.r16(pa.LIGHT_DIRTY))
            if s != last:
                hist.append((e.ticks(),) + s); log(hist[-1]); last = s
            time.sleep(0.01)
    res['history (tick, member x, bright centre, scroll counter, light_dirty)'] = hist
    return res
