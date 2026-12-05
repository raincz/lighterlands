"""R2_party_4 (party.md open list, "Name characters"): which characters can a name hold, and how
are they drawn?

Code: name entry $38F18..$38F48 (image addresses): Return ($44) commits, Backspace ($41)
deletes; any other raw key is looked up in the key map at $271B2, or $27222 while a Shift key
($4A9C / $4A9D = raw $60 / $61) is down; a 0 entry is ignored. In the program image both maps
are byte-identical: '#' 1-0 - = \\ Q-P [ ] numpad 1-3, A-L ; ' numpad 4-6, Z-M , . / numpad 7-9,
space, $0C for Backspace and cursor-left ($4F), $0D for Return. So letters are upper case either
way, and Shift changes nothing.

Here: boot to the menu, "1) generate characters", then for member 0 type groups of keys (field
cleared first with Backspace), commit each with Return, read ctrl +0x7C and the edit buffer
$58B9C, and screenshot the field. The two key maps are also read from memory at run time.

    .venv/bin/python tools/retail_cases/R2_party_4.py --slot 11 --work DIR
"""
import importlib.util, os, sys, time, json, argparse
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('pa', os.path.join(HERE, '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

GENERATE = (120, 118)
GROUPS = [
    ['grave', '1', '2', '0', 'minus', 'equal', 'backslash'],
    ['bracketleft', 'bracketright', 'semicolon', 'apostrophe', 'comma', 'period', 'slash'],
    ['a', 'space', 'b', 'KP_1', 'KP_5', 'KP_9', 'KP_0'],
    ['KP_Decimal', 'KP_Divide', 'KP_Multiply', 'KP_Subtract', 'KP_Add', 'KP_Enter', 'c'],
    ['d', 'Left', 'e', 'Right', 'f', 'Up', 'g'],
    ['Shift_L+q', 'Shift_R+w', 'Shift_L+1', 'Shift_L+minus', 'x', 'y', 'z'],
]


def name(e, m=0):
    return e.rd(0x35640 + 0xA2 * m + 0x7C, 8)


def run(e, log):
    res = {'maps_runtime': [e.rd(0x271B2, 0x70).hex(), e.rd(0x27222, 0x70).hex()]}
    res['maps_identical'] = res['maps_runtime'][0] == res['maps_runtime'][1]
    log('maps', res['maps_runtime'], res['maps_identical'])
    e.click_at(*GENERATE); time.sleep(4)
    e.set_warp(False); time.sleep(1)
    res['groups'] = []
    for k, keys in enumerate(GROUPS):
        for _ in range(9):
            e.key('BackSpace', hold=0.06); time.sleep(0.35)
        steps = []
        for key in keys:
            hold = 0.25 if 'Shift' in key else 0.06
            e.key(key, hold=hold); time.sleep(0.45)
            steps.append((key, e.rd(0x58B9C, 9).hex(), e.r16(0x58B9A)))
        e.key('Return', hold=0.06); time.sleep(0.6)
        n = name(e)
        g = dict(keys=keys, steps=steps, name_hex=n.hex(), name=n.decode('latin1'))
        res['groups'].append(g)
        log('group', k, g)
        e.shot(f'r2p4-group{k}.png')
    e.set_warp(True)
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
    log('RESULT ' + json.dumps(res, default=str))
