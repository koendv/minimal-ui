//! The ring as two Wu circles, at 3 levels: the outer circle on the ring's
//! outer edge, the inner on its inner edge, the same edges as [`Ring`]
//! (`r ± w/2`).
//!
//! From the centre row (angle 0) up, a row at a time: each circle advanced
//! until it is one pixel up; the outer circle gives only the outer partial
//! pixels, the inner only the inner ones, the run between full. Above the
//! inner circle's top the inner circle stays at the centre column and the
//! row is one run to the outer circle. Each row written twice, above and
//! below the centre (a frame buffer); the left half mirrored.
//!
//! The coverage along the axis, as Wu's circle: with doubled coordinates
//! (pixel centres `2x + 1`, the radius doubled `Q`), `F = Q² - DX² - V²` and
//! `M = max(DX, V)`, the disc covers `1/2 + F / 4M` of the pixel: across
//! the curve horizontally near angle 0, vertically near the top. Level
//! `k` (of 3) where `3F >= (2k - 4) 2M`: three compares, `F` by additions.
//! Going up, every boundary moves inward only. No multiply per row or per
//! pixel; the setup multiplies.
//!
//! [`Ring`]: crate::ring::Ring
use crate::pixel::{fill, put};

/// One pixel and its mirror, into the row above and the row below.
#[inline(always)]
fn emit(rows: &mut [Option<&mut [u8]>; 2], cx2: i32, x: i32, val: u8) {
    let m = cx2 - 1 - x;
    for r in rows.iter_mut().flatten() {
        put(r, x, val);
        if m != x {
            put(r, m, val);
        }
    }
}

/// The level of a disc's coverage, 0 to 3, by three compares.
#[inline(always)]
fn level(f: i32, m: i32) -> i32 {
    let f3 = f + 2 * f;
    let m4 = m << 2;
    (f3 >= -m4) as i32 + (f >= 0) as i32 + (f3 >= m4) as i32
}

/// A boundary: the last column `x` (right of the centre) where a disc's
/// level is at least 3 (`T = 4`) or at least 1 (`T = -4`); its `DX` and
/// `F` there. `x = xs - 1`: none in the row.
#[derive(Clone, Copy, Debug)]
struct Bound {
    x: i32,
    dx: i32,
    f: i32,
}

impl Bound {
    /// Inward until the condition holds; going up the boundary only moves
    /// inward.
    #[inline(always)]
    fn shrink<const T: i32>(&mut self, xs: i32, v: i32) {
        while self.x >= xs {
            let m = if self.dx > v { self.dx } else { v };
            let f3 = self.f + 2 * self.f;
            if (T > 0 && f3 >= m << 2) || (T < 0 && f3 >= -(m << 2)) {
                break;
            }
            self.f += 4 * self.dx - 4; // (DX - 2)²: F grows
            self.dx -= 2;
            self.x -= 1;
        }
    }

    /// One row up: `V` to `V + 2`.
    #[inline(always)]
    fn up<const T: i32>(&mut self, xs: i32, v: i32) {
        if self.x >= xs {
            self.f -= 4 * v + 4;
            self.shrink::<T>(xs, v + 2);
        }
    }
}

/// A ring drawn as two Wu circles into a frame buffer.
#[derive(Clone, Debug)]
pub struct WuRing {
    cx2: i32,
    cy2: i32,
    q_out: i32,
    q_in: i32,
    pair: u8,
}

impl WuRing {
    /// As [`Ring::new`](crate::ring::Ring::new): the centre doubled, the radius
    /// `r` and the thickness `w`; `w >= 2r` a disc.
    pub fn new(cx2: i32, cy2: i32, r: i32, w: i32, pair: u8) -> Self {
        WuRing { cx2, cy2, q_out: 2 * r + w, q_in: 2 * r - w, pair }
    }

    /// The ring from `r_out - w` to `r_out`: `r_out` the outer radius.
    pub fn with_outer(cx2: i32, cy2: i32, r_out: i32, w: i32, pair: u8) -> Self {
        WuRing { cx2, cy2, q_out: 2 * r_out, q_in: 2 * (r_out - w), pair }
    }

    /// The level at pixel (x, y), per pixel: the reference of the rows.
    pub fn direct(&self, x: i32, y: i32) -> i32 {
        if self.q_out <= 0 {
            return 0;
        }
        let dx = (2 * x + 1 - self.cx2).abs();
        let v = (2 * y + 1 - self.cy2).abs();
        let m = if dx > v { dx } else { v };
        let f = self.q_out * self.q_out - dx * dx - v * v;
        let lo = level(f, m);
        let li = if self.q_in > 0 { level(f - (self.q_out * self.q_out - self.q_in * self.q_in), m) } else { 0 };
        if lo > li { lo - li } else { 0 }
    }

