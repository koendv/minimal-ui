//! A CORDIC in software, for an MCU without one in hardware: cosine and sine,
//! and back, angle and length. Integer only, by shifts and additions, in two
//! formats: 16 bits, q1.15, and 32 bits, q1.31.
//!
//! Typical uses: a gauge, from the angle of the needle to its vector,
//! [`cos_sin_q15`]; touch, a finger dragged along an arc, from its vector to
//! the angle, [`phase_modulus_q15`]. In pixels, shifted left 4 for a
//! sixteenth of a pixel, up to 2047:
//!
//! ```
//! # use minimal_draw::cordic::{cos_sin_q15, phase_modulus_q15};
//! // the tip of a needle of 100 pixels at 45°, clockwise from 3 o'clock
//! let (x, y) = cos_sin_q15(0x2000, 100 << 4);
//! assert_eq!(((x + 8) >> 4, (y + 8) >> 4), (71, 71));
//! // a finger 71 pixels right of the centre and 71 below it
//! let (angle, _) = phase_modulus_q15(71 << 4, 71 << 4);
//! assert_eq!(angle, 0x2000);
//! ```
//!
//! A number is a fraction of full scale, -1.0 up to just below 1.0. An angle
//! is in half turns: -1.0 is -180°, 0.5 is 90°; as an integer it wraps, a
//! full turn all its values. With `y` down, as on a panel, angles run
//! clockwise.
//!
//! Both formats around one core of 24 bits, 20 steps. Of an argument in q1.31
//! the high 24 bits count; of a result the low 8 bits are 0.
//!
//! Not all the bits of a result in q1.31 are correct: of cosine and sine
//! about 18, of the angle and the length of a long vector 19; of a short
//! vector's angle fewer. In q1.15 all but the last, by the rounding; of a
//! short vector's angle fewer: off by up to `1 + 310 / length` units.
//!
//! Tuned for the Cortex-M0+, for RISC-V too: one branch a step. The
//! `black_box(())` in one arm is no instruction and changes no result; it
//! keeps the arms apart, where the compiler may merge them into sums with
//! chosen signs, more branches on a processor without conditional
//! instructions. The steps written out, each shift by a constant, are faster,
//! but three times the flash.
use core::hint::black_box;

/// `atan(2^-i)`, a half turn `1 << 24`.
const ATAN: [i32; 20] =
    [4194304, 2476042, 1308273, 664100, 333339, 166832, 83436, 41721, 20861, 10430, 5215, 2608, 1304, 652, 326, 163, 81, 41, 20, 10];

/// The largest and the smallest number of 24 bits.
const MAX: i32 = 0x7f_ffff;
const MIN: i32 = -0x80_0000;

/// `m cos(angle)` and `m sin(angle)`, in q1.15.
pub fn cos_sin_q15(angle: i16, m: i16) -> (i16, i16) {
    let (x, y) = rotate((angle as i32) << 9, scale((m as i32) << 8));
    (round(x), round(y))
}

/// `m cos(angle)` and `m sin(angle)`, in q1.31.
pub fn cos_sin_q31(angle: i32, m: i32) -> (i32, i32) {
    let (x, y) = rotate((angle >> 8) << 1, scale(m >> 8));
    (x << 8, y << 8)
}

/// The angle of the point `(x, y)` and its distance from `(0, 0)`, in q1.15.
/// A distance of 1.0 or more: the largest number. The angle of `(0, 0)` is 0.
pub fn phase_modulus_q15(x: i16, y: i16) -> (i16, i16) {
    let (a, m) = vector(scale((x as i32) << 8), scale((y as i32) << 8));
    (round(a), round(m))
}

/// The angle of the point `(x, y)` and its distance from `(0, 0)`, in q1.31.
/// A distance of 1.0 or more: the largest number. The angle of `(0, 0)` is 0.
pub fn phase_modulus_q31(x: i32, y: i32) -> (i32, i32) {
    let (a, m) = vector(scale(x >> 8), scale(y >> 8));
    (a << 8, m << 8)
}

/// 24 bits to 16, rounded.
#[inline(always)]
fn round(v: i32) -> i16 {
    let v = (v + 128) >> 8;
    if v > 32767 { 32767 } else { v as i16 }
}

/// `v` of 24 bits times what the steps lengthen it by, inverted:
/// `(v * 0x4DBA76) >> 23`, 0.60725, exactly, by shifts and additions, from the
/// lowest digit up: 2^22 + 2^20 - 2^17 - 2^14 - 2^11 + 2^9 + 2^7 - 2^3 - 2^1.
#[inline(always)]
fn scale(v: i32) -> i32 {
    let mut r = (-v >> 2) - v;
    r = (r >> 4) + v;
    r = (r >> 2) + v;
    r = (r >> 2) - v;
    r = (r >> 3) - v;
    r = (r >> 3) - v;
    r = (r >> 3) + v;
    r = (r >> 2) + v;
    r >> 1
}

/// Step `i`, towards `z` 0.
#[inline(always)]
fn turn(i: usize, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    let (xs, ys) = (x >> i, y >> i);
    if z >= 0 {
        (x - ys, y + xs, z - ATAN[i])
    } else {
        black_box(());
        (x + ys, y - xs, z + ATAN[i])
    }
}

/// Step `i`, towards `y` 0.
#[inline(always)]
fn level(i: usize, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    let (xs, ys) = (x >> i, y >> i);
    if y >= 0 {
        (x + ys, y - xs, z + ATAN[i])
    } else {
        black_box(());
        (x - ys, y + xs, z - ATAN[i])
    }
}

/// `(x, 0)`, scaled, turned by `z`, a half turn `1 << 24`. The steps reach a
/// quarter turn to either side: the left half as the right, turned by a half.
fn rotate(z: i32, x: i32) -> (i32, i32) {
    let left = !(-0x80_0000..0x80_0000).contains(&z);
    let mut z = if !left {
        z
    } else if z < 0 {
        z + 0x100_0000
    } else {
        z - 0x100_0000
    };
    let (mut x, mut y) = (x, 0);
    let mut i = 0;
    while i < ATAN.len() {
        (x, y, z) = turn(i, x, y, z);
        i += 1;
    }
    let _ = z;
    (half_turn(x, left), half_turn(y, left))
}

/// Negated for the left half, and within 24 bits.
#[inline(always)]
fn half_turn(v: i32, left: bool) -> i32 {
    let v = if left { -v } else { v };
    v.clamp(MIN, MAX)
}

/// The angle and the length of `(x, y)`, scaled, in 24 bits.
fn vector(x: i32, y: i32) -> (i32, i32) {
    // no direction: the steps would give an arbitrary angle
    if x == 0 && y == 0 {
        return (0, 0);
    }
    let left = x < 0;
    let (mut x, mut y, mut z) = if left { (-x, -y, 0) } else { (x, y, 0) };
    let mut i = 0;
    while i < ATAN.len() {
        (x, y, z) = level(i, x, y, z);
        i += 1;
    }
    let _ = y;
    z >>= 1;
    // a half turn, one short of 1.0, to stay within 24 bits
    if left {
        z += if z < 0 { MAX } else { -MAX };
    }
    (z, if x > MAX { MAX } else { x })
}

#[cfg(test)]
mod tests {
    use super::scale;

    /// Every value of 24 bits, against the product in one piece.
    #[test]
    fn scale_every_value() {
        for v in super::MIN..=super::MAX {
            assert_eq!(scale(v) as i64, (v as i64 * 0x4DBA76) >> 23, "{v}");
        }
    }
}
