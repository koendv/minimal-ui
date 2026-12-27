// A copy of integer_bezier.rs, an integer quadratic Bézier, untracked in
// the local clone of nano9_raster when copied: the reference of
// ../../src/bezier.rs. Changed: the `aa` gates removed, its tests
// left out (`cfg(any())`); the `inclusive` parts compiled out.

//! Quadratic Bézier polylines with dyadic sampling and integer rasterization.

use crate::Point;
use crate::PointAa;

const FRACTION_BITS: u32 = 24;
const ONE: i128 = 1 << FRACTION_BITS;
const HALF: i128 = ONE >> 1;

type FixedPoint = [i128; 2];

struct Axis {
    whole: i128,
    fraction: i128,
    step: i128,
    acceleration: i128,
}

impl Axis {
    fn new(p0: isize, p1: isize, p2: isize) -> Self {
        let (p0, p1, p2) = (p0 as i128, p1 as i128, p2 as i128);
        let a = p0 - (p1 << 1) + p2;
        Self {
            whole: p0,
            fraction: 0,
            step: p1 - p0,
            acceleration: a << 1,
        }
    }

    fn advance(&mut self, shift: u32) -> i128 {
        // Keep the whole and fractional parts separate so even a full-range
        // isize coordinate fits when the dyadic denominator is large.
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

        // With n equal parameter intervals, each chord deviates from the
        // curve by at most max(|B''|) / (8 n²) on either axis.
        let mut scale = 1i128;
        while scale < curvature {
            scale <<= 2;
        }

        let shift = scale.trailing_zeros();
        for axis in &mut axes {
            axis.step = (axis.step << ((shift >> 1) + 1)) + (axis.acceleration >> 1);
        }
        Self {
            axes,
            shift,
            remaining: 1 << (shift >> 1),
        }
    }

    fn next(&mut self) -> Option<FixedPoint> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        Some(self.axes.each_mut().map(|axis| axis.advance(self.shift)))
    }
}

fn round_fixed(value: i128) -> i128 {
    (value + HALF) >> FRACTION_BITS
}

fn snap(point: FixedPoint) -> FixedPoint {
    point.map(|value| round_fixed(value) << FRACTION_BITS)
}

