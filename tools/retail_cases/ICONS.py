"""ICONS: retail inventory icons (module +0x04, `object_icon` $11C18) for a set of known items,
to compare with the bake (sprites/<type>/icon_NN.png). Lab level 1.
Member 0 gets, by setup poke (give()): a chest in hand (open-chest icon while its inventory is
shown), then in slots 1..15: FIREBALL scroll (readable), FREEZE scroll (level 4: blank at the
starting magic level), a spent LIGHT scroll (power 1: blank), a lit and an unlit torch, swords
frame 0..3, keys frame 0, 3, 7, food frame 2, flask frame 1, shield frame 3. Then its inventory
screen is opened (right click on the portrait) and shot. Logged: each item's +0x0A, +0x15, +0x1E, the
member's magic level, the copper palette (the inventory screen's: PALETTES.DAT entry 4), and
both screen buffers (icons-screen0.bin, icons-screen1.bin).
tools/retail_cases/ICONS_compare.py WORK compares the buffers with the bake."""
import importlib.util, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
from _magic import scroll, give, magic, addr  # noqa: E402
from testmap import retail_record  # noqa: E402

ITEMS = []   # (label, id)


def level():
    lv = pa.lab_level(torch=False, sign=False, stairs=False, door=False)
    nid = iter(range(0x7F40, 0x7F80))

    def put(label, template, **f):
        i = next(nid)
        lv.add(template, 14.5, 12.5 + 0.1 * len(ITEMS), loose=True, x26=i, **f)
        ITEMS.append((label, i))

    put('scroll FIREBALL', scroll(0, 0))
    put('scroll FREEZE', scroll(4, 0))
    put('scroll LIGHT spent', scroll(1, 0, power=1))
    torch = retail_record('ttorch')
    put('torch lit', torch, x0a=8, x15=(0x40, 1), x1e=(36, 1), x23=(0x24, 1))
    put('torch unlit', torch, x0a=14, x15=(0, 1), x1e=(36, 1), x23=(0, 1))
    sword = retail_record('tsword')
    for f in range(4):
        put(f'sword {f}', sword, x0a=f)
    key = retail_record('tkey')
    for f in (0, 3, 7):
        put(f'key {f}', key, x0a=f)
    put('food 2', retail_record('tfood'), x0a=2)
    put('flask 1', retail_record('tflask'), x0a=1)
    put('shield 3', retail_record('shield'), x0a=3)
    return lv


def run(e, log):
    res = {'magic': magic(e, 0)}
    e.set_warp(False)
    e.wait_ticks(5)
    idx = {label: e.find_obj(i) for label, i in ITEMS}
    # fill slots 1..15 first (give() pushes the old hand item into the first free slot)
    for label, _ in reversed(ITEMS):
        give(e, 0, idx[label])
    give(e, 0, e.find_obj(pa.CHEST_ID))
    e.wait_ticks(5)
    res['slots'] = pa.slots(e, 0)
    res['items'] = {}
    for label in idx:
        a = addr(idx[label])
        res['items'][label] = dict(frame=e.r16(a + 0x0A), b15=hex(e.r8(a + 0x15)), b1e=e.r8(a + 0x1E))
    log(res)
    e.shot('icons-panel.png')
    x, y = pa.portrait_xy(e, 0); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    e.shot('icons-inventory.png')
    # both screen buffers (`$186E8`, `$186EC`: 4 planes of 40 × 200 bytes, $1F40 apart) and the
    # copper palette (`$178C4`: colour k's value at +4k), for the comparison by colour index
    for k, ptr in enumerate((0x186E8, 0x186EC)):
        open(os.path.join(e.work, f'icons-screen{k}.bin'), 'wb').write(e.rd(e.r32(ptr), 4 * 0x1F40))
    res['palette'] = [f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)]
    log('palette', res['palette'])
    return res
