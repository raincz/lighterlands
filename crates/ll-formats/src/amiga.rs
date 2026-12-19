//! Amiga disk images (plain 901120-byte ADF, standard sectors). See `docs/sources.md`.
//!
//! * Program disk ("DOS1" bootblock): raw block ranges read by the second-stage loader.
//! * Data disk ("DOS2"): Teque's own flat file table.

use crate::{Error, Result, be16, be32};

pub const BLOCK: usize = 512;
pub const ADF_SIZE: usize = 901_120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskKind {
    Program,
    Data,
}

/// Identify a Shadowlands Amiga disk from its bootblock.
pub fn identify(adf: &[u8]) -> Option<DiskKind> {
    if adf.len() != ADF_SIZE {
        return None;
    }
    if &adf[0..4] == b"DOS2" {
        return Some(DiskKind::Data);
    }
    if &adf[0..3] == b"DOS" && find_loads(adf).iter().any(|l| l.len == MAIN_LEN) {
        return Some(DiskKind::Program);
    }
    None
}

/// One entry of the data disk's file table.
#[derive(Debug, Clone)]
pub struct Dos2Entry {
    pub name: String,
    pub flags: u8,
    pub block: u32,
    pub size: u32,
}

impl Dos2Entry {
    pub fn data<'a>(&self, adf: &'a [u8]) -> Result<&'a [u8]> {
        let s = self.block as usize * BLOCK;
        adf.get(s..s + self.size as usize)
            .ok_or(Error::Truncated("dos2: file extends past disk"))
    }
}

/// Parse the "DOS2" file table of the data disk.
pub fn dos2_entries(adf: &[u8]) -> Result<Vec<Dos2Entry>> {
    if adf.get(0..4) != Some(b"DOS2") {
        return Err(Error::BadMagic { expected: "DOS2" });
    }
    let end = be16(adf, 12)? as usize;
    let mut v = Vec::new();
    let mut off = 0x10;
    while off + 20 <= end {
        let raw = &adf[off..off + 12];
        let name = String::from_utf8_lossy(raw)
            .trim_end_matches([' ', '\0'])
            .to_string();
        let a = be32(adf, off + 12)?;
        let size = be32(adf, off + 16)?;
        v.push(Dos2Entry {
            name,
            flags: (a >> 24) as u8,
            block: a & 0x00ff_ffff,
            size,
        });
        off += 20;
    }
    Ok(v)
}

/// A read issued by the second-stage loader: `move.l #dst,d0 / move.l #len,d1 / (move.l|moveq) #blk,d2 / move.l #'DOS',d3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoaderRead {
    pub dest: u32,
    pub len: u32,
    pub block: u32,
}

pub const TITLE_LEN: u32 = 32128;
/// The SKR loader's read of the makers' intro program (blocks 1000–1462 → `$1000`;
/// docs/sources.md): 236,700 bytes, its IFF ANIM at +0x1F2A.
pub const INTRO_LEN: u32 = 236_700;
pub const MAIN_LEN: u32 = 380_000;

/// Scan the program disk's loader blocks (22..44) for disk read calls.
pub fn find_loads(adf: &[u8]) -> Vec<LoaderRead> {
    let region = &adf[..(44 * BLOCK).min(adf.len())];
    let mut v = Vec::new();
    let mut i = 0;
    while i + 18 <= region.len() {
        let r = &region[i..];
        if r[0..2] == [0x20, 0x3c] && r[6..8] == [0x22, 0x3c] {
            let dest = u32::from_be_bytes(r[2..6].try_into().unwrap());
            let len = u32::from_be_bytes(r[8..12].try_into().unwrap());
            let (block, next) = if r[12..14] == [0x24, 0x3c] {
                (u32::from_be_bytes(r[14..18].try_into().unwrap()), 18)
            } else if r[12] == 0x74 {
                (r[13] as u32, 14)
            } else {
                i += 2;
                continue;
            };
            if region.len() >= i + next + 6
                && region[i + next..i + next + 6] == [0x26, 0x3c, 0x00, 0x44, 0x4f, 0x53]
            {
                v.push(LoaderRead { dest, len, block });
            }
        }
        i += 2;
    }
    v
}

fn region(adf: &[u8], l: &LoaderRead) -> Result<Vec<u8>> {
    let s = l.block as usize * BLOCK;
    adf.get(s..s + l.len as usize)
        .map(|b| b.to_vec())
        .ok_or(Error::Truncated("loader read past disk"))
}

/// Contents of the program disk.
pub struct ProgramDisk {
    /// Title picture: 128-byte header (ST palette at +4) followed by a 320x200 ST-interleaved screen.
    pub title: Vec<u8>,
    /// Main program image, loaded and entered at `$1000`. Raw (not hunk format).
    pub main: Vec<u8>,
    pub main_load: LoaderRead,
    /// The makers' intro program (SKR only; `INTRO_LEN`), if the loader reads one and it
    /// holds an IFF ANIM: the ANIM itself (VF and AGA disks hold filler there).
    pub intro: Option<Vec<u8>>,
}

