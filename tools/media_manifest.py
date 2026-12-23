#!/usr/bin/env python3
"""Writes crates/ll-import/media.toml, the manifest of every copy of the two games we know,
from the copies kept in reference/ (docs/importer.md, The known copies).

usage: media_manifest.py UNIEXTRACT > crates/ll-import/media.toml

UNIEXTRACT is the `uniextract` tool of the uni_assets_extractor crate (`cargo install --git
https://github.com/raincz/uni_assets_extractor.git --tag <the tag ll-import uses>`); it
describes the folders and the CD (their files' hashes). Disk images are known by their
whole-file hash, so a player's copy is recognised whatever it is called. The verdicts come
from reading every copy with our own reader (the notes say why)."""
import hashlib, subprocess, sys, tomllib

UNIEXTRACT = sys.argv[1]
SL, SW = 'reference/shadowlands', 'reference/shadoworlds'
GOG = f'{SW}/gog/setup_shadoworlds_0.9.1_(47187).exe'

# (id, title, kind, verdict, [(file, note)])
DISKS = [
    ('sl-amiga-program', 'Shadowlands, Amiga, program disk', 'amiga-disk', None, [
        (f'{SL}/amiga/Shadowlands (1992)(Domark)[cr SKR](Disk 1 of 2).adf', 'the SKR release'),
        (f'{SL}/amiga/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr VF].adf', 'the VF release (also sold as Teque disk A)'),
        (f'{SL}/amiga/Shadowlands (1992)(Domark)[cr VF][f AGA Krypt](Disk 1 of 2).adf', 'the VF release with AGA patches'),
    ]),
    ('sl-amiga-data', 'Shadowlands, Amiga, data disk', 'amiga-disk', None, [
        (f'{SL}/amiga/Shadowlands (1992)(Domark)[cr SKR](Disk 2 of 2).adf', 'the pristine data (SKR; also sold as Teque disk B)'),
    ]),
    ('sl-amiga-data-vf', 'Shadowlands, Amiga, data disk (VF)', 'amiga-disk',
     {'unusable': "it holds a played game's state (doors toggled, items gone), not the game's starting data"}, [
        (f'{SL}/amiga/Shadowlands (1992)(Domark)[cr VF][f AGA Krypt](Disk 2 of 2).adf', None),
    ]),
    ('sl-amiga-vf-atx', 'Shadowlands, Amiga, VF one-disk version', 'amiga-disk',
     {'unusable': "a repacked version whose disk layout Lighterlands doesn't read"}, [
        (f'{SL}/amiga/Shadowlands (1992)(Domark)[cr VF][m ATX].adf', None),
    ]),
    ('sl-atari-data', 'Shadowlands, Atari ST, data disk', 'floppy-disk', None, [
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 2 of 2)[cr Cynix].st', 'the Cynix release: the same files as the Amiga data disk'),
    ]),
    ('sl-atari-data-elite', 'Shadowlands, Atari ST, data disk (Elite)', 'floppy-disk',
     {'unusable': 'a bad dump: damaged near the end of the disk'}, [
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 2 of 2)[cr Elite].st', None),
    ]),
    ('sl-atari-program', 'Shadowlands, Atari ST, program disk (not needed: the data disk holds the game)', 'floppy-disk', None, [
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr Cynix].st', 'Cynix'),
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr Cynix][b].st', 'Cynix, a bad dump'),
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr Elite].st', 'Elite'),
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr Elite][b].st', 'Elite, a bad dump'),
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[cr Replicants].st', 'Replicants'),
        (f'{SL}/atari/Shadowlands (1992)(Domark)(Disk 1 of 2)[b].st', 'a bad dump'),
    ]),
    ('sw-amiga-program', 'Shadoworlds, Amiga, program disk', 'amiga-disk', None, [
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2).adf', 'the original (M5)'),
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[f AGA DCS].adf', 'with AGA patches (DCS)'),
    ]),
    ('sw-amiga-program-cdi', 'Shadoworlds, Amiga, program disk (CDI)', 'amiga-disk',
     {'unusable': "a cracked loader Lighterlands doesn't read: use the original program disk"}, [
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[cr CDI].adf', 'CDI'),
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[cr CDI][f AGA NOMAD].adf', 'CDI, AGA patches'),
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[cr CDI][f AGA NOMAD][m baddump].adf', 'CDI, AGA patches, a bad dump'),
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 1 of 2)[cr CDI][t +7 Backlash].adf', 'CDI, trainer'),
    ]),
    ('sw-amiga-data', 'Shadoworlds, Amiga, data disk', 'amiga-disk', None, [
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2).adf', 'the original (M5)'),
    ]),
    ('sw-amiga-data-cdi', 'Shadoworlds, Amiga, data disk (CDI)', 'amiga-disk',
     {'flawed': "a cracked release whose data differs from the original's; it reads, but play hasn't been checked on it"}, [
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2)[cr CDI].adf', None),
    ]),
    ('sw-amiga-data-cdi-bad', 'Shadoworlds, Amiga, data disk (CDI, bad dump)', 'amiga-disk',
     {'unusable': 'a bad dump'}, [
        (f'{SW}/amiga/Shadoworlds (1992)(Krisalis)(M5)(Disk 2 of 2)[cr CDI][m baddump].adf', None),
    ]),
]

