//! The arc: a ring, radius `r` and width `w`, cut at two directions from
//! its centre, at 3 levels, in an ink, into a [`Frame`] at 4 or 8 bpp, a
//! whole screen or a strip. The full ring the arc of a full turn. The
//! port of the primitives' `WuRing` and of the dial's ends.
//!
//! The ring as two Wu circles, the outer on the ring's outer edge, the
//! inner on its inner edge (`r ± w/2`), by rows from the centre row out,
//! each half row mirrored four ways: per half row from the centre out, the
//! inner edge's partial pixels, the full run, the outer edge's partial
//! pixels. Between 0 and 45° an edge has at most one partial pixel a row,
//! above 45° several, each stretch of one level one write. The levels by
//! `F`, stepped by additions along the row and up. Any centre.
//!
//! The coverage along the axis, as Wu's circle: with doubled coordinates
//! (pixel centres `2x + 1`, the radius doubled `Q`), `F = Q² - DX² - V²` and
//! `M = max(DX, V)`, the disc covers `1/2 + F / 4M` of the pixel. Level
//! `k` (of 3) where `3F >= (2k - 4) 2M`: three compares, `F` by additions.
//! Going up, every boundary moves inward only.
//!
//! The cut: the arc runs clockwise (y down) from the start direction `s` to
//! the end direction `e`. Each end a half plane through the centre, its
//! level by the distance along the axis, as the dial's: the cross product
//! `c` of the pixel with the direction, `m` the direction's larger
//! component, the coverage `1/2 + c / 2m`. Up to 180° the lower of the two
//! ends' levels, beyond the higher; below 90° the pixels behind the start
//! (a negative dot product with it) outside, beyond 270° the pixels behind
//! the end inside. A pixel's level the lower of
//! the ring's and the ends'. A full run whose two ends have the same
//! levels of the ends all of that level, the products linear along it;
//! else stepped by additions.
//!
//! The limits: doubled coordinates within ±4096 (the centre and the
//! frame's pixels, 2048 pixels), the directions' components within
//! ±32768.
use crate::ink::{Frame, Ink, fill, raise};

/// The level of a disc's coverage, 0 to 3, by three compares.
#[inline(always)]
fn disc_level(f: i32, m: i32) -> u8 {
    let f3 = f + 2 * f;
    let m4 = m << 2;
    (f3 >= -m4) as u8 + (f >= 0) as u8 + (f3 >= m4) as u8
}

/// The level 0 to 3 of a half plane: `c` the cross product of the pixel
/// (doubled) with the edge's direction, `m` the direction's larger
/// component; the coverage `1/2 + c / 2m`.
#[inline(always)]
fn plane_level(c: i32, m: i32) -> u8 {
    let c3 = c + 2 * c;
    let m2 = 2 * m;
    (c3 >= -m2) as u8 + (c >= 0) as u8 + (c3 >= m2) as u8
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

/// The cut of the ring.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// The full ring.
    Full,
    /// Nothing: the same direction twice, or a direction of length 0.
    Empty,
    /// From `s` clockwise to `e`; `ms`, `me` their larger components;
    /// `wide` beyond 180°, `narrow` below 90°, `broad` beyond 270°.
    Part { s: (i32, i32), e: (i32, i32), ms: i32, me: i32, wide: bool, narrow: bool, broad: bool },
}

/// An arc, or a full ring: [`Arc::ring`], [`Arc::new`].
#[derive(Clone, Debug)]
pub struct Arc {
    cx2: i32,
    cy2: i32,
    q_out: i32,
    q_in: i32,
    cut: Cut,
}

impl Arc {
    /// The full ring: the centre doubled (odd: a pixel centre, even: a
    /// corner), radius `r`, width `w`; `w >= 2r` a disc.
    pub fn ring(cx2: i32, cy2: i32, r: i32, w: i32) -> Self {
        Arc { cx2, cy2, q_out: 2 * r + w, q_in: 2 * r - w, cut: Cut::Full }
    }