pub fn program_disk(adf: &[u8]) -> Result<ProgramDisk> {
    let loads = find_loads(adf);
    let title = loads
        .iter()
        .find(|l| l.len == TITLE_LEN)
        .ok_or(Error::Corrupt("no title load found"))?;
    let main = loads
        .iter()
        .find(|l| l.len == MAIN_LEN)
        .ok_or(Error::Corrupt("no main-program load found"))?;
    let intro = loads
        .iter()
        .find(|l| l.len == INTRO_LEN)
        .and_then(|l| region(adf, l).ok())
        .and_then(|r| {
            // (the intro's code names "FORM" too: the first FORM … ANIM)
            let at =
                (0..r.len().saturating_sub(12)).find(|&i| crate::iff_anim::is_anim(&r[i..]))?;
            Some(r[at..].to_vec())
        });
    Ok(ProgramDisk {
        title: region(adf, title)?,
        main: region(adf, main)?,
        main_load: *main,
        intro,
    })
}

/// The main program's sampled sound effects (docs/sound.md): signed 8-bit PCM, played on two
/// channels at once by a routine both games share (Shadowlands VF `$28198`).
#[derive(Debug, Clone)]
pub struct Effects {
    /// Effect numbers 0..n−1 index these directly.
    pub samples: Vec<Vec<i8>>,
    /// Paula periods the caller picks by "pitch slot"; slot 0 (period 700) is the usual one.
    pub periods: Vec<u16>,
    /// Effect numbers n, n+1, …: (sample, pitch slot).
    pub variants: Vec<(u16, u16)>,
    /// Effect numbers the player refuses to play (Shadoworlds masks some out); empty if all play.
    pub disabled: Vec<u16>,
}

/// Finds the effect player in an Amiga main program (loaded at `$1000`) and reads its tables.
/// The player is found by its code (`lea $DFF000,a2; lsl.w #2,d0; lea table(pc),a0`); every
/// table is then reached through the code's own references, so the reader works on both games'
/// builds, whose layouts differ.
pub fn effects(main: &[u8]) -> Result<Effects> {
    const SIG: [u8; 10] = [0x45, 0xf9, 0x00, 0xdf, 0xf0, 0x00, 0xe5, 0x48, 0x41, 0xfa];
    let corrupt = || Error::Corrupt("effect player tables");
    let find_in = |from: usize, to: usize, pat: &[u8]| -> Option<usize> {
        main.get(from..to.min(main.len()))?
            .windows(pat.len())
            .position(|w| w == pat)
            .map(|i| from + i)
    };
    let at = find_in(0, main.len(), &SIG)
        .ok_or(Error::Corrupt("no effect player in the main program"))?;
    // pc-relative operand: the extension word's own address plus its displacement
    let rel16 = |ext: usize| -> Result<usize> {
        Ok((ext as isize + be16(main, ext)? as i16 as isize) as usize)
    };
    let rel8 = |ext: usize| -> Result<usize> {
        Ok((ext as isize + main[ext + 1] as i8 as isize) as usize)
    };
    // entry: `cmpi.w #last, d0`; effects above `last` are variants
    let cmpi = find_in(at.saturating_sub(0x40), at, &[0x0c, 0x40, 0x00]).ok_or_else(corrupt)?;
    let count = be16(main, cmpi + 2)? as usize + 1;
    // Shadoworlds: `move.l #mask, d2; btst d0, d2; beq skip`
    let disabled = match find_in(cmpi, at, &[0x24, 0x3c]) {
        Some(m) if main.get(m + 6..m + 8) == Some(&[0x01, 0x02]) => {
            let mask = be32(main, m + 2)?;
            (0..count as u16)
                .filter(|&e| mask & (1 << e) == 0)
                .collect()
        }
        _ => vec![],
    };
    let table = rel16(at + 10)?;
    let ptrs = (0..=count)
        .map(|i| Ok(be32(main, table + i * 4)? as usize))
        .collect::<Result<Vec<_>>>()?;
    let mut samples = Vec::with_capacity(count);
    for w in ptrs.windows(2) {
        let (a, b) = (w[0].wrapping_sub(0x1000), w[1].wrapping_sub(0x1000));
        let s = main
            .get(a..b)
            .filter(|s| !s.is_empty())
            .ok_or_else(corrupt)?;
        samples.push(s.iter().map(|&v| v as i8).collect());
    }
    // `add.w d1,d1; move.w periods(pc,d1.w),d0`
    let pm = find_in(at, at + 0x40, &[0xd2, 0x41, 0x30, 0x3b]).ok_or_else(corrupt)?;
    let periods_at = rel8(pm + 4)?;
    // variants: `subi.w #count,d0; lsl.w #2,d0; move.w pitch(pc,d0.w),d1; move.w sample(pc,d0.w),d0`
    let vm = find_in(
        at,
        at + 0x80,
        &[0x04, 0x40, 0x00, count as u8, 0xe5, 0x48, 0x32, 0x3b],
    )
    .ok_or_else(corrupt)?;
    let var_at = rel8(vm + 12)?;
    // the variant table ends where the second channel pair's code starts (`bne.b` target)
    let bne = find_in(at, at + 0x40, &[0x08, 0x3a, 0x00, 0x00]).ok_or_else(corrupt)? + 6;
    if main.get(bne) != Some(&0x66) {
        return Err(corrupt());
    }
    let var_end = bne + 2 + main[bne + 1] as i8 as isize as usize;
    let periods = (0..(var_at.saturating_sub(periods_at) / 2))
        .map(|i| be16(main, periods_at + i * 2))
        .collect::<Result<Vec<_>>>()?;
    let variants = (0..(var_end.saturating_sub(var_at) / 4))
        .map(|i| Ok((be16(main, var_at + i * 4)?, be16(main, var_at + i * 4 + 2)?)))
        .collect::<Result<Vec<_>>>()?;
    let sane = !periods.is_empty()
        && periods.iter().all(|&p| (100..4000).contains(&p))
        && variants
            .iter()
            .all(|&(s, p)| (s as usize) < count && (p as usize) < periods.len());
    if !sane {
        return Err(corrupt());
    }
    Ok(Effects {
        samples,
        periods,
        variants,
        disabled,
    })
}

