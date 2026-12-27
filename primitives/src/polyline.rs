//! The thick polyline: the samples' polyline, `w` pixels wide across at
//! every angle, round at the joints and at its two ends; 3 levels. The
//! points within `w/2` of the polyline: each segment's band cut square at
//! its two samples, and a disc at every sample. A graph's trace.
//!
//! By columns: per column the union of the bands and discs that reach it,
//! one interval per level, drawn as one run of levels `1 2 3…3 2 1`. No
//! pixel drawn twice by one polyline. The samples one or more columns apart,
//! `1 << sh`, at the columns' centres.
//!
//! A pixel's level by its distance `d` to the polyline: `[d ≤ r + 1/3] +
//! [d ≤ r] + [d ≤ r − 1/3]`, `r = w/2`. In 1/64 pixel: the thresholds at
//! 21/64, the square roots and quotients rounded down; a level at most one
//! off at the bounds. A band's half-height in a column `R·L/dx`, its square
//! cuts the lines through the samples perpendicular to it; a disc's
//! half-chords from a table, made once a polyline.
//!
//! Setup a segment: a square root and a division, in 32 bits, kept in a ring of 32 as
//! the columns move right: `w` up to 24 at one column a sample.
use crate::line::runs;
use crate::math::isqrt;

/// A segment's constants: the sample's y, the rise to the next, the band's
/// half-heights of the three levels, the square cuts' step per column.
#[derive(Clone, Copy, Default)]
struct Seg {
    y: i32,
    dy: i32,
    h: [i32; 3],
    q: i32,
}

/// The polyline through `ys` (doubled y: a pixel row's centre `2y + 1`),
/// sample `i` at the centre of column `x0 + (i << sh)`, `w` pixels wide,
/// in pair `pair`; into `buf`, rows of `stride` bytes, `height` rows,
/// clipped. Level 3 set, levels 1 and 2 raised where lower.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
pub fn draw(ys: &[i32], x0: i32, sh: u32, w: i32, pair: u8, buf: &mut [u8], stride: usize, height: i32) {
    let n = ys.len() as i32;
    if n == 0 || w <= 0 {
        return;
    }
    let p = pair << 4;
    let width = stride as i32;
    // the radii of the levels, 1/64
    let r = [32 * w + 21, 32 * w, 32 * w - 21];
    // the columns a sample's disc or a segment's ends reach past the sample
    let rc = (r[0] + 63) >> 6;
    debug_assert!(((2 * rc) >> sh) + 4 <= 32 && rc < 16, "too wide");
    // the discs' half-chords at 0..=rc columns from the centre, -1 none
    let mut chord = [[-1i32; 3]; 16];
    for (d, c) in chord.iter_mut().enumerate().take(rc as usize + 1) {
        for j in 0..3 {
            let e = r[j] * r[j] - (64 * d as i32) * (64 * d as i32);
            if e >= 0 {
                c[j] = isqrt(e as u32) as i32;
            }
        }
    }
    let s = 1 << sh;
    let ux = 64 << sh;
    let seg = |i: i32| -> Seg {
        let (y, d2) = (32 * ys[i as usize], ys[i as usize + 1] - ys[i as usize]);
        let dy = 32 * d2;
        // the length in 1/64 from doubled units, 1/16 of a doubled unit:
        // in u32 for a rise to 4000 doubled units at 16 columns a sample
        let u2 = 2 << sh;
        let l = (isqrt(((u2 * u2 + d2 * d2) as u32) << 8) * 2) as i32;
        let h = r.map(|r| (r * l) >> (6 + sh));
        let q = if dy == 0 { 0 } else { (ux << 12) / dy.abs() };
        Seg { y, dy, h, q }
    };
    let mut ring = [Seg::default(); 32];
    let mut next = 0;
    let xa = (x0 - rc).max(0);
    let xb = (x0 + ((n - 1) << sh) + rc).min(width - 1);
    for x in xa..=xb {
        let c = x - x0;
        let ia = ((c - rc) >> sh).max(0);
        let ib = (((c + rc) >> sh) + 1).min(n - 1);
        if next < ia {
            next = ia;
        }
        while next < ib.min(n - 1) {
            ring[(next & 31) as usize] = seg(next);
            next += 1;
        }
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for i in ia..=ib {
            let k = c - (i << sh);
            // the disc at sample i
            if k.abs() <= rc {
                let y = 32 * ys[i as usize];
                let ch = chord[k.unsigned_abs() as usize];
                for j in 0..3 {
                    if ch[j] >= 0 {
                        lo[j] = lo[j].min(y - ch[j]);
                        hi[j] = hi[j].max(y + ch[j]);
                    }
                }
            }
            // the band of segment i, cut square at its samples
            if i < n - 1 && k >= -rc && k <= s + rc {
                let g = &ring[(i & 31) as usize];
                let yc = g.y + ((k * g.dy) >> sh);
                let (mut blo, mut bhi) = (i32::MIN, i32::MAX);
                let (t0, t1) = ((k * g.q) >> 6, ((k - s) * g.q) >> 6);
                if g.dy > 0 {
                    blo = g.y - t0;
                    bhi = g.y + g.dy - t1;
                } else if g.dy < 0 {
                    bhi = g.y + t0;
                    blo = g.y + g.dy + t1;
                } else if k < 0 || k > s {
                    continue;
                }
                for j in 0..3 {
                    let (a, b) = ((yc - g.h[j]).max(blo), (yc + g.h[j]).min(bhi));
                    if a <= b {
                        lo[j] = lo[j].min(a);
                        hi[j] = hi[j].max(b);
                    }
                }
            }
        }
        if lo[0] > hi[0] {
            continue;
        }
        // the rows whose centres 64y + 32 lie within
        let mut rlo = [0; 3];
        let mut rhi = [0; 3];
        for j in 0..3 {
            if lo[j] > hi[j] {
                // an empty inner level: at the middle of the one around it
                let m = (rlo[j - 1] + rhi[j - 1] + 1) >> 1;
                (rlo[j], rhi[j]) = (m, m - 1);
                continue;
            }
            rlo[j] = ((lo[j] - 32 + 63) >> 6).max(0);
            rhi[j] = ((hi[j] - 32) >> 6).min(height - 1);
        }
        if rlo[0] > rhi[0] {
            continue;
        }
        runs(&rlo, &rhi, p, |a, b, v, full| {
            // one slice, every stride-th byte: no check a pixel
            let col = &mut buf[a as usize * stride + x as usize..=b as usize * stride + x as usize];
            if full {
                col.iter_mut().step_by(stride).for_each(|q| *q = v);
            } else {
                col.iter_mut().step_by(stride).filter(|q| v & 15 > **q & 15).for_each(|q| *q = v);
            }
        });
    }
}
