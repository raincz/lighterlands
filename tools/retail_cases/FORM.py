"""FORM: what selecting the walk-in-formation leg does, and the members' world sprites side by side.

Part A (party.md, Commands and the leader / Formations; movement.md, Formation): the members are
scattered with plain walks (within the leader's sight: a follower whose cell isn't visible is
skipped, `$10F6A`), then the leader's panel button 5 (the left leg, `panel_btn_formation`
`$A9B4`) is pressed and nothing else is done. Logged every 2 ticks: positions, walking bits
(+0x14 bit 1), formation bits (+0x14 bit 5, +0x07 bit 3), the cursor mode. Then the leader is sent
on a long walk and button 5 is pressed again while it walks (does it stop? do the others follow?),
and the walk cursor (button 2) is pressed to see the formation bit go.

Part B (objects.md, The party's sprite): the four members stand in a row two cells apart, all at
one facing and frame 0, their ticks held (+0x10/+0x11 = $FF), and both screen buffers
(`$186E8`/`$186EC`, 4 planes of 40 x 200 bytes) and the copper palette (`$178C4`) are dumped:
row-F.png, row-F-screen0/1.bin, with a `CAPTURE row-F {json}` log line (member positions, facing,
frame, the view origin). FORM_compare.py matches the bake's per-member frames against them.
Lab level of the party checks (_party-a.lab_level), nothing in it."""
import importlib.util, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)
import testmap  # noqa: E402

HIGHLIGHT = 0x358E4


def level():
    return pa.lab_level(torch=False, chest=False, sign=False, stairs=False, door=False)


def snap(e):
    out = []
    for m in range(4):
        a = e.obj_addr(m)
        x, y = pa.obj_xy(e, m)
        out.append(dict(x=round(x, 3), y=round(y, 3), f=e.r8(a + 8), b14=e.r8(a + 0x14),
                        b07=e.r8(a + 7), s=e.r8(a + 0x1C)))
    return out


def fmt(s):
    return ' '.join(f'{m}:({v["x"]:.3f},{v["y"]:.3f}) f{v["f"]} {"W" if v["b14"] & 2 else "-"}'
                    f'{"L" if v["b14"] & 0x20 else "-"}{"F" if v["b07"] & 8 else "-"}' for m, v in enumerate(s))


def watch(e, log, label, ticks=90, every=2):
    first = None
    last = None
    for k in range(0, ticks, every):
        s = snap(e)
        line = fmt(s)
        if line != last:
            log(f'{label} t+{k:3}', line, 'mode', e.r16(pb.CURSOR_MODE))
            last = line
        if first is None:
            first = s
        e.wait_ticks(every)
    return first, snap(e)


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    log('leader', L, 'preset', e.r16(pb.PRESET_CUR), 'grids', pb.grids(e), 'mode', e.r16(pb.CURSOR_MODE))
    log('start', fmt(snap(e)))
    # ---- A: scatter, then select the formation leg ----
    spots = {0: (15.5, 18.5), 1: (18.5, 16.5), 2: (13.5, 20.5), 3: (17.5, 21.5)}
    for m, (x, y) in spots.items():
        ok = pa.walk_to(e, m, x, y)
        log('scatter', m, ok)
    e.wait_ticks(10)
    before = snap(e)
    log('before button 5', fmt(before), 'cells visible',
        [e.visible(int(v['x']), int(v['y'])) for v in before])
    pb.panel_button(e, L, 5)
    first, after = watch(e, log, 'after 5')
    res['select'] = dict(before=fmt(before), after=fmt(after), highlight=e.r8(HIGHLIGHT),
                         mode=e.r16(pb.CURSOR_MODE))
    lx, ly = after[L]['x'], after[L]['y']
    res['select_rel'] = ' '.join(f'{m}:({v["x"] - lx:+.3f},{v["y"] - ly:+.3f})' for m, v in enumerate(after))
    log('relative to leader', res['select_rel'])
    # ---- the leader walks off: do the others follow without a click? ----
    e.command(0, L, testmap.cell(15.5), testmap.cell(12.5))
    first, after2 = watch(e, log, 'leader walks', ticks=120)
    res['leader_walk'] = fmt(after2)
    # ---- button 5 again while the leader walks ----
    e.command(0, L, testmap.cell(26.5), testmap.cell(12.5))
    e.wait_ticks(8)
    mid = snap(e)
    log('walking, before 2nd press', fmt(mid))
    pb.panel_button(e, L, 5)
    e.wait_ticks(2)
    log('just after 2nd press', fmt(snap(e)))
    first, after3 = watch(e, log, 'after 2nd 5', ticks=80)
    res['again'] = dict(before=fmt(mid), after=fmt(after3))
    # ---- the walk cursor clears the bit ----
    pb.panel_button(e, L, 2)
    e.wait_ticks(4)
    res['button2'] = fmt(snap(e))
    log('after button 2', res['button2'])
    # ---- B: the four members in a row ----
    row = [(13.5, 17.5), (15.5, 17.5), (17.5, 17.5), (19.5, 17.5)]
    for m in (3, 2, 1, 0):
        pa.walk_to(e, m, *row[m])
    e.wait_ticks(20)
    e.set_warp(False)
    for facing in (4, 2, 6, 0):
        for m in range(4):
            a = e.obj_addr(m)
            e.w8(a + 0x10, 0xFF); e.w8(a + 0x11, 0xFF)
            e.w8(a + 8, facing); e.w16(a + 0x0A, 0)
        e.wait_ticks(4)
        label = f'row-{facing}'
        e.shot(f'{label}.png')
        for k, ptr in enumerate((0x186E8, 0x186EC)):
            open(os.path.join(e.work, f'{label}-screen{k}.bin'), 'wb').write(e.rd(e.r32(ptr), 4 * 0x1F40))
        st = dict(members=snap(e), frames=[e.s16(e.obj_addr(m) + 0x0A) for m in range(4)],
                  palette=[f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)],
                  view=e.r32(0x18446) - e.r32(0x34B4C))
        log('CAPTURE', label, json.dumps(st))
    for m in range(4):
        a = e.obj_addr(m)
        e.w8(a + 0x10, 0); e.w8(a + 0x11, 0)
    e.set_warp(True)
    return res
