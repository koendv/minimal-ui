//! An integer quadratic Bézier, as opposed to nano9_raster's floating
//! point: integer_bezier.rs, untracked in the local clone of nano9_raster,
//! the algorithm unchanged, the word size and the fraction bits made
//! parameters. Three word sizes: [`w128`], i128 with 24 fraction bits, the
//! original's; [`w64`], i64 with 24 fraction bits, the same points for a
//! screen's coordinates; [`w32`], i32 with 10 fraction bits, for
//! coordinates within ±2^9 pixels.
//! [`draw`] writes any of them into a frame buffer of a byte a pixel at 3
//! levels; [`split`] times the parts of the i32 one.

use crate::pixel::put_cov;

/// A pixel.
pub type Point = (isize, isize);
/// A pixel and its coverage, 0 to 255.
pub type PointAa = (Point, u8);

macro_rules! bezier {
    ($name:ident, $t:ty, $bits:expr) => {
        pub mod $name {
            use super::{Point, PointAa};

            type T = $t;
            const FRACTION_BITS: u32 = $bits;
            const ONE: T = 1 << FRACTION_BITS;
            const HALF: T = ONE >> 1;
            type FixedPoint = [T; 2];

            struct Axis {
                whole: T,
                fraction: T,
                step: T,
                acceleration: T,
            }

            impl Axis {
                fn new(p0: isize, p1: isize, p2: isize) -> Self {
                    let (p0, p1, p2) = (p0 as T, p1 as T, p2 as T);
                    let a = p0 - (p1 << 1) + p2;
                    Self { whole: p0, fraction: 0, step: p1 - p0, acceleration: a << 1 }
                }

                #[inline(always)]
                fn advance(&mut self, shift: u32) -> T {
                    self.whole += self.step >> shift;
                    self.fraction += self.step & ((1 << shift) - 1);
                    self.whole += self.fraction >> shift;
                    self.fraction &= (1 << shift) - 1;
                    self.step += self.acceleration;
                    let fraction = if shift <= FRACTION_BITS {
                        self.fraction << (FRACTION_BITS - shift)
                    } else {
                        self.fraction >> (shift - FRACTION_BITS)
                    };
                    (self.whole << FRACTION_BITS) + fraction
                }
            }

            struct Samples {
                axes: [Axis; 2],
                shift: u32,
                remaining: u64,
            }

            impl Samples {
                fn new(p0: Point, p1: Point, p2: Point) -> Self {
                    let mut axes = [Axis::new(p0.0, p1.0, p2.0), Axis::new(p0.1, p1.1, p2.1)];
                    let curvature = axes[0].acceleration.abs().max(axes[1].acceleration.abs());
                    let mut scale: T = 1;
                    while scale < curvature {
                        scale <<= 2;
                    }
                    let shift = scale.trailing_zeros();
                    for axis in &mut axes {
                        axis.step = (axis.step << ((shift >> 1) + 1)) + (axis.acceleration >> 1);
                    }
                    Self { axes, shift, remaining: 1 << (shift >> 1) }
                }

                fn next(&mut self) -> Option<FixedPoint> {
                    if self.remaining == 0 {
                        return None;
                    }
                    self.remaining -= 1;
                    let s = self.shift;
                    Some(self.axes.each_mut().map(|axis| axis.advance(s)))
                }
            }

            fn round_fixed(value: T) -> T {
                (value + HALF) >> FRACTION_BITS
            }

            fn snap(point: FixedPoint) -> FixedPoint {
                point.map(|value| round_fixed(value) << FRACTION_BITS)
            }

            fn quotient_remainder(numerator: T, denominator: T) -> (T, T) {
                let mut remainder = numerator.abs();
                let mut quotient = 0;
                if remainder >= denominator {
                    let shift = denominator.leading_zeros() - remainder.leading_zeros();
                    let mut trial = denominator << shift;
                    let mut bit: T = 1 << shift;
                    while bit != 0 {
                        if remainder >= trial {
                            remainder -= trial;
                            quotient |= bit;
                        }
                        trial >>= 1;
                        bit >>= 1;
                    }
                }
                if numerator >= 0 {
                    (quotient, remainder)
                } else if remainder == 0 {
                    (-quotient, 0)
                } else {
                    (-quotient - 1, denominator - remainder)
                }
            }

            fn phase_numerator(minor_delta: T, offset: T) -> T {
                let mut bits = offset.abs();
                let mut term = minor_delta;
                let mut numerator = 0;
                while bits != 0 {
                    if bits & 1 != 0 {
                        numerator += term;
                    }
                    bits >>= 1;
                    term <<= 1;
                }
                if offset < 0 { -numerator } else { numerator }
            }

            pub struct Slice {
                major: T,
                minor: T,
                vertical: bool,
            }

            impl Slice {
                fn point(&self, minor: T) -> Point {
                    if self.vertical { (minor as isize, self.major as isize) } else { (self.major as isize, minor as isize) }
                }
            }

            struct Chord {
                vertical: bool,
                major: T,
                end: T,
                direction: T,
                minor: T,
                low: T,
                high: T,
                minor_step: T,
                error: T,
                error_step: T,
                denominator: T,
            }

            impl Chord {
                fn new(start: FixedPoint, end: FixedPoint) -> Option<Self> {
                    let first = start.map(round_fixed);
                    let last = end.map(round_fixed);
                    if first == last {
                        return None;
                    }
                    let vertical = (last[1] - first[1]).abs() > (last[0] - first[0]).abs();
                    let major = usize::from(vertical);
                    let minor = major ^ 1;
                    let direction = (last[major] - first[major]).signum();
                    let denominator = (end[major] - start[major]).abs();
                    let minor_delta = end[minor] - start[minor];
                    let offset = (first[major] << FRACTION_BITS) - start[major];
                    let offset = if direction < 0 { -offset } else { offset };
                    let (phase, error) = quotient_remainder(phase_numerator(minor_delta, offset), denominator);
                    let (minor_step, error_step) = quotient_remainder(minor_delta << FRACTION_BITS, denominator);
                    Some(Self {
                        vertical,
                        major: first[major],
                        end: last[major],
                        direction,
                        minor: start[minor] + phase,
                        low: start[minor].min(end[minor]),
                        high: start[minor].max(end[minor]),
                        minor_step,
                        error,
                        error_step,
                        denominator,
                    })
                }

                #[inline(always)]
                fn next(&mut self) -> Option<Slice> {
                    if self.major == self.end {
                        return None;
                    }
                    let slice = Slice { major: self.major, minor: self.minor.clamp(self.low, self.high), vertical: self.vertical };
                    self.major += self.direction;
                    self.minor += self.minor_step;
                    self.error += self.error_step;
                    if self.error >= self.denominator {
                        self.minor += 1;
                        self.error -= self.denominator;
                    }
                    Some(slice)
                }
            }

            struct CurveWalk {
                samples: Samples,
                start: FixedPoint,
                chord: Option<Chord>,
                subpixel: bool,
            }

            impl CurveWalk {
                fn new(p0: Point, p1: Point, p2: Point, subpixel: bool) -> Self {
                    Self { samples: Samples::new(p0, p1, p2), start: [p0.0 as T, p0.1 as T].map(|v| v << FRACTION_BITS), chord: None, subpixel }
                }

                fn next(&mut self) -> Option<Slice> {
                    loop {
                        if let Some(slice) = self.chord.as_mut().and_then(Chord::next) {
                            return Some(slice);
                        }
                        let mut end = self.samples.next()?;
                        if !self.subpixel {
                            end = snap(end);
                        }
                        if let Some(chord) = Chord::new(self.start, end) {
                            self.chord = Some(chord);
                            self.start = end;
                        }
                    }
                }
            }

            /// The split, stage 1: the samples alone (snapped when
            /// aliased); a value of them, to keep the work.
            pub fn samples_only(p0: Point, p1: Point, p2: Point, subpixel: bool) -> i64 {
                let mut s = Samples::new(p0, p1, p2);
                let mut acc: T = 0;
                while let Some(mut e) = s.next() {
                    if !subpixel {
                        e = snap(e);
                    }
                    acc ^= e[0] ^ e[1];
                }
                acc as i64
            }

            /// Stage 2: the samples and each chord set up, no pixel; the
            /// count of the chords in the high word.
            pub fn chords_only(p0: Point, p1: Point, p2: Point, subpixel: bool) -> i64 {
                let mut s = Samples::new(p0, p1, p2);
                let mut start: FixedPoint = [p0.0 as T, p0.1 as T].map(|v| v << FRACTION_BITS);
                let (mut acc, mut n): (T, i64) = (0, 0);
                while let Some(mut e) = s.next() {
                    if !subpixel {
                        e = snap(e);
                    }
                    if let Some(c) = Chord::new(start, e) {
                        acc ^= c.minor ^ c.minor_step ^ c.error;
                        start = e;
                        n += 1;
                    }
                }
                (n << 32) | (acc as i64 & 0xffff_ffff)
            }

            /// As integer_bezier.rs's `QuadBezierInt`: aliased, half-open.
            pub struct QuadBezierInt {
                walk: CurveWalk,
            }

            impl QuadBezierInt {
                pub fn new(p0: Point, p1: Point, p2: Point) -> Self {
                    Self { walk: CurveWalk::new(p0, p1, p2, false) }
                }
            }

            impl Iterator for QuadBezierInt {
                type Item = Point;
                fn next(&mut self) -> Option<Point> {
                    let slice = self.walk.next()?;
                    Some(slice.point(round_fixed(slice.minor)))
                }
            }

            /// As integer_bezier.rs's `QuadBezierIntAa`: 8-bit coverage, the ends
            /// included.
            pub struct QuadBezierIntAa {
                walk: CurveWalk,
                pending: Option<PointAa>,
                endpoint: Option<Point>,
            }

            impl QuadBezierIntAa {
                pub fn new(p0: Point, p1: Point, p2: Point) -> Self {
                    Self { walk: CurveWalk::new(p0, p1, p2, true), pending: None, endpoint: Some(p2) }
                }
            }

            impl Iterator for QuadBezierIntAa {
                type Item = PointAa;
                fn next(&mut self) -> Option<PointAa> {
                    if let Some(pixel) = self.pending.take() {
                        return Some(pixel);
                    }
                    let Some(slice) = self.walk.next() else {
                        return self.endpoint.take().map(|point| (point, 255));
                    };
                    let lower = slice.minor >> FRACTION_BITS;
                    let fraction = slice.minor & (ONE - 1);
                    let upper_coverage = (((fraction << 8) - fraction + HALF) >> FRACTION_BITS) as u8;
                    if upper_coverage == 255 {
                        return Some((slice.point(lower + 1), 255));
                    }
                    if upper_coverage != 0 {
                        self.pending = Some((slice.point(lower + 1), upper_coverage));
                    }
                    Some((slice.point(lower), 255 - upper_coverage))
                }
            }
        }
    };
}

