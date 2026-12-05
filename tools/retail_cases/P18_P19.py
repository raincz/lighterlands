"""P18 two sounds at once, P19 a sliding door right after another sound.

Four visible floor plates (retail level 4 plate, weight 80..3999) in a row; the leader steps on
each in turn (walk cursor, footsteps off with F so they don't interfere):
  A (14.5,20.5) -> gate, delay 0 -> sliding door A "on"      (plate sound $0C, then door $00)
  B (18.5,20.5) -> gate, delay 2 -> sliding door B "on"      (control: 16 ticks later)
  C (22.5,20.5) -> gate, delay 0 -> show hidden food C       (plate $0C, then show $15)
  D (26.5,20.5) -> gate, delay 3 -> show hidden food D       (control: 24 ticks later)
Observation, at normal speed: every sfx_request resets sfx_frames_since ($283F0, +1 per frame in
the frame interrupt) and every effect actually written to Paula bumps sfx_play_count ($28456);
both are polled every ~2 ms. With ALSOFT_DRIVERS=wave / ALSOFT_CONF set before the launch (see
_party-b.alsoft_env), FS-UAE's mix is also written to WORK/audio.wav; the file size at each
event is logged to place it in the recording."""
import importlib.util, os, time, struct
from testmap import Level, retail_record, cell

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)

PLATES = {'A': (14.5, 0x7C01), 'B': (18.5, 0x7C02), 'C': (22.5, 0x7C03), 'D': (26.5, 0x7C04)}
DOOR_A, DOOR_B, FOOD_C, FOOD_D = 0x7C11, 0x7C12, 0x7C13, 0x7C14


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    plate = retail_record(id=10293)
    door = retail_record(id=11074)
    food = retail_record('tfood')
    offs = {}
    offs['A'] = lv.gate([(PLATES['A'][1], 0)], DOOR_A, 4, delay=0)
    offs['B'] = lv.gate([(PLATES['B'][1], 0)], DOOR_B, 4, delay=2)
    offs['C'] = lv.gate([(PLATES['C'][1], 0)], FOOD_C, 3, delay=0)
    offs['D'] = lv.gate([(PLATES['D'][1], 0)], FOOD_D, 3, delay=3)
    for k, (x, id_) in PLATES.items():
        lv.add(plate, x, 20.5, x26=id_, x22=offs[k], x24=0xFFFF, x1e=0xFFFF, x12=0xFFFF)
    lv.add(door, 12.0, 10.5, x26=DOOR_A)
    lv.add(door, 16.0, 10.5, x26=DOOR_B)
    lv.add(food, 22.5, 12.5, x00=0xFFE4, x14=(0, 1), x26=FOOD_C)
    lv.add(food, 26.5, 12.5, x00=0xFFE4, x14=(0, 1), x26=FOOD_D)
    return lv


def watch(e, secs, log, tag, wav):
    """poll the sound counters; return the request/play events seen"""
    evs = []
    last_f = e.r16(pb.SFX_FRAMES_SINCE); last_c = e.r16(pb.SFX_PLAY_COUNT)
    t0 = time.time()
    while time.time() - t0 < secs:
        f = e.r16(pb.SFX_FRAMES_SINCE); c = e.r16(pb.SFX_PLAY_COUNT)
        if f < last_f or c != last_c:
            ev = dict(t=round(time.time() - t0, 3), tick=e.ticks(), frames_since_prev=last_f,
                      played=c - last_c, wav=os.path.getsize(wav) if wav and os.path.exists(wav) else None)
            evs.append(ev)
            log(f'  {tag} sfx request: {ev}')
        last_f, last_c = f, c
        time.sleep(0.002)
    return evs


def run(e, log):
    res = {}
    wav = os.path.join(e.work, 'audio.wav')
    L = e.r16(pb.LEADER)
    e.key('f'); time.sleep(0.3)
    log('footsteps', e.r8(pb.FOOTSTEPS), 'mute', e.r8(pb.SFX_MUTE))
    pb.panel_button(e, L, 2); time.sleep(0.3)
    log('cursor mode', e.r16(pb.CURSOR_MODE))
    for k, (x, id_) in PLATES.items():
        e.command(0, L, cell(x), cell(22.5))
        e.wait_ticks(60)
        e.set_warp(False); time.sleep(1.0)
        log(f'plate {k}: stepping on, tick {e.ticks()}, wav {os.path.getsize(wav) if os.path.exists(wav) else None}')
        e.command(0, L, cell(x), cell(20.5))
        evs = watch(e, 6.0, log, k, wav)
        res[k] = evs
        log(k, 'events', evs, 'event queue', pb.events(e))
        e.shot(f'plate_{k}.png')
        e.set_warp(True)
        e.command(0, L, cell(x), cell(22.5)); e.wait_ticks(40)
    for name, id_ in (('door A', DOOR_A), ('door B', DOOR_B), ('food C', FOOD_C), ('food D', FOOD_D)):
        i = e.find_obj(id_)
        log(name, e.obj(i).hex() if i is not None else None)
    return res
