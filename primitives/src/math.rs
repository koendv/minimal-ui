//! Integer math: the square root, the sine and cosine, the atan2.

/// floor(sqrt(n)), bit by bit: no multiply, no division.
pub fn isqrt(mut n: u32) -> u32 {
    let (mut r, mut b) = (0u32, 1u32 << 30);
    while b > n {
        b >>= 2;
    }
    while b != 0 {
        if n >= r + b {
            n -= r + b;
            r = (r >> 1) + b;
        } else {
            r >>= 1;
        }
        b >>= 2;
    }
    r
}

/// floor(sqrt(n)) of a u64, bit by bit.
pub fn isqrt64(mut n: u64) -> u64 {
    let (mut r, mut b) = (0u64, 1u64 << 62);
    while b > n {
        b >>= 2;
    }
    while b != 0 {
        if n >= r + b {
            n -= r + b;
            r = (r >> 1) + b;
        } else {
            r >>= 1;
        }
        b >>= 2;
    }
    r
}

/// The scale of [`sin`] and [`cos`]: 1.0 is 32768.
pub const ONE: i32 = 32768;

/// sin of 0 to 90 degrees by whole degrees, times 32768, rounded: the
/// values of LVGL's `sin0_90_table` (lv_math.c).
const SIN90: [u16; 91] = [
    0, 572, 1144, 1715, 2286, 2856, 3425, 3993, 4560, 5126, 5690, 6252, 6813, 7371, 7927, 8481, 9032, 9580, 10126, 10668, 11207,
    11743, 12275, 12803, 13328, 13848, 14365, 14876, 15384, 15886, 16384, 16877, 17364, 17847, 18324, 18795, 19261, 19720, 20174,
    20622, 21063, 21498, 21926, 22348, 22763, 23170, 23571, 23965, 24351, 24730, 25102, 25466, 25822, 26170, 26510, 26842, 27166,
    27482, 27789, 28088, 28378, 28660, 28932, 29197, 29452, 29698, 29935, 30163, 30382, 30592, 30792, 30983, 31164, 31336, 31499,
    31651, 31795, 31928, 32052, 32166, 32270, 32365, 32449, 32524, 32588, 32643, 32688, 32723, 32748, 32763, 32768,
];

/// sin of `q` quarter degrees (any integer), times [`ONE`]: the table by
/// whole degrees, the quarters between by linear interpolation, rounded.
pub fn sin(q: i32) -> i32 {
    let q = q.rem_euclid(1440);
    // to 0..=360 quarters of the first quadrant, and the sign
    let (a, neg) = match q {
        0..=360 => (q, false),
        361..=720 => (720 - q, false),
        721..=1080 => (q - 720, true),
        _ => (1440 - q, true),
    };
    let (d, f) = ((a >> 2) as usize, a & 3);
    let s0 = SIN90[d] as i32;
    let v = if f == 0 { s0 } else { s0 + (((SIN90[d + 1] as i32 - s0) * f + 2) >> 2) };
    if neg { -v } else { v }
}

/// cos of `q` quarter degrees, times [`ONE`].
pub fn cos(q: i32) -> i32 {
    sin(q + 360)
}

/// Angles of [`atan2`]: 1/16 degree.
pub const DEG: i32 = 16;
/// A full turn in 1/16 degree.
pub const FULL: i32 = 360 * DEG;

/// The screen angle of (x, y), y down, in 1/16 degree, 0 to 5759: octants
/// and atan t ≈ 45t + 15.66 t(1 - t) degrees (within 0.35°); one division.
pub fn atan2(y: i32, x: i32) -> i32 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0 && ay == 0 {
        return 0;
    }
    let (mn, mx) = if ax >= ay { (ay, ax) } else { (ax, ay) };
    let t = ((mn as i64) << 15) / mx as i64; // Q15, 0..=1
    let a = ((720 * t + (((250 * t) >> 15) * ((1 << 15) - t))) >> 15) as i32;
    let mut a = if ax >= ay { a } else { 90 * DEG - a };
    if x < 0 {
        a = 180 * DEG - a;
    }
    if y < 0 {
        a = FULL - a;
    }
    a % FULL
}
