//! The CORDIC: its accuracy against `f64`, and checksums of its results, so
//! that a change of a single bit shows.
use minimal_draw::cordic::{cos_sin_q15, cos_sin_q31, phase_modulus_q15, phase_modulus_q31};
use std::f64::consts::PI;

/// q1.15, a block a number: its one argument, `m` or `x`, `0x8000 + 40503 i`,
/// the other all 65536 values.
const COS_SIN_Q15: [u32; 34] = [
    0x406691ac, 0x4ddc5a35, 0xebe15cb7, 0xc418423f, 0x457ab377, 0x80b5c367, 0x852b038a, 0xc02058dc, 0x13f99e3a, 0xad6239d5, 0x10c4ccb7,
    0xa38d57f3, 0x2311bbba, 0xe62b5bc7, 0x0b594fb8, 0x30258d35, 0xfdc07572, 0xbaa6d345, 0xc93b6c80, 0x075f7600, 0x134b2e8b, 0x0a1a49c2,
    0x1e5ba9eb, 0x5c5d199e, 0x8617fc1a, 0xaca81b47, 0x76983735, 0x123d173f, 0x5ddc57cc, 0xd9b610a0, 0x72b7ac58, 0x3848108f, 0x11923eb1,
    0x621857a6,
];
const PHASE_MODULUS_Q15: [u32; 34] = [
    0xbe73c55b, 0x7a90af39, 0x67742507, 0x6df45d39, 0xce90b28a, 0x4578170d, 0x08cf7bcc, 0x7ef25201, 0x5ef8a14d, 0xf283384f, 0x9a19eace,
    0x0de239d6, 0xbb3185d0, 0x045e30a5, 0x8b1d94ea, 0x6eb1600a, 0xf70c5aac, 0x6dc79329, 0xb153abd0, 0x40e0219d, 0xaac13896, 0xe4485419,
    0x812af9e4, 0x17739acc, 0xb36e2383, 0x73be1632, 0xa22682c3, 0xc7bf2751, 0xd0c1da07, 0x2cd068d8, 0x95d967b7, 0x81dc5a10, 0x5f848261,
    0x9e2ea43c,
];

/// q1.31, first every pair of `EDGES`, then a number a block of 65536 random
/// pairs.
const COS_SIN_Q31: [u32; 17] = [
    0x4cf769c5, 0x70eb5fc5, 0xf8dc07c5, 0x87f758c5, 0x1a1ce6c5, 0x4853e1c5, 0xabd4abc5, 0x103906c5, 0x732ebdc5, 0x6792c5c5, 0xeb6e46c5,
    0x7033b9c5, 0x65770cc5, 0x493787c5, 0x8c865bc5, 0xdac338c5, 0x267e6bc5,
];
const PHASE_MODULUS_Q31: [u32; 17] = [
    0xb4d448c5, 0x772cb9c5, 0x9f67fdc5, 0x7313cac5, 0x21f851c5, 0x4a1e64c5, 0xef4adfc5, 0x0f50d8c5, 0x779a67c5, 0xe21ba5c5, 0xd2c09ac5,
    0xa9cef4c5, 0xee6078c5, 0xe7b0f7c5, 0xee5b7cc5, 0x3ef3ccc5, 0x55d0eac5,
];

const EDGES: [u32; 16] = [
    0, 0x100, 0xffffff00, 0x7f, 0x3fffffff, 0x40000000, 0x40000100, 0xc0000000, 0xbfffff00, 0x7fffffff, 0x7fffff00, 0x80000000, 0x80000100,
    0x5a827999, 0xa57d8667, 0x12345678,
];

/// FNV-1a, by words.
struct Sum(u32);

impl Sum {
    fn new() -> Self {
        Sum(0x811c9dc5)
    }

    fn add(&mut self, v: u32) {
        self.0 = (self.0 ^ v).wrapping_mul(16777619);
    }
}

fn check_q15(want: &[u32], f: impl Fn(i16, i16) -> (i16, i16)) {
    for (i, &want) in want.iter().enumerate() {
        let fixed = 0x8000u32.wrapping_add(i as u32 * 40503) as i16;
        let mut s = Sum::new();
        for a in 0..=65535u16 {
            let (p, q) = f(fixed, a as i16);
            s.add(p as u16 as u32 | (q as u16 as u32) << 16);
        }
        assert_eq!(s.0, want, "block {i}, {fixed}");
    }
}

