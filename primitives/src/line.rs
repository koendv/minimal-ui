//! The thick anti-aliased line, at 3 levels: the rectangle around the
//! segment, `w` pixels wide across the line, the ends flat. Four half
//! planes, each an integer `gx·x + gy·y + c` (three times the value, in
//! doubled coordinates: pixel centres `2x + 1`): the two sides,
//! `w·L ± cross(u, p)`, and the two ends, `dot(u, p)` and `L² - dot(u, p)`,
//! with `u` the segment and `L` its length, one integer square root at
//! setup. A pixel's level is that of its smallest edge value, by the
//! distance along the axis as the dial's ends: `[c ≥ -m2] + [c ≥ 0] + [c ≥
//! m2]`, `m2` twice the larger component of `u`, the same for all four.
//!
//! Two ways to visit the pixels, the same levels:
//! - [`Line::rows`]: row by row; per edge and per threshold a bound,
//!   moved from row to row by an exact incremental division (three
//!   divisions per pair of opposite edges at setup); each row runs of one
//!   level, the full part a fill. [`Line::cols`] the same by columns, for
//!   a frame; [`Line::draw`] by columns where the line is steep: fewer
//!   scan lines.
//! - [`Line::murphy`]: a reference, not for production code: slower than
//!   `rows` in every case measured. Murphy's walk (IBM TDB 20(12), 1978): a Bresenham
//!   base line, extended by a pixel at each end, and at each base pixel a
//!   Bresenham line across it, the two in phase, one more across line at a
//!   diagonal step of both; each across line as far as the side edges'
//!   anti-aliased band. Every pixel by itself.
//!
//! No multiply or division per pixel in either; [`Line::direct`] the
//! reference, per pixel.
use crate::math::isqrt;
use crate::pixel::{fill, put};

/// Three times an edge's value at pixel (x, y): `gx·x + gy·y + c`.
#[derive(Clone, Copy)]
struct Edge {
    gx: i32,
    gy: i32,
    c: i32,
}

pub struct Line {
    e: [Edge; 4],
    m2: i32,
    /// w·L, L the length doubled
    wl: i32,
    /// the end points, doubled
    a: (i32, i32),
    b: (i32, i32),
    /// the rows and the columns that may be lit
    y0: i32,
    y1: i32,
    x0: i32,
    x1: i32,
    pair: u8,
}

#[inline(always)]
fn level(c: i32, m2: i32) -> u8 {
    (c >= -m2) as u8 + (c >= 0) as u8 + (c >= m2) as u8
}

/// N = q·d − r, 0 ≤ r < d, plus k = kq·d + kr, 0 ≤ kr < d: without a
/// branch.
#[inline(always)]
pub(crate) fn add((q, r): (i32, i32), (kq, kr): (i32, i32), d: i32) -> (i32, i32) {
    let r = r - kr;
    // all ones where r went below 0
    let m = r >> 31;
    (q + kq - m, r + (d & m))
}

/// k as kq·d + kr, 0 ≤ kr < d, d > 0: one division (`/` and `%` one
/// call where there is no divide instruction).
pub(crate) fn split(k: i32, d: i32) -> (i32, i32) {
    let (q, r) = (k / d, k % d);
    if r < 0 { (q - 1, r + d) } else { (q, r) }
}

/// a + b, both as kq·d + kr: without a division.
fn sum((aq, ar): (i32, i32), (bq, br): (i32, i32), d: i32) -> (i32, i32) {
    let r = ar + br;
    if r >= d { (aq + bq + 1, r - d) } else { (aq + bq, r) }
}

/// −a, as kq·d + kr: without a division.
fn neg((q, r): (i32, i32), d: i32) -> (i32, i32) {
    if r == 0 { (-q, 0) } else { (-q - 1, d - r) }
}

/// Two opposite edges, their gradients opposite, so their sum `k` the same
/// at every pixel: the sides, or the ends. Along a scan line one edge
/// rises, the lower bound, and the other falls, the upper; per scan line
/// one bound stepped, the six bounds of the three thresholds by adding
/// constants. Flat: no gradient along the scan line, a scan line all in or
/// all out.
#[derive(Clone, Copy)]
enum Pair {
    Flat {
        /// the first edge's value on the scan line, its step, the sum
        rc: i32,
        gs: i32,
        k: i32,
    },
    Slope {
        /// the rising edge's gradient along the scan line
        d: i32,
        /// N = −(the rising edge's value at t = 0) as q·d − r: q = ceil(N / d)
        b: (i32, i32),
        /// N's step per scan line
        step: (i32, i32),
        /// the thresholds t: the rising edge ≥ t from ceil((N + t) / d); the
        /// falling one, k minus the rising, ≥ t up to floor((N + k − t) / d)
        lo: [(i32, i32); 3],
        hi: [(i32, i32); 3],
    },
}

