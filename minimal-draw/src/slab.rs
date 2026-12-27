//! The slab: a band `w` pixels wide around the line through two points, at
//! 3 levels, in an ink, cut by two vertical or two horizontal lines at
//! pixel edges; into a [`Frame`] at 2, 4 or 8 bpp, a whole screen or a strip.
//! A parallelogram: QuickDraw's line, its two sides parallel and stepped
//! together (`DrawLine.a`), anti-aliased here and as wide as the band
//! across, not as a rectangular pen.
//!
//! The two sides those of [`crate::line::Line`]: `w·L ± cross(u, p)`,
//! three times the value, in doubled coordinates, a pair of opposite
//! edges, their sum the same at every pixel. A pixel's level that of the
//! smaller side value, by the distance along the axis: `[c ≥ -m2] + [c ≥
//! 0] + [c ≥ m2]`. The cuts are half-open ranges of whole pixels,
//! [`Cut::X`] columns or [`Cut::Y`] rows: a pixel in the range or not, no
//! anti-aliasing. Two slabs cut at the same column tile: the segments of a
//! trace, from sample to sample, neither overlap nor leave a gap.
//!
//! [`Slab::rows`] row by row, [`Slab::cols`] column by column: one scan,
//! x and y swapped; per scan line the pair's bound stepped by an exact
//! incremental division, the other bounds by adding constants; each scan
//! line the runs `1 2 3…3 2 1`. [`Slab::draw`] the fewer scan lines in the
//! frame. No multiply or division per pixel or per scan line;
//! [`Slab::direct`] the reference, per pixel.
use crate::ink::{Frame, Ink, runs};
use crate::line::{Edge, Pair, col_runs, level};
use crate::math::isqrt;

/// The cuts: the columns `X(x0, x1)`, x0 ≤ x < x1, or the rows `Y(y0,
/// y1)`. `X` needs a line not vertical, `Y` one not horizontal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    X(i32, i32),
    Y(i32, i32),
}

/// A slab: [`Slab::new`], [`Slab::line`].
pub struct Slab {
    /// the sides, `w·L + cross` and `w·L − cross`
    e: [Edge; 2],
    m2: i32,
    cut: Cut,
    /// the rows and the columns that may be lit: the cut's range across
    /// it, the band's extent within it along
    y0: i32,
    y1: i32,
    x0: i32,
    x1: i32,
    empty: bool,
}

/// The pixel range of the centres from doubled a to doubled b, a ≤ b:
/// centre `2x + 1` within; half-open.
fn centres(a: i32, b: i32) -> (i32, i32) {
    ((a - 1).div_euclid(2) + ((a - 1).rem_euclid(2) != 0) as i32, (b - 1).div_euclid(2) + 1)
}

impl Slab {
    /// The band `w` pixels wide around the line through (ax2, ay2) and
    /// (bx2, by2), doubled coordinates (a pixel's centre `2x + 1`), cut by
    /// `cut`. The points less than 1448 pixels apart, as
    /// [`crate::line::Line`].
    pub fn new(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32, cut: Cut) -> Self {
        let (ux, uy) = (bx2 - ax2, by2 - ay2);
        let l2 = ux * ux + uy * uy;
        // w·L, L to 1/16
        let wl = (w * isqrt((l2 as u32) << 8) as i32 + 8) >> 4;
        let s = ux * (1 - ay2) - uy * (1 - ax2);
        let e = [Edge { gx: -6 * uy, gy: 6 * ux, c: 3 * (wl + s) }, Edge { gx: 6 * uy, gy: -6 * ux, c: 3 * (wl - s) }];
        let m2 = 2 * ux.abs().max(uy.abs());
        let empty = (ux, uy) == (0, 0)
            || match cut {
                Cut::X(a, b) => a >= b || ux == 0,
                Cut::Y(a, b) => a >= b || uy == 0,
            };
        if empty {
            return Slab { e, m2, cut, y0: 0, y1: -1, x0: 0, x1: -1, empty };
        }
        // the band along the cut: the centre line at the cut's outer pixel
        // edges, doubled, and the band's half extent across the cut, w·L
        // over the component along it; a pixel more for the levels
        let pix = |v: i32| v.div_euclid(2);
        let band = |a: i32, b: i32, p0: i32, q0: i32, up: i32, uq: i32| {
            let at = |p2: i32| q0 + (uq * (p2 - p0)).div_euclid(up);
            let (p, q) = (at(2 * a), at(2 * b));
            let h = wl / up.abs() + 1;
            (pix(p.min(q) - h) - 1, pix(p.max(q) + h) + 1)
        };
        let (x0, x1, y0, y1) = match cut {
            Cut::X(a, b) => {
                let (y0, y1) = band(a, b, ax2, ay2, ux, uy);
                (a, b - 1, y0, y1)
            }
            Cut::Y(a, b) => {
                let (x0, x1) = band(a, b, ay2, ax2, uy, ux);
                (x0, x1, a, b - 1)
            }
        };
        Slab { e, m2, cut, y0, y1, x0, x1, empty }
    }