fn check_q31(want: &[u32], f: impl Fn(i32, i32) -> (i32, i32)) {
    let mut s = Sum::new();
    let add = |s: &mut Sum, a: u32, b: u32| {
        let (p, q) = f(a as i32, b as i32);
        s.add(p as u32);
        s.add(q as u32);
    };
    for b in EDGES {
        for a in EDGES {
            add(&mut s, a, b);
        }
    }
    assert_eq!(s.0, want[0], "the edges");
    for (i, &want) in want[1..].iter().enumerate() {
        let mut z = (i as u32 + 1).wrapping_mul(0x9E3779B1) | 1;
        let mut random = || {
            z ^= z << 13;
            z ^= z >> 17;
            z ^= z << 5;
            z
        };
        let mut s = Sum::new();
        for _ in 0..65536 {
            let a = random();
            let b = random();
            add(&mut s, a, b);
        }
        assert_eq!(s.0, want, "block {i}");
    }
}

#[test]
fn cos_sin_checksums() {
    check_q15(&COS_SIN_Q15, |m, a| cos_sin_q15(a, m));
    check_q31(&COS_SIN_Q31, cos_sin_q31);
}

#[test]
fn phase_modulus_checksums() {
    check_q15(&PHASE_MODULUS_Q15, phase_modulus_q15);
    check_q31(&PHASE_MODULUS_Q31, phase_modulus_q31);
}

/// Two angles, in half turns, apart.
fn apart(a: f64, b: f64) -> f64 {
    ((a - b + 1.0).rem_euclid(2.0) - 1.0).abs()
}

/// A result against the exact one, 1.0 the largest number of the format.
fn off_q15(v: i16, want: f64) -> f64 {
    (v as f64 / 32768.0 - want.min(32767.0 / 32768.0)).abs()
}

fn off_q31(v: i32, want: f64) -> f64 {
    (v as f64 / 2f64.powi(31) - want.min(1.0 - 2f64.powi(-23))).abs()
}

#[test]
fn accuracy() {
    let (mut e15, mut e31, mut a15, mut a31, mut m15, mut m31) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    for a in i16::MIN..=i16::MAX {
        let t = a as f64 / 32768.0;
        let (c, s) = ((t * PI).cos(), (t * PI).sin());
        for m in [32767i16, 20000, 1000, -1000, -32767, -32768] {
            let l = m as f64 / 32768.0;
            let (x, y) = cos_sin_q15(a, m);
            e15 = e15.max(off_q15(x, l * c)).max(off_q15(y, l * s));
            let (x, y) = cos_sin_q31((a as i32) << 16, (m as i32) << 16);
            e31 = e31.max(off_q31(x, l * c)).max(off_q31(y, l * s));
        }
        let (x, y) = ((c * 30000.0) as i16, (s * 30000.0) as i16);
        let (t, l) = ((y as f64).atan2(x as f64) / PI, (x as f64).hypot(y as f64) / 32768.0);
        let (p, m) = phase_modulus_q15(x, y);
        a15 = a15.max(apart(p as f64 / 32768.0, t));
        m15 = m15.max((m as f64 / 32768.0 - l).abs());
        let (p, m) = phase_modulus_q31((x as i32) << 16, (y as i32) << 16);
        a31 = a31.max(apart(p as f64 / 2f64.powi(31), t));
        m31 = m31.max((m as f64 / 2f64.powi(31) - l).abs());
    }
    println!("q1.15, of 2^-15: cos, sin {:.2}, angle {:.2}, length {:.2}", e15 * 32768.0, a15 * 32768.0, m15 * 32768.0);
    println!("q1.31, bits: cos, sin {:.1}, angle {:.1}, length {:.1}", -e31.log2(), -a31.log2(), -m31.log2());
    let unit = 1.0 / 32768.0;
    assert!(e15 < 0.6 * unit && a15 < 1.1 * unit && m15 < 0.6 * unit);
    assert!(e31 < 2f64.powi(-18) && a31 < 2f64.powi(-18) && m31 < 2f64.powi(-18));
}

/// Every length at the quarter turns and the angles beside them, where the
/// core changes halves: a checksum an angle.
#[test]
fn quarter_turns_checksums() {
    const ANGLES: [i16; 12] = [-0x8000, -0x7fff, -0x4001, -0x4000, -0x3fff, -1, 0, 1, 0x3fff, 0x4000, 0x4001, 0x7fff];
    const WANT: [u32; 12] = [
        0x392c623a, 0xc5a3623a, 0x79bb7d1e, 0x18af9dc5, 0xc6366b16, 0x21639dc5, 0x051b9dc5, 0x5d1e9dc5, 0x826901b4, 0x84589dc5, 0xf198d9cc,
        0xef59623a,
    ];
    let got = ANGLES.map(|a| {
        let mut s = Sum::new();
        for m in i16::MIN..=i16::MAX {
            let (x, y) = cos_sin_q15(a, m);
            s.add(x as u16 as u32 | (y as u16 as u32) << 16);
        }
        s.0
    });
    assert_eq!(got, WANT, "{got:#010x?}");
}

