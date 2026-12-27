//! The slab: a band `w` pixels wide around a line through two points, cut
//! by two vertical or two horizontal lines at pixel edges, 3 levels. A
//! parallelogram: QuickDraw's line, its two sides parallel and stepped
//! together (`DrawLine.a`), anti-aliased here and as wide as the band
//! across, not as a rectangular pen.
//!
//! The two sides as in [`crate::line`]: `w·L ± cross(u, p)`, three times
//! the value, in doubled coordinates; their sum is the same at every pixel,
//! `6·w·L`. A pixel's level that of the smaller side value, by the distance
//! along the axis: `[c ≥ -m2] + [c ≥ 0] + [c ≥ m2]`. The cuts are half-open
//! ranges of whole pixels, [`Cut::X`] columns or [`Cut::Y`] rows: a pixel in
//! the range or not, no anti-aliasing. Two slabs cut at the same column
//! tile: the segments of a trace, from sample to sample, neither overlap
//! nor leave a gap.
//!
//! By rows only: each row one run per level, in consecutive bytes, the
//! full part a fill; in row strips as in a frame. Per row one bound
//! stepped by an exact incremental division, the other five by adding
//! constants, without a branch. No multiply or division per pixel or per
//! row.
use crate::line::{add, runs, split};
use crate::math::isqrt;
use crate::pixel::fill;

/// The cuts: the columns `X(x0, x1)`, x0 ≤ x < x1, or the rows `Y(y0,
/// y1)`. `X` needs a line not vertical, `Y` one not horizontal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    X(i32, i32),
    Y(i32, i32),
}

pub struct Slab {
    /// the side `w·L + cross`, three times: `gx·x + gy·y + c`; the other
    /// side `k` minus this one
    gx: i32,
    gy: i32,
    c: i32,
    k: i32,
    m2: i32,
    cut: Cut,
    /// the rows that may be lit
    y0: i32,
    y1: i32,
    empty: bool,
    pair: u8,
}

#[inline(always)]
fn level(c: i32, m2: i32) -> u8 {
    (c >= -m2) as u8 + (c >= 0) as u8 + (c >= m2) as u8
}

/// The pixel range of the centres from doubled a to doubled b, a ≤ b:
/// centre `2x + 1` within; half-open.
fn centres(a: i32, b: i32) -> (i32, i32) {
    ((a - 1).div_euclid(2) + ((a - 1).rem_euclid(2) != 0) as i32, (b - 1).div_euclid(2) + 1)
}

impl Slab {
    /// The band `w` pixels wide around the line through (ax2, ay2) and
    /// (bx2, by2), doubled coordinates (a pixel's centre `2x + 1`), cut by
    /// `cut`; `pair` the colour pair. The points less than 1448 pixels
    /// apart, as [`crate::line::Line`].
    pub fn new(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32, pair: u8, cut: Cut) -> Self {
        let (ux, uy) = (bx2 - ax2, by2 - ay2);
        let l2 = ux * ux + uy * uy;
        let wl = (w * isqrt((l2 as u32) << 8) as i32 + 8) >> 4;
        let s = ux * (1 - ay2) - uy * (1 - ax2);
        let pix = |v: i32| v.div_euclid(2);
        let empty = (ux, uy) == (0, 0)
            || match cut {
                Cut::X(a, b) => a >= b || ux == 0,
                Cut::Y(a, b) => a >= b || uy == 0,
            };
        let (y0, y1) = match cut {
            _ if empty => (0, -1),
            Cut::Y(a, b) => (a, b - 1),
            Cut::X(a, b) => {
                // the centre line at the cut's outer pixel edges, doubled,
                // and the band's half height, w·L / |ux|; a pixel more for
                // the edges' levels
                let at = |x2: i32| ay2 + (uy * (x2 - ax2)).div_euclid(ux);
                let (p, q) = (at(2 * a), at(2 * b));
                let h = wl / ux.abs() + 1;
                (pix(p.min(q) - h) - 1, pix(p.max(q) + h) + 1)
            }
        };
        Slab { gx: -6 * uy, gy: 6 * ux, c: 3 * (wl + s), k: 6 * wl, m2: 2 * ux.abs().max(uy.abs()), cut, y0, y1, empty, pair }
    }

