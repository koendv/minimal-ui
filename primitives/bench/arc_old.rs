// minimal-draw/src/arc.rs before the arc replaced (git eba7eca), for the
// bench of ../arc_watch_cases.rs: the old arc against the new one.
// The arc: a ring, radius `r` and width `w`, cut at two directions from
// its centre, at 3 levels, in an ink, into a [`Frame`] at 2, 4 or 8 bpp, a
// whole screen or a strip. The full ring the arc of a full turn.
//
// On the half-pixel grid: four samples a pixel, at the centres of its
// quarters, sample `u` of a row at `2u + 1` in quarter pixels; a pixel's
// level by the count of its samples inside, of 4 to 3 levels by `LEVEL`.
// Per sub-row the circles walked to their last sample inside, by
// additions, as Bresenham's, from the centre row out, below and above.
//
// The cut: the arc runs clockwise (y down) from the start direction `s`
// to the end direction `e`. Each end a half plane through the centre, its
// line walked per sub-row by additions, the rows above the centre its
// point mirror; up to 180° the samples in both half planes, beyond in
// either. A sample on the start's line inside, on the end's outside.
//
// Per sub-row up to 4 pieces, left to right: the ring's left and right
// half, each cut. Per pixel row both sub-rows' pieces walked together:
// a pixel at a piece's end by the count of its samples, the pixels
// between of one count in one write.
//
// The limits: coordinates and the centre within ±1024 pixels, the
// directions' components within ±1024. One multiplication pair per arc,
// the sign of the ends' cross product; none in the walk.
use minimal_draw::ink::{Frame, Ink, fill, put_level, raise};

/// The level of a pixel with `n` of its four samples inside:
/// `round(3n / 4)`.
const LEVEL: [u8; 5] = [0, 1, 2, 2, 3];

/// Beyond any piece; an empty piece `(BIG, -BIG)`; after a sub-row's
/// pieces `(BIG, BIG)`, never ended.
const BIG: i32 = 1 << 24;

/// An arc, or a full ring: [`Arc::ring`], [`Arc::new`].
#[derive(Clone, Debug)]
pub struct Arc {
    cx2: i32,
    cy2: i32,
    q_out: i32,
    q_in: i32,
    /// the start and the end direction; `full` the full ring, `wide`
    /// beyond 180°
    s: (i32, i32),
    e: (i32, i32),
    full: bool,
    wide: bool,
}

impl Arc {
    /// The full ring: the centre doubled (odd: a pixel centre, even: a
    /// corner), radius `r`, width `w`; `w >= 2r` a disc.
    pub fn ring(cx2: i32, cy2: i32, r: i32, w: i32) -> Self {
        Arc { cx2, cy2, q_out: 2 * r + w, q_in: 2 * r - w, s: (0, 0), e: (0, 0), full: true, wide: false }
    }

