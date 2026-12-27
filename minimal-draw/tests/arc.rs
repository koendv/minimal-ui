//! The arc: the full ring against the per-pixel levels at 4 and 8 bpp, the
//! error against an exact annulus, clipping (the primitives' test of
//! `WuRing`); arcs against the per-pixel levels; in strips of 1, 5 and 16
//! rows. `cargo test --release --test arc -- --nocapture`.
use minimal_draw::arc::Arc;
use minimal_draw::ink::{Frame, Ink, get, row_bytes};

const W: usize = 96;
const H: usize = 96;
const WI: i32 = W as i32;
const HI: i32 = H as i32;

/// The ink of the tests: index 1 level 3, 2 level 2, 3 level 1.
const INK: Ink = Ink::aa(1);

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// The levels of a frame drawn in `INK` over the background 0.
fn levels<const BPP: u32>(buf: &[u8]) -> Vec<u8> {
    let s = row_bytes::<BPP>(W);
    (0..W * H)
        .map(|p| {
            let i = get::<BPP>(&buf[(p / W) * s..], p % W);
            if i == 0 { 0 } else { 4 - i }
        })
        .collect()
}

fn whole<const BPP: u32>(a: &Arc) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    a.draw(&mut Frame::<BPP, W, H>::new(&mut buf), &INK);
    buf
}

/// The strips cover the frame's rows and the rest of the last strip.
fn strips<const BPP: u32, const S: usize>(a: &Arc) -> Vec<u8> {
    let n = H.div_ceil(S);
    let mut buf = vec![0u8; n * Frame::<BPP, W, S>::LEN];
    for (k, b) in buf.chunks_mut(Frame::<BPP, W, S>::LEN).enumerate() {
        a.draw(&mut Frame::<BPP, W, S>::strip(b, (k * S) as i32), &INK);
    }
    buf.truncate(Frame::<BPP, W, H>::LEN);
    buf
}

/// The frame at `BPP` the levels of `direct`, every pixel.
fn check<const BPP: u32>(a: &Arc, what: &str) {
    let got = levels::<BPP>(&whole::<BPP>(a));
    let diff: Vec<_> = (0..W * H)
        .filter(|&j| got[j] != a.direct((j % W) as i32, (j / W) as i32))
        .map(|j| (j % W, j / W, got[j], a.direct((j % W) as i32, (j / W) as i32)))
        .take(8)
        .collect();
    assert!(diff.is_empty(), "bpp {BPP}, {what}: (x, y, drawn, direct) {diff:?}");
}

/// The fraction of pixel (x, y) inside the annulus, 16 × 16 samples.
fn exact(cx: f64, cy: f64, ri: f64, ro: f64, x: usize, y: usize) -> f64 {
    let mut n = 0;
    for j in 0..16 {
        for i in 0..16 {
            let px = x as f64 + (i as f64 + 0.5) / 16.0 - cx;
            let py = y as f64 + (j as f64 + 0.5) / 16.0 - cy;
            let d2 = px * px + py * py;
            n += (d2 < ro * ro && d2 >= ri * ri) as u32;
        }
    }
    n as f64 / 256.0
}