    /// A thick line from (ax2, ay2) to (bx2, by2) as a slab: cut across
    /// the major axis, at the pixels whose centres lie within the segment.
    /// The ends cut straight, not square to the line.
    pub fn line(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32, pair: u8) -> Self {
        let cut = if (by2 - ay2).abs() > (bx2 - ax2).abs() {
            let (a, b) = centres(ay2.min(by2), ay2.max(by2));
            Cut::Y(a, b)
        } else {
            let (a, b) = centres(ax2.min(bx2), ax2.max(bx2));
            Cut::X(a, b)
        };
        Slab::new(ax2, ay2, bx2, by2, w, pair, cut)
    }

    /// The level at pixel (x, y), per pixel: the reference.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        let inside = match self.cut {
            Cut::X(a, b) => (a..b).contains(&x),
            Cut::Y(a, b) => (a..b).contains(&y),
        };
        if self.empty || !inside {
            return 0;
        }
        let c = self.gx * x + self.gy * y + self.c;
        level(c.min(self.k - c), self.m2)
    }

    /// Row by row into `buf`, rows of `stride` bytes, `height` rows;
    /// clipped. In row strips as in a frame.
    pub fn rows(&self, buf: &mut [u8], stride: usize, height: i32) {
        let width = stride as i32;
        let ya = self.y0.max(0);
        let yb = self.y1.min(height - 1);
        let (xa, xb) = match self.cut {
            Cut::X(a, b) => (a.max(0), (b - 1).min(width - 1)),
            Cut::Y(..) => (0, width - 1),
        };
        if self.empty || ya > yb || xa > xb {
            return;
        }
        let (m2, k) = (self.m2, self.k);
        let th = [-m2, 0, m2];
        let p = self.pair << 4;
        let mut draw = |y: i32, lo: [i32; 3], hi: [i32; 3]| {
            if lo[0] > hi[0] {
                return;
            }
            let o = y as usize * stride;
            let row = &mut buf[o..o + stride];
            runs(&lo, &hi, p, |a, b, v, full| {
                if full {
                    fill(row, a, b, v);
                } else {
                    for q in &mut row[a as usize..=b as usize] {
                        if v & 15 > *q & 15 {
                            *q = v;
                        }
                    }
                }
            });
        };
        if self.gx == 0 {
            // the sides horizontal: a row all of one level
            for y in ya..=yb {
                let c = self.gy * y + self.c;
                let c = c.min(k - c);
                let lo = th.map(|t| if c >= t { xa } else { width });
                draw(y, lo, [xb; 3]);
            }
            return;
        }
        // the lower side, the one rising with x: d = its gx > 0
        let (d, gy, c) = if self.gx > 0 { (self.gx, self.gy, self.c) } else { (-self.gx, -self.gy, k - self.c) };
        // N = -(gy·y + c): the side ≥ t from x = ceil((t + N) / d); the
        // other side, k minus it, ≥ t up to x = floor((k − t + N) / d)
        let lo_k = th.map(|t| split(t, d));
        let hi_k = th.map(|t| split(k - t, d));
        let step = split(-gy, d);
        let n = -(gy * ya + c);
        let mut b = (n.div_euclid(d) + (n.rem_euclid(d) != 0) as i32, 0);
        b.1 = b.0 * d - n;
        for y in ya..=yb {
            let mut lo = [0i32; 3];
            let mut hi = [0i32; 3];
            for j in 0..3 {
                lo[j] = add(b, lo_k[j], d).0.max(xa);
                let (q, r) = add(b, hi_k[j], d);
                hi[j] = (q - (r != 0) as i32).min(xb);
            }
            draw(y, lo, hi);
            b = add(b, step, d);
        }
    }
}
