//! The three word sizes against the original (a copy in
//! original/integer_bezier.rs): i128 and i64 the same points, in the same
//! order; i32 the pixels compared. `cargo test --release -- --nocapture`.
use original::{QuadBezierInt, QuadBezierIntAa};
use primitives::bezier::{draw, w32, w64, w128};

/// The original's types, at its crate root.
type Point = (isize, isize);
type PointAa = (Point, u8);

#[path = "original/integer_bezier.rs"]
#[allow(dead_code)]
mod original;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: isize) -> isize {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as isize
    }
}

/// Curves of a screen of 240 x 240, the control point up to a screen
/// beyond it.
fn curves() -> Vec<[(isize, isize); 3]> {
    let mut g = Rng(5);
    (0..2000)
        .map(|k| {
            let s = if k % 4 == 0 { 30 } else { 240 };
            let o = (g.next(240), g.next(240));
            let p = |g: &mut Rng| (o.0 + g.next(2 * s) - s, o.1 + g.next(2 * s) - s);
            let (a, c) = (p(&mut g), p(&mut g));
            let b = (o.0 + g.next(4 * s) - 2 * s, o.1 + g.next(4 * s) - 2 * s);
            [a, b, c]
        })
        .collect()
}

#[test]
fn i128_and_i64_same_points() {
    for [a, b, c] in curves() {
        assert!(QuadBezierInt::new(a, b, c).eq(w128::QuadBezierInt::new(a, b, c)), "{a:?} {b:?} {c:?}");
        assert!(QuadBezierIntAa::new(a, b, c).eq(w128::QuadBezierIntAa::new(a, b, c)), "{a:?} {b:?} {c:?}");
        assert!(QuadBezierInt::new(a, b, c).eq(w64::QuadBezierInt::new(a, b, c)), "{a:?} {b:?} {c:?}");
        assert!(QuadBezierIntAa::new(a, b, c).eq(w64::QuadBezierIntAa::new(a, b, c)), "{a:?} {b:?} {c:?}");
    }
}

#[test]
fn i32_pixels() {
    let (w, h) = (240usize, 240usize);
    for aa in [false, true] {
        let (mut differ, mut px, mut most, mut curves_d, mut same_order) = (0u64, 0u64, 0i32, 0u32, 0u32);
        for [a, b, c] in curves() {
            let mut f0 = vec![0u8; w * h];
            let mut f2 = vec![0u8; w * h];
            draw(0, a, b, c, aa, &mut f0, w, h, 1);
            draw(2, a, b, c, aa, &mut f2, w, h, 1);
            let mut d = false;
            for (x, y) in f0.iter().zip(&f2) {
                px += (*x | *y != 0) as u64;
                if x != y {
                    differ += 1;
                    d = true;
                    most = most.max(((*x & 15) as i32 - (*y & 15) as i32).abs());
                }
            }
            curves_d += d as u32;
            same_order += if aa { QuadBezierIntAa::new(a, b, c).eq(w32::QuadBezierIntAa::new(a, b, c)) } else { QuadBezierInt::new(a, b, c).eq(w32::QuadBezierInt::new(a, b, c)) } as u32;
        }
        println!("i32, {}: {differ} of {px} pixels differ, by up to {most} level(s); {curves_d} of 2000 curves differ; {same_order} the same points",
            if aa { "anti-aliased" } else { "aliased" });
    }
}