    /// A thick line from (ax2, ay2) to (bx2, by2) as a slab: cut across
    /// the major axis, at the pixels whose centres lie within the segment.
    /// The ends cut straight, not square to the line.
    pub fn line(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32) -> Self {
        let cut = if (by2 - ay2).abs() > (bx2 - ax2).abs() {
            let (a, b) = centres(ay2.min(by2), ay2.max(by2));
            Cut::Y(a, b)
        } else {
            let (a, b) = centres(ax2.min(bx2), ax2.max(bx2));
            Cut::X(a, b)
        };
        Slab::new(ax2, ay2, bx2, by2, w, cut)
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
        let [a, b] = self.e.map(|e| e.gx * x + e.gy * y + e.c);
        level(a.min(b), self.m2)
    }

    /// Into `f`, in `ink`, row by row: the rows of the slab the frame
    /// holds, clipped.
    pub fn rows<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        self.scan::<false, BPP, W, H>(f, ink);
    }

    /// Into `f`, in `ink`, column by column, as [`Self::rows`] with x and y
    /// swapped; in a strip its rows alone. The same pixels as `rows`.
    pub fn cols<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        self.scan::<true, BPP, W, H>(f, ink);
    }

    /// Into `f`, in `ink`: by columns where the slab has fewer columns
    /// than rows in the frame, else by rows. A trace's segment, a column
    /// or a few wide and steep, by columns, in a strip too; a long steep
    /// slab in a strip by rows, the strip's few. The same pixels as `rows`.
    pub fn draw<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let (r0, r1) = (f.y0(), f.y0().saturating_add(H as i32 - 1));
        let rows = self.y1.min(r1) - self.y0.max(r0);
        let cols = self.x1.min(W as i32 - 1) - self.x0.max(0);
        if cols < rows {
            self.cols(f, ink);
        } else {
            self.rows(f, ink);
        }
    }

    /// The scan lines: rows, or (`C`) columns. `s` the scan line, `t` the
    /// place along it; an edge's gradient along it `ga`, across `gs`. The
    /// cut and the band's extent clip both.
    #[inline(always)]
    fn scan<const C: bool, const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        if self.empty {
            return;
        }
        // the frame's rows on the screen, its columns
        let (r0, r1) = (f.y0(), f.y0().saturating_add(H as i32 - 1));
        let (s0, s1, t0, t1) = if C { (self.x0, self.x1, self.y0, self.y1) } else { (self.y0, self.y1, self.x0, self.x1) };
        let (smin, smax, tmin, tmax) = if C { (0, W as i32 - 1, r0, r1) } else { (r0, r1, 0, W as i32 - 1) };
        let (sa, sb) = (s0.max(smin), s1.min(smax));
        let (ta, tb) = (t0.max(tmin), t1.min(tmax));
        if sa > sb || ta > tb {
            return;
        }
        let ga = |e: &Edge| if C { e.gy } else { e.gx };
        let gs = |e: &Edge| if C { e.gx } else { e.gy };
        let m2 = self.m2;
        let mut sides = Pair::new(self.e[0], self.e[1], sa, m2, ga, gs);
        for sl in sa..=sb {
            let (mut lo, mut hi) = ([ta; 3], [tb; 3]);
            sides.bound(m2, tb + 1, true, &mut lo, &mut hi);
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
