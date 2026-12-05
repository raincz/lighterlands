"""P1 (torch light shape in the dark) and P2 (holding the attack/use panel button lights / puts out
a torch in hand).

Lab level: a lit wall torch (fuel 36) on the north wall of cell (12,10). The game runs at normal
speed (warp off after boot) so the torch is still fresh. Member 0 takes the torch from the wall
(take command), walks to (16.5,17.5); the day phase is poked to night (outdoor level 1: night base
light 0 = a dark dungeon for the light code). Then the light bits of the map are read.
P2: panel button 3 of member 0 is held ~1.5 s, twice (put out, then light), sampling the torch
record (+0x15 bit 6 lit, +0x23 light intensity), the hold counter $A95A and the lit-cell counts."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
cell = pa.testmap.cell


def level():
    return pa.lab_level(chest=False, sign=False, stairs=False, door=False)


def run(e, log):
    res = {}
    e.set_warp(False)
    torch = e.find_obj(pa.TORCH_ID)
    c = e.ctrl(0)
    e.command(1, 0, cell(12.5), cell(10.25), torch, 2)            # take the torch off the north wall
    e.wait_until(lambda: e.s16(c + 8) == torch * 48, timeout=60)
    pa.walk_to(e, 0, 16.5, 17.5)
    pa.make_night(e); e.wait_ticks(4)
    t = e.obj(torch)
    g = pa.light_grid(e, 8, 10, 26, 26)
    res['P1'] = dict(member_cell=pa.member_cell(e, 0), fuel=t[0x1E], intensity=hex(t[0x23]), lit=bool(t[0x15] & 0x40),
                     counts=pa.counts(g), grid=pa.grid_str(g).split('\n'))
    log('P1', res['P1']['counts'], 'fuel', t[0x1E]); log(pa.grid_str(g))
    e.shot('p1-torch-night.png')
    # P2
    def sample():
        r = e.obj(torch)
        return (e.ticks(), bool(r[0x15] & 0x40), r[0x23], e.r16(0xA95A), pa.counts(pa.light_grid(e, 8, 10, 26, 26))['bright'])
    for k, what in enumerate(('put out', 'light')):
        s = pa.hold_panel(e, 0, 3, 1.5, sample)
        s += [sample() for _ in range(6) if not time.sleep(0.1)]
        dedup = [x for i, x in enumerate(s) if i == 0 or x[1:3] != s[i - 1][1:3] or x[4] != s[i - 1][4]]
        res[f'P2_{what}'] = dedup
        log('P2', what, dedup)
        e.shot(f'p2-{what.replace(" ", "")}.png')
        time.sleep(1)
    return res
