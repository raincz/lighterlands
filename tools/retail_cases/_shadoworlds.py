"""Shared helpers for the Shadoworlds retail cases (run with tools/sw_amiga_emu.py run WORK CASE.py).
Baked object lists (assets/baked/shadoworlds/objects/NN.json, file NN = level index NN-1) give
ids and positions; the emulator object table is looked up by id."""
import os, sys, json, time, struct

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, 'tools'))


def baked(file_no):
    return json.load(open(os.path.join(ROOT, f'assets/baked/shadoworlds/objects/{file_no:02}.json')))


def rec(e, id_):
    i = e.find_obj(id_)
    return i, (e.obj(i) if i is not None else None)


def monitor(e, ids, until, log, poll=0.01, fields=lambda r: (struct.unpack('>h', r[:2])[0],)):
    """log every change of fields(record) for the given ids until until() is true"""
    idx = {i: e.find_obj(i) for i in ids}
    last = {}
    while not until():
        for i, k in idx.items():
            v = fields(e.obj(k))
            if last.get(i) != v:
                log(f't{e.ticks()} {time.time():.3f} id {i}: {v}')
                last[i] = v
        time.sleep(poll)
    return last


def real_rate(e, secs=10):
    """game ticks per real second (warp must be off)"""
    t0, k0 = time.time(), e.ticks()
    time.sleep(secs)
    return (e.ticks() - k0) / (time.time() - t0)


def give(e, member, idx, slot):
    """setup poke: put object idx into inventory slot (0 = hand) of a member: ctrl+8+2*slot holds
    the object's table offset; the item is marked carried (+0x14 bit 0, +0x16 = -1) like a chest's
    content; carry sync then moves it with the member."""
    c = e.ctrl(member)
    a = e.obj_addr(idx)
    e.w8(a + 0x14, e.r8(a + 0x14) | 1)
    e.w16(a + 0x16, 0xFFFF)
    e.w16(c + 8 + 2 * slot, 0x30 * idx)


def slots(e, member):
    c = e.ctrl(member)
    return [e.s16(c + 8 + 2 * k) for k in range(17)]


def new_objects(e, before, n=400):
    """objects present now that weren't in `before` (a set of (index, type))"""
    now = {(i, struct.unpack('>h', r[:2])[0]) for i, r in e.all_objs(n)}
    return now - before, now


PORTRAITS = {0: (115, 420), 1: (250, 420), 2: (525, 420), 3: (660, 420)}   # window pixels


def make_leader(e, member, log=print):
    """click a member's portrait (the real UI) until it is the leader; a transit made by
    sw_amiga_emu.goto() leaves the last member sent as the leader"""
    for _ in range(3):
        if e.leader() == member:
            return True
        e.click_win(*PORTRAITS[member])
        e.wait_ticks(5)
    log('leader now', e.leader())
    return e.leader() == member