impl Pair {
    /// Edges e and o, opposite, on scan line s0; `ga` an edge's gradient
    /// along the scan line, `gs` across.
    fn new(e: Edge, o: Edge, s0: i32, m2: i32, ga: impl Fn(&Edge) -> i32, gs: impl Fn(&Edge) -> i32) -> Self {
        let k = e.c + o.c;
        if ga(&e) == 0 {
            return Pair::Flat { rc: gs(&e) * s0 + e.c, gs: gs(&e), k };
        }
        let l = if ga(&e) > 0 { e } else { o };
        let d = ga(&l);
        // four divisions: the start, the step, m2 and k; the thresholds'
        // constants from them
        let n = -(gs(&l) * s0 + l.c);
        let (q, r) = split(n, d);
        let q = q + (r != 0) as i32;
        let (m, kk) = (split(m2, d), split(k, d));
        Pair::Slope {
            d,
            b: (q, q * d - n),
            step: split(-gs(&l), d),
            lo: [neg(m, d), (0, 0), m],
            hi: [sum(kk, m, d), kk, sum(kk, neg(m, d), d)],
        }
    }

    /// The intervals of the three thresholds on this scan line, `lo` and
    /// `hi` narrowed to them; then the next scan line.
    #[inline(always)]
    fn bound(&mut self, m2: i32, tmax: i32, narrow: bool, lo: &mut [i32; 3], hi: &mut [i32; 3]) {
        match self {
            Pair::Flat { rc, gs, k } => {
                if narrow {
                    let c = (*rc).min(*k - *rc);
                    for (j, t) in [-m2, 0, m2].into_iter().enumerate() {
                        if c < t {
                            lo[j] = tmax;
                        }
                    }
                }
                *rc += *gs;
            }
            Pair::Slope { d, b, step, lo: lk, hi: hk } => {
                if narrow {
                    for j in 0..3 {
                        lo[j] = lo[j].max(add(*b, lk[j], *d).0);
                        let (q, r) = add(*b, hk[j], *d);
                        hi[j] = hi[j].min(q - (r != 0) as i32);
                    }
                }
                *b = add(*b, *step, *d);
            }
        }
    }
}

/// Pixels a..=b of `row` raised to `v`'s level where lower: a run of the
/// edge, levels 1 and 2. Clipped by the caller.
#[inline(always)]
pub(crate) fn raise(row: &mut [u8], a: i32, b: i32, v: u8) {
    if a > b {
        return;
    }
    for p in &mut row[a as usize..=b as usize] {
        if v & 15 > *p & 15 {
            *p = v;
        }
    }
}

/// The runs of a scan line, from the outside in: levels 1 and 2 raised,
/// the full part (level 3 of `p`) set; `run(a, b, v, full)` called for each
/// run not empty. The intervals `lo[j]..=hi[j]` of the thresholds nested;
/// an empty inner one: the outer one all of the level below.
#[inline(always)]
pub(crate) fn runs(lo: &[i32; 3], hi: &[i32; 3], p: u8, mut run: impl FnMut(i32, i32, u8, bool)) {
    let mut go = |a: i32, b: i32, v: u8, full: bool| {
        if a <= b {
            run(a, b, v, full);
        }
    };
    let (mut a, mut b) = (lo[0], hi[0]);
    for j in 1..3 {
        let level = p | j as u8;
        if lo[j] > hi[j] {
            go(a, b, level, false);
            return;
        }
        go(a, lo[j] - 1, level, false);
        go(hi[j] + 1, b, level, false);
        (a, b) = (lo[j], hi[j]);
    }
    go(a, b, p | 3, true);
}

/// The pixels (x, a..=b) of a column: from `col`, the slice from (x, a)
/// on, every `stride`-th byte, `b - a + 1` of them; raised to `v`'s level
/// where lower, or (`full`) set. Clipped by the caller.
#[inline(always)]
fn column(col: &mut [u8], stride: usize, n: usize, v: u8, full: bool) {
    let mut j = 0;
    for _ in 0..n {
        let p = &mut col[j];
        if full || v & 15 > *p & 15 {
            *p = v;
        }
        j += stride;
    }
}

