"""P14 right-click closing the inventory with a lifted item, P15 FORCE button held (worn sword,
spent scroll), P16 other members' hand boxes vs distance.

Setup: a closed field with a sword, a scroll and a dagger one cell north of the party; members 0, 1
and 2 pick them up with injected take commands (cmd 1); the retail templates come from a chest, so their carried bit (+0x14 b0) is cleared. Pokes (setup only): sword condition
+0x1E, scroll charges +0x1E, FORCE ctrl+0x52, member 3's position (P16)."""
import importlib.util, os, time, struct
from testmap import Level, retail_record, cell

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)

SWORD, SCROLL, DAGGER = 0x7E01, 0x7E02, 0x7E03


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    lv.add(retail_record('tsword'), 20.25, 22.5, x26=SWORD, x14=(0, 1))
    lv.add(retail_record('tscroll'), 20.75, 22.5, x26=SCROLL, x14=(0, 1))
    lv.add(retail_record('tdagger'), 20.5, 21.75, x26=DAGGER, x14=(0, 1))
    return lv


def take(e, log, member, id_):
    i = e.find_obj(id_)
    r = e.obj(i)
    x, y = struct.unpack('>HH', r[2:6])
    e.command(1, member, x, y, target=i)
    ok = e.wait_until(lambda: e.r16(e.ctrl(member) + 8) == 0x30 * e.find_obj(id_), timeout=60)
    log(f'member {member} took {id_:04x}: {bool(ok)} (hand slot {e.r16(e.ctrl(member) + 8):04x})')
    return bool(ok)