    /// The bound of a disc of doubled radius `q` at row `v`, from outside.
    fn start<const T: i32>(&self, q: i32, xs: i32, v: i32) -> Bound {
        if q <= 0 {
            return Bound { x: xs - 1, dx: 0, f: 0 };
        }
        let x = xs + q / 2 + 2;
        let dx = 2 * x + 1 - self.cx2;
        let mut b = Bound { x, dx, f: q * q - dx * dx - v * v };
        b.shrink::<T>(xs, v);
        b
    }

    /// The ring into `buf`, rows of `stride` bytes, `height` rows; columns
    /// and rows outside clipped. `upper`, `lower`: the halves written (both:
    /// each row computed once, written twice).
    pub fn draw(&self, buf: &mut [u8], stride: usize, height: i32, upper: bool, lower: bool) {
        if self.q_out <= 0 {
            return;
        }
        let xs = self.cx2 >> 1;
        let mut v = if self.cy2 & 1 != 0 { 0 } else { 1 };
        let k = self.q_out * self.q_out - self.q_in * self.q_in; // F_in = F_out - k
        let hi = self.pair << 4;
        let mut o3 = self.start::<4>(self.q_out, xs, v);
        let mut o0 = self.start::<-4>(self.q_out, xs, v);
        let mut i3 = self.start::<4>(self.q_in, xs, v);
        let mut i0 = self.start::<-4>(self.q_in, xs, v);
        while o0.x >= xs {
            // the rows of this V: above and below the centre
            let yu = (self.cy2 - 1 - v) >> 1;
            let yd = (self.cy2 - 1 + v) >> 1;
            let mut rows: [Option<&mut [u8]>; 2] = [None, None];
            let inside = |y: i32| y >= 0 && y < height;
            if yu == yd {
                // the centre row (V = 0): once, with the upper half
                if upper && inside(yu) {
                    let o = yu as usize * stride;
                    rows[0] = Some(&mut buf[o..o + stride]);
                }
            } else {
                let (a, b) = buf.split_at_mut(yd.clamp(0, height) as usize * stride);
                if upper && inside(yu) {
                    let o = yu as usize * stride;
                    rows[0] = Some(&mut a[o..o + stride]);
                }
                if lower && inside(yd) {
                    rows[1] = Some(&mut b[..stride]);
                }
            }
            if i0.x < o3.x {
                // the inner band: the inner circle's level alone (the outer full)
                let lo = if i3.x + 1 > xs { i3.x + 1 } else { xs };
                let (mut x, mut dx, mut f) = (i0.x, i0.dx, i0.f); // F of the inner circle
                while x >= lo {
                    let m = if dx > v { dx } else { v };
                    let l = 3 - level(f, m);
                    if l > 0 {
                        emit(&mut rows, self.cx2, x, hi | l as u8);
                    }
                    f += 4 * dx - 4;
                    dx -= 2;
                    x -= 1;
                }
                // the full run
                let a0 = if i0.x + 1 > xs { i0.x + 1 } else { xs };
                for r in rows.iter_mut().flatten() {
                    fill(r, a0, o3.x, hi | 3);
                    fill(r, self.cx2 - 1 - o3.x, self.cx2 - 1 - a0, hi | 3);
                }
                // the outer band: the outer circle's level alone
                let (mut x, mut dx, mut f) = (o0.x, o0.dx, o0.f);
                while x > o3.x {
                    let m = if dx > v { dx } else { v };
                    let l = level(f, m);
                    if l > 0 {
                        emit(&mut rows, self.cx2, x, hi | l as u8);
                    }
                    f += 4 * dx - 4;
                    dx -= 2;
                    x -= 1;
                }
            } else {
                // no full run: both circles' levels
                let lo = if i3.x + 1 > xs { i3.x + 1 } else { xs };
                let (mut x, mut dx, mut f) = (o0.x, o0.dx, o0.f);
                while x >= lo {
                    let m = if dx > v { dx } else { v };
                    let li = if self.q_in > 0 { level(f - k, m) } else { 0 };
                    let l = level(f, m) - li;
                    if l > 0 {
                        emit(&mut rows, self.cx2, x, hi | l as u8);
                    }
                    f += 4 * dx - 4;
                    dx -= 2;
                    x -= 1;
                }
            }
            // one row up: each circle advanced until one pixel up
            o3.up::<4>(xs, v);
            o0.up::<-4>(xs, v);
            i3.up::<4>(xs, v);
            i0.up::<-4>(xs, v);
            v += 2;
        }
    }
}