impl Line {
    /// From (ax2, ay2) to (bx2, by2), doubled coordinates (a pixel's centre
    /// `2x + 1`), `w` pixels wide; `pair` the colour pair. The segment
    /// shorter than 1448 pixels.
    pub fn new(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32, pair: u8) -> Self {
        let (ux, uy) = (bx2 - ax2, by2 - ay2);
        let l2 = ux * ux + uy * uy;
        // w·L, L to 1/16
        let wl = (w * isqrt((l2 as u32) << 8) as i32 + 8) >> 4;
        // the cross product and the dot product at pixel (0, 0), and their
        // steps per pixel
        let s = ux * (1 - ay2) - uy * (1 - ax2);
        let t = ux * (1 - ax2) + uy * (1 - ay2);
        let e = [
            Edge { gx: -6 * uy, gy: 6 * ux, c: 3 * (wl + s) },
            Edge { gx: 6 * uy, gy: -6 * ux, c: 3 * (wl - s) },
            Edge { gx: 6 * ux, gy: 6 * uy, c: 3 * t },
            Edge { gx: -6 * ux, gy: -6 * uy, c: 3 * (l2 - t) },
        ];
        let m = w + 4;
        let pix = |v: i32| v.div_euclid(2);
        Line {
            e,
            m2: 2 * ux.abs().max(uy.abs()),
            wl,
            a: (ax2, ay2),
            b: (bx2, by2),
            y0: pix(ay2.min(by2) - m),
            y1: pix(ay2.max(by2) + m),
            x0: pix(ax2.min(bx2) - m),
            x1: pix(ax2.max(bx2) + m),
            pair,
        }
    }

    fn empty(&self) -> bool {
        self.a == self.b
    }