/// Which game an Amiga main program or data disk belongs to: Shadoworlds' carry the
/// `talien2.obj` type module (in the program's file-name table, on the data disk as a file).
pub fn is_shadoworlds(main_or_names: &[u8]) -> bool {
    main_or_names.windows(11).any(|w| w == b"talien2.obj")
}

/// The *beyond tile* in an Amiga main program (loaded at `$1000`): the floor tile Shadowlands'
/// engine draws on the map's edge ring and everything beyond it (docs/levels.md; Shadoworlds'
/// program holds one too but draws a per-level floor tile instead). It is stored in
/// Atari ST format and converted at startup by a routine that names it
/// (`lea tile,a0; move.w #15,d7; move.l (a0)+,d0` …). Returns 32×16 palette indices.
pub fn beyond_tile(main: &[u8]) -> Option<Vec<u8>> {
    const SIG: [u8; 14] = [
        0x3e, 0x3c, 0x00, 0x0f, 0x20, 0x18, 0x22, 0x18, 0x24, 0x18, 0x26, 0x18, 0x41, 0xe8,
    ];
    let at = main.windows(SIG.len()).position(|w| w == SIG)?;
    if at < 6 || main[at - 6..at - 4] != [0x41, 0xf9] {
        return None;
    }
    let addr = u32::from_be_bytes(main[at - 4..at].try_into().ok()?) as usize;
    let tile = main.get(addr.checked_sub(0x1000)?..)?.get(..256)?;
    Some(crate::st::interleaved(tile, 32, 16, 4))
}

/// Decode Amiga row-planar art (the Shadowlands engine's 32-wide blits, e.g. Shadowlands
/// `$6906`, Shadoworlds `blit32_xy` `$75B2`): per row, `planes` planes of `w / 8` bytes one
/// after another. Returns one palette index per pixel; `None` if `buf` is too short.
pub fn row_planar(buf: &[u8], w: usize, h: usize, planes: usize) -> Option<Vec<u8>> {
    let row = w / 8 * planes;
    let d = buf.get(..row * h)?;
    Some(
        (0..w * h)
            .map(|i| {
                let (y, x) = (i / w, i % w);
                (0..planes).fold(0u8, |c, p| {
                    let b = d[y * row + p * (w / 8) + x / 8];
                    c | ((b >> (7 - x % 8)) & 1) << p
                })
            })
            .collect(),
    )
}

/// Decode a 1-bit mask (drawn in one colour by the engine's mask blitters, e.g. the damage
/// badges): rows of `stride` big-endian words, the leftmost `w` pixels used, bit 15 first.
/// `None` if `buf` is too short.
pub fn bit_mask(buf: &[u8], w: usize, h: usize, stride: usize) -> Option<Vec<bool>> {
    let d = buf.get(..h * stride * 2)?;
    Some(
        (0..w * h)
            .map(|i| {
                let (r, x) = (i / w, i % w);
                let o = (r * stride + x / 16) * 2;
                u16::from_be_bytes([d[o], d[o + 1]]) >> (15 - x % 16) & 1 != 0
            })
            .collect(),
    )
}

/// Decode a 16×16 mouse pointer image as the engine keeps it for its two attached sprites:
/// 16 lines of 8 bytes (sprite A's two words, then sprite B's); colour = A0 | A1 << 1 |
/// B0 << 2 | B1 << 3, the index into colours 16–31 (0 transparent). `None` if `buf` is
/// too short.
pub fn attached_sprite(buf: &[u8]) -> Option<Vec<u8>> {
    let d = buf.get(..128)?;
    Some(
        (0..256)
            .map(|i| {
                let (y, x) = (i / 16, i % 16);
                (0..4).fold(0u8, |c, k| {
                    let w = u16::from_be_bytes([d[y * 8 + 2 * k], d[y * 8 + 2 * k + 1]]);
                    c | ((w >> (15 - x) & 1) as u8) << k
                })
            })
            .collect(),
    )
}