def sample_hold(e, gx, gy, secs, read):
    """hold the left button on (gx,gy); sample read() every ~50 ms with the time and game tick"""
    e.mouse_to(gx, gy, tol=0)
    out = [(0.0, e.ticks(), read())]
    t0 = time.time()
    e.button(1, down=True)
    while time.time() - t0 < secs:
        time.sleep(0.05)
        out.append((round(time.time() - t0, 2), e.ticks(), read()))
    e.button(1, down=False)
    time.sleep(0.5)
    out.append(('released+0.5', e.ticks(), read()))
    return out


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    log('leader', L, pb.fmt_members(e))
    for m, id_ in ((0, SWORD), (1, SCROLL), (2, DAGGER)):
        take(e, log, m, id_)
    e.wait_ticks(20)
    log(pb.fmt_members(e))
    sw = e.obj_addr(e.find_obj(SWORD)); sc = e.obj_addr(e.find_obj(SCROLL)); dg = e.obj_addr(e.find_obj(DAGGER))

    # ---------------- P15: FORCE button ----------------
    e.w8(sw + 0x1E, 40)
    e.w8(e.ctrl(0) + 0x52, 20)
    log('member 0 magic level', e.r8(e.ctrl(0) + 0x3B), 'member 1', e.r8(e.ctrl(1) + 0x3B))
    pb.open_inventory(e, 0, log)
    e.shot('p15_inv0.png')
    e.set_warp(False); time.sleep(0.5)
    fx, fy = pb.centre(pb.FORCE_BTN, 20, 16)
    # one short click first
    before = (e.r8(sw + 0x1E), e.r8(e.ctrl(0) + 0x52))
    e.click_at(fx, fy, hold=0.06); time.sleep(0.5)
    after = (e.r8(sw + 0x1E), e.r8(e.ctrl(0) + 0x52))
    res['P15_sword_click'] = f'one click (60 ms): sword cond/FORCE {before} -> {after}'
    log(res['P15_sword_click'])
    s = sample_hold(e, fx, fy, 2.0, lambda: (e.r8(sw + 0x1E), e.r8(e.ctrl(0) + 0x52)))
    log('sword hold samples (t, tick, (cond, FORCE))', s)
    res['P15_sword_hold'] = f'{s[0]} ... {s[-2]} ... {s[-1]}'
    e.shot('p15_sword_after.png')
    # spent scroll, member 1
    e.w8(sc + 0x1E, 1)
    e.w8(e.ctrl(1) + 0x52, 60)
    px, py = pb.centre(pb.PORTRAIT[1], 54, 47)
    e.click_at(px, py); time.sleep(0.8)
    log('shown member', e.r16(0xE312))
    before = (e.r8(sc + 0x1E), e.r8(e.ctrl(1) + 0x52))
    e.click_at(fx, fy, hold=0.06); time.sleep(0.5)
    after = (e.r8(sc + 0x1E), e.r8(e.ctrl(1) + 0x52))
    res['P15_scroll_click'] = f'one click: scroll charges/FORCE {before} -> {after}'
    log(res['P15_scroll_click'])
    s = sample_hold(e, fx, fy, 2.0, lambda: (e.r8(sc + 0x1E), e.r8(e.ctrl(1) + 0x52)))
    log('scroll hold samples (t, tick, (charges, FORCE))', s)
    res['P15_scroll_hold'] = f'{s[0]} ... {s[-2]} ... {s[-1]}'
    e.shot('p15_scroll_after.png')
    e.set_warp(True)

    # ---------------- P16: hand boxes vs distance ----------------
    px, py = pb.centre(pb.PORTRAIT[0], 54, 47)
    e.click_at(px, py); time.sleep(0.8)
    log('shown member', e.r16(0xE312))
    m0 = e.obj_addr(0); m3 = e.obj_addr(3)
    x0, y0 = e.r16(m0 + 2), e.r16(m0 + 4)
    x3, y3 = e.r16(m3 + 2), e.r16(m3 + 4)
    p16 = []
    for dx, dy in ((0x40, 0), (0xC0, 0), (0xC1, 0), (-0xC0, 0), (-0xC1, 0), (0, 0x100), (0, 0x101),
                   (0, -0x100), (0, -0x101), (0xC0, 0x100), (0x100, 0)):
        e.w16(m3 + 2, x0 + dx); e.w16(m3 + 4, y0 + dy)
        time.sleep(0.2)
        # the zones are recomputed only in the full redraw ($F362 -> inv_member_zones $E4F2):
        # click the shown member's portrait again, which redraws (and re-floods visibility)
        e.click_at(px, py); time.sleep(0.8)
        st = e.rd(pb.INV_ZONE_STATUS, 4)
        zx = e.r16(0x12D78 + 4 * 3)
        p16.append(f'dx {dx:+#x} dy {dy:+#x}: status {list(st)} hand-zone x {zx:#x}')
        log(p16[-1])
        e.shot(f'p16_{dx:+x}_{dy:+x}.png'.replace('+', 'p').replace('-', 'm'))
    e.w16(m3 + 2, x3); e.w16(m3 + 4, y3)
    res['P16'] = p16

    # ---------------- P14: lift + right-click close ----------------
    time.sleep(0.5)
    # (a) lift member 2's dagger from its hand box while member 0 is shown
    hx, hy = 0x108 + 8, 0x6F + 8
    e.click_at(hx, hy); time.sleep(0.6)
    log('inv_mode after lifting from member 2 hand box', e.r16(pb.INV_MODE), 'src', hex(e.r32(pb.INV_SRC)),
        'held', hex(e.r32(pb.INV_HELD)))
    e.shot('p14_lifted.png')
    ms = pb.fmt_members(e)
    pb.close_inventory(e)
    e.wait_ticks(5)
    r = e.obj(e.find_obj(DAGGER))
    dx_, dy_ = struct.unpack('>HH', r[2:6])
    res['P14_other_hand'] = (f'dagger lifted from member 2 hand box (shown: member 0), right-click close -> '
                             f'dagger at ({dx_ / 256:.3f},{dy_ / 256:.3f}) lv{r[0x1b]} type {r[0]:02x}{r[1]:02x}; '
                             f'members {ms}; m2 hand {e.r16(e.ctrl(2) + 8):04x}')
    log(res['P14_other_hand'])
    e.shot('p14_after_close_a.png')
    # (b) lift own hand item (member 1's scroll) and close
    e.wait_ticks(10)
    pb.open_inventory(e, 1, log)
    sx, sy = pb.centre(pb.SLOTS[0], 16, 16)
    e.click_at(sx, sy); time.sleep(0.6)
    log('inv_mode after lifting own hand', e.r16(pb.INV_MODE))
    ms = pb.fmt_members(e)
    pb.close_inventory(e)
    e.wait_ticks(5)
    r = e.obj(e.find_obj(SCROLL))
    x_, y_ = struct.unpack('>HH', r[2:6])
    res['P14_own_hand'] = (f'scroll lifted from member 1 own hand, close -> ({x_ / 256:.3f},{y_ / 256:.3f}) '
                           f'lv{r[0x1b]}; members {ms}')
    log(res['P14_own_hand'])
    e.shot('p14_after_close_b.png')
    return res
