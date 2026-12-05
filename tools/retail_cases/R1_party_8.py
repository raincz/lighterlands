"""R1_party_8 (party.md "Names and faces"): how are names entered and faces chosen on the
character creation screen ("1) generate characters")?

Code: name entry $38E22..$38FB4 (image addresses, relocated block): an 8-character field at
(208,72); keys come from the last raw key $169A8 (auto-repeat after 11 frames), mapped through
$271B2, or $27222 with Shift ($4A9C/$4A9D); Backspace ($41) deletes, Return ($44) commits: the
name is written centred, space-padded, into ctrl +0x7C. Faces: $3365E builds member d0's portrait
(1440 bytes at party_faces $35958 + $5A0*n) from part selections ($534DC, 10 bytes per member).

Here: boot to the menu, "1", then for member 0: click each of the five icons left of the bars
(left, then right button), logging the part bytes, a hash of the face and screenshots; then type
names (with Backspace, Shift and a 10-letter name) and read ctrl +0x7C.

    .venv/bin/python tools/retail_cases/R1_party_8.py --slot 10 --work DIR
"""
import importlib.util, os, sys, time, json, argparse, hashlib
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('pa', os.path.join(HERE, '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

GENERATE = (120, 118)
ICONS = [(133, y) for y in (33, 55, 78, 100, 122)]     # from the P5 screenshot (window/2.4, (wy-65)/2.25)
PORTRAITS = (33, 113, 192, 273)


def parts(e, m=0):
    return e.rd(0x534DC + 10 * m, 10).hex()


def face(e, m=0):
    return hashlib.md5(e.rd(0x35958 + 0x5A0 * m, 0x5A0)).hexdigest()[:8]


def name(e, m=0):
    return e.rd(0x35640 + 0xA2 * m + 0x7C, 8)


def typ(e, keys, log=None):
    for k in keys:
        e.key(k, hold=0.04); time.sleep(0.4)
        if log:
            log('key', k, 'buf', e.rd(0x58B9C, 9).hex(), 'cursor', e.r16(0x58B9A))


def run(e, log):
    res = {}
    e.click_at(*GENERATE); time.sleep(4); e.shot('r1p8-creation.png')
    res['start'] = dict(parts=parts(e), face=face(e), name=name(e).hex(), buf=e.rd(0x58B9C, 9).hex())
    log(res['start'])
    res['icons'] = []
    for k, (x, y) in enumerate(ICONS):
        for b in (1, 1, 3):
            before = (parts(e), face(e))
            e.click_at(x, y, b=b); time.sleep(0.8)
            after = (parts(e), face(e))
            res['icons'].append(dict(icon=k, button=b, before=before, after=after))
            log('icon', k, 'button', b, before, '->', after)
        e.shot(f'r1p8-icon{k}.png')
    # names, at normal speed (in warp a held key auto-repeats over the whole field)
    e.set_warp(False); time.sleep(1)
    typ(e, ['t', 'e', 's', 't', 'x', 'BackSpace', 'Return'], log)
    time.sleep(0.5)
    res['name_test'] = dict(raw=name(e).hex(), txt=name(e).decode('latin1'), buf=e.rd(0x58B9C, 9).hex())
    log('name 1', res['name_test'])
    e.shot('r1p8-name1.png')
    typ(e, ['Shift_L+a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'Return'], log)
    time.sleep(0.5)
    res['name_long'] = dict(raw=name(e).hex(), txt=name(e).decode('latin1'))
    log('name 2', res['name_long'])
    e.shot('r1p8-name2.png')
    # another member: does the name field belong to the selected member?
    e.click_at(PORTRAITS[1], 158); time.sleep(1)
    typ(e, ['z', 'Return'], log)
    time.sleep(0.5)
    res['member1_name'] = name(e, 1).decode('latin1')
    res['member0_name_after'] = name(e, 0).decode('latin1')
    res['member1_parts_face'] = (parts(e, 1), face(e, 1))
    e.shot('r1p8-member1.png')
    log(res)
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
