//! The rounded box: a box on whole pixels, its corners quarter circles of
//! radius `r`, filled or a frame, 3 levels, in an ink, into a [`Frame`] at 2,
//! 4 or 8 bpp, a whole screen or a strip. A button, a bar, a panel; a button
//! focused filled, not focused a frame.
//!
//! A pixel's level by its distance `d` to the outline, inside positive:
//! `[d ≥ -1/3] + [d ≥ 0] + [d ≥ 1/3]`, as the thick line's. The straight
//! sides on pixel edges: crisp, every pixel inside at least half a pixel
//! in, level 3. In a corner the distance radial, from the corner's centre:
//! the levels' bounds the circles of radius `r + 1/3`, `r` and `r − 1/3`.
//!
//! The corner as a table ([`Corner`]): per row of the corner the column
//! where level 1, level 2 and level 3 begin, from the box's edge. The
//! four corners mirror one table. A row of the box: a corner row its runs
//! `1 2 3…3 2 1` from the table, a row between the corners one fill. No
//! state from row to row: a strip draws its own rows alone.
//!
//! The table in integers, coordinates in sixths of a pixel: the radii
//! `6r + 2`, `6r` and `6r − 2` whole; each circle walked a row at a time
//! by adding. [`Corner::new`] a `const fn`: the table a `static` of the
//! radius used, `Corner<r>`, computed by the compiler, 3r + 1 bytes of
//! flash, no code of `new` linked, no stack. At run time, for a radius
//! known only then, the table on the stack and `new`'s code in flash.
//!
//! The frame ([`RoundFrame`]): the box less the box `t` pixels in on every
//! side, its corners concentric, of radius `r − t`: a band of the same
//! thickness all round. A pixel's level the lower of the outer box's and 3
//! less the inner box's: exact, as no pixel's centre lies on a threshold
//! circle (in sixths the squares of the distances are 18 modulo 36, the
//! radii's squares never). A row: two groups of runs, left and right,
//! each `1 2 3…3 2 1`, from the two tables.
use crate::ink::{Frame, Ink, fill_span, runs};

/// The corner of radius `r`, up to `N` (at most 255): per row, from the
/// box's edge, the column where level 1, 2 and 3 begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner<const N: usize> {
    r: u8,
    t: [[u8; 3]; N],
}

impl<const N: usize> Corner<N> {
    /// The corner of radius `r` for a box `w` × `h`: `r` capped at half
    /// the shorter side (`r = h / 2`: a pill), and at `N`.
    pub const fn new(r: i32, w: i32, h: i32) -> Self {
        let mut r = r;
        if r > w / 2 {
            r = w / 2;
        }
        if r > h / 2 {
            r = h / 2;
        }
        if r > N as i32 {
            r = N as i32;
        }
        if r < 0 {
            r = 0;
        }
        let mut t = [[0u8; 3]; N];
        let mut j = 0;
        while j < 3 {
            // the circle of radius R, sixths: row k's centre DY = 6r − 6k − 3
            // above the corner's centre, column i's DX = 6r − 6i − 3 left
            // of it; e = R² − DY² − DX² of the column left of i, the one
            // to try next
            let big = 6 * r + 2 - 2 * j as i32;
            let (mut dy, mut dx) = (6 * r - 3, 3);
            let mut e = big * big - dy * dy - dx * dx;
            let mut i = r;
            let mut k = 0;
            while k < r {
                while i > 0 && e >= 0 {
                    i -= 1;
                    e -= 12 * dx + 36;
                    dx += 6;
                }
                t[k as usize][j] = i as u8;
                // the next row: DY 6 smaller
                e += 12 * dy - 36;
                dy -= 6;
                k += 1;
            }
            j += 1;
        }
        Corner { r: r as u8, t }
    }

    /// The radius, capped.
    pub const fn radius(&self) -> i32 {
        self.r as i32
    }

    /// The table, a row of the corner a line.
    pub fn table(&self) -> &[[u8; 3]] {
        &self.t[..self.r as usize]
    }
}

/// The box: from (x, y), `w` × `h` pixels, the corners by a table.
#[derive(Clone, Copy)]
pub struct RoundBox<'a> {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    t: &'a [[u8; 3]],
}

impl<'a> RoundBox<'a> {
    /// The box at (x, y), `w` × `h`, its corners `t` ([`Corner::table`],
    /// made for this box's size or a larger one).
    pub fn new(x: i32, y: i32, w: i32, h: i32, t: &'a [[u8; 3]]) -> Self {
        debug_assert!(2 * t.len() as i32 <= w.max(0) && 2 * t.len() as i32 <= h.max(0));
        RoundBox { x, y, w, h, t }
    }