/// From the angle to the vector and back, every angle, within a
/// unit at 32000, two at 10000.
#[test]
fn there_and_back() {
    for m in [32000i16, 10000] {
        for a in i16::MIN..=i16::MAX {
            let (x, y) = cos_sin_q15(a, m);
            let (b, l) = phase_modulus_q15(x, y);
            let off = b.wrapping_sub(a) as i32;
            // the shorter the vector, the coarser its own rounding
            assert!(off.abs() <= if m == 32000 { 1 } else { 2 }, "{a} at {m}: back {b}");
            assert!((l - m).abs() <= 1, "{a} at {m}: length {l}");
        }
    }
}

/// The angle of every short vector, up to 128 units each way: off by at most
/// `1 + 310 / length` units.
#[test]
fn short_vectors() {
    let mut worst = 0f64;
    for y in -128i16..=128 {
        for x in -128i16..=128 {
            if (x, y) == (0, 0) {
                continue;
            }
            let (fx, fy) = (x as f64, y as f64);
            let (a, l) = phase_modulus_q15(x, y);
            let off = 32768.0 * apart(a as f64 / 32768.0, fy.atan2(fx) / PI);
            worst = worst.max((off - 1.0) * fx.hypot(fy));
            assert!((l as f64 - fx.hypot(fy)).abs() < 0.7, "({x}, {y}): length {l}");
        }
    }
    println!("short vectors: off by at most 1 + {worst:.0} / length, of 2^-15");
    assert!(worst < 310.0);
}

/// Every pair of edge values, 0 and those around each power of 2, both signs,
/// against `f64`. The angle by how far it moves the point: a short vector's
/// is coarser.
#[test]
fn edges() {
    let around = |bits: u32| {
        let mut v = vec![0i32];
        for k in 0..bits {
            let p = 1i32.wrapping_shl(k);
            for d in -1..=1 {
                v.extend([p.wrapping_add(d), p.wrapping_neg().wrapping_add(d)]);
            }
        }
        v
    };
    let (mut e15, mut m15, mut a15) = (0f64, 0f64, 0f64);
    for a in around(16).into_iter().map(|v| v as i16) {
        for b in around(16).into_iter().map(|v| v as i16) {
            let (fa, fb) = (a as f64 / 32768.0, b as f64 / 32768.0);
            let (x, y) = cos_sin_q15(a, b);
            e15 = e15.max(off_q15(x, fb * (fa * PI).cos())).max(off_q15(y, fb * (fa * PI).sin()));
            let (p, m) = phase_modulus_q15(a, b);
            m15 = m15.max(off_q15(m, fa.hypot(fb)));
            a15 = a15.max((apart(p as f64 / 32768.0, fb.atan2(fa) / PI) - 1.0 / 32768.0) * PI * fa.hypot(fb));
        }
    }
    let (mut e31, mut m31, mut a31) = (0f64, 0f64, 0f64);
    let one = 2f64.powi(31);
    for a in around(32) {
        for b in around(32) {
            let (fa, fb) = (a as f64 / one, b as f64 / one);
            let (x, y) = cos_sin_q31(a, b);
            e31 = e31.max(off_q31(x, fb * (fa * PI).cos())).max(off_q31(y, fb * (fa * PI).sin()));
            let (p, m) = phase_modulus_q31(a, b);
            m31 = m31.max(off_q31(m, fa.hypot(fb)));
            a31 = a31.max(apart(p as f64 / one, fb.atan2(fa) / PI) * PI * fa.hypot(fb));
        }
    }
    println!("edges, q1.15, of 2^-15: cos, sin {:.2}, length {:.2}, angle {:.3}", e15 * 32768.0, m15 * 32768.0, a15 * 32768.0);
    println!("edges, q1.31, bits: cos, sin {:.1}, length {:.1}, angle {:.1}", -e31.log2(), -m31.log2(), -a31.log2());
    let unit = 1.0 / 32768.0;
    assert!(e15 < 0.6 * unit && m15 < 0.6 * unit && a15 < 0.05 * unit);
    assert!(e31 < 2f64.powi(-18) && m31 < 2f64.powi(-18) && a31 < 2f64.powi(-18));
}

/// 45 degrees, the axes, a full length turned to the other side, and
/// `(0, 0)`.
#[test]
fn known_points() {
    assert_eq!(cos_sin_q15(0, 16384), (16384, 0));
    assert_eq!(cos_sin_q15(0x4000, 16384), (0, 16384));
    assert_eq!(cos_sin_q15(-0x8000, 16384), (-16384, 0));
    assert_eq!(phase_modulus_q15(10000, 10000), (0x2000, 14142));
    assert_eq!(cos_sin_q15(-0x8000, -0x8000), (32767, 0));
    assert_eq!(cos_sin_q31(i32::MIN, i32::MIN).0, 0x7fffff00);
    assert_eq!(phase_modulus_q15(0, 0), (0, 0));
    assert_eq!(phase_modulus_q31(0, 0), (0, 0));
}
