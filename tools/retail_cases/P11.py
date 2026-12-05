"""P11 formation editor bug: in the inventory, lift a marker, drop it on another member's cell
(swap), close the inventory with the swapped-out marker still on the cursor."""
import importlib.util, os, time
from testmap import Level

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    return lv


def walk(e, L, x, y):
    if e.r16(pb.CURSOR_MODE) != 4:
        pb.panel_button(e, L, 5); time.sleep(0.3)
    e.command(0, L, int(x * 256), int(y * 256))
    e.wait_ticks(10)
    for _ in range(100):
        e.wait_ticks(4)
        if all(not (e.r8(e.obj_addr(i) + 0x14) & 2) for i in range(4)):
            break
    e.wait_ticks(12)


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    pb.panel_button(e, L, 5); time.sleep(0.4)
    e.key('F1'); time.sleep(0.4)
    walk(e, L, 20.5, 16.5)
    res['baseline'] = f'grids {pb.grids(e)}; after walking north: {pb.fmt_members(e)}'
    log(res['baseline'])
    pb.open_inventory(e, L, log)
    log('grids in inventory', pb.grids(e), 'preset', e.r16(pb.PRESET_CUR))
    e.shot('inv0.png')
    cx, cy = pb.centre(pb.GRID1[5], 11, 11)          # row 1, col 1: marker '2' (member 1)
    e.click_at(cx, cy); time.sleep(0.6)
    log('lifted: inv_mode', e.r16(pb.INV_MODE), 'held', e.r16(pb.INV_HELD), 'grids', pb.grids(e))
    e.shot('inv1_lifted.png')
    cx, cy = pb.centre(pb.GRID1[9], 11, 11)          # row 2, col 1: marker '3' (member 2) -> swap
    e.click_at(cx, cy); time.sleep(0.6)
    log('swapped: inv_mode', e.r16(pb.INV_MODE), 'held', e.r16(pb.INV_HELD), 'src', hex(e.r32(pb.INV_SRC)),
        'grids', pb.grids(e))
    e.shot('inv2_swapped.png')
    pb.close_inventory(e)
    time.sleep(0.5)
    g = pb.grids(e)
    bank = e.rd(pb.PRESETS, 32)
    res['after_close'] = f'grids {g}; inv_mode {e.r16(pb.INV_MODE)}'
    log(res['after_close'])
    # reopen to show the editor state
    pb.open_inventory(e, L, log); e.shot('inv3_reopened.png'); pb.close_inventory(e); time.sleep(0.5)
    before = pb.fmt_members(e)
    walk(e, L, 20.5, 26.5)
    res['walk_after'] = f'before {before}; after walking south 10 cells: {pb.fmt_members(e)}'
    log(res['walk_after'])
    e.shot('walk_after.png')
    return res
