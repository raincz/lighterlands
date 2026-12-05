"""O16 (Amiga re-check): the code-14 key 12418 on the code-14 lock 12419 plays the ending.
Retail level 13 installed as level 1 (its gates kept), party at (38, 33) in front of the lock.
Setup pokes: the three monster4 and the Lyncher near the lock hidden (type negated); the key
(carried by the Lyncher) put into the leader's hand. The use is a real command 4."""
import os, time, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
import struct

FLAG = 0x32F9C


def level():
    lv = ob.RetailLevel(13)
    for i in (12258, 12259, 12262, 12263):
        r = lv.objects[lv.find(i)]
        t = struct.unpack('>h', r[:2])[0]
        lv.set(i, x00=(~t) & 0xFFFF)
    lv.start = (38, 33)
    return lv


def run(e, log):
    lock, key = e.find_obj(12419), e.find_obj(12418)
    log('lock', lock, e.obj(lock).hex(), '\nkey', key, e.obj(key).hex(), '\nflag', hex(e.r8(FLAG)))
    ob.give(e, 0, key)
    e.wait_ticks(2)
    ob.act(e, 4, 0, lock, wall=True)
    t0 = time.time(); tk0 = e.ticks()
    seen = None; shots = []
    while time.time() - t0 < 150:
        st = (e.r8(FLAG), e.r8(ob.oaddr(lock) + 0x14), ob.otype(e, key))
        if st != seen:
            log(f'{time.time() - t0:5.1f}s tick+{e.ticks() - tk0} flag {st[0]:#x} lock+14 {st[1]:#x} key type {st[2]}')
            seen = st
        if int(time.time() - t0) % 10 == 0 and int(time.time() - t0) not in shots:
            shots.append(int(time.time() - t0)); e.shot(f'ending-{shots[-1]:03d}s.png')
        time.sleep(0.2)
    return {'flag': hex(e.r8(FLAG)), 'lock14': hex(e.r8(ob.oaddr(lock) + 0x14)), 'key_type': ob.otype(e, key),
            'shots': shots}