// Compute the Euclidean quotient and remainder by testing shifted copies of
// the positive denominator. Chords use this during setup, never per pixel.
fn quotient_remainder(numerator: i128, denominator: i128) -> (i128, i128) {
    let mut remainder = numerator.abs();
    let mut quotient = 0;
    if remainder >= denominator {
        let shift = denominator.leading_zeros() - remainder.leading_zeros();
        let mut trial = denominator << shift;
        let mut bit = 1 << shift;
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

// Offset the first minor-axis sample to the nearest major-axis pixel center.
// The offset is at most half a pixel, so only its fractional bits are needed.
fn phase_numerator(minor_delta: i128, offset: i128) -> i128 {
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
    if offset < 0 {
        -numerator
    } else {
        numerator
    }
}

struct Slice {
    major: i128,
    minor: i128,
    vertical: bool,
}

impl Slice {
    fn point(&self, minor: i128) -> Point {
        if self.vertical {
            (minor as isize, self.major as isize)
        } else {
            (self.major as isize, minor as isize)
        }
    }
}

struct Chord {
    vertical: bool,
    major: i128,
    end: i128,
    direction: i128,
    minor: i128,
    low: i128,
    high: i128,
    minor_step: i128,
    error: i128,
    error_step: i128,
    denominator: i128,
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
        let (minor_step, error_step) =
            quotient_remainder(minor_delta << FRACTION_BITS, denominator);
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

    fn next(&mut self) -> Option<Slice> {
        if self.major == self.end {
            return None;
        }
        let slice = Slice {
            major: self.major,
            minor: self.minor.clamp(self.low, self.high),
            vertical: self.vertical,
        };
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
        Self {
            samples: Samples::new(p0, p1, p2),
            start: [p0.0 as i128, p0.1 as i128].map(|value| value << FRACTION_BITS),
            chord: None,
            subpixel,
        }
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

/// Aliased quadratic Bézier rasterized with integer shifts and additions.
///
/// Emits a connected, half-open pixel walk from `p0` toward `p2` by
/// rasterizing chords between dyadic samples. The chord approximation is
/// within one eighth of a pixel per axis before rounding the vertices.
pub struct QuadBezierInt {
    walk: CurveWalk,
    #[cfg(feature = "inclusive")]
    endpoint: Point,
}

impl QuadBezierInt {
    /// Build a quadratic Bézier through endpoints `p0` and `p2` with control
    /// point `p1`.
    pub fn new(p0: Point, p1: Point, p2: Point) -> Self {
        Self {
            walk: CurveWalk::new(p0, p1, p2, false),
            #[cfg(feature = "inclusive")]
            endpoint: p2,
        }
    }
}

impl Iterator for QuadBezierInt {
    type Item = Point;

    fn next(&mut self) -> Option<Point> {
        let slice = self.walk.next()?;
        Some(slice.point(round_fixed(slice.minor)))
    }
}

#[cfg(feature = "inclusive")]
#[cfg_attr(docsrs, doc(cfg(feature = "inclusive")))]
impl crate::Inclusive for QuadBezierInt {
    type Item = Point;

    fn inclusive(self) -> impl Iterator<Item = Point> {
        let endpoint = self.endpoint;
        self.chain(core::iter::once(endpoint))
    }
}

/// Anti-aliased quadratic Bézier with 8-bit coverage and inclusive endpoints.
///
/// Chords retain subpixel vertices. Each major-axis step distributes coverage
/// between the two neighboring pixels on the minor axis. When chords revisit
/// a pixel, use the maximum coverage for that pixel.
pub struct QuadBezierIntAa {
    walk: CurveWalk,
    pending: Option<PointAa>,
    endpoint: Option<Point>,
}

impl QuadBezierIntAa {
    /// Build a quadratic Bézier through endpoints `p0` and `p2` with control
    /// point `p1`.
    pub fn new(p0: Point, p1: Point, p2: Point) -> Self {
        Self {
            walk: CurveWalk::new(p0, p1, p2, true),
            pending: None,
            endpoint: Some(p2),
        }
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

#[cfg(any())]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn aliased_arch_is_connected_and_half_open() {
        let start = (-9, 0);
        let end = (7, 0);
        let points: Vec<_> = QuadBezierInt::new(start, (-1, 16), end).collect();

        assert_eq!(points.first(), Some(&start));
        assert_eq!(points.iter().map(|point| point.1).max(), Some(8));
        assert!(!points.contains(&end));
        for pair in points.windows(2) {
            assert!(pair[0].0.abs_diff(pair[1].0) <= 1);
            assert!(pair[0].1.abs_diff(pair[1].1) <= 1);
        }
    }

    #[test]
    fn aliased_straight_line_handles_full_range_coordinates() {
        let start = (isize::MIN, isize::MAX);
        let end = (isize::MAX - 1, isize::MAX);
        let mut line = QuadBezierInt::new(start, (-1, isize::MAX), end);

        assert_eq!(line.next(), Some(start));
        assert_eq!(line.next(), Some((isize::MIN + 1, isize::MAX)));
    }

    #[cfg(feature = "inclusive")]
    #[test]
    fn inclusive_point_curve_emits_one_pixel() {
        use crate::Inclusive;

        let point = (-1, 1);
        assert!(QuadBezierInt::new(point, point, point)
            .inclusive()
            .eq([point]));
    }

        #[test]
    fn antialiasing_splits_coverage_and_includes_endpoints() {
        let start = (0, 0);
        let end = (4, 2);
        let pixels: Vec<_> = QuadBezierIntAa::new(start, (2, 1), end).collect();

        assert_eq!(
            pixels,
            [
                (start, 255),
                ((1, 0), 127),
                ((1, 1), 128),
                ((2, 1), 255),
                ((3, 1), 127),
                ((3, 2), 128),
                (end, 255),
            ]
        );
    }

        #[test]
    fn antialiasing_keeps_subpixel_curve_vertices() {
        let start = (0, 0);
        let end = (2, 0);
        let pixels: Vec<_> = QuadBezierIntAa::new(start, (1, 1), end).collect();

        assert_eq!(
            pixels,
            [(start, 255), ((1, 0), 127), ((1, 1), 128), (end, 255)]
        );
    }
}