    /// The ring of [`Arc::ring`] from direction (sx, sy) clockwise to
    /// (ex, ey), y down, any length: the same direction twice, or one of
    /// length 0, nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(cx2: i32, cy2: i32, r: i32, w: i32, sx: i32, sy: i32, ex: i32, ey: i32) -> Self {
        let cross = sx as i64 * ey as i64 - sy as i64 * ex as i64;
        let dot = sx as i64 * ex as i64 + sy as i64 * ey as i64;
        let cut = if (sx, sy) == (0, 0) || (ex, ey) == (0, 0) || (cross == 0 && dot > 0) {
            Cut::Empty
        } else {
            Cut::Part {
                s: (sx, sy),
                e: (ex, ey),
                ms: sx.abs().max(sy.abs()),
                me: ex.abs().max(ey.abs()),
                wide: cross < 0,
                narrow: cross > 0 && dot > 0,
                broad: cross < 0 && dot > 0,
            }
        };
        Arc { cut, ..Self::ring(cx2, cy2, r, w) }
    }

    /// The ring's level at the doubled offset (dx, dy) from the centre.
    #[inline(always)]
    fn ring_level(&self, dx: i32, dy: i32) -> u8 {
        let (dx, v) = (dx.abs(), dy.abs());
        let m = if dx > v { dx } else { v };
        let f = self.q_out * self.q_out - dx * dx - v * v;
        let lo = disc_level(f, m);
        let li = if self.q_in > 0 { disc_level(f - (self.q_out * self.q_out - self.q_in * self.q_in), m) } else { 0 };
        lo.saturating_sub(li)
    }

    /// The ends' level from the products of the pixel: `cs` with the start,
    /// `cu` with the end, `ds` and `de` its dot products with the start and
    /// the end.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn ends(cs: i32, cu: i32, ds: i32, de: i32, ms: i32, me: i32, wide: bool, narrow: bool, broad: bool) -> u8 {
        if narrow && ds < 0 {
            return 0;
        }
        if broad && de < 0 {
            return 3;
        }
        let (ls, lu) = (plane_level(cs, ms), plane_level(cu, me));
        if wide { ls.max(lu) } else { ls.min(lu) }
    }

    /// The level at pixel (x, y), per pixel: the reference.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        if self.q_out <= 0 {
            return 0;
        }
        let (dx, dy) = (2 * x + 1 - self.cx2, 2 * y + 1 - self.cy2);
        let lr = self.ring_level(dx, dy);
        match self.cut {
            Cut::Full => lr,
            Cut::Empty => 0,
            Cut::Part { s, e, ms, me, wide, narrow, broad } => {
                let (cs, cu, ds, de) = Self::products(s, e, dx, dy);
                lr.min(Self::ends(cs, cu, ds, de, ms, me, wide, narrow, broad))
            }
        }
    }

    /// The bound of a disc of doubled radius `q` at line `v`, from outside:
    /// across the line, the centre at `ca2` doubled, its first pixel `xs`.
    fn start<const T: i32>(q: i32, ca2: i32, xs: i32, v: i32) -> Bound {
        if q <= 0 {
            return Bound { x: xs - 1, dx: 0, f: 0 };
        }
        let x = xs + q / 2 + 2;
        let dx = 2 * x + 1 - ca2;
        let mut b = Bound { x, dx, f: q * q - dx * dx - v * v };
        b.shrink::<T>(xs, v);
        b
    }

    /// Into `f`, in `ink`: the rows the frame holds, clipped.
    pub fn draw<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        if self.q_out <= 0 {
            return;
        }
        match self.cut {
            Cut::Full => self.draw_ring(f, ink),
            Cut::Empty => {}
            Cut::Part { .. } => self.draw_cut(f, ink),
        }
    }

    /// The first row's `V`: 0 on a centre row, 1 between two rows.
    #[inline(always)]
    fn v0(&self) -> i32 {
        if self.cy2 & 1 != 0 { 0 } else { 1 }
    }

    /// The walk from the centre row up: `per` with each `V` and the
    /// circles' bounds there (outer 3, outer 1, inner 3, inner 1).
    #[inline(always)]
    fn walk(&self, mut per: impl FnMut(i32, &[Bound; 4])) {
        let xs = self.cx2 >> 1;
        let mut v = self.v0();
        let mut b = [
            Self::start::<4>(self.q_out, self.cx2, xs, v),
            Self::start::<-4>(self.q_out, self.cx2, xs, v),
            Self::start::<4>(self.q_in, self.cx2, xs, v),
            Self::start::<-4>(self.q_in, self.cx2, xs, v),
        ];
        while b[1].x >= xs {
            per(v, &b);
            // one row up: each circle's bounds inward
            b[0].up::<4>(xs, v);
            b[1].up::<-4>(xs, v);
            b[2].up::<4>(xs, v);
            b[3].up::<-4>(xs, v);
            v += 2;
        }
    }

    /// The rows at `V = v`, with their `DY`: -v and +v, the centre row once.
    #[inline(always)]
    fn rows(&self, v: i32) -> impl Iterator<Item = (i32, i32)> {
        let n = if v == 0 { 1 } else { 2 };
        [((self.cy2 - 1 - v) >> 1, -v), ((self.cy2 - 1 + v) >> 1, v)].into_iter().take(n)
    }

    /// The full ring.
    #[inline(always)]
    fn draw_ring<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let (cx2, xs) = (self.cx2, self.cx2 >> 1);
        let k = self.q_out * self.q_out - self.q_in * self.q_in;
        self.walk(|v, b| {
            for (y, _) in self.rows(v) {
                if let Some(row) = f.row(y) {
                    Self::row(cx2, v, xs, b, k, |a, bb, l, m| {
                        if l == 3 {
                            fill::<BPP>(row, a, bb, ink);
                        } else {
                            raise::<BPP>(row, a, bb, l, ink);
                            if m {
                                raise::<BPP>(row, cx2 - 1 - bb, cx2 - 1 - a, l, ink);
                            }
                        }
                    });
                }
            }
        });
    }

    /// The arc: the ring's pieces, each cut by the ends. Each end line
    /// stepped along with the walk ([`Line`]) locates its band of partial
    /// pixels in a row; there the levels pixel by pixel, between the bands
    /// one level a stretch; all from the exact products, as [`Arc::direct`].
    #[inline(never)]
    fn draw_cut<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let Cut::Part { s, e, ms, me, .. } = self.cut else {
            return;
        };
        let (cx2, xs) = (self.cx2, self.cx2 >> 1);
        let k = self.q_out * self.q_out - self.q_in * self.q_in;
        // the lines stop beyond the ring
        let xmax = xs + self.q_out / 2 + 2;
        let xmin = cx2 - 1 - xmax;
        // the start and the end, its product the other way round. Below
        // 90° the line behind the start needs no band: outside the two
        // bands each end's level is 0 or 3, both 3 only inside the wedge,
        // in front of the start
        let v0 = self.v0();
        let mut lines = [Line::new(s.0, s.1, ms, s.1, cx2, xs, v0), Line::new(-e.0, -e.1, me, e.1, cx2, xs, v0)];
        self.walk(|v, b| {
            for l in &mut lines {
                l.step(xmin, xmax);
            }
            // the row's span
            let (lo, hi) = (cx2 - 1 - b[1].x, b[1].x);
            for (y, dy) in self.rows(v) {
                let Some(row) = f.row(y) else {
                    continue;
                };
                let mut z = [(0, 0); 2];
                let mut any = false;
                // a band only in the rows of its segment
                for (z, l) in z.iter_mut().zip(&lines) {
                    *z = if l.seg(dy, cx2, xs, b[2].x, b[1].x) { l.zone(dy, cx2, lo, hi) } else { (hi + 1, hi) };
                    any |= z.0 <= z.1;
                }
                let (zones, ec) = if any { (&z[..], None) } else { (&z[..0], None) };
                Self::row(cx2, v, xs, b, k, |a, bb, l, m| {
                    self.cut_run::<BPP>(row, dy, a, bb, l, zones, ec, ink);
                    if m {
                        self.cut_run::<BPP>(row, dy, cx2 - 1 - bb, cx2 - 1 - a, l, zones, ec, ink);
                    }
                });
            }
        });
    }

    /// The ends' level at pixel `x` of the row at `DY = dy`.
    #[inline(always)]
    fn ends_at(&self, x: i32, dy: i32) -> u8 {
        let Cut::Part { s, e, ms, me, wide, narrow, broad } = self.cut else {
            return 3;
        };
        let (cs, cu, ds, de) = Self::products(s, e, 2 * x + 1 - self.cx2, dy);
        Self::ends(cs, cu, ds, de, ms, me, wide, narrow, broad)
    }

    /// Pixels `a..=b` of the row at `DY = dy`, at the ring's level `lr`
    /// and the ends': in a band pixel by pixel, between the bands a stretch
    /// at the level of its first pixel (`ec` when the same all along).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn cut_run<const BPP: u32>(&self, row: &mut [u8], dy: i32, a: i32, b: i32, lr: u8, zones: &[(i32, i32)], ec: Option<u8>, ink: &Ink) {
        if lr == 0 {
            return;
        }
        let mut put = |a: i32, b: i32, l: u8| match l {
            0 => {}
            3 => fill::<BPP>(row, a, b, ink),
            l => raise::<BPP>(row, a, b, l, ink),
        };
        let mut x = a;
        while x <= b {
            if zones.iter().any(|z| z.0 <= x && x <= z.1) {
                put(x, x, lr.min(self.ends_at(x, dy)));
                x += 1;
                continue;
            }
            let mut n = b + 1;
            for z in zones {
                if z.0 > x && z.0 < n {
                    n = z.0;
                }
            }
            put(x, n - 1, lr.min(ec.unwrap_or_else(|| self.ends_at(x, dy))));
            x = n;
        }
    }

    /// One row, at `V = v`, by the bounds `b`: to `out` the full run, a row
    /// across the centre or its two halves (`false`), and each half's
    /// stretches of partial pixels from the centre out, the right half's,
    /// to be mirrored (`true`); with the ring's level.
    #[inline(always)]
    fn row(cx2: i32, v: i32, xs: i32, b: &[Bound; 4], k: i32, mut out: impl FnMut(i32, i32, u8, bool)) {
        let [o3, o0, i3, i0] = *b;
        // the full run: one across the centre where the inner circle misses
        // the row
        if i0.x < xs {
            if o3.x >= xs {
                out(cx2 - 1 - o3.x, o3.x, 3, false);
            }
        } else if o3.x > i0.x {
            out(i0.x + 1, o3.x, 3, false);
            out(cx2 - 1 - o3.x, cx2 - 2 - i0.x, 3, false);
        }
        // the inner edge, F of the inner circle; the outer's F + k, its
        // level 3 up to o3
        Self::edge(v, i0, i3.x + 1, &mut out, |f, m, x| {
            let lo = if x <= o3.x { 3 } else { disc_level(f + k, m) };
            lo.saturating_sub(disc_level(f, m))
        });
        // the outer edge beyond the inner circle
        Self::edge(v, o0, o3.x.max(i0.x) + 1, &mut out, |f, m, _| disc_level(f, m));
    }

    /// The partial pixels of an edge, from its bound `from` in to pixel
    /// `end`, F stepped by additions; each stretch of one level to `out`.
    #[inline(always)]
    fn edge(v: i32, from: Bound, end: i32, out: &mut impl FnMut(i32, i32, u8, bool), level: impl Fn(i32, i32, i32) -> u8) {
        let Bound { mut x, mut dx, mut f } = from;
        if x < end {
            return;
        }
        let at = |x: i32, dx: i32, f: i32| level(f, if dx > v { dx } else { v }, x);
        let (mut last, mut cur) = (x, at(x, dx, f));
        while x > end {
            f += 4 * dx - 4;
            dx -= 2;
            x -= 1;
            let l = at(x, dx, f);
            if l != cur {
                out(x + 1, last, cur, true);
                (last, cur) = (x, l);
            }
        }
        out(end, last, cur, true);
    }

    /// The products of the pixel at the doubled offset (dx, dy) with the
    /// ends: the cross products with the start and the end, the dot
    /// products with the start and the end.
    #[inline(always)]
    fn products(s: (i32, i32), e: (i32, i32), dx: i32, dy: i32) -> (i32, i32, i32, i32) {
        (s.0 * dy - s.1 * dx, dx * e.1 - dy * e.0, s.0 * dx + s.1 * dy, e.0 * dx + e.1 * dy)
    }
}

