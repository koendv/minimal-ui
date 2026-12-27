//! A thick anti-aliased circle, integer only, row by row: after a first
//! version in C (dropped), the same results byte for byte, kept as the
//! checksums of tests/ref15.txt and tests/ref3.txt.
//!
//! The ring is the outer disc minus the inner disc. Each disc's edge is
//! anti-aliased over a band one pixel wide, centred on its radius, by
//! Vadillo's squared distance, in doubled coordinates: pixel centres at
//! `2x + 1`, the centre given doubled (odd: a pixel centre, even: a corner),
//! the radii doubled, `q_out = 2r + w`, `q_in = 2r - w`.
//!
//! An edge of doubled radius `q`: `D < (q - 1)²` inside (`LEVELS`),
//! `D >= (q + 1)²` outside (0), between `LEVELS ((q + 1)² - D) / 4q`
//! rounded. At 15 levels by a reciprocal computed once per edge; at 3 (the
//! feature `levels3`, the engine's levels per ink) by three compares,
//! level >= k exactly where `3D <= 3 (q + 1)² - (2k - 1) 2q`. The ring:
//! `cov_out(D) - cov_in(D)`, clamped at 0.
//!
//! Per row the four thresholds' extents are walked from the row before;
//! the hole skipped, the bands per pixel, the full part filled. Rows above
//! and below the ring: one compare.
use crate::pixel::{fill, put};

/// The levels of the intensity: 15, or 3 with the feature `levels3`.
pub const LEVELS: i32 = if cfg!(feature = "levels3") { 3 } else { 15 };

#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    /// the doubled radius
    q: i32,
    /// `(q - 1)²`: below, fully inside
    lo2: i32,
    /// `(q + 1)²`: at or above, outside
    hi2: i32,
    /// `(15 << 16) / 4q`, at 15 levels
    inv: i32,
    /// level >= k + 1 where `3D <= t[k] = 3 hi2 - (2k + 1) 2q`, at 3 levels
    t: [i32; 3],
}

impl Edge {
    fn new(q: i32) -> Self {
        if q <= 0 {
            // no disc: every D outside
            return Edge { q, lo2: 0, hi2: 0, inv: 0, t: [-1; 3] };
        }
        let a = q - 1;
        let hi2 = (q + 1) * (q + 1);
        if LEVELS == 15 {
            Edge { q, lo2: a * a, hi2, inv: (15 << 16) / (4 * q), t: [-1; 3] }
        } else {
            let t = [3 * hi2 - 2 * q, 3 * hi2 - 6 * q, 3 * hi2 - 10 * q];
            Edge { q, lo2: a * a, hi2, inv: 0, t }
        }
    }

    /// The intensity of the disc's coverage at squared distance `d`: 0 to
    /// `LEVELS`.
    #[inline(always)]
    fn cov(&self, d: i32) -> i32 {
        if LEVELS == 15 {
            if d < self.lo2 {
                return 15;
            }
            if d >= self.hi2 {
                return 0;
            }
            let i = ((self.hi2 - d) * self.inv + (1 << 15)) >> 16;
            if i > 15 { 15 } else { i }
        } else {
            // d < lo2 passes all three, d >= hi2 none
            let d3 = d + 2 * d;
            (d3 <= self.t[0]) as i32 + (d3 <= self.t[1]) as i32 + (d3 <= self.t[2]) as i32
        }
    }
}

/// A ring being drawn, its rows given in order.
#[derive(Clone, Debug)]
pub struct Ring {
    cx2: i32,
    cy2: i32,
    out: Edge,
    inn: Edge,
    /// the first pixel right of the centre
    xs: i32,
    /// the least `DX²`: 0 with the centre on a pixel, else 1
    dx2min: i32,
    /// the extents of the four thresholds in the last row
    ext: [i32; 4],
    pair: u8,
}

impl Ring {
    /// The centre doubled (odd: a pixel centre, even: a pixel corner), the
    /// radius `r` and the thickness `w` in pixels: the ring from `r - w/2` to
    /// `r + w/2`; `w >= 2r` a disc. `pair` the colour pair, 0 to 15.
    pub fn new(cx2: i32, cy2: i32, r: i32, w: i32, pair: u8) -> Self {
        let xs = cx2 >> 1;
        Ring {
            cx2,
            cy2,
            out: Edge::new(2 * r + w),
            inn: Edge::new(2 * r - w),
            xs,
            dx2min: if cx2 & 1 != 0 { 0 } else { 1 },
            ext: [xs - 1; 4],
            pair,
        }
    }

    #[inline(always)]
    fn dx_of(&self, x: i32) -> i32 {
        2 * x + 1 - self.cx2
    }

