//! The dial: a ring of fixed radius and width, an arc on it set by a finger.
//! The ring's coverage drawn once (two Wu circles, 3 levels) into a frame
//! buffer of a byte a pixel: the colour pair in the high nibble, the level
//! in the low. A change of the arc rewrites only the pair nibbles, and only
//! in boxes around the change; the boxes expanded through the colour table
//! and sent.
//!
//! The angles: screen angles, clockwise from 3 o'clock, in 1/16 degree. The
//! dial starts at 135° (lower left) and runs clockwise over 270° to 45°
//! (lower right); the sweep is the angle from the start. The arc's start
//! edge on the diagonal, exact; its end edge along the ray to the finger,
//! anti-aliased at 3 levels by the distance along the axis (as Wu): the
//! cross product of the pixel with the ray, by additions along a row. Both
//! edges are half planes: a sweep up to 180° their intersection, beyond
//! their union. Pixels on an edge take the pairs between track and active.
//! Below 90° the pixels behind the start (a negative dot product with its
//! direction) are track: for a tiny sweep the two edges' bands would else
//! meet along the whole line, on the far side of the centre too.
//!
//! The sines ([`math::sin`]): a table by whole degrees, interpolated to a
//! quarter degree, half a pixel at the rim of a 240 × 240 screen.
use crate::math::{self, FULL};
pub use crate::math::{DEG, atan2};
use crate::wu_ring::WuRing;

/// A quarter degree in the angles' unit.
const QDEG: i32 = DEG / 4;
/// The start of the dial: 135°, the lower left.
pub const START: i32 = 135 * DEG;
/// The dial's range: 270°.
pub const RANGE: i32 = 270 * DEG;
/// The most of the dial in one box: 15°.
pub const PIECE: i32 = 15 * DEG;

/// The pairs: 0 the background, then the track, track and active mixed 1/3
/// and 2/3, the active arc.
pub const TRACK: u8 = 1;
pub const MIX1: u8 = 2;
pub const MIX2: u8 = 3;
pub const ACTIVE: u8 = 4;
const PAIRS: [u8; 4] = [TRACK, MIX1, MIX2, ACTIVE];

/// The start's direction, (-1, 1), and the end of the range's, (1, 1), in
/// screen coordinates (y down).
const S: (i32, i32) = (-1, 1);
const E: (i32, i32) = (1, 1);

/// The sweep of the screen angle `a`, held to the range: from the dead zone
/// at the bottom, the nearer end.
pub fn sweep_of(a: i32) -> i32 {
    let s = (a - START).rem_euclid(FULL);
    if s <= RANGE {
        s
    } else if s > RANGE + (FULL - RANGE) / 2 {
        0
    } else {
        RANGE
    }
}

/// A level 0 to 3 of a half plane: the cross product `c` of the pixel
/// (doubled coordinates) with the edge's direction, `m` the larger
/// component of the direction; the coverage 1/2 + c / 2m.
#[inline(always)]
fn level(c: i32, m: i32) -> usize {
    let c3 = c + 2 * c;
    let m2 = 2 * m;
    (c3 >= -m2) as usize + (c >= 0) as usize + (c3 >= m2) as usize
}

/// A box of pixels, x0..=x1, y0..=y1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Box {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
}

impl Box {
    pub fn pixels(&self) -> u32 {
        ((self.x1 - self.x0 + 1) * (self.y1 - self.y0 + 1)) as u32
    }
}

/// The dial.
#[derive(Clone, Debug)]
pub struct Dial {
    cx2: i32,
    cy2: i32,
    r_out: i32,
    r_in: i32,
    width: i32,
    height: i32,
    /// the sweep shown, 0 to RANGE
    sweep: i32,
    /// the end's direction
    u: (i32, i32),
}

impl Dial {
    /// The dial on a screen of `width` x `height`: the centre doubled, the
    /// ring from `r_out - w` to `r_out`; the arc empty.
    pub fn new(cx2: i32, cy2: i32, r_out: i32, w: i32, width: i32, height: i32) -> Self {
        Dial { cx2, cy2, r_out, r_in: r_out - w, width, height, sweep: 0, u: S }
    }

    pub fn sweep(&self) -> i32 {
        self.sweep
    }

    /// The ring's coverage into the frame buffer, all track: once.
    pub fn draw_ring(&self, fb: &mut [u8]) {
        WuRing::with_outer(self.cx2, self.cy2, self.r_out, self.r_out - self.r_in, TRACK).draw(fb, self.width as usize, self.height, true, true);
    }

    /// The end towards the point (x, y) of the screen, in pixels (a touch);
    /// held to the range. Returns the sweep before.
    pub fn set_point(&mut self, x: i32, y: i32) -> i32 {
        let (ux, uy) = (2 * x + 1 - self.cx2, 2 * y + 1 - self.cy2);
        let old = self.sweep;
        let s = sweep_of(atan2(uy, ux));
        self.sweep = s;
        self.u = if s == 0 {
            S
        } else if s == RANGE {
            E
        } else {
            (ux, uy)
        };
        old
    }

    /// The end at a sweep (for the tests without a finger): the direction
    /// from the sines, by quarter degrees. Returns the sweep before.
    pub fn set_sweep(&mut self, sweep: i32) -> i32 {
        let old = self.sweep;
        let s = sweep.clamp(0, RANGE);
        let q = (START + s) / QDEG;
        let (sn, cs) = (math::sin(q), math::cos(q));
        self.sweep = s;
        self.u = if s == 0 {
            S
        } else if s == RANGE {
            E
        } else {
            (cs, sn)
        };
        old
    }

