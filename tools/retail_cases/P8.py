"""P8: examine a sign without light. Lab level with the retail sign 10014 ("BEYOND THIS POINT LIES
GREAT EVIL...") on the east wall at (30.88,20.5). Member 0 examines it (command 7, as the examine
cursor would) first by day (control), then at night (day phase poked to 3: base light 0, no torch).
Screenshots of both message boxes; Return closes each."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
cell = pa.testmap.cell


def level():
    return pa.lab_level(torch=False, chest=False, stairs=False, door=False)


def examine(e, log, name):
    sign = e.find_obj(pa.SIGN_ID)
    e.command(7, 0, cell(30.75), cell(20.5), sign, 1)
    ok = e.wait_until(lambda: e.r16(pa.UI + 0x112) == 8 and pa.member_cell(e, 0) == (30, 20), timeout=60)
    time.sleep(1.5)
    light = pa.light_grid(e, 30, 20, 30, 20)[0][0]
    e.shot(f'p8-{name}.png')
    log(name, 'box up' if ok else 'no box', 'light at member cell', light)
    e.key('Return'); time.sleep(1)
    return dict(box=bool(ok), light=light, shot=f'p8-{name}.png')


def run(e, log):
    res = {}
    e.w16(pa.DAY_PHASE, 1); e.w16(pa.PHASE_CD, 16000); e.w16(pa.LIGHT_DIRTY, 1)
    res['day'] = examine(e, log, 'day')
    e.command(0, 0, cell(28.5), cell(20.5)); time.sleep(2)
    pa.make_night(e); e.wait_ticks(4)
    res['night'] = examine(e, log, 'night')
    return res
