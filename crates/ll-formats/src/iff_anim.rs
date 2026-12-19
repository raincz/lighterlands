//! IFF ANIM with ANIM5 (byte vertical delta) frames, as Deluxe Paint wrote them: Shadowlands'
//! intro on the SKR and Atari ST program disks (docs/sources.md; its player and timing in
//! assets/analysis/sw/drafts/cinematics.md, Shadowlands intro). Only what that file uses:
//! frame 0 a full ILBM (320×200, ByteRun1, one CMAP for every frame), then ANHD + DLTA forms of
//! operation 5, double-buffered (each delta applies to the frame two back).

use crate::flicker::Frame;
use crate::st::Rgb;
use crate::{Error, Result};

fn be32(d: &[u8], at: usize) -> Result<usize> {
    d.get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or(Error::Truncated("IFF chunk"))
}

/// The chunks of a FORM's body (`data` after the FORM type): id and contents, in order.
fn chunks(data: &[u8]) -> Result<Vec<(&[u8], &[u8])>> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 8 <= data.len() {
        let id = &data[p..p + 4];
        let len = be32(data, p + 4)?;
        let body = data
            .get(p + 8..p + 8 + len)
            .ok_or(Error::Truncated("IFF chunk"))?;
        out.push((id, body));
        p += 8 + len + (len & 1);
    }
    Ok(out)
}

/// ByteRun1: `n` bytes unpacked from `src`.
fn unbyterun(src: &[u8], n: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    let get = |i: usize| src.get(i).copied().ok_or(Error::Truncated("ByteRun1"));
    while out.len() < n {
        let c = get(i)?;
        i += 1;
        if c < 128 {
            let k = c as usize + 1;
            out.extend_from_slice(src.get(i..i + k).ok_or(Error::Truncated("ByteRun1"))?);
            i += k;
        } else if c > 128 {
            let v = get(i)?;
            i += 1;
            out.extend(std::iter::repeat_n(v, 257 - c as usize));
        }
    }
    out.truncate(n);
    Ok(out)
}

/// The contents of the first chunk `id` among `cs`.
fn find<'a>(cs: &[(&[u8], &'a [u8])], id: &[u8]) -> Option<&'a [u8]> {
    cs.iter().find(|(i, _)| *i == id).map(|c| c.1)
}

/// Is `d` an IFF ANIM?
pub fn is_anim(d: &[u8]) -> bool {
    d.len() > 12 && &d[0..4] == b"FORM" && &d[8..12] == b"ANIM"
}

/// Every frame of the ANIM `d` (its first `limit` when given), each the whole screen in the
/// one palette.
pub fn decode(d: &[u8], limit: Option<usize>) -> Result<Vec<Frame>> {
    if !is_anim(d) {
        return Err(Error::BadMagic {
            expected: "FORM ANIM",
        });
    }
    let len = be32(d, 4)?;
    let body = d.get(12..8 + len).ok_or(Error::Truncated("ANIM form"))?;
    let forms: Vec<&[u8]> = chunks(body)?
        .into_iter()
        .filter(|(id, b)| *id == b"FORM" && b.len() >= 4 && &b[0..4] == b"ILBM")
        .map(|(_, b)| &b[4..])
        .collect();
    let first = chunks(forms.first().ok_or(Error::Corrupt("ANIM: no frames"))?)?;
    let bmhd = find(&first, b"BMHD").ok_or(Error::Corrupt("ANIM: no BMHD"))?;
    if bmhd.len() < 20 {
        return Err(Error::Truncated("BMHD"));
    }
    let w = u16::from_be_bytes([bmhd[0], bmhd[1]]) as usize;
    let h = u16::from_be_bytes([bmhd[2], bmhd[3]]) as usize;
    let np = bmhd[8] as usize;
    let compression = bmhd[10];
    let cmap = find(&first, b"CMAP").ok_or(Error::Corrupt("ANIM: no CMAP"))?;
    let palette: Vec<Rgb> = cmap
        .as_chunks::<3>()
        .0
        .iter()
        .take(1 << np)
        .copied()
        .collect();
    let bpr = w.div_ceil(16) * 2;
    let raw = {
        let b = find(&first, b"BODY").ok_or(Error::Corrupt("ANIM: no BODY"))?;
        if compression == 1 {
            unbyterun(b, bpr * h * np)?
        } else {
            b.to_vec()
        }
    };
    // the planes, interleaved by row in the BODY
    let mut a = vec![vec![0u8; bpr * h]; np];
    for y in 0..h {
        for (k, plane) in a.iter_mut().enumerate() {
            let o = (y * np + k) * bpr;
            plane[y * bpr..(y + 1) * bpr]
                .copy_from_slice(raw.get(o..o + bpr).ok_or(Error::Truncated("BODY"))?);
        }
    }
    let compose = |planes: &[Vec<u8>]| -> Frame {
        let mut pixels = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let bit = 7 - (x & 7);
                let mut c = 0u8;
                for (k, p) in planes.iter().enumerate() {
                    c |= ((p[y * bpr + (x >> 3)] >> bit) & 1) << k;
                }
                pixels[y * w + x] = c;
            }
        }
        Frame {
            pixels,
            palette: palette.clone(),
            rect: (0, 0, w as u16, h as u16),
        }
    };
    let want = limit.unwrap_or(usize::MAX);
    let mut out = vec![compose(&a)];
    let mut bufs = [a.clone(), a];
    for (n, f) in forms.iter().skip(1).enumerate() {
        if out.len() >= want {
            break;
        }
        let cs = chunks(f)?;
        let anhd = find(&cs, b"ANHD").ok_or(Error::Corrupt("ANIM: no ANHD"))?;
        if anhd.first() != Some(&5) {
            return Err(Error::Corrupt("ANIM: only operation 5 is read"));
        }
        let dlta = find(&cs, b"DLTA").ok_or(Error::Corrupt("ANIM: no DLTA"))?;
        // double-buffered: delta n changes the frame two back
        let buf = &mut bufs[(n + 1) % 2];
        delta5(buf, dlta, bpr, h)?;
        out.push(compose(buf));
    }
    Ok(out)
}

/// One ANIM5 delta: per plane (16 pointers, 0 = unchanged), per byte column, a count of ops:
/// 0 = a run (count, value), below 128 = skip that many rows, else that many literal bytes.
fn delta5(planes: &mut [Vec<u8>], d: &[u8], bpr: usize, h: usize) -> Result<()> {
    let get = |i: usize| d.get(i).copied().ok_or(Error::Truncated("DLTA"));
    for (k, plane) in planes.iter_mut().enumerate() {
        let mut i = be32(d, k * 4)?;
        if i == 0 {
            continue;
        }
        for col in 0..bpr {
            let ops = get(i)?;
            i += 1;
            let mut y = 0usize;
            let mut set = |y: &mut usize, v: u8| {
                if *y < h {
                    plane[*y * bpr + col] = v;
                }
                *y += 1;
            };
            for _ in 0..ops {
                let op = get(i)?;
                i += 1;
                if op == 0 {
                    let (cnt, v) = (get(i)?, get(i + 1)?);
                    i += 2;
                    for _ in 0..cnt {
                        set(&mut y, v);
                    }
                } else if op < 128 {
                    y += op as usize;
                } else {
                    for _ in 0..op & 127 {
                        let v = get(i)?;
                        i += 1;
                        set(&mut y, v);
                    }
                }
            }
        }
    }
    Ok(())
}
