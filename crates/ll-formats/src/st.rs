//! Atari ST graphics primitives: 12-bit palettes and word-interleaved bitplanes.
//! The art for all versions was authored in these formats.

/// 8-bit RGB.
pub type Rgb = [u8; 3];

/// Convert an ST palette word (3 bits per channel, 0x0RGB) to 8-bit RGB.
pub fn st_color(w: u16) -> Rgb {
    let c = |s: u16| (((w >> s) & 7) as u32 * 255 / 7) as u8;
    [c(8), c(4), c(0)]
}

/// Read `n` big-endian ST palette words.
pub fn palette(buf: &[u8], n: usize) -> Vec<Rgb> {
    buf.as_chunks::<2>()
        .0
        .iter()
        .take(n)
        .map(|c| st_color(u16::from_be_bytes([c[0], c[1]])))
        .collect()
}

/// Decode an ST word-interleaved planar image (`planes` consecutive words per 16 pixels)
/// into one palette index per pixel. `w` must be a multiple of 16.
pub fn interleaved(buf: &[u8], w: usize, h: usize, planes: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h];
    let groups = w / 16;
    for y in 0..h {
        for g in 0..groups {
            let base = (y * groups + g) * planes * 2;
            for p in 0..planes {
                let word = u16::from_be_bytes([buf[base + 2 * p], buf[base + 2 * p + 1]]);
                for b in 0..16 {
                    px[y * w + g * 16 + b] |= (((word >> (15 - b)) & 1) as u8) << p;
                }
            }
        }
    }
    px
}
