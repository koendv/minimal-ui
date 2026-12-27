//! The thick anti-aliased line, at 3 levels, in an ink, into a [`Frame`]
//! at 2, 4 or 8 bpp, a whole screen or a strip: the rectangle around the
//! segment, `w` pixels wide across the line, the ends square. Four half
//! planes, each an integer `gx·x + gy·y + c` (three times the value, in
//! doubled coordinates: pixel centres `2x + 1`): the two sides,
//! `w·L ± cross(u, p)`, and the two ends, `dot(u, p)` and `L² - dot(u, p)`,
//! with `u` the segment and `L` its length, one integer square root at
//! setup. A pixel's level that of its smallest edge value, by the distance
//! along the axis: `[c ≥ -m2] + [c ≥ 0] + [c ≥ m2]`, `m2` twice the larger
//! component of `u`, the same for all four.
//!
//! [`Line::rows`] row by row: per edge and per threshold a bound, moved
//! from row to row by an exact incremental division; each row runs of one
//! level, `1 2 3…3 2 1`, the full part a fill. [`Line::cols`] the same by
//! columns; [`Line::draw`] by columns where the line is steep: fewer scan
//! lines. No multiply or division per pixel or per scan line;
//! [`Line::direct`] the reference, per pixel.
use crate::ink::{Frame, Ink, runs};
use crate::math::isqrt;

/// Three times an edge's value at pixel (x, y): `gx·x + gy·y + c`.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub(crate) gx: i32,
    pub(crate) gy: i32,
    pub(crate) c: i32,
}

/// A thick line: [`Line::new`].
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
}

#[inline(always)]
pub(crate) fn level(c: i32, m2: i32) -> u8 {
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
pub(crate) enum Pair {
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
    pub(crate) fn new(e: Edge, o: Edge, s0: i32, m2: i32, ga: impl Fn(&Edge) -> i32, gs: impl Fn(&Edge) -> i32) -> Self {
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
    /// `hi` narrowed to them, `end` past the last place; then the next scan
    /// line.
    #[inline(always)]
    pub(crate) fn bound(&mut self, m2: i32, end: i32, narrow: bool, lo: &mut [i32; 3], hi: &mut [i32; 3]) {
        match self {
            Pair::Flat { rc, gs, k } => {
                if narrow {
                    let c = (*rc).min(*k - *rc);
                    for (j, t) in [-m2, 0, m2].into_iter().enumerate() {
                        if c < t {
                            lo[j] = end;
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

/// The runs of a column `x`, as [`runs`] of a row: levels 1 and 2 raised,
/// level 3 filled; the intervals nested, inside the frame, the outer one
/// not empty.
#[inline(always)]
pub(crate) fn col_runs<const BPP: u32, const W: usize, const H: usize>(
    f: &mut Frame<'_, BPP, W, H>,
    x: i32,
    lo: &[i32; 3],
    hi: &[i32; 3],
    ink: &Ink,
) {
    let mut go = |a: i32, b: i32, level: u8| {
        if a <= b {
            if level == 3 {
                f.vfill(x, a, b, ink);
            } else {
                f.vraise(x, a, b, level, ink);
            }
        }
    };
    let (mut a, mut b) = (lo[0], hi[0]);
    for j in 1..3 {
        if lo[j] > hi[j] {
            go(a, b, j as u8);
            return;
        }
        go(a, lo[j] - 1, j as u8);
        go(hi[j] + 1, b, j as u8);
        (a, b) = (lo[j], hi[j]);
    }
    go(a, b, 3);
}

impl Line {
    /// From (ax2, ay2) to (bx2, by2), doubled coordinates (a pixel's centre
    /// `2x + 1`), `w` pixels wide. The segment shorter than 1448 pixels.
    pub fn new(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32) -> Self {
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

    /// Into `f`, in `ink`, row by row: the rows of the line the frame
    /// holds, clipped.
    ///
    /// In a row each edge is linear in x, so the pixels where the smallest
    /// edge value reaches a threshold are one interval, and the intervals of
    /// the three thresholds are nested: a row is runs of the levels 1, 2,
    /// 3, 2, 1, never a pixel by itself. Per edge and threshold the bound of
    /// its interval, moved from row to row by an exact incremental division.
    pub fn rows<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        self.scan::<false, BPP, W, H>(f, ink);
    }

    /// Into `f`, in `ink`, column by column, as [`Self::rows`] with x and y
    /// swapped; in a strip its rows alone. The same pixels as `rows`.
    pub fn cols<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        self.scan::<true, BPP, W, H>(f, ink);
    }

    /// Into `f`, in `ink`: by columns where the line is steep, |dy| > |dx|,
    /// and the frame holds all its rows; else by rows: the fewer scan lines
    /// in the frame. A strip that cuts a steep line by rows: by columns each
    /// strip would walk all the line's columns for its few rows. The same
    /// pixels as `rows`.
    pub fn draw<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let (ux, uy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let (r0, r1) = (f.y0(), f.y0().saturating_add(H as i32 - 1));
        if uy.abs() > ux.abs() && self.y0 >= r0 && self.y1 <= r1 {
            self.cols(f, ink);
        } else {
            self.rows(f, ink);
        }
    }

    /// The scan lines: rows, or (`C`) columns. `s` the scan line, `t` the
    /// place along it; an edge's gradient along it `ga`, across `gs`.
    ///
    /// The sides and the ends each a [`Pair`]. Between the two ends' scan
    /// lines only the sides bound a scan line: the ends' bounds stepped,
    /// not used. The ends' scan lines: those a corner of the line, the
    /// edge's band of levels included, may reach.
    #[inline(always)]
    fn scan<const C: bool, const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        // the frame's rows on the screen, its columns
        let (r0, r1) = (f.y0(), f.y0().saturating_add(H as i32 - 1));
        let (s0, s1, smin, smax, tmin, tmax) =
            if C { (self.x0, self.x1, 0, W as i32 - 1, r0, r1) } else { (self.y0, self.y1, r0, r1, 0, W as i32 - 1) };
        let sa = s0.max(smin);
        let sb = s1.min(smax);
        // the line's places along the scan lines: none in the frame, no
        // scan line visited (a column scan in a strip the line misses)
        let (t0, t1) = if C { (self.y0, self.y1) } else { (self.x0, self.x1) };
        if self.empty() || sa > sb || t0 > tmax || t1 < tmin {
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
        for sl in sa..=sb {
            let (mut lo, mut hi) = ([tmin; 3], [tmax; 3]);
            sides.bound(m2, tmax + 1, true, &mut lo, &mut hi);
            ends.bound(m2, tmax + 1, sl < mid0 || sl > mid1, &mut lo, &mut hi);
            if lo[0] > hi[0] {
                continue;
            }
            if C {
                col_runs(f, sl, &lo, &hi, ink);
            } else if let Some(row) = f.row(sl) {
                runs::<BPP>(row, &lo, &hi, ink);
            }
        }
    }
}
