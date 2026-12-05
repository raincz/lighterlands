"""R1_party_5: save and load, three party.md questions.

- "Secret walls after loading": level 4 as level 1 with the party in the trapped room (as O18);
  the brick opens destroy 10407 (cell (39,6) flags $88 -> $00). Saved; then, as a control, the
  cell's flags are poked back to $88 (wall) in RAM; loaded: is the wall gone again?
  (destroy.obj INIT clears the latch +0x15 bit 1 and calls its own TICK ($84-$D0), which hands the
  cell to the wall remover again while the request bit +0x14 bit 6 is still set.)
- "RNG after loading": rng_state $35376 lies in the saved block ($35296..$44020). It is poked to
  $12345678 just before the save and to $DEADBEEF after it; after the load the LFSR distance from
  $12345678 is computed (_emulator.lfsr_distance).
- "Help after loading": game_load ($1604E) waits up to $5DB frames after reading saved.dat, ending
  early when key_table+$5F (Help, $4A9B) is down ($1609A-$160A6). Two loads at normal speed: the
  first without a key, the second with Help pressed repeatedly; each is timed in PAL frames
  ($C5A4) and host seconds while dat_453E is set (st at $16056, sf at $160B0).

    .venv/bin/python tools/retail_cases/R1_party_5.py --slot 10 --work DIR
"""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r1', os.path.join(HERE, '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)
_s = importlib.util.spec_from_file_location('ob', os.path.join(HERE, '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from _emulator import lfsr_distance  # noqa: E402

SAVE_DISK = True
FRAMES = 0xC5A4
LOADING = 0x453E
DISK_BUTTON = (0xBA + 10, 0xA5 + 8)
SAVE_BTN, LOAD_BTN = (89, 101), (157, 101)
DLG_LEFT = (113, 101)
RETRY = (92, 110)
WARN_LOAD = (184, 101)


def level():
    lv = ob.RetailLevel(4)
    lv.start = (33, 2)
    return lv


def cellflag(e):
    return e.r8(e.r32(ob.MAP_FLAGS) + 6 * 64 + 39)


def open_inventory(e):
    x, y = r1.portrait_xy(e, 0); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)


def do_load(e, log, label, help_key):
    """from the inventory screen: disk button, Load, confirm; time the dat_453E span"""
    e.click_at(*DISK_BUTTON); time.sleep(1.5)
    e.click_at(*LOAD_BTN); time.sleep(2)
    e.click_at(*WARN_LOAD); time.sleep(2)
    e.shot(f'{label}-click-to-load.png')
    e.key('Return')
    t0 = time.time()
    if not e.wait_until(lambda: e.r8(LOADING), timeout=30, poll=0.002):
        return dict(error='load flag never set')
    f0, h0 = e.r16(FRAMES), time.time()
    log(label, 'load started', time.time() - t0)
    n_help = 0
    while e.r8(LOADING) and time.time() - h0 < 90:
        if help_key and time.time() - h0 > 1.0:
            e.key('Help', hold=0.15); n_help += 1
        else:
            time.sleep(0.01)
    f1, h1 = e.r16(FRAMES), time.time()
    e.shot(f'{label}-after-load.png')
    return dict(frames=(f1 - f0) & 0xFFFF, host_s=round(h1 - h0, 2), help_presses=n_help)


def run(e, log):
    res = {}
    brick, wall = e.find_obj(10406), e.find_obj(10407)
    res['cell_before'] = hex(cellflag(e))
    ob.act(e, 3, 0, brick)
    e.wait_until(lambda: cellflag(e) == 0, timeout=60)
    e.wait_ticks(10)
    res['cell_opened'] = hex(cellflag(e)); res['wall_14_opened'] = hex(e.obj(e.find_obj(10407))[0x14])
    log(res)
    # save
    open_inventory(e)
    e.click_at(*DISK_BUTTON); time.sleep(1.5)
    e.key('F6'); time.sleep(1)
    e.w32(r1.RNG, 0x12345678)
    e.click_at(*SAVE_BTN); time.sleep(4)
    e.click_at(*DLG_LEFT); time.sleep(4)
    e.click_at(*RETRY); time.sleep(10)
    e.shot('r1p5-saved.png')
    res['rng_after_save'] = hex(e.r32(r1.RNG))
    res['rng_steps_save'] = lfsr_distance(0x12345678, e.r32(r1.RNG), limit=100000)
    res['save_adf_nonzero'] = sum(1 for b in open(os.path.join(e.work, 'save.adf'), 'rb').read() if b)
    e.key('Return'); time.sleep(1.5)
    # controls
    e.w32(r1.RNG, 0xDEADBEEF)
    e.w8(e.r32(ob.MAP_FLAGS) + 6 * 64 + 39, 0x88)
    res['cell_poked_closed'] = hex(cellflag(e))
    e.set_warp(False); time.sleep(1)
    res['load1_no_key'] = do_load(e, log, 'load1', False)
    log(res['load1_no_key'])
    rng = e.r32(r1.RNG)
    res['rng_right_after_load'] = hex(rng)
    res['rng_steps_from_saved_marker'] = lfsr_distance(0x12345678, rng, limit=1_000_000)
    for _ in range(3):
        time.sleep(1.5); e.key('Return')
    e.wait_ticks(30)
    res['cell_after_load'] = hex(cellflag(e))
    res['wall_14_after_load'] = hex(e.obj(e.find_obj(10407))[0x14])
    res['tick_after_load'] = e.ticks()
    e.shot('r1p5-after-load1.png')
    log(res)
    # second load, with Help
    e.set_warp(True)
    open_inventory(e)
    e.set_warp(False); time.sleep(1)
    res['load2_help'] = do_load(e, log, 'load2', True)
    for _ in range(3):
        time.sleep(1.5); e.key('Return')
    e.wait_ticks(10)
    res['cell_after_load2'] = hex(cellflag(e))
    e.command(0, 0, int(39.5 * 256), int(5.5 * 256))
    e.wait_ticks(100)
    res['leader_after_walk_north'] = e.pos(0)
    log(res)
    return res


if __name__ == '__main__':
    r1.main(sys.modules[__name__])
