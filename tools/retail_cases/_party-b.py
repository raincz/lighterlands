"""Shared helpers for the party-b batch (P10-P19): UI zones in game pointer coordinates,
inventory open/close, panel buttons, formation dumps, sound counters.

Game pointer coordinates (ui_block $DCFA +2/+4) are what the game hit-tests, so every zone here
is taken from the program's own zone tables (cited per constant). Import from a case with:

    import importlib.util, os
    _s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
    pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)
"""
import os, struct, time

# ---- addresses (docs/symbols/shadowlands-amiga-skr.sym) ----
KEYS = 0x4A3C                 # key_table: $FF while raw key down
CURSOR_MODE = 0xDE0C
INV_OPEN = 0x358D8            # set while the inventory screen runs (a73e)
MAIN_VIEW = 0x358D9           # set while the main view runs
LEADER = 0x358DE
PRESET_CUR = 0x35354
GRIDS = 0x35356               # 2 x 16 bytes, cell = member + 1
PRESETS = 0x3529A             # 5 x 32
INV_MODE = 0xE238             # 0 idle, 1 item on cursor, 2 marker on cursor
INV_HELD = 0xEDA2             # held item (long) / marker (word)
INV_SRC = 0xE318              # where the held thing came from
INV_ZONE_STATUS = 0xE31E      # 4 bytes, per member: 4 = hand/shield boxes shown
FOOTSTEPS = 0x17F0E
SFX_MUTE = 0x28458
SFX_PLAY_COUNT = 0x28456      # +1 per effect actually written to Paula
SFX_FRAMES_SINCE = 0x283F0    # frames since the last request (cleared by every request)
EVQ = 0x3537E                 # event queue 48 x 10
CMDQ = 0x33960

# ---- zones (game pointer coordinates) ----
# main view portrait panels: dat_12cdc (x,y,w,h) is REWRITTEN at run time by the portrait layout
# code ($11BBC; Esc switches layouts), so read it from RAM (panels()); buttons inside: dat_12cfe
PANEL_TABLE = 0x12CDC
PANEL_BTN = {0: (2, 11, 7, 9), 1: (2, 39, 7, 9), 2: (22, 36, 26, 24), 3: (0, 14, 22, 22),
             4: (22, 14, 26, 22), 5: (0, 36, 22, 24), 6: (0, 0, 48, 14)}
# inventory screen
GRID1 = [(0x09 + 11 * (i % 4), 0x83 + 11 * (i // 4)) for i in range(16)]   # 11x11 cells
GRID2 = [(0x42 + 11 * (i % 4), 0x83 + 11 * (i // 4)) for i in range(16)]
PRESET_BTN = [(0x0D + 18 * i, 0x7B) for i in range(5)]                    # 18x6
FORCE_BTN = (0x89, 0x1F)                                                  # 20x16 (inv_buttons #0)
SLOTS = [(0x8C, 0x30), (0x3B, 0x1E), (0x28, 0x1E), (0x15, 0x1E), (0x15, 0x2F), (0x28, 0x2F),
         (0x3B, 0x2F), (0x4E, 0x2F), (0x4E, 0x40), (0x3B, 0x40), (0x28, 0x40), (0x15, 0x40),
         (0x15, 0x51), (0x28, 0x51), (0x3B, 0x51), (0x4E, 0x51)]          # 16x16 (inv_slot_positions)
PORTRAIT = [(0x109, 0x00), (0x109, 0x31), (0x109, 0x62), (0x109, 0x93)]  # 54x47


def centre(zone, w, h):
    return zone[0] + w // 2, zone[1] + h // 2


def panels(e):
    d = e.rd(PANEL_TABLE, 32)
    return [struct.unpack('>HHHH', d[8 * i:8 * i + 8]) for i in range(4)]


def panel_button(e, member, n, b=1):
    x, y = panels(e)[member][:2]
    bx, by, bw, bh = PANEL_BTN[n]
    return e.click_at(x + bx + bw // 2, y + by + bh // 2, b=b)


def grids(e):
    g = e.rd(GRIDS, 32)
    return ['/'.join(''.join('.' if c == 0 else str(c) for c in g[k * 16 + r * 4:k * 16 + r * 4 + 4])
                     for r in range(4)) for k in (0, 1)]


def members(e):
    out = []
    for i in range(4):
        r = e.obj(i)
        x, y = struct.unpack('>HH', r[2:6])
        out.append(dict(i=i, x=x / 256, y=y / 256, f14=r[0x14], f1c=r[0x1c], lv=r[0x1b]))
    return out


def fmt_members(e):
    return ' '.join(f'{m["i"]}:({m["x"]:.3f},{m["y"]:.3f}) s{m["f1c"]:x}' for m in members(e))


def open_inventory(e, member, log=print, timeout=10):
    """right-click the member's portrait panel; wait for the inventory loop"""
    x, y = panels(e)[member][:2]
    for _ in range(3):
        e.click_at(x + 24, y + 30, b=3)
        if e.wait_until(lambda: e.r8(INV_OPEN) and not e.r8(MAIN_VIEW), timeout=timeout):
            time.sleep(0.5)
            return True
    log('inventory did not open')
    return False


def close_inventory(e, at=(200, 100), timeout=10):
    """right press in the inventory closes it (inv_click $E9A8)"""
    e.click_at(at[0], at[1], b=3)
    return bool(e.wait_until(lambda: e.r8(MAIN_VIEW), timeout=timeout))


def hold(e, gx, gy, seconds, b=1):
    e.mouse_to(gx, gy, tol=1)
    e.button(b, down=True)
    time.sleep(seconds)
    e.button(b, down=False)


def key_down(e, keysym, down):
    from Xlib import X, XK
    from Xlib.ext import xtest
    c = e.dpy.keysym_to_keycode(XK.string_to_keysym(keysym))
    xtest.fake_input(e.dpy, X.KeyPress if down else X.KeyRelease, c); e.dpy.sync()
    return c


def events(e):
    """live event-queue entries: (index, delay, target id, action, gate, level)"""
    d = e.rd(EVQ, 480)
    out = []
    for i in range(48):
        dl, tid, act, gate, lvl = struct.unpack('>HHHHH', d[i * 10:i * 10 + 10])
        if dl != 0xFFFF:
            out.append((i, dl, tid, act, gate, lvl))
    return out


def alsoft_env(work):
    """Make FS-UAE's OpenAL Soft write its mix to WORK/audio.wav (set before launch: the
    harness passes os.environ through to fs-uae)."""
    conf = os.path.join(work, 'alsoft.conf')
    os.makedirs(work, exist_ok=True)
    open(conf, 'w').write(f'[general]\ndrivers=wave\n[wave]\nfile={os.path.join(work, "audio.wav")}\n')
    os.environ['ALSOFT_CONF'] = conf
    os.environ['ALSOFT_DRIVERS'] = 'wave'
    return os.path.join(work, 'audio.wav')
