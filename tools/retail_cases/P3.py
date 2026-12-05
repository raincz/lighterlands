"""P3: put a lit torch in a chest and carry the chest. Lab level: lit wall torch + empty chest.
Normal speed. Member 0 takes the torch, then the chest (chest in hand, torch in slot 1), opens its
inventory and moves the torch into the chest's first content slot through the UI (lift from slot 1
at (59,30), drop on content slot (168,31)). Logged: torch +0x15 (bit 6 lit), chest +0x12.
Then (engine question, setup poke): the torch inside the chest is relit by RAM (+0x15 |= $40) with
fuel 36, night is poked, and member 0 walks 13 -> 22 -> 13 on row 17 while the bright-cell centre is
logged against the member's cell; then fuel is poked to 15 (< 20) and the walk repeated."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
cell = pa.testmap.cell


def level():
    return pa.lab_level(sign=False, stairs=False, door=False)


def centre(e):
    g = pa.light_grid(e, 0, 0, 40, 30)
    b = [(x, y) for y in range(31) for x in range(41) if g[y][x] == 2]
    return (sum(x for x, y in b) / len(b), sum(y for x, y in b) / len(b)) if b else None


def walk_log(e, log, torch, tx, ty, n):
    e.command(0, 0, cell(tx), cell(ty))
    out, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        c = centre(e)
        if c is None:            # read during a recompute
            continue
        s = (pa.member_cell(e, 0)[0], c[0], e.obj(torch)[0x1E])
        if s != last:
            out.append((e.ticks(),) + s); last = s
        time.sleep(0.02)
    lag = sum(1 for x in out if x[1] != x[2])
    log(f'walk to {tx}: {len(out)} changes, {lag} with light off the member cell'); log(out)
    return out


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
    res['slots'] = pa.slots(e, 0)[:3]
    x, y = pa.portrait_xy(e, 0); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    e.shot('p3-inventory.png')
    def st():
        t, ch = e.obj(torch), e.obj(chest)
        return dict(t=e.ticks(), torch15=hex(t[0x15]), lit=bool(t[0x15] & 0x40), fuel=t[0x1E], chest12=ch[0x12:0x14].hex(),
                    ctrl2a=hex(e.r8(c + 0x2A)), slots=pa.slots(e, 0)[:3])
    res['before'] = st(); log('before', res['before'])
    e.click_at(59 + 6, 30 + 6); time.sleep(0.5)
    res['lifted'] = st(); log('lifted', res['lifted'])
    e.click_at(168 + 6, 31 + 6); time.sleep(0.5)
    res['in_chest'] = st(); log('in chest', res['in_chest'])
    e.shot('p3-torch-in-chest.png')
    e.wait_ticks(200)
    res['in_chest_200'] = st(); log('200 ticks later', res['in_chest_200'])
    e.mouse_to(160, 100); e.button(3); time.sleep(1)
    # engine question: a lit torch inside a carried chest
    a = e.obj_addr(torch)
    e.w8(a + 0x1E, 36); e.w8(a + 0x15, e.r8(a + 0x15) | 0x40)
    pa.make_night(e); e.wait_ticks(4)
    res['relit_poke'] = st(); log('relit by poke', res['relit_poke'], 'centre', centre(e))
    res['walk_fuel36_out'] = walk_log(e, log, torch, 22.5, 17.5, 130)
    res['walk_fuel36_back'] = walk_log(e, log, torch, 13.5, 17.5, 130)
    e.w8(a + 0x1E, 15)
    res['walk_fuel15_out'] = walk_log(e, log, torch, 22.5, 17.5, 130)
    res['walk_fuel15_back'] = walk_log(e, log, torch, 13.5, 17.5, 130)
    return res
