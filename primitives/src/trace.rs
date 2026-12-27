//! The trace: a polyline through samples one or more columns apart, drawn
//! by columns, an oscilloscope's way. Per column one vertical run: from the
//! lowest to the highest y the polyline reaches in the column, widened by
//! half the width up and down; levels 1 and 2 at the run's two ends, 3
//! between. No setup per segment, no pixel drawn twice by one trace.
//!
//! The thickness vertical: a steep part of the trace looks thinner than a
//! flat one, at 45° `w/√2` across. In 1/64 pixel: the level thresholds at
//! ±21/64 pixel, near ±1/3; the polyline's height at a column edge rounded
//! down to 1/64. The sample spacing a power of two, `1 << sh`: a shift,
//! no division.
//!
//! [`signal`], [`signals`], [`frame`]: the benches' test signals and
//! their frame by the three ways.
use crate::line::runs;
use crate::math;

/// y in 1/64 pixel from doubled coordinates.
const U: i32 = 32;

/// The trace through `ys` (doubled y: a pixel row's centre `2y + 1`), the
/// sample `i` at the centre of column `x0 + (i << sh)`, `w` pixels high
/// where flat, in pair `pair`; into `buf`, rows of `stride` bytes,
/// `height` rows, clipped. Level 3 set, levels 1 and 2 raised where
/// lower.
#[allow(clippy::too_many_arguments)]
pub fn columns(ys: &[i32], x0: i32, sh: u32, w: i32, pair: u8, buf: &mut [u8], stride: usize, height: i32) {
    let Some(&first) = ys.first() else { return };
    let p = pair << 4;
    let half = U * w;
    let mut col = |x: i32, a: i32, b: i32| {
        if x < 0 || x >= stride as i32 {
            return;
        }
        let (top, bottom) = (a.min(b) - half, a.max(b) + half);
        // level j + 1 and higher: the row's centre 64y + 32 at least t_j
        // inside
        let mut lo = [0; 3];
        let mut hi = [0; 3];
        for (j, t) in [-21, 0, 21].into_iter().enumerate() {
            lo[j] = ((top + t - 32 + 63) >> 6).max(0);
            hi[j] = ((bottom - t - 32) >> 6).min(height - 1);
        }
        if lo[0] > hi[0] {
            return;
        }
        runs(&lo, &hi, p, |a, b, v, full| {
            let mut i = a as usize * stride + x as usize;
            for _ in a..=b {
                let q = &mut buf[i];
                if full || v & 15 > *q & 15 {
                    *q = v;
                }
                i += stride;
            }
        });
    };
    // the polyline's height at the left edge of the sample's column
    let mut edge = U * first;
    let mut x = x0;
    for s in ys.windows(2) {
        let (a, d) = (U * s[0], s[1] - s[0]);
        // at edge k: a + 16·d·(2k − 1) / 2^sh, in 1/64
        let (mut v, step) = (16 * d, 32 * d);
        let e1 = a + (v >> sh);
        col(x, edge.min(a).min(e1), edge.max(a).max(e1));
        let mut e = e1;
        for k in 1..1 << sh {
            v += step;
            let next = a + (v >> sh);
            col(x + k, e, next);
            e = next;
        }
        edge = e;
        x += 1 << sh;
    }
    let last = U * ys[ys.len() - 1];
    col(x, edge, last);
}

/// The simplest trace: a sample a column from `x0`, column `x0 + i` one
/// vertical run from the lower to the higher of samples i and i + 1 (the
/// last one its sample alone), a pixel wide, level 3 in pair `pair`; no
/// anti-aliasing. `ys` doubled: row `y >> 1`. Clipped.
pub fn vlines(ys: &[i32], x0: i32, pair: u8, buf: &mut [u8], stride: usize, height: i32) {
    let v = (pair << 4) | 3;
    for (i, &a) in ys.iter().enumerate() {
        let x = x0 + i as i32;
        if x < 0 || x >= stride as i32 {
            continue;
        }
        let b = ys.get(i + 1).copied().unwrap_or(a);
        let (lo, hi) = (((a.min(b)) >> 1).max(0), ((a.max(b)) >> 1).min(height - 1));
        if lo > hi {
            continue;
        }
        let col = &mut buf[lo as usize * stride + x as usize..=hi as usize * stride + x as usize];
        col.iter_mut().step_by(stride).for_each(|q| *q = v);
    }
}