    /// The level at pixel (x, y), per pixel: the reference.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        if self.empty() {
            return 0;
        }
        let c = self.e.iter().map(|e| e.gx * x + e.gy * y + e.c).min().unwrap();
        level(c, self.m2)
    }

    /// Row by row into `buf`, rows of `stride` bytes, `height` rows;
    /// clipped. In row strips as in a frame.
    ///
    /// In a row each edge is linear in x, so the pixels where the smallest
    /// edge value reaches a threshold are one interval, and the intervals of
    /// the three thresholds are nested: a row is runs of the levels 1, 2,
    /// 3, 2, 1, never a pixel by itself. Per edge and threshold the bound of
    /// its interval, moved from row to row by an exact incremental division.
    /// An edge with `gx` > 0 bounds from the left, < 0 from the right, = 0
    /// the whole row: the roles fixed at setup, the sides a pair of opposite
    /// signs, the ends another.
    pub fn rows(&self, buf: &mut [u8], stride: usize, height: i32) {
        self.scan::<false, false>(buf, stride, height);
    }

    /// Column by column, as [`Self::rows`] with x and y swapped: the runs
    /// down a column, every `stride`-th byte. The whole frame, or a region
    /// drawn in columns, not a row strip. The same pixels as `rows`.
    pub fn cols(&self, buf: &mut [u8], stride: usize, height: i32) {
        self.scan::<true, false>(buf, stride, height);
    }

    /// Into a frame: by columns where the line is steep, |dy| > |dx|, else
    /// by rows; the fewer scan lines. The same pixels as `rows`.
    pub fn draw(&self, buf: &mut [u8], stride: usize, height: i32) {
        let (ux, uy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        if uy.abs() > ux.abs() {
            self.cols(buf, stride, height);
        } else {
            self.rows(buf, stride, height);
        }
    }

    /// [`Self::draw`]'s setup alone, no scan line drawn: the benches'
    /// split of a line's time.
    #[doc(hidden)]
    pub fn draw_setup(&self, buf: &mut [u8], stride: usize, height: i32) {
        let (ux, uy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        if uy.abs() > ux.abs() {
            self.scan::<true, true>(buf, stride, height);
        } else {
            self.scan::<false, true>(buf, stride, height);
        }
    }

    /// The scan lines: rows, or (`C`) columns; `S` the setup alone. `s` the scan line, `t` the
    /// place along it; an edge's gradient along it `ga`, across `gs`.
    ///
    /// The sides and the ends each a [`Pair`]. Between the two ends' scan
    /// lines only the sides bound a scan line, as in a slab: the ends'
    /// bounds stepped, not used. The ends' scan lines: those a corner of
    /// the line, the edge's band of levels included, may reach.
    #[inline(always)]
    fn scan<const C: bool, const S: bool>(&self, buf: &mut [u8], stride: usize, height: i32) {
        let width = stride as i32;
        let (s0, s1, smax, tmax) = if C { (self.x0, self.x1, width, height) } else { (self.y0, self.y1, height, width) };
        let sa = s0.max(0);
        let sb = s1.min(smax - 1);
        if self.empty() || sa > sb {
            return;
        }
        let ga = |e: &Edge| if C { e.gy } else { e.gx };
        let gs = |e: &Edge| if C { e.gx } else { e.gy };
        let m2 = self.m2;
        let mut sides = Pair::new(self.e[0], self.e[1], sa, m2, ga, gs);
        let mut ends = Pair::new(self.e[2], self.e[3], sa, m2, ga, gs);
        // the ends' scan lines: the corners at a scan coordinate of the end
        // ± w·|u along the scan line| / L, doubled, w·L·|u_t| / L²; and 2
        // pixels for the bands of levels and the rounding
        let ((pa, pb), (u_s, u_t)) = if C {
            ((self.a.0, self.b.0), (self.b.0 - self.a.0, self.b.1 - self.a.1))
        } else {
            ((self.a.1, self.b.1), (self.b.1 - self.a.1, self.b.0 - self.a.0))
        };
        // in u32: w·L·|u_t| below 2³² for the segments of `new`, widths to
        // about 500
        let l2 = (u_s * u_s + u_t * u_t) as u32;
        let h = (self.wl as u32 * u_t.unsigned_abs() / l2) as i32 + 1;
        let pix = |v: i32| v.div_euclid(2);
        let (top, bottom) = (pa.min(pb), pa.max(pb));
        // the middle: past the first end's scan lines, before the second's
        let (mid0, mid1) = (pix(top + h) + 3, pix(bottom - h) - 3);
        if S {
            core::hint::black_box((&sides, &ends, mid0, mid1));
            return;
        }
        let p = self.pair << 4;
        for sl in sa..=sb {
            let (mut lo, mut hi) = ([0i32; 3], [tmax - 1; 3]);
            sides.bound(m2, tmax, true, &mut lo, &mut hi);
            ends.bound(m2, tmax, sl < mid0 || sl > mid1, &mut lo, &mut hi);
            if lo[0] > hi[0] {
                continue;
            }
            if C {
                runs(&lo, &hi, p, |a, b, v, full| {
                    let o = a as usize * stride + sl as usize;
                    let n = (b - a + 1) as usize;
                    column(&mut buf[o..o + (n - 1) * stride + 1], stride, n, v, full);
                });
            } else {
                // the row's slice once, not a run
                let o = sl as usize * stride;
                let row = &mut buf[o..o + stride];
                runs(&lo, &hi, p, |a, b, v, full| {
                    if full {
                        fill(row, a, b, v);
                    } else {
                        raise(row, a, b, v);
                    }
                });
            }
        }
    }

    /// Murphy's walk into `buf`, rows of `stride` bytes, `height` rows;
    /// clipped per pixel.
    pub fn murphy(&self, buf: &mut [u8], stride: usize, height: i32) {
        if self.empty() {
            return;
        }
        let pix = |v: i32| v.div_euclid(2);
        let (mut ax, mut ay, mut bx, mut by) = (pix(self.a.0), pix(self.a.1), pix(self.b.0), pix(self.b.1));
        let (ux, uy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        // the base line one pixel longer at each end, along the major axis
        if ux.abs() >= uy.abs() {
            ax -= ux.signum();
            bx += ux.signum();
        } else {
            ay -= uy.signum();
            by += uy.signum();
        }
        // the steps by the segment's own slope, not by the rounded pixels
        let w = Walk { l: self, buf, stride, height };
        let (sx, sy) = (if ux < 0 { -1 } else { 1 }, if uy < 0 { -1 } else { 1 });
        if ux.abs() >= uy.abs() {
            w.run::<false>(ax, ay, (bx - ax).abs(), ux.abs(), uy.abs(), sx, sy);
        } else {
            w.run::<true>(ay, ax, (by - ay).abs(), uy.abs(), ux.abs(), sy, sx);
        }
    }
}

/// Murphy's walk in (major, minor) coordinates: S, the major axis y.
struct Walk<'a> {
    l: &'a Line,
    buf: &'a mut [u8],
    stride: usize,
    height: i32,
}

impl Walk<'_> {
    #[inline(always)]
    fn xy<const S: bool>(a: i32, b: i32) -> (i32, i32) {
        if S { (b, a) } else { (a, b) }
    }

    /// The edges' gradients along a and along b.
    #[inline(always)]
    fn grads<const S: bool>(&self) -> ([i32; 4], [i32; 4]) {
        let e = &self.l.e;
        let g = |f: fn(&Edge) -> i32| [f(&e[0]), f(&e[1]), f(&e[2]), f(&e[3])];
        if S { (g(|e| e.gy), g(|e| e.gx)) } else { (g(|e| e.gx), g(|e| e.gy)) }
    }

    /// The base line from (a, b), `n` + 1 pixels; `da` ≥ `db` ≥ 0 its
    /// slope, `sa`, `sb` its steps.
    #[allow(clippy::too_many_arguments)]
    fn run<const S: bool>(mut self, mut a: i32, mut b: i32, n: i32, da: i32, db: i32, sa: i32, sb: i32) {
        let threshold = da - 2 * db;
        let (e_diag, e_square) = (-2 * da, 2 * db);
        let (mut p_error, mut error) = (0, 0);
        // across: the base direction turned by 90°, the way of Murphy's
        // table (pxstep, pystep): against the major step, with the minor
        // step; the phase of the two sides depends on it
        let (pa, pb) = (-sa, sb);
        for _ in 0..=n {
            self.across::<S>(a, b, pa, pb, p_error, da, db);
            if error >= threshold {
                b += sb;
                error += e_diag;
                if p_error >= threshold {
                    self.across::<S>(a, b, pa, pb, p_error + e_diag + e_square, da, db);
                    p_error += e_diag;
                }
                p_error += e_square;
            }
            error += e_square;
            a += sa;
        }
    }

    /// One line across, both sides of the base pixel (a, b): b steps by
    /// `pb` every pixel, a by `pa` at the error's threshold; until the
    /// side edges' band ends.
    #[allow(clippy::too_many_arguments)]
    fn across<const S: bool>(&mut self, a: i32, b: i32, pa: i32, pb: i32, einit: i32, da: i32, db: i32) {
        let l = self.l;
        let threshold = da - 2 * db;
        let (e_diag, e_square) = (-2 * da, 2 * db);
        let (ga, gb) = self.grads::<S>();
        // the edges' steps for a step across: along a, along b
        let (sa, sb) = (ga.map(|g| g * pa), gb.map(|g| g * pb));
        // the side edge that falls on the first side (the other falls on
        // the second): each side stops on its own edge only, as a base pixel
        // may lie outside the other
        let k = if sb[0] * da + sa[0] * db < 0 { 0 } else { 1 };
        let (x, y) = Self::xy::<S>(a, b);
        let c0 = [0, 1, 2, 3].map(|i| l.e[i].gx * x + l.e[i].gy * y + l.e[i].c);
        let p = l.pair << 4;
        // the first side, the base pixel included
        let (mut a1, mut b1, mut c, mut err) = (a, b, c0, einit);
        loop {
            if c[k] < -l.m2 {
                break;
            }
            self.put::<S>(a1, b1, p | level(c[0].min(c[1]).min(c[2].min(c[3])), l.m2));
            if err >= threshold {
                a1 += pa;
                for i in 0..4 {
                    c[i] += sa[i];
                }
                err += e_diag;
            }
            err += e_square;
            b1 += pb;
            for i in 0..4 {
                c[i] += sb[i];
            }
        }
        // the other side, from the base pixel's neighbour
        let (mut a1, mut b1, mut c, mut err) = (a, b, c0, -einit);
        loop {
            if err > threshold {
                a1 -= pa;
                for i in 0..4 {
                    c[i] -= sa[i];
                }
                err += e_diag;
            }
            err += e_square;
            b1 -= pb;
            for i in 0..4 {
                c[i] -= sb[i];
            }
            if c[1 - k] < -l.m2 {
                break;
            }
            self.put::<S>(a1, b1, p | level(c[0].min(c[1]).min(c[2].min(c[3])), l.m2));
        }
    }

    #[inline(always)]
    fn put<const S: bool>(&mut self, a: i32, b: i32, v: u8) {
        if v & 15 == 0 {
            return;
        }
        let (x, y) = Self::xy::<S>(a, b);
        if (x as u32) < self.stride as u32 && (y as u32) < self.height as u32 {
            let o = y as usize * self.stride;
            put(&mut self.buf[o..o + self.stride], x, v);
        }
    }
}
