//! The arc: a ring, radius `r` and width `w`, cut at two directions from
//! its centre, at 3 levels, in an ink, into a [`Frame`] at 2, 4 or 8 bpp, a
//! whole screen or a strip. The full ring the arc of a full turn.
//!
//! On the half-pixel grid: four samples a pixel, at the centres of its
//! quarters; from the centre, sample `k` of a sub-row at `k + 1/2` half
//! pixels, the same for a centre on a pixel centre or a corner, only the
//! grouping into pixels shifted. A pixel's level by the count of its
//! samples inside, of 4 to 3 levels by `LEVEL`.
//!
//! As QuickDraw's `DrawArc`: the sub-rows from the top down; per sub-row
//! the two circles walked to their last sample inside, by additions, the
//! circle error `x (x + 1) + m (m + 1) - q² + 1`. Each end a line through
//! the centre, active only in the half it points into, above or below the
//! centre; per sub-row its first sample on or right of the line, stepped
//! by a fixed step and a remainder, exact. Per half the arc there none,
//! all, from the start's line, up to the end's, between the two, or
//! around the half's middle; per sub-row at most 3 pieces, left to right.
//! A sample on the start's line inside, on the end's outside, at every
//! sweep.
//!
//! Per pixel row both sub-rows' pieces walked together: a pixel at a
//! piece's end by the count of its samples, the pixels between of one
//! count in one write.
//!
//! The limits: coordinates and the centre within ±1024 pixels, the
//! directions' components within ±1024. Multiplications and divisions only
//! at the start of an arc and of each end's line; none in the walk.
use crate::ink::{Frame, Ink, fill, put_level, raise};

/// The level of a pixel with `n` of its four samples inside:
/// `round(3n / 4)`.
const LEVEL: [u8; 5] = [0, 1, 2, 2, 3];

/// Beyond any piece: after a sub-row's pieces `(BIG, BIG)`, never ended.
const BIG: i32 = 1 << 24;

/// Beyond any line's crossing of a sub-row: the side of a cut not bounded.
const FAR: i32 = 1 << 30;

/// The arc within a half, above or below the centre: none of it, all of
/// it, from the start's line on, up to the end's line, between the two
/// lines, or around the half's middle, outside the two. As bits: 1 the
/// start's line bounds it, 2 the end's, 4 the union of the two, not the
/// intersection.
const EMPTY: u8 = 8;
const FULL: u8 = 0;
const START: u8 = 1;
const END: u8 = 2;
const BETWEEN: u8 = 3;
const AROUND: u8 = 7;

/// An arc, or a full ring: [`Arc::ring`], [`Arc::new`].
#[derive(Clone, Debug)]
pub struct Arc {
    cx2: i32,
    cy2: i32,
    q_out: i32,
    q_in: i32,
    /// the start and the end direction
    s: (i32, i32),
    e: (i32, i32),
    /// the arc in the half above the centre, [0], and below, [1]
    kind: [u8; 2],
}

/// The angle of `a` before that of `b`, clockwise from +X, y down, in
/// [0°, 360°).
fn before(a: (i32, i32), b: (i32, i32)) -> bool {
    let ha = a.1 < 0 || (a.1 == 0 && a.0 < 0);
    let hb = b.1 < 0 || (b.1 == 0 && b.0 < 0);
    (!ha && hb) || (ha == hb && a.0 * b.1 - a.1 * b.0 > 0)
}

/// `v` in the clockwise arc from `s`, included, to `e`, excluded.
fn inside(s: (i32, i32), e: (i32, i32), v: (i32, i32)) -> bool {
    if before(s, e) { !before(v, s) && before(v, e) } else { !before(v, s) || before(v, e) }
}

impl Arc {
    /// The full ring: the centre doubled (odd: a pixel centre, even: a
    /// corner), radius `r`, width `w`; `w >= 2r` a disc.
    pub fn ring(cx2: i32, cy2: i32, r: i32, w: i32) -> Self {
        Arc { cx2, cy2, q_out: 2 * r + w, q_in: 2 * r - w, s: (0, 0), e: (0, 0), kind: [FULL; 2] }
    }