SW_FILES = ['SW.EXE', 'G.BLK', 'I.BLK', 'M.BLK', 'T.BLK']

# (id, title, [(role media)], [mounted media])
SETS = [
    ('shadowlands-amiga-program', 'Shadowlands, Amiga program disk', ['sl-amiga-program'], []),
    ('shadowlands-amiga-data', 'Shadowlands, Amiga data disk', ['sl-amiga-data'], []),
    ('shadowlands-atari-data', 'Shadowlands, Atari ST data disk', ['sl-atari-data'], []),
    ('shadowlands-dos', 'Shadowlands, DOS', ['sl-dos'], []),
    ('shadoworlds-amiga-program', 'Shadoworlds, Amiga program disk', ['sw-amiga-program'], []),
    ('shadoworlds-amiga-data', 'Shadoworlds, Amiga data disk', ['sw-amiga-data', 'sw-amiga-data-cdi'], []),
    ('shadoworlds-dos', 'Shadoworlds, DOS', ['sw-gog', 'sw-cd', 'sw-dos'], ['sw-cd', 'sw-dos']),
]


def q(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


def hashes(d):
    return f'size = {len(d)}, md5 = {q(hashlib.md5(d).hexdigest())}, sha256 = {q(hashlib.sha256(d).hexdigest())}'


def describe(path, ins, id, globs):
    """`uniextract describe` of a medium (`ins`: entries stepped into), its files kept to `globs`."""
    cmd = [UNIEXTRACT, 'describe', path, *sum((['--in', i] for i in ins), []), id]
    for g in globs:
        cmd += ['--files', g]
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    return tomllib.loads(out)['medium'][0]


def medium(id, title, kind, verdict=None, holds=None):
    out = ['[[medium]]', f'id = {q(id)}', f'title = {q(title)}', f'kind = {q(kind)}']
    if verdict:
        (k, why), = verdict.items()
        out.append(f'verdict = {{ {k} = {q(why)} }}')
    if holds:
        out.append('holds = [' + ', '.join(q(h) for h in holds) + ']')
    return out + ['']


def variant(data, note):
    out = ['[[medium.variant]]']
    if note:
        out.append(f'note = {q(note)}')
    return out + ['files = [{ ' + hashes(data) + ' }]', '']


def files(checks):
    out = []
    for f in checks:
        out.append('[[medium.files]]')
        out += [f'{k} = {q(f[k]) if isinstance(f[k], str) else f[k]}'
                for k in ('path', 'size', 'md5', 'sha256') if k in f]
        out.append('')
    return out


L = ['# The copies of Shadowlands and Shadoworlds Lighterlands knows: every disk image, folder,',
     '# CD and installer we have read, with its verdict, and the sets the bake takes its pieces',
     '# from (one per game and platform). Generated by tools/media_manifest.py from reference/;',
     '# edit the script, not this. The format: the uni_assets_extractor crate, docs/manifest.md.',
     '']
for id, title, kind, verdict, copies in DISKS:
    L += medium(id, title, kind, verdict)
    for path, note in copies:
        L += variant(open(path, 'rb').read(), note)

L += medium('sl-dos', 'Shadowlands, DOS (the installed game folder)', 'folder')
L += files(describe(f'{SL}/dos', [], 'sl-dos', [])['files'])

cd = [f for f in describe(GOG, ['CD/SHADOW.img'], 'sw-cd', SW_FILES)['files'] if '/' not in f['path']]
L += medium('sw-gog', 'Shadoworlds, GOG offline installer', 'gog-installer', holds=['sw-cd'])
L += variant(open(GOG, 'rb').read(), 'GOG 0.9.1 (47187)')
L += medium('sw-cd', 'Shadoworlds, CD image', 'disc-image')
L += files(cd)
L += medium('sw-dos', "Shadoworlds, DOS (the CD's files in a folder)", 'folder')
L += files(cd)

for id, title, media, mounts in SETS:
    L += ['[[set]]', f'id = {q(id)}', f'title = {q(title)}', '',
          '[[set.alternative]]',
          'roles = [{ role = "copy", media = [' + ', '.join(q(m) for m in media) + '] }]', '']
    for m in mounts:
        L += ['[[set.mount]]', f'medium = {q(m)}', '']
print('\n'.join(L).rstrip() + '\n')