    /// The boxes holding every pixel that differs between the sweeps `a`
    /// and `b`: the dial between them in pieces of at most 15°, a box each,
    /// the edges' partial pixels inside by a margin of 2.
    pub fn boxes(&self, a: i32, b: i32, mut f: impl FnMut(Box)) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let mut p0 = lo;
        loop {
            let p1 = (p0 + PIECE).min(hi);
            f(self.piece(p0, p1));
            if p1 >= hi {
                break;
            }
            p0 = p1;
        }
    }

    /// The box of the dial from sweep p0 to p1: the corners at the two
    /// rays, inner and outer, and the outer circle's extremes between.
    fn piece(&self, p0: i32, p1: i32) -> Box {
        let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        let mut add = |q: i32, r: i32| {
            let (sn, cs) = (math::sin(q), math::cos(q));
            let x2 = self.cx2 + ((2 * r * cs) >> 15);
            let y2 = self.cy2 + ((2 * r * sn) >> 15);
            x0 = x0.min(x2 >> 1);
            x1 = x1.max(x2 >> 1);
            y0 = y0.min(y2 >> 1);
            y1 = y1.max(y2 >> 1);
        };
        let (q0, q1) = (p0 / QDEG, (p1 + QDEG - 1) / QDEG);
        for q in [q0, q1] {
            add(START / QDEG + q, self.r_out);
            add(START / QDEG + q, self.r_in);
        }
        // the extremes of the outer circle: left, up, right at sweeps 45°,
        // 135°, 225° (straight down lies outside the range)
        for k in [45, 135, 225] {
            if q0 <= 4 * k && 4 * k <= q1 {
                add(START / QDEG + 4 * k, self.r_out);
            }
        }
        Box {
            x0: (x0 - 2).max(0),
            x1: (x1 + 2).min(self.width - 1),
            y0: (y0 - 2).max(0),
            y1: (y1 + 2).min(self.height - 1),
        }
    }

    /// The pair of a pixel: `cs`, `cu` its cross products with the start
    /// and the end, `ds` its dot product with the start, `mu` the larger
    /// component of the end's direction.
    #[inline(always)]
    fn pair(&self, cs: i32, cu: i32, ds: i32, mu: i32) -> u8 {
        if self.sweep == 0 || (self.sweep < 90 * DEG && ds < 0) {
            return TRACK;
        }
        let ls = level(cs, 1);
        let lu = level(cu, mu);
        let l = if self.sweep <= 180 * DEG { ls.min(lu) } else { ls.max(lu) };
        PAIRS[l]
    }

    /// The pairs of the ring's pixels in the box rewritten for the arc
    /// now; the levels kept. Per pixel additions and compares.
    pub fn paint(&self, fb: &mut [u8], b: Box) {
        let (ux, uy) = self.u;
        let mu = ux.abs().max(uy.abs());
        let w = self.width as usize;
        for y in b.y0..=b.y1 {
            let dy = 2 * y + 1 - self.cy2;
            let dx0 = 2 * b.x0 + 1 - self.cx2;
            // cross(s, p) and cross(p, u), stepped along the row
            let mut cs = S.0 * dy - S.1 * dx0;
            let mut cu = dx0 * uy - dy * ux;
            let mut ds = S.0 * dx0 + S.1 * dy;
            let row = &mut fb[y as usize * w..y as usize * w + w];
            for v in &mut row[b.x0 as usize..=b.x1 as usize] {
                if *v & 15 != 0 {
                    *v = (self.pair(cs, cu, ds, mu) << 4) | (*v & 15);
                }
                cs -= 2 * S.1;
                cu += 2 * uy;
                ds += 2 * S.0;
            }
        }
    }

    /// The pair of pixel (x, y), per pixel: the reference of `paint`.
    pub fn pair_at(&self, x: i32, y: i32) -> u8 {
        let (dx, dy) = (2 * x + 1 - self.cx2, 2 * y + 1 - self.cy2);
        let (ux, uy) = self.u;
        self.pair(S.0 * dy - S.1 * dx, dx * uy - dy * ux, S.0 * dx + S.1 * dy, ux.abs().max(uy.abs()))
    }
}

/// A colour, 8 bits a channel.
#[derive(Clone, Copy, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

const fn mix1(x: u8, y: u8, k: i32, n: i32) -> u8 {
    (x as i32 + (y as i32 - x as i32) * k / n) as u8
}

const fn mix(a: Rgb, b: Rgb, k: i32, n: i32) -> Rgb {
    Rgb(mix1(a.0, b.0, k, n), mix1(a.1, b.1, k, n), mix1(a.2, b.2, k, n))
}

/// The colour table in RGB565, big-endian, made at compile time: entry
/// pair << 4 | level, the pair's colour over the background at level/3.
pub const fn clut565(bg: Rgb, track: Rgb, active: Rgb) -> [[u8; 2]; 256] {
    let pairs = [bg, track, mix(track, active, 1, 3), mix(track, active, 2, 3), active];
    let mut t = [[0u8; 2]; 256];
    let mut i = 0;
    while i < 256 {
        let (p, l) = (i >> 4, (i & 15) as i32);
        let c = if p < 5 && l <= 3 { mix(bg, pairs[p], l, 3) } else { bg };
        let v = ((c.0 as u16 >> 3) << 11) | ((c.1 as u16 >> 2) << 5) | (c.2 as u16 >> 3);
        t[i] = [(v >> 8) as u8, v as u8];
        i += 1;
    }
    t
}

/// A row of the frame buffer through the colour table.
#[inline(always)]
pub fn expand(src: &[u8], dst: &mut [u8], clut: &[[u8; 2]; 256]) {
    for (s, d) in src.iter().zip(dst.chunks_exact_mut(2)) {
        d.copy_from_slice(&clut[*s as usize]);
    }
}