/// A line through the centre, `c = a DY - b DX` its product, stepped
/// along with the walk: `x` the last pixel of the row at `DY = V` where
/// `h = c sign(b)` (falling along the row) is at least 0, `h` there. `m`
/// its anti-aliasing's scale.
#[derive(Clone, Copy, Debug)]
struct Line {
    a: i32,
    b: i32,
    m: i32,
    /// the sign of the ray's `DY`, from the centre to the end
    ry: i32,
    /// `2 a sign(b)`, `h`'s step a row up; `2 |b|`, its step a pixel.
    ka: i32,
    kb: i32,
    x: i32,
    h: i32,
    /// beyond the ring: `x` left there
    out: bool,
}

impl Line {
    /// Before the first row: at pixel `xs`, `V = v0 - 2`.
    fn new(a: i32, b: i32, m: i32, ry: i32, cx2: i32, xs: i32, v0: i32) -> Self {
        let ka = if b < 0 { -2 * a } else { 2 * a };
        let kb = 2 * b.abs();
        let h = (ka >> 1) * (v0 - 2) - (kb >> 1) * (2 * xs + 1 - cx2);
        Line { a, b, m, ry: ry.signum(), ka, kb, x: xs, h, out: b == 0 }
    }

    /// The row at `DY = dy` one of the segment's: on the ray's side, the
    /// crossing between the inner circle (its last full pixel `i3`) and the
    /// outer (its last pixel `o0`), right of the centre or mirrored.
    #[inline(always)]
    fn seg(&self, dy: i32, cx2: i32, xs: i32, i3: i32, o0: i32) -> bool {
        if dy * self.ry < 0 {
            return false;
        }
        let x = if dy >= 0 { self.x } else { cx2 - 2 - self.x };
        let x = if 2 * x + 2 - cx2 >= 0 { x } else { cx2 - 2 - x };
        (i3 < xs || x >= i3) && x <= o0
    }

