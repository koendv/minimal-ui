// SPDX-License-Identifier: MIT
// After nano9_raster's src/celis.rs, Copyright (c) Marc Brinkmann, Shane
// Celis, MIT; the corners by the true width and the frame buffer added.

//! Celis's anti-aliased thick line (nano9_raster, `celis::ThickLineFillAa`),
//! integer only, into a frame buffer of a byte a pixel (the colour pair in
//! the high nibble, the level, 0 to 3, in the low), as the line module.
//!
//! The box: the four corners, the ends' spokes `half = wd / 2` off the
//! line, at the start and at the end (pixels, inclusive). Its rows filled
//! by [`Spanner`] between the two chains of Bresenham lines from the lowest
//! corner to the highest; then the four edges by Zingl's anti-aliased
//! [`LineAa`], biased outward, each pixel the larger level.
//!
//! The corners two ways ([`Width`]):
//! - `Steps`, as nano9_raster: `half` steps along a Bresenham line across
//!   the line; a step is √2 on a diagonal, the line thicker at 45°.
//! - `True`: `half` pixels across, `round(half · (dy, -dx) / L)`, `L` by an
//!   integer square root (to 1/16), a rounded division.
//!
//! The original takes the width as `f32` and uses it once, `(wd / 2.0) as
//! isize`; here an integer, the same for every whole width.
use crate::math::isqrt64 as isqrt;
use crate::pixel::put_cov;
use nano9_raster::{Inclusive, Line, LineAa, Point, Spanner};

/// The corners' rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    /// as nano9_raster: steps along a Bresenham line across
    Steps,
    /// the distance across, rounded to pixels
    True,
}

fn offset(p: Point, dir: Point, steps: isize) -> Point {
    if steps <= 0 || (dir.0 == 0 && dir.1 == 0) {
        return p;
    }
    let target = (p.0 + dir.0, p.1 + dir.1);
    Line::new(p, target).nth(steps as usize).unwrap_or(target)
}

/// n / d rounded, d > 0.
fn div_round(n: i64, d: i64) -> i64 {
    if n >= 0 { (2 * n + d) / (2 * d) } else { -((-2 * n + d) / (2 * d)) }
}

/// The corners a, b, c, d in cycle order: the spoke at `start`, then the
/// spoke at `end`; a and d on the `(dy, -dx)` side.
pub fn corners(start: Point, end: Point, wd: isize, width: Width) -> [Point; 4] {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let half = wd.abs() / 2;
    match width {
        Width::Steps => [
            offset(start, (dy, -dx), half),
            offset(start, (-dy, dx), half),
            offset(end, (-dy, dx), half),
            offset(end, (dy, -dx), half),
        ],
        Width::True => {
            let l2 = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
            if l2 == 0 || half == 0 {
                return [start, start, end, end];
            }
            let l16 = isqrt((l2 as u64) << 8) as i64;
            let ox = div_round(16 * half as i64 * dy as i64, l16) as isize;
            let oy = div_round(-16 * half as i64 * dx as i64, l16) as isize;
            [(start.0 + ox, start.1 + oy), (start.0 - ox, start.1 - oy), (end.0 - ox, end.1 - oy), (end.0 + ox, end.1 + oy)]
        }
    }
}

/// The corners rotated: a the least (y, x), c the greatest.
fn min_max(v: [Point; 4]) -> [Point; 4] {
    let mut i = 0;
    for j in 1..4 {
        if (v[j].1, v[j].0) < (v[i].1, v[i].0) {
            i = j;
        }
    }
    [v[i], v[(i + 1) % 4], v[(i + 2) % 4], v[(i + 3) % 4]]
}

/// The line from `start` to `end`, `wd` wide, into `buf`, rows of `stride`
/// bytes, `height` rows; clipped.
#[allow(clippy::too_many_arguments)]
pub fn draw(start: Point, end: Point, wd: isize, width: Width, buf: &mut [u8], stride: usize, height: isize, pair: u8) {
    let v = corners(start, end, wd, width);
    let [a, b, c, d] = min_max(v);
    let full = (pair << 4) | 3;
    for s in Spanner::new(Line::new(a, b).chain(Line::new(b, c).inclusive()), Line::new(a, d).chain(Line::new(d, c).inclusive())) {
        if s.y < 0 || s.y >= height {
            continue;
        }
        let x0 = s.x0.max(0);
        let x1 = s.x1.min(stride as isize - 1);
        if x0 <= x1 {
            let o = s.y as usize * stride;
            buf[o + x0 as usize..=o + x1 as usize].fill(full);
        }
    }
    let edges = LineAa::new(v[0], v[1])
        .bias(true)
        .inclusive()
        .chain(LineAa::new(v[1], v[2]).bias(true).inclusive().skip(1))
        .chain(LineAa::new(v[2], v[3]).bias(true).inclusive().skip(1))
        .chain(LineAa::new(v[3], v[0]).bias(true).inclusive().skip(1));
    for ((x, y), cov) in edges {
        put_cov(buf, stride, height as usize, x, y, pair, cov);
    }
}
