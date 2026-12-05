"""Helpers for the round-1 party.md checks (R1_party_*).

launch_cfg(): Emu.launch() with extra FS-UAE config lines (memory size, save disk, ...), since
Emu.launch() writes its config and starts FS-UAE in one go. main(): a stand-alone runner for cases
that need such a launch (retail_run.py can't pass a config):

    .venv/bin/python tools/retail_cases/R1_party_N.py --slot 10 --work DIR [--keep]

A case using it defines level() (or None), run(e, log), and optional EXTRA_CFG (str) and
SAVE_DISK (bool: blank writable save disk in the swap list, F6 = save disk into DF0, F7 = disk 1).
"""
import os, sys, time, json, argparse, subprocess, struct, traceback, signal

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import amiga_emu  # noqa: E402
import testmap  # noqa: E402

UI = 0xDCFA
PORTRAIT_ZONES = 0x12CDC
LEADER = 0x358DE
AWAY = 0x3557C
DEAD = 0x358DD
CUR_LEVEL = 0x358DA
RNG = 0x35376
DAY_PHASE, PHASE_CD = 0x358C8, 0x358CE
LIGHT_DIRTY = 0x33070
MAP_FLAGS_PTR = 0x34B4C


def launch_cfg(work, slot, files=None, extra_cfg='', save_disk=False, warp=True):
    work = os.path.abspath(work)
    old = os.path.join(work, 'state.json')
    if os.path.exists(old):
        pid = json.load(open(old)).get('uae')
        if pid and os.path.exists(f'/proc/{pid}'):
            raise RuntimeError(f'{work} belongs to a running emulator (pid {pid})')
    os.makedirs(os.path.join(work, 'fb'), exist_ok=True)
    os.makedirs(os.path.join(work, 'base'), exist_ok=True)
    d2 = open(os.path.join(amiga_emu.AMIGA, 'disk2.adf'), 'rb').read()
    if files:
        d2 = testmap.patch_disk(d2, files)
    open(os.path.join(work, 'disk2.adf'), 'wb').write(d2)
    d1 = os.path.join(amiga_emu.AMIGA, 'disk1.adf')
    swap = ''
    if save_disk:
        save = os.path.join(work, 'save.adf')
        open(save, 'wb').write(bytes(901120))
        d1 = os.path.join(work, 'disk1.adf')
        open(d1, 'wb').write(open(os.path.join(amiga_emu.AMIGA, 'disk1.adf'), 'rb').read())
        swap = (f'floppy_image_0 = {d1}\nfloppy_image_1 = {save}\nwritable_floppy_images = 1\n'
                'keyboard_key_f6 = action_drive_0_insert_floppy_1\n'
                'keyboard_key_f7 = action_drive_0_insert_floppy_0\n')
    else:
        swap = 'writable_floppy_images = 0\n'
    rom = os.path.join(amiga_emu.ROMDIR, sorted(f for f in os.listdir(amiga_emu.ROMDIR)
                                                if f.lower().endswith('.rom'))[0])
    display = f':{100 + slot}'
    cfg = os.path.join(work, 'sl.fs-uae')
    open(cfg, 'w').write(f"""[fs-uae]
amiga_model = A500
kickstart_file = {rom}
floppy_drive_0 = {d1}
floppy_drive_1 = {os.path.join(work, 'disk2.adf')}
base_dir = {os.path.join(work, 'base')}
fullscreen = 0
window_width = 768
window_height = 576
automatic_input_grab = 0
initial_input_grab = 0
floppy_drive_speed = 0
warp_mode = 1
console_debugger = 1
""" + swap + extra_cfg)
    lock = f'/tmp/.X{100 + slot}-lock'
    if os.path.exists(lock):
        raise RuntimeError(f'display {display} in use (slot {slot})')
    xvfb = subprocess.Popen(['Xvfb', display, '-screen', '0', '1024x768x24', '-fbdir',
                             os.path.join(work, 'fb'), '-nolisten', 'tcp'],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    time.sleep(1.5)
    fifo = os.path.join(work, 'dbg.in')
    if not os.path.exists(fifo):
        os.mkfifo(fifo)
    holder = subprocess.Popen(['sh', '-c', f'exec sleep 1000000 > "{fifo}"'], start_new_session=True)
    env = dict(os.environ, DISPLAY=display, SDL_AUDIODRIVER='dummy')
    uae = subprocess.Popen(f'exec fs-uae "{cfg}" < "{fifo}" > "{work}/uae.out" 2>&1', shell=True,
                           cwd=work, env=env, start_new_session=True)
    st = dict(display=display, slot=slot, xvfb=xvfb.pid, uae=uae.pid, holder=holder.pid,
              warp=True, warp_after_boot=warp, t_launch=time.time(), main_bin=amiga_emu.MAIN_BIN)
    json.dump(st, open(os.path.join(work, 'state.json'), 'w'))
    return amiga_emu.Emu(work)


def main(m):
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')

    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    lv = m.level() if hasattr(m, 'level') else None
    files = lv.disk_files() if lv is not None else None
    e = launch_cfg(a.work, a.slot, files, getattr(m, 'EXTRA_CFG', ''), getattr(m, 'SAVE_DISK', False),
                   warp=getattr(m, 'WARP', True))
    res = None
    try:
        e.boot(log=log)
        e.shot('start.png')
        res = m.run(e, log)
        e.shot('end.png')
    except Exception:
        log(traceback.format_exc())
        try:
            e.shot('error.png')
        except Exception:
            pass
        res = {'error': traceback.format_exc().splitlines()[-1]}
    finally:
        if not a.keep:
            e.stop()
    log('RESULT ' + json.dumps(res, default=str))


# ---------- UI ----------
def portrait_xy(e, member):
    return e.s16(PORTRAIT_ZONES + 8 * member), e.s16(PORTRAIT_ZONES + 8 * member + 2)


def click_portrait(e, member, b=1):
    """click the middle of a member's main-view portrait (left: make leader)"""
    x, y = portrait_xy(e, member)
    return e.click_at(x + 24, y + 30, b=b)


def light_grid(e, x0, y0, x1, y1):
    fp = e.r32(MAP_FLAGS_PTR)
    d = e.rd(fp, 64 * (y1 + 1))
    return [[d[y * 64 + x] & 3 for x in range(x0, x1 + 1)] for y in range(y0, y1 + 1)]


def member_state(e, m):
    a = e.obj_addr(m)
    c = e.ctrl(m)
    return dict(type=e.s16(a), pos=e.pos(m), lv1b=struct.unpack('b', e.rd(a + 0x1B, 1))[0], hp=e.r16(a + 0x20),
                s14=hex(e.r8(a + 0x14)), script=e.r16(a + 0x1C), abs_level=e.r16(c + 0x5C))


def party_state(e):
    return dict(t=e.ticks(), level=e.r16(CUR_LEVEL), leader=e.r16(LEADER), away=hex(e.r8(AWAY)),
                dead=hex(e.r8(DEAD)))


def to_level2(e, members=range(4)):
    """setup poke (as E2): put members next to level 1's stairs (59.5, 0.5) and walk them in;
    waits for the switch to level 2 (cur_level 1)"""
    OBJ = 0x44E20
    for m, (dx, dy) in zip(range(4), [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]):
        if m in members:
            e.w16(OBJ + 0x30 * m + 2, testmap.cell(59 + dx)); e.w16(OBJ + 0x30 * m + 4, testmap.cell(2 + dy))
    time.sleep(1)
    for m in members:
        e.command(0, m, testmap.cell(59.5), testmap.cell(0.5)); time.sleep(0.2)
    return e.wait_until(lambda: e.r16(CUR_LEVEL) == 1, timeout=90)


def sw_main(m):
    """Stand-alone Shadoworlds runner. Works around a library mismatch: Emu.launch() now stores
    state['main_bin'] (default: the Shadowlands program) and Emu.find_base() prefers it, so
    SWEmu.launch() (which doesn't pass main_bin) never finds the Shadoworlds program and boot()
    fails with 'program never appeared in memory'. Here state['main_bin'] is set to the SW image."""
    import sw_amiga_emu
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')

    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    e = sw_amiga_emu.SWEmu.launch(a.work, a.slot, warp=True)
    e.st['main_bin'] = sw_amiga_emu.MAIN_BIN
    e.save()
    res = None
    try:
        e.boot(log=log)
        e.shot('start.png')
        res = m.run(e, log)
        e.shot('end.png')
    except Exception:
        log(traceback.format_exc())
        try:
            e.shot('error.png')
        except Exception:
            pass
        res = {'error': traceback.format_exc().splitlines()[-1]}
    finally:
        if not a.keep:
            e.stop()
    log('RESULT ' + json.dumps(res, default=str))