/// Dots: a sample a column from `x0`, the pixel of its row only, level 3
/// in pair `pair`; nothing between the samples. `ys` doubled: row
/// `y >> 1`. Clipped.
pub fn dots(ys: &[i32], x0: i32, pair: u8, buf: &mut [u8], stride: usize, height: i32) {
    let v = (pair << 4) | 3;
    for (i, &y) in ys.iter().enumerate() {
        let (x, y) = (x0 + i as i32, y >> 1);
        if x >= 0 && x < stride as i32 && y >= 0 && y < height {
            buf[y as usize * stride + x as usize] = v;
        }
    }
}

/// Test signal `k` (0 a sine, 1 a sine with noise, 2 a square wave, 3 a
/// chirp to a period of 8 columns) at column `x`, on a screen 240 high:
/// doubled y.
pub fn signal(k: usize, x: i32) -> i32 {
    let at = |amp: i32, q: i32| 240 - (2 * amp * math::sin(q) + math::ONE / 2).div_euclid(math::ONE);
    match k {
        0 => at(100, 12 * x),
        1 => {
            let h = (x as u32).wrapping_mul(2654435761) >> 27;
            at(60, 18 * x) + 2 * (h as i32 - 16) * 10 / 16
        }
        2 => {
            if (x / 30) % 2 == 0 {
                80
            } else {
                400
            }
        }
        _ => at(90, 3 * x * x / 8),
    }
}

/// The benches' frame: the four signals ([`signal`]), `n` samples
/// `1 << sh` columns apart from column 0, `w` wide, channel k in pair
/// k + 1; `how` 0 a thick line a segment ([`crate::line::Line::draw`]), 1
/// a slab a segment cut at the samples' columns, 2 by columns; for the
/// split of the lines' time, 3 `Line::new` alone, 4 `Line::new` and
/// `draw`'s setup, no scan line; 5 the polyline ([`crate::polyline`]); 6
/// [`vlines`], a sample a column only (`sh` 0; else nothing); 7 [`dots`],
/// the same.
#[allow(clippy::too_many_arguments)]
pub fn frame(ys: &[[i32; 240]; 4], n: usize, sh: u32, w: i32, how: u8, buf: &mut [u8], stride: usize, height: i32) {
    use crate::line::Line;
    use crate::slab::{Cut, Slab};
    for (k, ys) in ys.iter().enumerate() {
        let (ys, pair) = (&ys[..n], k as u8 + 1);
        if how == 2 {
            columns(ys, 0, sh, w, pair, buf, stride, height);
            continue;
        }
        if how == 6 || how == 7 {
            if sh == 0 && how == 6 {
                vlines(ys, 0, pair, buf, stride, height);
            } else if sh == 0 {
                dots(ys, 0, pair, buf, stride, height);
            }
            continue;
        }
        if how == 5 {
            crate::polyline::draw(ys, 0, sh, w, pair, buf, stride, height);
            continue;
        }
        for (i, s) in ys.windows(2).enumerate() {
            let (xa, xb) = ((i as i32) << sh, (i as i32 + 1) << sh);
            if how == 0 {
                Line::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], w, pair).draw(buf, stride, height);
            } else if how == 3 {
                core::hint::black_box(Line::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], w, pair));
            } else if how == 4 {
                Line::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], w, pair).draw_setup(buf, stride, height);
            } else {
                Slab::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], w, pair, Cut::X(xa, xb)).rows(buf, stride, height);
            }
        }
    }
}

/// The four signals at `n` samples `1 << sh` columns apart.
pub fn signals(n: usize, sh: u32) -> [[i32; 240]; 4] {
    let mut ys = [[0; 240]; 4];
    for (k, c) in ys.iter_mut().enumerate() {
        for (i, y) in c.iter_mut().take(n).enumerate() {
            *y = signal(k, (i as i32) << sh);
        }
    }
    ys
}
