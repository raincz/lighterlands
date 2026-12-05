"""P9: open a door, save, reload: is it still open?

Not runnable through retail_run.py (it needs a writable save disk): run it directly,
    .venv/bin/python tools/retail_cases/P9.py --slot N --work DIR
It boots the lab level (door + lever + gate, no other objects) with _party-a.launch_with_save_disk():
disk copies in the work dir, a blank save.adf in the floppy swap list (F6 = save disk into DF0,
F7 = disk 1 back). Member 0 pulls the lever (operate command), the gate opens the door, then the
game is saved through the inventory disk button (Save, OK, Retry -> the game formats the blank
disk and writes saved.dat). As a control the live door record is then poked back to closed
(frame 0, off, closed position), and the game is loaded through the same button (Load, Load,
"load saved game", "ready to play"). The door record and the map edge flags are read after the
load, and member 0 walks through the doorway."""
import importlib.util, os, sys, time, json, argparse
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

# dialog buttons, game pointer coordinates (from screenshots)
DISK_BUTTON = (0xBA + 10, 0xA5 + 8)        # inventory: disk menu zone (inv_buttons #2)
SAVE_BTN, LOAD_BTN = (89, 101), (157, 101)   # "save or load ?" box
DLG_LEFT = (113, 101)                        # "ok" of "please insert disk for game save."
RETRY = (92, 110)                            # "retry" of "please insert disk to save your game on!"
WARN_LOAD = (184, 101)                       # "load" of "warning! current game will be lost..."


def level():
    return pa.lab_level(torch=False, chest=False, sign=False, stairs=False)


def door(e, fp):
    r = e.obj(e.find_obj(pa.DOOR_ID))
    return dict(t=e.ticks(), frame=r[0x0b], s14=hex(r[0x14]), pos=pa.obj_xy(e, e.find_obj(pa.DOOR_ID)),
                flag_20_24=hex(e.r8(fp + 24 * 64 + 20)), flag_20_23=hex(e.r8(fp + 23 * 64 + 20)),
                flag_20_25=hex(e.r8(fp + 25 * 64 + 20)))


def shots(e, prefix, n, gap=1.5):
    for i in range(n):
        time.sleep(gap); e.shot(f'{prefix}{i}.png')


def run(e, log):
    res = {}
    fp = e.r32(pa.MAP_FLAGS_PTR)
    res['before'] = door(e, fp); log('before', res['before'])
    lever = e.find_obj(pa.LEVER_ID)
    e.command(3, 0, pa.testmap.cell(19.5), pa.testmap.cell(23.5), lever, 1)
    e.wait_until(lambda: e.obj(e.find_obj(pa.DOOR_ID))[0x14] & 0x10 and e.obj(e.find_obj(pa.DOOR_ID))[0x0b] == 2, timeout=60)
    e.wait_ticks(10)
    res['opened'] = door(e, fp); log('opened', res['opened'])
    e.shot('p9-open.png')
    # save
    x, y = pa.portrait_xy(e, 0); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    e.click_at(*DISK_BUTTON); time.sleep(1.5); e.shot('p9-diskmenu.png')
    e.key('F6'); time.sleep(1)
    e.click_at(*SAVE_BTN); shots(e, 'p9-save-a', 3)
    e.click_at(*DLG_LEFT); shots(e, 'p9-save-b', 3)        # ok -> read fails -> "insert disk" box
    e.click_at(*RETRY); shots(e, 'p9-save-c', 8)           # retry -> format + write -> "game saved."
    res['save_adf_nonzero'] = sum(1 for b in open(os.path.join(e.work, 'save.adf'), 'rb').read() if b)
    log('save.adf non-zero bytes', res['save_adf_nonzero'])
    e.key('Return'); time.sleep(1.5)                       # back in the inventory
    # control: close the live door in RAM, so only the load can make it open again
    i = e.find_obj(pa.DOOR_ID); a = e.obj_addr(i)
    e.w16(a + 0x0A, 0); e.w8(a + 0x14, 0); e.w16(a + 2, 0x1400); e.w16(a + 4, 0x1880)
    res['poked_closed'] = door(e, fp); log('poked closed', res['poked_closed'])
    e.click_at(*DISK_BUTTON); time.sleep(1.5)
    e.click_at(*LOAD_BTN); time.sleep(2); e.shot('p9-load-warning.png')
    e.click_at(*WARN_LOAD); shots(e, 'p9-load-a', 4)       # "click to load saved game"
    e.key('Return'); shots(e, 'p9-load-b', 5)              # loads, "ready to play"
    e.key('Return'); time.sleep(1.5)
    fp = e.r32(pa.MAP_FLAGS_PTR)
    res['after_load'] = door(e, fp); log('after load', res['after_load'])
    e.shot('p9-after-load.png')
    e.command(0, 0, pa.testmap.cell(19.5), pa.testmap.cell(24.5)); time.sleep(4)
    e.command(0, 0, pa.testmap.cell(22.5), pa.testmap.cell(24.5)); time.sleep(6)
    res['member0_after_walk_through'] = pa.obj_xy(e, 0); log('member 0', res['member0_after_walk_through'])
    e.shot('p9-walk-through.png')
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    e = pa.launch_with_save_disk(a.work, a.slot, level().disk_files())
    res = None
    try:
        e.boot(log=log)
        res = run(e, log)
    except Exception as ex:
        import traceback; log(traceback.format_exc()); res = {'error': str(ex)}
    finally:
        if not a.keep:
            pa.hard_stop(e)
    log('RESULT ' + json.dumps(res))