    /// The ring of [`Arc::ring`] from direction (sx, sy) clockwise to
    /// (ex, ey), y down, any length: the same direction twice, or one of
    /// length 0, nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(cx2: i32, cy2: i32, r: i32, w: i32, sx: i32, sy: i32, ex: i32, ey: i32) -> Self {
        let mut a = Arc { s: (sx, sy), e: (ex, ey), kind: [EMPTY; 2], ..Self::ring(cx2, cy2, r, w) };
        // the end clockwise from the start, by less than a half turn, at
        // cross > 0; the same direction at cross = 0 and dot > 0
        let cross = sx * ey - sy * ex;
        if (sx | sy) == 0 || (ex | ey) == 0 || (cross == 0 && sx * ex + sy * ey > 0) {
            a.q_out = 0;
            return a;
        }
        for h in 0..2 {
            // above the centre the directions with y < 0, below y > 0. Both
            // ends in the half: the arc between them, or around. Neither:
            // both in the other half, the arc through this one where the
            // end comes before the start there; on the X axis, opposite,
            // where the start points to the side the half's sweep begins
            let (s_in, e_in) = if h == 0 { (sy < 0, ey < 0) } else { (sy > 0, ey > 0) };
            a.kind[h] = if s_in && e_in {
                if cross > 0 { BETWEEN } else { AROUND }
            } else if s_in {
                START
            } else if e_in {
                END
            } else if cross < 0 || (cross == 0 && (sx > 0) == (h == 1)) {
                FULL
            } else {
                EMPTY
            };
        }
        a
    }

    /// The level at pixel (x, y), per pixel: the reference. Its four
    /// samples, at the centres of its quarters, inside the outer circle,
    /// not inside the inner and within the cut, counted.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        if self.q_out <= 0 {
            return 0;
        }
        let (qo, qi) = (2 * self.q_out, 2 * self.q_in);
        let mut n = 0;
        for sx in [4 * x + 1 - 2 * self.cx2, 4 * x + 3 - 2 * self.cx2] {
            for sy in [4 * y + 1 - 2 * self.cy2, 4 * y + 3 - 2 * self.cy2] {
                let d = sx * sx + sy * sy;
                let ring = d <= qo * qo && (qi <= 0 || d > qi * qi);
                let cut = self.kind == [FULL; 2] || inside(self.s, self.e, (sx, sy));
                n += (ring && cut) as usize;
            }
        }
        LEVEL[n]
    }

    /// Into `f`, in `ink`: the rows the frame holds, clipped.
    #[allow(clippy::needless_range_loop)]
    pub fn draw<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let (q, k) = (self.q_out, self.kind);
        if q <= 0 || k == [EMPTY; 2] {
            return;
        }
        let qq = [q, self.q_in];
        // the sub-rows m, from the centre: from the first of the arc's
        // halves to the last
        let m_first = if k[0] == EMPTY { 0 } else { -q };
        let m_last = if k[1] == EMPTY { -1 } else { q - 1 };
        // the circles, outer and inner: x the last sample inside right of
        // the centre, e = x (x + 1) + m (m + 1) - q² + 1, inside at e <= 0;
        // at the top x = 0, at the centre x = q - 1, both e = 1 - q
        let (mut cx, mut ce) = ([0; 2], [0; 2]);
        for c in 0..2 {
            cx[c] = if m_first == 0 { qq[c] - 1 } else { 0 };
            ce[c] = 1 - qq[c];
        }
        // the ends' lines, the start [0] and the end [1], active in the
        // half they point into (lh: 0 above, 1 below, 2 none): lx the first
        // sample on or right of the line, at k >= n / d, d = 2 |dy|,
        // n = dx (2m + 1) - dy times the sign of dy; le = lx d - n, 0 on
        // the line; per sub-row n grows by 2 dx, lq d + lr
        let ends = [self.s, self.e];
        let (mut lx, mut le, mut ld, mut lq, mut lr, mut lh) = ([0; 2], [0; 2], [1; 2], [0; 2], [0; 2], [2; 2]);
        for j in 0..2 {
            let (dx, dy) = ends[j];
            if dy == 0 {
                continue;
            }
            let m = if dy < 0 { -q } else { 0 };
            let (mut n, mut step) = (dx * (2 * m + 1) - dy, 2 * dx);
            if dy < 0 {
                (n, step) = (-n, -step);
            }
            let d = 2 * dy.abs();
            // lx = ceil(n / d), lq = floor(step / d)
            let (a, b) = (n / d, n % d);
            (lx[j], le[j], ld[j]) = if b > 0 { (a + 1, d - b, d) } else { (a, -b, d) };
            let (a, b) = (step / d, step % d);
            (lq[j], lr[j], lh[j]) = if b < 0 { (a - 1, b + d, (dy > 0) as usize) } else { (a, b, (dy > 0) as usize) };
        }
        // the pixel rows from the first sub-row's to the last's, and not
        // below the frame
        let (cx2, cy2) = (self.cx2, self.cy2);
        let mut y = (m_first + cy2) >> 1;
        let y_last = ((m_last + cy2) >> 1).min(f.y0() + H as i32 - 1);
        // the pieces of the two sub-rows, in samples of the screen, each
        // sub-row's closed by (BIG, BIG)
        let mut p = [[(BIG, BIG); 4]; 2];
        while y <= y_last {
            for t in 0..2 {
                let m = 2 * y + t as i32 - cy2;
                if m < m_first || m > m_last {
                    p[t][0] = (BIG, BIG);
                    continue;
                }
                let h = (m >= 0) as usize;
                // the circles to their last sample inside: above the centre
                // outward, below inward; then each one sub-row on
                let inner = m >= -qq[1] && m < qq[1];
                for c in 0..1 + inner as usize {
                    if m < 0 {
                        while ce[c] + cx[c] + cx[c] + 2 <= 0 {
                            cx[c] += 1;
                            ce[c] += cx[c] + cx[c];
                        }
                    } else {
                        while ce[c] > 0 {
                            ce[c] -= cx[c] + cx[c];
                            cx[c] -= 1;
                        }
                    }
                    ce[c] += m + m + 2;
                }
                // the ring: one span, or two beside the inner circle
                let (mut g, mut ng) = ([(-cx[0] - 1, cx[0]), (0, 0)], 1);
                if inner {
                    (g, ng) = ([(-cx[0] - 1, -cx[1] - 2), (cx[1] + 1, cx[0])], 2);
                }
                // the cut: one or two intervals, left to right. Below the
                // centre the angle falls along the sub-row, above it rises:
                // below, the start keeps the samples left of its line, the
                // end those right of it; above, the reverse
                let (mut c, mut nc) = ([(-FAR, FAR), (0, 0)], 1);
                let kh = k[h];
                if kh != FULL {
                    let (sb, eb) = if h == 1 {
                        ((-FAR, lx[0] + (le[0] == 0) as i32 - 1), (lx[1] + (le[1] == 0) as i32, FAR))
                    } else {
                        ((lx[0], FAR), (-FAR, lx[1] - 1))
                    };
                    // the intersection of the lines' intervals, or around
                    // the half's middle their union
                    if kh & 1 != 0 {
                        c[0] = sb;
                    }
                    if kh & 2 != 0 {
                        c[0] = (c[0].0.max(eb.0), c[0].1.min(eb.1));
                    }
                    if kh & 4 != 0 {
                        let (l, r) = if h == 1 { (sb, eb) } else { (eb, sb) };
                        (c[0], nc) = ((-FAR, FAR), 1);
                        if l.1 + 1 < r.0 {
                            (c, nc) = ([l, r], 2);
                        }
                    }
                }
                // the pieces, at most 3
                let mut n = 0;
                for i in 0..ng {
                    for j in 0..nc {
                        let (a, b) = (g[i].0.max(c[j].0), g[i].1.min(c[j].1));
                        if a <= b {
                            p[t][n] = (a + cx2, b + cx2);
                            n += 1;
                        }
                    }
                }
                p[t][n] = (BIG, BIG);
                // one sub-row on: the lines of this half
                for j in 0..2 {
                    if lh[j] == h {
                        lx[j] += lq[j];
                        le[j] -= lr[j];
                        if le[j] < 0 {
                            le[j] += ld[j];
                            lx[j] += 1;
                        }
                    }
                }
            }
            if let Some(row) = f.row(y) {
                draw_row::<BPP>(row, &p[0], &p[1], ink);
            }
            y += 1;
        }
    }
}

