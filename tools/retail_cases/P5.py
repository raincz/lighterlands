"""P5: character creation bars. Not runnable through retail_run.py (it needs "1) generate
characters" instead of quick start): run directly,
    .venv/bin/python tools/retail_cases/P5.py --slot N --work DIR
Boots to the title menu, clicks "1", then reads the four sliders ctrl +0x90..+0x96 of each member
(ctrl templates $35640 + $A2*n): the first roll of member 0, eight clicks on the "?" button
(re-roll), the other three portraits, then clicks and drags all over the bar area."""
import importlib.util, os, sys, time, json, argparse, struct
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

GENERATE = (120, 118)       # menu button "1"
REROLL = (214, 10)          # the "?" box above the bars
PORTRAITS = (33, 113, 192, 273)   # member faces along the bottom, y 158


def sliders(e, m):
    return list(struct.unpack('>4h', e.rd(0x35640 + 0xA2 * m + 0x90, 8)))


def run(e, log):
    res = {'rolls': []}
    e.click_at(*GENERATE); time.sleep(4); e.shot('p5-creation.png')
    v = sliders(e, 0); res['first'] = v; log('member 0 first roll', v, sum(v))
    for i in range(8):
        e.click_at(*REROLL); time.sleep(0.6)
        v = sliders(e, 0); res['rolls'].append((v, sum(v))); log('re-roll', v, sum(v))
    res['members'] = []
    for m, gx in enumerate(PORTRAITS):
        e.click_at(gx, 158); time.sleep(1)
        v = sliders(e, m); res['members'].append((m, v, sum(v))); log('member', m, v, sum(v))
    e.shot('p5-member3.png')
    before = [sliders(e, m) for m in range(4)]
    for gy in range(17, 60, 3):                 # rows: combat ~20, magik ~30, strength ~41, health ~52
        for gx in (196, 215, 235, 255, 265):
            e.click_at(gx, gy); time.sleep(0.15)
    for gy in (20, 30, 41, 52):
        e.mouse_to(196, gy); e.button(1, down=True)
        for gx in range(196, 268, 6):
            e.mouse_to(gx, gy); time.sleep(0.05)
        e.button(1, down=False); time.sleep(0.2)
    after = [sliders(e, m) for m in range(4)]
    res['bar_clicks_changed_anything'] = before != after
    log('bars clicked/dragged: before', before, 'after', after)
    e.shot('p5-after-bar-clicks.png')
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    e = pa.amiga_emu.Emu.launch(a.work, a.slot)
    res = None
    try:
        pa.boot_to_menu(e, log=log)
        res = run(e, log)
    except Exception as ex:
        import traceback; log(traceback.format_exc()); res = {'error': str(ex)}
    finally:
        pa.hard_stop(e)
    log('RESULT ' + json.dumps(res))
