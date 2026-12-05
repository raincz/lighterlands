"""P4: put a hurt character to sleep (inventory sleep button): heal / hunger rates, and waking it.
Setup poke: member 1 (WARRIOR, strength 20/20) HP set to 5. The inventory is opened on member 1
(right click on its portrait), the sleep button (eye icon, inv_buttons #1 at (125,165)) clicked,
and HP / food / water / the countdowns ctrl +0x8A/+0x8C/+0x8E are logged for 1300 ticks; then the
inventory is closed and a panel button (5) of member 1 is clicked."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)


def level():
    return None


def run(e, log):
    res = {}
    a = e.obj_addr(1); c = e.ctrl(1)
    def st():
        return dict(t=e.ticks(), hp=e.r16(a + 0x20), food=e.r8(c + 0x41), water=e.r8(c + 0x40), strength=e.r8(c + 0x3C),
                    asleep=bool(e.r8(a + 7) & 0x20), script=hex(e.r16(a + 0x1C)))
    awake = []
    t0 = e.ticks(); last = None
    while e.ticks() - t0 < 1300:                     # awake reference (other members idle too)
        s = st(); k = (s['hp'], s['food'], s['water'])
        if k != last: awake.append(s); last = k
        time.sleep(0.05)
    res['awake_changes'] = awake
    e.w16(a + 0x20, 5)
    x, y = pa.portrait_xy(e, 1); e.mouse_to(x + 24, y + 30); e.button(3); time.sleep(1.5)
    e.shot('p4-inventory.png')
    e.click_at(125 + 10, 165 + 8); time.sleep(0.5)
    log('after sleep click', st())
    asleep = []; t0 = e.ticks(); last = None
    while e.ticks() - t0 < 1300:
        s = st(); k = (s['hp'], s['food'], s['water'])
        if k != last: asleep.append(s); last = k; log(s)
        time.sleep(0.05)
    res['asleep_changes'] = asleep
    e.shot('p4-asleep.png')
    e.mouse_to(160, 100); e.button(3); time.sleep(1)              # close the inventory
    res['closed'] = st(); log('closed', res['closed'])
    e.click_at(*pa.panel_point(e, 1, 5))
    w = []
    for _ in range(10):
        w.append(st()); time.sleep(0.1)
    res['after_button'] = w; log('after button', w[0], w[-1])
    e.shot('p4-woken.png')
    return res