    /// One row up, `x` after the crossing; left beyond the ring for good,
    /// as the crossing only moves away from the centre.
    #[inline(always)]
    fn step(&mut self, xmin: i32, xmax: i32) {
        if self.out {
            return;
        }
        self.h += self.ka;
        while self.h < 0 {
            if self.x < xmin {
                self.out = true;
                return;
            }
            self.x -= 1;
            self.h += self.kb;
        }
        while self.h >= self.kb {
            if self.x >= xmax {
                self.out = true;
                return;
            }
            self.x += 1;
            self.h -= self.kb;
        }
    }

    /// The pixels of the row at `DY = dy` within `lo..=hi` whose level by
    /// this line is to be taken pixel by pixel: the two beside the crossing
    /// and its band of partial levels; empty (`z.0 > z.1`) where the line
    /// misses the span. Beyond them on either side its level is the same.
    #[inline(always)]
    fn zone(&self, dy: i32, cx2: i32, lo: i32, hi: i32) -> (i32, i32) {
        if self.b == 0 {
            return (hi + 1, hi);
        }
        // the row below the centre the mirror of the row above
        let x = if dy >= 0 { self.x } else { cx2 - 2 - self.x };
        let p = x.clamp(lo - 1, hi);
        let (mut z0, mut z1) = (p.max(lo), (p + 1).min(hi));
        let band = |x: i32| {
            let l = plane_level(self.a * dy - self.b * (2 * x + 1 - cx2), self.m);
            l == 1 || l == 2
        };
        while z0 > lo && band(z0 - 1) {
            z0 -= 1;
        }
        while z1 < hi && band(z1 + 1) {
            z1 += 1;
        }
        (z0, z1)
    }
}