    /// The ring of [`Arc::ring`] from direction (sx, sy) clockwise to
    /// (ex, ey), y down, any length: the same direction twice, or one of
    /// length 0, nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(cx2: i32, cy2: i32, r: i32, w: i32, sx: i32, sy: i32, ex: i32, ey: i32) -> Self {
        let cross = sx * ey - sy * ex;
        let same = cross == 0 && sx.signum() == ex.signum() && sy.signum() == ey.signum();
        let mut a = Arc { s: (sx, sy), e: (ex, ey), full: false, wide: cross < 0, ..Self::ring(cx2, cy2, r, w) };
        if (sx, sy) == (0, 0) || (ex, ey) == (0, 0) || same {
            (a.q_out, a.q_in) = (0, 0);
        }
        a
    }

    /// The level at pixel (x, y), per pixel: the reference. Its four
    /// samples, at the centres of its quarters, inside the outer circle,
    /// not inside the inner and within the cut, counted.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        let (qo, qi) = (2 * self.q_out, 2 * self.q_in);
        let mut n = 0;
        for sx in [4 * x + 1 - 2 * self.cx2, 4 * x + 3 - 2 * self.cx2] {
            for sy in [4 * y + 1 - 2 * self.cy2, 4 * y + 3 - 2 * self.cy2] {
                let d = sx * sx + sy * sy;
                let ring = d <= qo * qo && (qi <= 0 || d >= qi * qi);
                let (s, e) = (self.s, self.e);
                let (cs, cu) = (s.0 * sy - s.1 * sx, sx * e.1 - sy * e.0);
                let cut = self.full || if self.wide { cs >= 0 || cu > 0 } else { cs >= 0 && cu > 0 };
                n += (ring && cut) as usize;
            }
        }
        LEVEL[n]
    }

    /// Into `f`, in `ink`: the rows the frame holds, clipped.
    #[allow(clippy::needless_range_loop)]
    pub fn draw<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        if self.q_out <= 0 {
            return;
        }
        // us the first sample right of the centre; r - u the point mirror
        // of sample u
        let us = self.cx2;
        let r = 2 * self.cx2 - 1;
        // the circles, outer and inner: u the last sample inside right of
        // the centre (us - 1: none), dx = 2u + 1 - 2 cx2, e = q² - dx² -
        // dy²; from outside, at dx = q + 3 and dy = 1, e = -6q - 10
        let (mut u, mut dx, mut e) = ([us - 1; 2], [0; 2], [0; 2]);
        let q2 = [2 * self.q_out, 2 * self.q_in];
        for c in 0..2 {
            let q = q2[c];
            if q > 0 {
                (u[c], dx[c], e[c]) = (us + q / 2 + 1, q + 3, -6 * q - 10);
            }
        }
        // the ends' lines, the start (a, b) = s, the end (a, b) = -e, c = a
        // DY - b DX; h = c sign(b) falling along the row, p the last
        // sample with h >= 0, below the centre; ka, kb h's steps a sub-row
        // and a sample; at the centre's row p = us - 1, h = |b|, then half
        // a step. Along the rows (b = 0) h the sign of a. Left beyond the
        // ring (out), as the crossing only moves away from the centre.
        let (umax, umin) = (us + self.q_out + 1, r - us - self.q_out - 1);
        let (mut ka, mut kb, mut p, mut h) = ([0; 2], [0; 2], [0; 2], [0; 2]);
        let (mut left, mut out) = ([false; 2], [true; 2]);
        if !self.full {
            let ab = [self.s, (-self.e.0, -self.e.1)];
            for j in 0..2 {
                let (a, b) = ab[j];
                ka[j] = if b < 0 { -2 * a } else { 2 * a };
                kb[j] = 2 * b.abs();
                left[j] = b > 0;
                (p[j], h[j], out[j]) = if b == 0 { (0, a, true) } else { (us - 1, b.abs() + (ka[j] >> 1), false) };
            }
        }
        let (mut dy, mut t) = (1, 0);
        let mut prev = [[(BIG, -BIG); 5]; 2];
        loop {
            // inward until inside
            for c in 0..2 {
                while u[c] >= us && e[c] < 0 {
                    e[c] += 4 * dx[c] - 4;
                    dx[c] -= 2;
                    u[c] -= 1;
                }
            }
            for j in 0..2 {
                while !out[j] && h[j] < 0 {
                    if p[j] < umin {
                        (out[j], h[j]) = (true, 1);
                    } else {
                        p[j] -= 1;
                        h[j] += kb[j];
                    }
                }
                while !out[j] && h[j] >= kb[j] {
                    if p[j] > umax {
                        (out[j], h[j]) = (true, 1);
                    } else {
                        p[j] += 1;
                        h[j] -= kb[j];
                    }
                }
            }
            // the sub-row's pieces, below the centre and above
            // the ring's halves, one piece where the inner circle misses
            let ring = if u[1] < us { [(r - u[0], u[0]), (BIG, -BIG)] } else { [(r - u[0], r - 1 - u[1]), (u[1] + 1, u[0])] };
            let mut sp = [[(BIG, -BIG), (BIG, -BIG), (BIG, -BIG), (BIG, -BIG), (BIG, BIG)]; 2];
            for k in 0..2 {
                let up = k == 1;
                let mut cut = [(-BIG, BIG), (BIG, -BIG)];
                if !self.full {
                    // each end's half plane a ray: (-BIG, x) or (x, BIG); a
                    // sample on the line (h = 0) the start's, not the end's
                    let mut c = [(0, 0); 2];
                    for j in 0..2 {
                        if kb[j] == 0 {
                            c[j] = if (h[j] > 0) != up { (-BIG, BIG) } else { (-BIG, -BIG) };
                            continue;
                        }
                        let z = h[j] == 0;
                        let hl = p[j] - (z && j == 1) as i32;
                        let lr = p[j] + 1 - (z && j == 0) as i32;
                        c[j] = if left[j] && !up {
                            (-BIG, hl)
                        } else if !up {
                            (lr, BIG)
                        } else if left[j] {
                            (-BIG, r - lr)
                        } else {
                            (r - hl, BIG)
                        };
                    }
                    let (lo, hi) = (c[0].0.max(c[1].0), c[0].1.min(c[1].1));
                    if !self.wide {
                        cut[0] = (lo, hi);
                    } else if lo <= hi + 1 {
                        cut[0] = (c[0].0.min(c[1].0), c[0].1.max(c[1].1));
                    } else {
                        // left to right
                        cut = if c[0].0 == -BIG { c } else { [c[1], c[0]] };
                    }
                }
                for n in 0..4 {
                    let (a, c) = (ring[n >> 1], cut[n & 1]);
                    if a.0.max(c.0) <= a.1.min(c.1) {
                        sp[k][n] = (a.0.max(c.0), a.1.min(c.1));
                    }
                }
            }
            // a pixel row with its two sub-rows: below, the row of sample
            // row cy2 + t, its second; above, of cy2 - 1 - t, its first;
            // the centre's pixel row once
            let (sb, sa) = (self.cy2 + t, self.cy2 - 1 - t);
            if sb & 1 != 0
                && let Some(row) = f.row(sb >> 1)
            {
                draw_row::<BPP>(row, if t == 0 { &sp[1] } else { &prev[0] }, &sp[0], ink);
            }
            if sa & 1 == 0
                && t > 0
                && let Some(row) = f.row(sa >> 1)
            {
                draw_row::<BPP>(row, &sp[1], &prev[1], ink);
            }
            prev = sp;
            if u[0] < us {
                break;
            }
            // one sub-row on
            for c in 0..2 {
                if u[c] >= us {
                    e[c] -= 4 * dy + 4;
                }
            }
            for j in 0..2 {
                if !out[j] {
                    h[j] += ka[j];
                }
            }
            dy += 2;
            t += 1;
        }
    }
}

/// A pixel row from the pieces of its two sub-rows, `a` and `b`, each
/// left to right, apart by a sample at least: from pixel to pixel, each
/// sub-row's samples in its current piece counted; over the pixels where
/// neither count changes, one write.
#[inline(never)]
fn draw_row<const BPP: u32>(row: &mut [u8], a: &[(i32, i32); 5], b: &[(i32, i32); 5], ink: &Ink) {
    // from far left, where an empty piece (BIG, -BIG) has ended
    let (mut i, mut j, mut x) = (0, 0, -BIG / 4);
    loop {
        // each sub-row's first piece not ended before pixel x
        while a[i].1 < 2 * x {
            i += 1;
        }
        while b[j].1 < 2 * x {
            j += 1;
        }
        if i == 4 && j == 4 {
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
