"""R4 combat helper: DOS MAIN.EXE (DOSBox) carried-bones level arrival, run for real.

Builds on the R2-logic DOSBox driver (tools/retail_cases/_r2_logic.py) and the R2_party_5 DS
finder. The level is retail level 1 (Amiga objects, DOS map/EXPRESS as in R2_logic_5) with the
party start at (12, 17) and one added exit at (15.5, 17.5) to retail level 2 (2.25, 3.25).

No mouse is used in the game: members are moved by poking a walk order into DOS RAM, the way
cmd_walk does on the Amiga (record +0x14 |= 2, ctrl +0/+2 = walk target, ctrl +4 = -1). A member
is killed by poking HP (+0x20) to 0; the bones are put into a carrier's slot by poking the slot
word (ctrl +8 + 2k = bones' table offset), bones +0x14 |= 1 (carried) and +0x16 = carrier offset.

Watched (DS offsets): [4814] current level, [4800] away mask, [4801]/[4802] level-switch request,
[4817] dead mask, [4818]/[481A] leader number/pointer, and each member's type, HP, position,
ctrl +5C (level).
"""
import importlib.util, os, sys, time, json, struct
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))


def _load(name, file):
    s = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
    return m


rl = _load('r2l', '_r2_logic.py')
p5 = _load('p5', 'R2_party_5.py')
from testmap import Level, cell

EXIT = (15.5, 17.5)
START = (12, 17)
REC0 = 0x61BA


def files():
    lv = Level.from_retail(1)
    lv.start = START
    lv.express = open(os.path.join(rl.DOS, 'GRA/EXPRESS.PAK'), 'rb').read()
    lv.add_exit(EXIT[0], EXIT[1], level=2, dest=(2.25, 3.25))
    f = lv.disk_files()
    return {'GRA/LLIST.OBJ': f['llist.obj'], 'GRA/SPRITES.PAK': f['sprites.pak'],
            'GRA/EXPRESS.PAK': f['express.pak'],
            'GRA/MMAP001.CRU': open(os.path.join(rl.DOS, 'GRA/MMAP001.CRU'), 'rb').read()}


class G:
    """guest DS access"""
    def __init__(self, d):
        self.d = d
        self.host, self.img, self.ds = p5.find_ds(d)

    def rd(self, off, n):
        return self.d.read(self.host + off, n)

    def r16(self, off):
        return struct.unpack('<H', self.rd(off, 2))[0]

    def r8(self, off):
        return self.rd(off, 1)[0]

    def w(self, off, data):
        f = open(f'/proc/{self.d.pid()}/mem', 'r+b', 0); f.seek(self.host + off); f.write(data); f.close()

    def w16(self, off, v):
        self.w(off, struct.pack('<H', v & 0xFFFF))

    def w8(self, off, v):
        self.w(off, bytes([v & 0xFF]))

    def rec(self, i):
        return REC0 + 0x30 * i

    def ctrl(self, m):
        return self.r16(self.rec(m) + 0x16)

    def find_type(self, t, n=400):
        out = []
        for i in range(4, n):
            if struct.unpack('<h', self.rd(self.rec(i), 2))[0] == t:
                out.append(i)
        return out

    def state(self):
        ms = []
        for m in range(4):
            r = self.rd(self.rec(m), 0x30)
            c = self.ctrl(m)
            ms.append(dict(t=struct.unpack('<h', r[0:2])[0], hp=struct.unpack('<H', r[0x20:0x22])[0],
                           xy=(hex(struct.unpack('<H', r[2:4])[0]), hex(struct.unpack('<H', r[4:6])[0])),
                           lv=self.r16(c + 0x5C), s=r[0x1C], b14=hex(r[0x14])))
        return dict(level=self.r16(0x4814), away=hex(self.r8(0x4800)), sw=(self.r8(0x4801), self.r16(0x4802)),
                    dead=hex(self.r8(0x4817)), leader=self.r16(0x4818), ptr=hex(self.r16(0x481A)), m=ms)

    def walk(self, m, x, y):
        c = self.ctrl(m)
        self.w16(c + 0, cell(x)); self.w16(c + 2, cell(y)); self.w16(c + 4, 0xFFFF)
        r = self.rec(m)
        self.w8(r + 0x14, self.r8(r + 0x14) | 2)


def boot(d):
    time.sleep(6); d.key('v'); time.sleep(10)
    d.click_game(160, 100); time.sleep(5)
    for _ in range(4):
        d.click_game(155, 120); time.sleep(4)
        if p5.find_ds_safe(d):
            break
    time.sleep(3)
    return G(d)
