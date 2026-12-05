"""Shared helpers for the party batch (P1-P9). Load with:

    import importlib.util, os
    _s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(__file__), '_party-a.py'))
    pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
"""
import os, sys, time, signal, struct

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import amiga_emu  # noqa: E402
import testmap  # noqa: E402

UI = 0xDCFA
MAP_FLAGS_PTR = 0x34B4C        # long: map flag plane (64 wide), bits 0-1 light
LIGHT_DIRTY = 0x33070
DAY_PHASE = 0x358C8
PHASE_CD = 0x358CE
CUR_LEVEL = 0x358DA
LEADER = 0x358DE
AWAY = 0x3557C
DEAD = 0x358DD
UNAVAIL = 0x358DC
PORTRAIT_ZONES = 0x12CDC     # runtime table (layout-dependent; Esc switches): x, y, w, h per member
# dat_12cfe: panel button zones inside a portrait (x, y, w, h)
PANEL = [(2, 0xB, 7, 9), (2, 0x27, 7, 9), (0x16, 0x24, 0x1A, 0x18), (0, 0xE, 0x16, 0x16),
         (0x16, 0xE, 0x1A, 0x16), (0, 0x24, 0x16, 0x18), (0, 0, 0x30, 0xE)]


def portrait_xy(e, member):
    return e.s16(PORTRAIT_ZONES + 8 * member), e.s16(PORTRAIT_ZONES + 8 * member + 2)


def panel_point(e, member, button):
    """a game-pointer point inside panel button `button` of member's portrait that is not inside
    an earlier zone of the list (first match wins)"""
    x, y, w, h = PANEL[button]
    for dy in range(h):
        for dx in range(w):
            px, py = x + dx, y + dy
            if not any(zx <= px < zx + zw and zy <= py < zy + zh for zx, zy, zw, zh in PANEL[:button]):
                # prefer the zone centre when it is free
                cx, cy = x + w // 2, y + h // 2
                if not any(zx <= cx < zx + zw and zy <= cy < zy + zh for zx, zy, zw, zh in PANEL[:button]):
                    px, py = cx, cy
                bx, by = portrait_xy(e, member)
                return bx + px, by + py
    raise ValueError