/// A pixel row from the pieces of its two sub-rows, `a` and `b`, each
/// left to right, apart by a sample at least, closed by `(BIG, BIG)`: from
/// pixel to pixel, each sub-row's samples in its current piece counted;
/// over the pixels where neither count changes, one write.
#[inline(never)]
fn draw_row<const BPP: u32>(row: &mut [u8], a: &[(i32, i32); 4], b: &[(i32, i32); 4], ink: &Ink) {
    // from far left
    let (mut i, mut j, mut x) = (0, 0, -BIG / 4);
    loop {
        // each sub-row's first piece not ended before pixel x
        while a[i].1 < 2 * x {
            i += 1;
        }
        while b[j].1 < 2 * x {
            j += 1;
        }
        if a[i].0 == BIG && b[j].0 == BIG {
            return;
        }
        // the count at pixel x and the last pixel of the same count
        let (s0, s1) = (2 * x, 2 * x + 1);
        let (mut n, mut e);
        let (l, h) = a[i];
        if l > s1 {
            (n, e) = (0, (l >> 1) - 1);
        } else if l <= s0 && h >= s1 {
            (n, e) = (2, (h - 1) >> 1);
        } else {
            (n, e) = ((l <= s0 && s0 <= h) as usize + (l <= s1 && s1 <= h) as usize, x);
        }
        let (l, h) = b[j];
        if l > s1 {
            e = e.min((l >> 1) - 1);
        } else if l <= s0 && h >= s1 {
            n += 2;
            e = e.min((h - 1) >> 1);
        } else {
            n += (l <= s0 && s0 <= h) as usize + (l <= s1 && s1 <= h) as usize;
            e = x;
        }
        if n == 4 {
            fill::<BPP>(row, x, e, ink);
        } else if n > 0 && e == x {
            put_level::<BPP>(row, x, LEVEL[n], ink);
        } else if n > 0 {
            raise::<BPP>(row, x, e, LEVEL[n], ink);
        }
        x = e + 1;
    }
}