    /// The level at pixel (x, y), on its own: the tests' reference.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        if x < self.x || x > x1 || y < self.y || y > y1 {
            return 0;
        }
        let r = self.t.len() as i32;
        let (i, k) = ((x - self.x).min(x1 - x), (y - self.y).min(y1 - y));
        if i >= r || k >= r {
            return 3;
        }
        let (dx, dy) = (6 * r - 6 * i - 3, 6 * r - 6 * k - 3);
        let s = dx * dx + dy * dy;
        let le = |big: i32| (s <= big * big) as u8;
        le(6 * r + 2) + le(6 * r) + le(6 * r - 2)
    }

    /// The frame `t` pixels thick: the inner box's corners `inner`, the
    /// table of the corner of radius `r − t` for the box `w − 2t` × `h −
    /// 2t` ([`Corner::new`] caps it so).
    pub fn frame(&self, t: i32, inner: &'a [[u8; 3]]) -> RoundFrame<'a> {
        let (x, y, w, h) = (self.x + t, self.y + t, self.w - 2 * t, self.h - 2 * t);
        RoundFrame { outer: *self, inner: RoundBox::new(x, y, w, h, inner) }
    }

    /// The intervals of the three levels on row `y`, unclipped: level j + 1
    /// and higher on `lo[j]..=hi[j]`; all empty off the box's rows.
    #[inline(always)]
    fn spans(&self, y: i32) -> ([i32; 3], [i32; 3]) {
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        if y < self.y || y > y1 || self.w <= 0 {
            return ([1; 3], [0; 3]);
        }
        let k = (y - self.y).min(y1 - y);
        let e = if (k as usize) < self.t.len() { self.t[k as usize] } else { [0; 3] };
        (e.map(|a| self.x + a as i32), e.map(|a| x1 - a as i32))
    }

    /// The rows of the box `f` holds, screen coordinates, in `ink`.
    #[inline(always)]
    fn ys<const BPP: u32, const W: usize, const H: usize>(&self, f: &Frame<'_, BPP, W, H>) -> core::ops::RangeInclusive<i32> {
        let y0 = f.y0();
        self.y.max(y0)..=(self.y + self.h - 1).min(y0.saturating_add(H as i32 - 1))
    }

    /// Into `f`, in `ink`: the rows of the box the frame holds, clipped.
    pub fn rows<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let w = W as i32;
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        let r = self.t.len() as i32;
        for y in self.ys(f) {
            let Some(row) = f.row(y) else { continue };
            let k = (y - self.y).min(y1 - y);
            if k >= r {
                let (a, b) = (self.x.max(0), x1.min(w - 1));
                if a <= b {
                    fill_span::<BPP>(row, a as usize, b as usize, ink);
                }
                continue;
            }
            let e = self.t[k as usize];
            let lo = e.map(|a| (self.x + a as i32).max(0));
            let hi = e.map(|a| (x1 - a as i32).min(w - 1));
            if lo[0] <= hi[0] {
                runs::<BPP>(row, &lo, &hi, ink);
            }
        }
    }
}

/// The runs of the levels nested on `lo[j]..=hi[j]`, clipped to `w` pixels.
#[inline(always)]
fn group<const BPP: u32>(row: &mut [u8], w: i32, lo: [i32; 3], hi: [i32; 3], ink: &Ink) {
    let lo = lo.map(|a| a.max(0));
    let hi = hi.map(|b| b.min(w - 1));
    if lo[0] <= hi[0] {
        runs::<BPP>(row, &lo, &hi, ink);
    }
}

/// A run at level 3, clipped to `w` pixels.
#[inline(always)]
fn solid<const BPP: u32>(row: &mut [u8], w: i32, a: i32, b: i32, ink: &Ink) {
    let (a, b) = (a.max(0), b.min(w - 1));
    if a <= b {
        fill_span::<BPP>(row, a as usize, b as usize, ink);
    }
}

/// The frame: [`RoundBox::frame`].
pub struct RoundFrame<'a> {
    outer: RoundBox<'a>,
    inner: RoundBox<'a>,
}

impl RoundFrame<'_> {
    /// The level at pixel (x, y), on its own: the tests' reference.
    pub fn direct(&self, x: i32, y: i32) -> u8 {
        self.outer.direct(x, y).min(3 - self.inner.direct(x, y))
    }

    /// Into `f`, in `ink`: the rows of the frame `f` holds, clipped.
    pub fn rows<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink) {
        let w = W as i32;
        let o = &self.outer;
        // the split of a row the inner box leaves whole
        let mid = o.x + o.w / 2;
        for y in o.ys(f) {
            let (olo, ohi) = o.spans(y);
            let ([l0, l1, l2], [h0, h1, h2]) = self.inner.spans(y);
            // an empty interval of the inner box at the middle of the one
            // around it, or of the box: the row split there, the levels
            // nested on either side
            let (l0, h0) = if l0 > h0 { (mid, mid - 1) } else { (l0, h0) };
            let (l1, h1) = if l1 > h1 {
                let m = (l0 + h0 + 1) >> 1;
                (m, m - 1)
            } else {
                (l1, h1)
            };
            let (l2, h2) = if l2 > h2 {
                let m = (l1 + h1 + 1) >> 1;
                (m, m - 1)
            } else {
                (l2, h2)
            };
            let Some(row) = f.row(y) else { continue };
            // both straight: the two sides, crisp
            if olo[0] == olo[2] && l0 == l2 && h0 == h2 && l0 <= h0 {
                solid::<BPP>(row, w, olo[0], l0 - 1, ink);
                solid::<BPP>(row, w, h0 + 1, ohi[0], ink);
                continue;
            }
            // level j + 1 and higher: the outer box's j + 1 less the inner
            // box's 3 − j
            group::<BPP>(row, w, olo, [l2 - 1, l1 - 1, l0 - 1], ink);
            group::<BPP>(row, w, [h2 + 1, h1 + 1, h0 + 1], ohi, ink);
        }
    }
}
