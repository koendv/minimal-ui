//! The writes into the frame buffer: a byte a pixel, the colour pair in
//! the high nibble, the level in the low.

/// Spans up to this long written by a loop, longer by `fill` (memset).
pub const SHORT_SPAN: usize = 16;

/// Pixel `x` of `row` set to `v` if `v`'s level is higher; clipped.
#[inline(always)]
pub fn put(row: &mut [u8], x: i32, v: u8) {
    if let Some(p) = row.get_mut(x as u32 as usize) {
        if v & 15 > *p & 15 {
            *p = v;
        }
    }
}

/// Pixel (x, y) of a frame buffer, `stride` bytes a row, `height` rows,
/// from a coverage `cov` of 0 to 255: the level `round(3 cov / 255)`, if
/// higher; clipped.
#[inline(always)]
pub fn put_cov(buf: &mut [u8], stride: usize, height: usize, x: isize, y: isize, pair: u8, cov: u8) {
    if (x as usize) < stride && (y as usize) < height {
        let l = ((3 * cov as u32 + 127) / 255) as u8;
        let p = &mut buf[y as usize * stride + x as usize];
        if l > *p & 15 {
            *p = (pair << 4) | l;
        }
    }
}

/// Pixels a..=b of `row` set to `v`, clipped: the full part, the highest
/// level, a tie overwritten. Short spans by a loop: a call to memset costs
/// more than the few bytes it writes.
#[inline(always)]
pub fn fill(row: &mut [u8], a: i32, b: i32, v: u8) {
    let a = if a < 0 { 0 } else { a as usize };
    let b = if b >= row.len() as i32 { row.len() as i32 - 1 } else { b };
    if b >= 0 && a <= b as usize {
        if let Some(s) = row.get_mut(a..=b as usize) {
            if s.len() > SHORT_SPAN {
                s.fill(v);
            } else {
                short_fill(s, v);
            }
        }
    }
}

/// A short span, byte by byte. LLVM turns a plain loop into a call to
/// memset; the stores through `write_volatile` keep the loop.
#[inline(always)]
fn short_fill(s: &mut [u8], v: u8) {
    for p in s {
        // SAFETY: `p` a valid, exclusive reference
        unsafe { core::ptr::write_volatile(p, v) };
    }
}