    /// The largest `x >= xs` with `DX² + dy2 < t`, `xs - 1` if none, walked
    /// from `x`.
    fn walk(&self, mut x: i32, dy2: i32, t: i32) -> i32 {
        if x < self.xs - 1 {
            x = self.xs - 1;
        }
        loop {
            let d = self.dx_of(x + 1);
            if d * d + dy2 < t {
                x += 1;
            } else {
                break;
            }
        }
        while x >= self.xs {
            let d = self.dx_of(x);
            if d * d + dy2 >= t {
                x -= 1;
            } else {
                break;
            }
        }
        x
    }

    /// One pixel and its mirror; the higher intensity wins, 0 not written.
    #[inline(always)]
    fn put2(&self, row: &mut [u8], x: i32, v: u8) {
        put(row, x, v);
        let m = self.cx2 - 1 - x;
        if m != x {
            put(row, m, v);
        }
    }

    /// The band pixels `x0` to `x1` and their mirrors.
    fn band(&self, row: &mut [u8], x0: i32, x1: i32, dy2: i32, hi: u8) {
        if x0 > x1 {
            return;
        }
        let mut dx = self.dx_of(x0);
        let mut d = dx * dx + dy2;
        for x in x0..=x1 {
            let i = self.out.cov(d) - self.inn.cov(d);
            if i > 0 {
                self.put2(row, x, hi | i as u8);
            }
            d += 4 * dx + 4;
            dx += 2;
        }
    }

    /// The extents of row `y`, walked from the row before; `None` where the
    /// row misses the ring, else `DY²`.
    #[inline(always)]
    fn advance(&mut self, y: i32) -> Option<i32> {
        if self.out.q <= 0 {
            return None;
        }
        let dy = 2 * y + 1 - self.cy2;
        let dy2 = dy * dy;
        if dy2 + self.dx2min >= self.out.hi2 {
            // the row above or below the ring: the extents from the start
            self.ext = [self.xs - 1; 4];
            return None;
        }
        let t = [self.inn.lo2, self.inn.hi2, self.out.lo2, self.out.hi2];
        for k in 0..4 {
            self.ext[k] = if self.inn.q <= 0 && k < 2 {
                self.xs - 1
            } else {
                self.walk(self.ext[k], dy2, t[k])
            };
        }
        Some(dy2)
    }

    /// The walks of row `y` alone, nothing drawn: to time them (the bench).
    pub fn walks(&mut self, y: i32) {
        self.advance(y);
    }

    /// Row `y` of the ring into `row`, its pixel 0 at x = 0; columns outside
    /// `row` clipped.
    pub fn row(&mut self, y: i32, row: &mut [u8]) {
        self.row_parts::<true, true>(y, row);
    }

    /// Row `y` with the bands alone, nothing filled: to time them (the
    /// bench).
    pub fn row_bands(&mut self, y: i32, row: &mut [u8]) {
        self.row_parts::<true, false>(y, row);
    }

    /// Row `y` with the fills alone, no band: to time them (the bench).
    pub fn row_fills(&mut self, y: i32, row: &mut [u8]) {
        self.row_parts::<false, true>(y, row);
    }

    /// The row with its bands, its fills, or both.
    #[inline(always)]
    fn row_parts<const BANDS: bool, const FILLS: bool>(&mut self, y: i32, row: &mut [u8]) {
        let Some(dy2) = self.advance(y) else {
            return;
        };
        let xo = self.ext[3];
        if xo < self.xs {
            return;
        }
        let hole = self.ext[0];
        let mut full0 = self.ext[1] + 1;
        let full1 = self.ext[2];
        let hi = self.pair << 4;
        let a = if hole + 1 < self.xs { self.xs } else { hole + 1 };
        if full0 < self.xs {
            full0 = self.xs;
        }
        if full0 <= full1 {
            if BANDS {
                self.band(row, a, full0 - 1, dy2, hi);
            }
            if FILLS {
                fill(row, full0, full1, hi | LEVELS as u8);
                fill(row, self.cx2 - 1 - full1, self.cx2 - 1 - full0, hi | LEVELS as u8);
            }
            if BANDS {
                self.band(row, full1 + 1, xo, dy2, hi);
            }
        } else if BANDS {
            self.band(row, a, xo, dy2, hi);
        }
    }

    /// The same intensity per pixel, without the walk: the reference of the
    /// walk.
    pub fn direct(&self, x: i32, y: i32) -> i32 {
        if self.out.q <= 0 {
            return 0;
        }
        let dx = 2 * x + 1 - self.cx2;
        let dy = 2 * y + 1 - self.cy2;
        let d = dx * dx + dy * dy;
        let i = self.out.cov(d) - self.inn.cov(d);
        if i > 0 { i } else { 0 }
    }
}