/// The full ring: the frame the levels of `direct` at 8 and 4 bpp; the
/// error against an exact annulus; clipped at the four edges.
#[test]
fn rings() {
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0, 0u32);
    for r in [1, 2, 3, 4, 6, 10, 20, 40] {
        for w in 1..=9 {
            for par in 0..2 {
                let (cx2, cy2) = (2 * (WI / 2) + par, 2 * (HI / 2) + par);
                let g = Arc::ring(cx2, cy2, r, w);
                check::<8>(&g, &format!("ring r {r} w {w} par {par}"));
                check::<4>(&g, &format!("ring r {r} w {w} par {par}"));
                let img = levels::<8>(&whole::<8>(&g));
                let (ro, ri) = (r as f64 + w as f64 / 2.0, (r as f64 - w as f64 / 2.0).max(0.0));
                for y in 0..H {
                    for x in 0..W {
                        let e = exact(cx2 as f64 / 2.0, cy2 as f64 / 2.0, ri, ro, x, y) * 15.0;
                        let got = img[y * W + x] as f64 * 5.0;
                        if (e > 0.0 && e < 15.0) || (got > 0.0 && got < 15.0) {
                            if r >= 3 {
                                worst = worst.max((got - e).abs());
                            }
                            sum += (got - e).abs();
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    println!("the ring against an exact annulus, levels of 15, edge pixels {n}: worst {worst:.2} (r >= 3), mean {:.2}", sum / n as f64);
    for c in 0..4 {
        let cx2 = if c & 1 != 0 { 2 * WI - 11 } else { 9 };
        let cy2 = if c & 2 != 0 { 2 * HI - 7 } else { 5 };
        let g = Arc::ring(cx2, cy2, 30, 5);
        check::<8>(&g, &format!("clipped, case {c}"));
        check::<4>(&g, &format!("clipped, case {c}"));
    }
}

/// Arcs: centres on pixel centres and corners, off the frame too; radii 1
/// to 45, widths 1 to 12, discs among them; directions random, the same
/// twice, opposite, of length 0; quarter, half and three-quarter turns, the
/// dial's 135° start.
fn arcs() -> Vec<(String, Arc)> {
    let mut g = Rng(7);
    let mut v = Vec::new();
    for k in 0..1500 {
        let (cx2, cy2) = (g.next(2 * WI + 40) - 20, g.next(2 * HI + 40) - 20);
        let (r, w) = (1 + g.next(45), 1 + g.next(12));
        let (sx, sy) = (g.next(41) - 20, g.next(41) - 20);
        let (ex, ey) = match k % 10 {
            0 => (sx, sy),
            1 => (-sx, -sy),
            2 => (2 * sx, 2 * sy),
            3 => (sx + g.next(3) - 1, sy + g.next(3) - 1),
            _ => (g.next(41) - 20, g.next(41) - 20),
        };
        v.push((format!("arc {k}: {cx2} {cy2} r {r} w {w} ({sx}, {sy}) to ({ex}, {ey})"), Arc::new(cx2, cy2, r, w, sx, sy, ex, ey)));
    }
    for (sx, sy, ex, ey) in
        [(1, 0, 0, 1), (1, 0, -1, 0), (1, 0, 0, -1), (0, -1, 1, 0), (-1, 1, 1, 1), (-1, 1, 0, -1), (-1, 1, 1, -1), (3, 7, 7, 3)]
    {
        for (r, w) in [(10, 2), (30, 5), (40, 12), (20, 40)] {
            v.push((format!("({sx}, {sy}) to ({ex}, {ey}), r {r} w {w}"), Arc::new(97, 97, r, w, sx, sy, ex, ey)));
            v.push((format!("({sx}, {sy}) to ({ex}, {ey}), r {r} w {w}, a corner"), Arc::new(96, 96, r, w, sx, sy, ex, ey)));
        }
    }
    v
}

#[test]
fn arcs_direct() {
    let mut lit = [0usize; 4];
    for (what, a) in arcs() {
        check::<8>(&a, &what);
        check::<4>(&a, &what);
        for y in 0..HI {
            for x in 0..WI {
                lit[a.direct(x, y) as usize] += 1;
            }
        }
    }
    assert!(lit[1] > 10_000 && lit[2] > 10_000 && lit[3] > 100_000, "{lit:?}");
}

/// In strips of 1, 5 and 16 rows, the screen's coordinates: the same bytes
/// as the whole frame, rings, and arcs with `arcs`.
fn strips_at<const BPP: u32>(arcs: bool) {
    let mut all = if arcs { self::arcs() } else { Vec::new() };
    for (r, w) in [(1, 1), (10, 2), (30, 5), (45, 12), (20, 40)] {
        all.push((format!("ring r {r} w {w}"), Arc::ring(97, 95, r, w)));
    }
    for (what, a) in all.iter().step_by(if arcs { 3 } else { 1 }) {
        let full = whole::<BPP>(a);
        assert_eq!(strips::<BPP, 1>(a), full, "bpp {BPP}, {what}, strips of 1");
        assert_eq!(strips::<BPP, 5>(a), full, "bpp {BPP}, {what}, strips of 5");
        assert_eq!(strips::<BPP, 16>(a), full, "bpp {BPP}, {what}, strips of 16");
    }
}

#[test]
fn ring_strips() {
    strips_at::<8>(false);
    strips_at::<4>(false);
}

#[test]
fn arc_strips() {
    strips_at::<8>(true);
    strips_at::<4>(true);
}

/// The level of pixel (x, y) by its four samples, counted apart from
/// `direct`: inside the ring and at an angle, clockwise from +X, y down, in
/// [s, e); in quarter pixels from the centre.
#[allow(clippy::too_many_arguments)]
fn by_angle(cx2: i32, cy2: i32, r: i32, w: i32, s: (i32, i32), e: (i32, i32), x: i32, y: i32) -> u8 {
    let angle = |v: (i32, i32)| {
        let a = (v.1 as f64).atan2(v.0 as f64);
        if a < 0.0 { a + std::f64::consts::TAU } else { a }
    };
    let (qo, qi) = (2 * (2 * r + w), 2 * (2 * r - w));
    let (a0, a1) = (angle(s), angle(e));
    let mut n = 0;
    for v in [(1, 1), (3, 1), (1, 3), (3, 3)] {
        let p = (4 * x + v.0 - 2 * cx2, 4 * y + v.1 - 2 * cy2);
        let d = p.0 * p.0 + p.1 * p.1;
        let a = angle(p);
        let cut = if a0 < a1 { a0 <= a && a < a1 } else { a0 <= a || a < a1 };
        n += (d <= qo * qo && (qi <= 0 || d > qi * qi) && cut) as usize;
    }
    [0, 1, 2, 2, 3][n]
}

/// Half turns, the end opposite the start, samples on the lines among
/// them: a sample on the start's line inside, on the end's outside, as at
/// every other sweep; the two halves of a ring cover each sample once.
#[test]
fn half_turns() {
    for s in [(1, 1), (-1, -1), (2, 1), (1, 0), (-1, 0), (0, 1), (0, -1), (3, -2), (-1, 1)] {
        for (r, w) in [(10, 4), (10, 5), (25, 2), (6, 12)] {
            for (cx2, cy2) in [(96, 96), (97, 97), (96, 97)] {
                let e = (-s.0, -s.1);
                let a = Arc::new(cx2, cy2, r, w, s.0, s.1, e.0, e.1);
                let b = Arc::new(cx2, cy2, r, w, e.0, e.1, s.0, s.1);
                let (la, lb) = (levels::<8>(&whole::<8>(&a)), levels::<8>(&whole::<8>(&b)));
                for y in 0..HI {
                    for x in 0..WI {
                        let p = (y * WI + x) as usize;
                        let what = format!("{s:?} to {e:?}, r {r} w {w}, centre {cx2} {cy2}, pixel ({x}, {y})");
                        assert_eq!(la[p], by_angle(cx2, cy2, r, w, s, e, x, y), "{what}");
                        assert_eq!(lb[p], by_angle(cx2, cy2, r, w, e, s, x, y), "{what}, the other half");
                    }
                }
            }
        }
    }
}