def hard_stop(e):
    """Emu.stop() plus SIGKILL for anything that survived SIGTERM, and the X lock."""
    e.stop()
    time.sleep(1)
    for k in ('uae', 'holder', 'xvfb'):
        try:
            os.killpg(e.st[k], signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        try:
            os.kill(e.st[k], signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
    time.sleep(0.5)
    lock = f'/tmp/.X{100 + e.st["slot"]}-lock'
    if os.path.exists(lock):
        try:
            pid = int(open(lock).read().strip())
            if not os.path.exists(f'/proc/{pid}'):
                os.remove(lock)
        except Exception:
            pass


def light_grid(e, x0, y0, x1, y1):
    """map light bits for cells x0..x1, y0..y1 (inclusive) as rows of ints"""
    fp = e.r32(MAP_FLAGS_PTR)
    d = e.rd(fp, 64 * (y1 + 1))
    return [[d[y * 64 + x] & 3 for x in range(x0, x1 + 1)] for y in range(y0, y1 + 1)]


def grid_str(g):
    return '\n'.join(''.join('.:#'[v] if v < 3 else '?' for v in row) for row in g)


def counts(g):
    flat = [v for row in g for v in row]
    return {'bright': flat.count(2), 'dim': flat.count(1), 'dark': flat.count(0)}


def make_night(e):
    """outdoor level: switch to the night phase (base light 0) for a long time"""
    e.w16(DAY_PHASE, 3)
    e.w16(PHASE_CD, 30000)
    e.w16(LIGHT_DIRTY, 1)              # 1 = one recompute ($FFFF would recompute every tick)


def slots(e, member):
    c = e.ctrl(member)
    return [e.s16(c + 8 + 2 * i) for i in range(17)]


def give(e, member, obj_index, slot=0):
    """put object obj_index (table index) into a member's slot (ctrl +8 + 2*slot holds the byte
    offset index*48? -> see slot_value)"""
    raise NotImplementedError


def member_cell(e, m):
    r = e.obj(m)
    x, y = struct.unpack('>HH', r[2:6])
    return x >> 8, y >> 8


def obj_xy(e, i):
    r = e.obj(i)
    x, y = struct.unpack('>HH', r[2:6])
    return x / 256, y / 256


# ---------- the shared test level ----------
TORCH_ID, CHEST_ID, SIGN_ID, STAIRS_ID, DOOR_ID, LEVER_ID = 0x7F11, 0x7F12, 10014, 0x7F14, 0x7F15, 0x7F16


def lab_level(torch=True, chest=True, sign=True, stairs=True, door=True):
    """A walled field x 8..30, y 10..26 on level 1 (outdoor: night = dark), party at (12,17).
    torch: lit wall torch (fuel 36) on the north wall of cell (12,10).
    chest: empty chest loose at (13.5,17.5).
    sign: retail sign 10014 (keeps its id: the text key) on the east wall at (30.88,20.5).
    stairs: retail stairs 10029 (to level 2) at (27.5,13.5).
    door: retail swinging door 10080 in a wall x=20, y 22..26, gap at y 24, frame 0 (closed),
          opened (action 4, on) by a gate from lever 0x7F16 (retail lever 10037) on that wall at (19.88,23.5)."""
    from testmap import Level, retail_record
    lv = Level()
    lv.room(8, 10, 30, 26)
    lv.start = (12, 17)
    if torch:
        lv.add(retail_record(id=11644), 12.5, 10.0, x26=TORCH_ID)
    if chest:
        lv.add(retail_record(id=10060), 13.5, 17.5, x12=0xFFFF, x18=0xFFFF, x26=CHEST_ID)   # retail contents point at level-list entries 1, 2
    if sign:
        lv.add(retail_record(id=10014), 30.88, 20.5)
    if stairs:
        lv.add(retail_record(id=10029), 27.5, 13.5, x26=STAIRS_ID)
    if door:
        for y in (22, 23, 25, 26):
            lv.wall_w(20, y)
        lv.add(retail_record(id=10080), 20.0, 24.5, x0a=0, x26=DOOR_ID)
        g = lv.gate([(LEVER_ID, 0)], target=DOOR_ID, action=4)          # lever on -> door on (open)
        lv.add(retail_record(id=10037), 19.88, 23.5, x12=0xFFFF, x1e=0xFFFF, x22=g, x24=0xFFFF,
               x26=LEVER_ID)
    return lv


def hold_panel(e, member, button, secs, sample=None, log=print):
    """press and hold a panel button for `secs` real seconds; sample() is called every 50 ms"""
    x, y = panel_point(e, member, button)
    e.mouse_to(x, y, tol=0)
    out = []
    e.button(1, down=True)
    t0 = __import__('time').time()
    while __import__('time').time() - t0 < secs:
        if sample:
            out.append(sample())
        __import__('time').sleep(0.05)
    e.button(1, down=False)
    return out


def boot_to_menu(e, log=print):
    """Emu.boot() up to the title menu (generate / quick start / load), without choosing."""
    t0 = time.time()
    def screen_sig():
        return e.shot().resize((32, 24)).tobytes()
    def stable_screen(min_t, max_t):
        last, since = None, time.time()
        t1 = time.time()
        while time.time() - t1 < max_t:
            s = screen_sig()
            if s != last:
                last, since = s, time.time()
            elif time.time() - since > min_t and any(s):
                return True
            time.sleep(0.3)
        return False
    if not e.wait_until(lambda: any(screen_sig()), timeout=180, poll=0.5):
        raise RuntimeError('no picture')
    time.sleep(2); e._motion(512, 384)
    for _ in range(40):
        time.sleep(0.3); e.click()
        if e.find_base(timeout=3) is not None:
            break
    else:
        raise RuntimeError('program never appeared in memory')
    stable_screen(2, 60); e.click()
    stable_screen(2, 60); e.click()
    stable_screen(2, 60)
    e.shot('menu.png')
    log(f'{time.time() - t0:5.1f}s at the menu')


def launch_with_save_disk(work, slot, files=None, warp=True):
    """Emu.launch() variant: a writable blank (unformatted) save disk in the floppy swap list.
    Keys: F6 = save disk into DF0, F7 = disk 1 back into DF0 (FS-UAE input actions)."""
    import subprocess, json
    work = os.path.abspath(work)
    os.makedirs(os.path.join(work, 'fb'), exist_ok=True)
    os.makedirs(os.path.join(work, 'base'), exist_ok=True)
    d2 = open(os.path.join(amiga_emu.AMIGA, 'disk2.adf'), 'rb').read()
    if files:
        d2 = testmap.patch_disk(d2, files)
    open(os.path.join(work, 'disk2.adf'), 'wb').write(d2)
    save = os.path.join(work, 'save.adf')
    open(save, 'wb').write(bytes(901120))
    d1 = os.path.join(work, 'disk1.adf')          # a copy: the drives are writable
    open(d1, 'wb').write(open(os.path.join(amiga_emu.AMIGA, 'disk1.adf'), 'rb').read())
    rom = os.path.join(amiga_emu.ROMDIR, sorted(f for f in os.listdir(amiga_emu.ROMDIR) if f.lower().endswith('.rom'))[0])
    display = f':{100 + slot}'
    cfg = os.path.join(work, 'sl.fs-uae')
    open(cfg, 'w').write(f"""[fs-uae]
amiga_model = A500
kickstart_file = {rom}
floppy_drive_0 = {d1}
floppy_drive_1 = {os.path.join(work, 'disk2.adf')}
floppy_image_0 = {d1}
floppy_image_1 = {save}
writable_floppy_images = 1
base_dir = {os.path.join(work, 'base')}
fullscreen = 0
window_width = 768
window_height = 576
automatic_input_grab = 0
initial_input_grab = 0
floppy_drive_speed = {0 if warp else 100}
warp_mode = {1 if warp else 0}
console_debugger = 1
keyboard_key_f6 = action_drive_0_insert_floppy_1
keyboard_key_f7 = action_drive_0_insert_floppy_0
""")
    lock = f'/tmp/.X{100 + slot}-lock'
    if os.path.exists(lock):
        raise RuntimeError(f'display {display} in use')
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
              warp=warp, t_launch=time.time())
    json.dump(st, open(os.path.join(work, 'state.json'), 'w'))
    return amiga_emu.Emu(work)


def walk_to(e, m, x, y, timeout=60):
    """queue a walk for member m, re-queueing while it is dropped (busy member), until it arrives"""
    t0 = time.time()
    while time.time() - t0 < timeout:
        if obj_xy(e, m) == (x, y):
            return True
        if not (e.r8(e.obj_addr(m) + 0x14) & 2):          # not walking: (re)queue
            e.command(0, m, testmap.cell(x), testmap.cell(y))
        time.sleep(0.3)
    return False
