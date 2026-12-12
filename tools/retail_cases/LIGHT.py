"""LIGHT: how retail draws light (reference captures for the renderer; party.md, Light, Drawing).

Scene set by the environment variable LIGHT_SCENE (default corridor); run each into its own work
dir (assets/analysis/skr/checks/LIGHT/<scene>). The party starts where the scene is, so the view
is centred on it (the view centre is about (+2.25, -1.25) cells from the start cell).

A dungeon lab: retail level 2 (palette 0, dungeon tiles, base light always 0) installed as level 1,
its objects and gates dropped and its walls wiped in x 2..40, y 2..30, then:
  corridor: one cell wide, row y 6, x 3..30, a lit wall torch (retail 11644, fuel 36) on the north
            wall of cell (17, 6);
  room:     x 8..17, y 12..22, a swinging door (retail 10080, closed) in the east wall at
            (18.0, 16.5), a sword (12.5, 21.5), a key (16.5, 20.5) and a torch (unlit) to carry.
Scenes (positions set by poke, then light_dirty; every scene re-pokes the torches' fuel):
  corridor:     the party unlit in the corridor: leader (15, 6) and (19, 6) bright, (20, 6) dim,
                (22, 6) dark; then the wall torch out (corridor_dark);
  room:         room_torch: the leader at (12, 18) carrying the lit torch; the others at (13, 18)
                bright, (15, 18) dim, (17, 18) dark; room_dark: the torch put out (total
                darkness); room_light60: the leader's LIGHT at intensity $60 (ctrl +0x6E, duration
                +0x6C), no torch.
Each scene saves <scene>.png and logs the light bits (0 '.', 1 ':', 2 '#') of x 2..32, y 2..28, the
raw map flags of the same box, and the cells the view shows. Run with tools/retail_run.py."""
import importlib.util
import os
import struct

_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
from testmap import Level, retail_record  # noqa: E402

TORCH_W, TORCH_C, DOOR, SWORD, KEY = 0x7F21, 0x7F22, 0x7F23, 0x7F25, 0x7F26
BOX = (2, 2, 32, 28)
SCENE = os.environ.get('LIGHT_SCENE', 'corridor')


def level():
    lv = Level.from_retail(2)
    lv.objects = []
    lv.gates = b''
    lv.wall_slot = 0
    for y in range(2, 31):
        for x in range(2, 41):
            i = y * 64 + x
            lv.a[i] &= 0x0F
            lv.b[i] = 0
    # corridor y 6, x 3..30
    for x in range(3, 31):
        lv.wall_n(x, 6)
        lv.wall_n(x, 7)
    lv.wall_w(3, 6)
    lv.wall_w(31, 6)
    lv.add(retail_record(id=11644), 17.5, 6.0, x26=TORCH_W)
    # room x 8..17, y 12..22, door gap at (18, 16)
    lv.room(8, 12, 17, 22)
    lv.wall_w(18, 16, on=False)
    lv.add(retail_record(id=10080), 18.0, 16.5, x0a=0, x26=DOOR)
    lv.add('tsword', 12.5, 21.5, visible=True, loose=True, x26=SWORD)
    lv.add('tkey', 16.5, 20.5, visible=True, loose=True, x26=KEY)
    lv.add('ttorch', 10.5, 13.5, visible=True, loose=True, x26=TORCH_C)
    lv.start = (15, 6) if SCENE == 'corridor' else (12, 18)
    return lv


def place(e, cells):
    """members 0..3 to cell centres (x, y)"""
    for k, (x, y) in enumerate(cells):
        e.wr(e.obj_addr(k) + 2, struct.pack('>HH', int((x + 0.5) * 256), int((y + 0.5) * 256)))


def fuel(e, idx, lit=True):
    a = e.obj_addr(idx)
    e.w8(a + 0x1E, 36)
    e.w8(a + 0x23, 0x24 if lit else 0)
    e.w8(a + 0x15, (e.r8(a + 0x15) | 0x40) if lit else (e.r8(a + 0x15) & ~0x40))


def dump(e, log, name):
    x0, y0, x1, y1 = BOX
    fp = e.r32(pa.MAP_FLAGS_PTR)
    slots = e.r16(0x34B58)
    d = e.rd(fp, 64 * (y1 + 1))
    s = e.rd(fp + slots, 64 * (y1 + 1))
    vo = e.r32(0x18446) - fp
    rows, raw, vis = [], [], []
    for y in range(y0, y1 + 1):
        rows.append(f'{y:2} ' + ''.join('.:#?'[d[y * 64 + x] & 3] for x in range(x0, x1 + 1)))
        raw.append(f'{y:2} ' + ' '.join(f'{d[y * 64 + x]:02x}' for x in range(x0, x1 + 1)))
        vis.append(f'{y:2} ' + ''.join('v' if s[y * 64 + x] & 0x80 else '.' for x in range(x0, x1 + 1)))
    head = '   ' + ''.join(str(x % 10) for x in range(x0, x1 + 1))
    log(f'== {name}: light (x {x0}..{x1}; . dark, : dim, # bright), view origin cell ({vo % 64},{vo // 64})')
    log(head); log('\n'.join(rows))
    log(f'== {name}: visible from the leader (map_slots bit 7)'); log(head); log('\n'.join(vis))
    log(f'== {name}: raw map flags'); log('\n'.join(raw))
    flat = [d[y * 64 + x] & 3 for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
    return {'counts': [flat.count(i) for i in range(4)], 'grid': rows,
            'members': [pa.member_cell(e, m) for m in range(4)], 'view_origin': (vo % 64, vo // 64)}


def scene(e, log, name, res):
    e.w16(pa.LIGHT_DIRTY, 1)
    e.wait_ticks(6)
    res[name] = dump(e, log, name)
    e.shot(f'{name}.png')


def run(e, log):
    res = {}
    tw, tc = e.find_obj(TORCH_W), e.find_obj(TORCH_C)
    fuel(e, tc, lit=False)
    if SCENE == 'corridor':
        fuel(e, tw)
        place(e, [(15, 6), (19, 6), (20, 6), (22, 6)])
        scene(e, log, 'corridor', res)
        fuel(e, tw, lit=False)
        scene(e, log, 'corridor_dark', res)
        return res
    place(e, [(12, 18), (13, 18), (15, 18), (17, 18)])
    fuel(e, tw, lit=False)
    e.give(0, tc)
    fuel(e, tc)
    scene(e, log, 'room_torch', res)
    fuel(e, tc, lit=False)
    scene(e, log, 'room_dark', res)
    c = e.ctrl(0)
    e.w16(c + 0x6C, 4000)
    e.w8(c + 0x6E, 0x60)
    e.w8(c + 0x2A, (e.r8(c + 0x2A) | 1) & ~0x30)
    scene(e, log, 'room_light60', res)
    return res
