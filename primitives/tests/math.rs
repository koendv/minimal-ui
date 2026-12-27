//! The integer math: the square roots against floating point; the sine
//! table against sin × 32768 rounded, every quarter degree against the
//! exact sine; cos as the sine shifted.
use primitives::math::{ONE, cos, isqrt, isqrt64, sin};

#[test]
fn square_roots() {
    for n in (0..1u32 << 20).chain((0..4096).map(|k| u32::MAX - k)).chain((1..65536u32).map(|k| k * k)) {
        let r = isqrt(n) as u64;
        assert!(r * r <= n as u64 && (r + 1) * (r + 1) > n as u64, "{n}");
    }
    for n in (0..1u64 << 16).map(|k| k * 0x9E37_79B9_7F4A_7C15 >> 8) {
        let r = isqrt64(n) as u128;
        assert!(r * r <= n as u128 && (r + 1) * (r + 1) > n as u128, "{n}");
    }
}

#[test]
fn sines() {
    // the table: whole degrees exact to the rounding
    for d in 0..=90 {
        let exact = ((d as f64).to_radians().sin() * ONE as f64).round() as i32;
        assert_eq!(sin(4 * d), exact, "{d}°");
    }
    // every quarter degree, all turns: within 2 of the exact sine
    let mut worst = 0.0f64;
    for q in -1440..2 * 1440 {
        let exact = (q as f64 / 4.0).to_radians().sin() * ONE as f64;
        worst = worst.max((sin(q) as f64 - exact).abs());
        assert_eq!(cos(q), sin(q + 360));
    }
    println!("sin: worst {worst:.2} of {ONE}: {:.4} pixel at a radius of 120", worst / ONE as f64 * 120.0);
    assert!(worst <= 2.0);
}
