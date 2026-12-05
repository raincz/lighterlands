"""R1_movement_1: can a portrait chosen at character creation set bits 1 or 4 of $3595C (byte 4 of
member 0's portrait, which thrown-item slot 7 reads as its pit/teleporter avoid bits, E6)?

Not runnable through retail_run.py (it needs "1) generate characters"): run directly,
    .venv/bin/python tools/retail_cases/R1_movement_1.py --slot N --work DIR
Boots to the title menu, clicks "1", dumps the first 8 bytes of each portrait ($35958 + 1440 n),
clicks member 0's hair button (the top one of the four feature buttons beside the big portrait)
12 times, dumping after each click, stops on the style with byte 4 = $3F, then enters the game
(Enter the Shadowlands -> "no" to saving -> "continue") and reads $3595C in play.

Result (2026-12-05, slot 16, assets/analysis/skr/checks/R1-movement/faces): the hair button
rewrites $35958 in place; member 0's six hair styles give byte 4 = $00, $3F, $01, $00, $01 (stock),
$00. The $3F style ('00041fd73fff3ffb') sets bits 1 and 4, and $3595C stays $3F in the game."""
import importlib.util, os, sys, time, json, argparse
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

GENERATE = (120, 118)
HAIR = (122, 29)            # top feature button beside the big portrait
ENTER = (252, 101)          # the arrows after "Enter the Shadowlands"
NO_SAVE = (169, 108)
CONTINUE = (182, 108)


def faces(e):
    return [e.rd(0x35958 + 1440 * k, 8).hex() for k in range(4)]


def run(e, log):
    res = {'clicks': []}
    e.click_at(*GENERATE); time.sleep(4); e.shot('creation.png')
    res['stock'] = faces(e); log('stock', res['stock'])
    for n in range(12):
        e.click_at(*HAIR); time.sleep(0.8)
        f = faces(e); res['clicks'].append(f[0]); log('hair click', n + 1, f)
        if f[0][8:10] == '3f' and n >= 6:
            break
    e.shot('hair-3f.png')
    e.click_at(*ENTER); time.sleep(6)
    e.click_at(*NO_SAVE); time.sleep(6)
    e.click_at(*CONTINUE); time.sleep(20)
    res['in_game_tick'] = e.r32(0x358CA)
    res['in_game_3595C'] = hex(e.r8(0x3595C))
    e.shot('in-game.png')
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
    log('RESULT ' + json.dumps(res))