bezier!(w128, i128, 24);
bezier!(w64, i64, 24);
bezier!(w32, i32, 10);

/// The split of the i32 version: `stage` 0 the samples alone, 1 with the
/// chords set up, 2 the walk, the pixels not written, 3 the whole draw.
/// Returns a value of the work (the chords' count in the high word at
/// stage 1).
#[allow(clippy::too_many_arguments)]
pub fn split(stage: u32, p0: Point, p1: Point, p2: Point, aa: bool, buf: &mut [u8], stride: usize, height: usize) -> i64 {
    match stage {
        0 => w32::samples_only(p0, p1, p2, aa),
        1 => w32::chords_only(p0, p1, p2, aa),
        2 if aa => w32::QuadBezierIntAa::new(p0, p1, p2).fold(0i64, |a, ((x, y), c)| a.wrapping_add((x ^ y) as i64 + c as i64)),
        2 => w32::QuadBezierInt::new(p0, p1, p2).fold(0i64, |a, (x, y)| a.wrapping_add((x ^ y) as i64)),
        _ => {
            draw(2, p0, p1, p2, aa, buf, stride, height, 1);
            0
        }
    }
}

/// The curve into `buf`, rows of `stride` bytes, `height` rows, clipped:
/// `kind` 0 i128, 1 i64, 2 i32; `aa` anti-aliased, else aliased (each
/// pixel level 3); `pair` the colour pair.
#[allow(clippy::too_many_arguments)]
pub fn draw(kind: u32, p0: Point, p1: Point, p2: Point, aa: bool, buf: &mut [u8], stride: usize, height: usize, pair: u8) {
    let mut put = |(x, y): Point, c: u8| put_cov(buf, stride, height, x, y, pair, c);
    match (kind, aa) {
        (0, false) => w128::QuadBezierInt::new(p0, p1, p2).for_each(|p| put(p, 255)),
        (0, true) => w128::QuadBezierIntAa::new(p0, p1, p2).for_each(|(p, c)| put(p, c)),
        (1, false) => w64::QuadBezierInt::new(p0, p1, p2).for_each(|p| put(p, 255)),
        (1, true) => w64::QuadBezierIntAa::new(p0, p1, p2).for_each(|(p, c)| put(p, c)),
        (_, false) => w32::QuadBezierInt::new(p0, p1, p2).for_each(|p| put(p, 255)),
        (_, true) => w32::QuadBezierIntAa::new(p0, p1, p2).for_each(|(p, c)| put(p, c)),
    }
}
