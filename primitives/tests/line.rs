//! The thick line: `rows`, `cols` and `draw` against the per-pixel levels, exactly; Murphy's
//! walk against the same, its missing pixels counted; the levels against
//! the exact area of the rectangle. `cargo test --release --features
//! levels3 --test line -- --nocapture`.
use primitives::line::Line;

const W: i32 = 96;
const H: i32 = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// Lines: end points anywhere, off the screen too, on pixel centres or
/// corners; widths 1 to 16.
fn lines() -> Vec<(i32, i32, i32, i32, i32)> {
    let mut g = Rng(7);
    let mut v = Vec::new();
    for k in 0..3000 {
        let (ax, ay) = (g.next(2 * W + 40) - 20, g.next(2 * H + 40) - 20);
        let (bx, by) = if k % 3 == 0 {
            // short ones
            (ax + g.next(21) - 10, ay + g.next(21) - 10)
        } else {
            (g.next(2 * W + 40) - 20, g.next(2 * H + 40) - 20)
        };
        let (ax, ay, bx, by) = if k % 2 == 0 { (ax | 1, ay | 1, bx | 1, by | 1) } else { (ax, ay, bx, by) };
        v.push((ax, ay, bx, by, 1 + g.next(16)));
    }
    // axis-parallel and diagonal ones
    for w in [1, 2, 3, 8, 16] {
        v.push((21, 81, 171, 81, w));
        v.push((81, 21, 81, 141, w));
        v.push((21, 21, 141, 141, w));
        v.push((141, 21, 21, 141, w));
        v.push((20, 80, 170, 80, w));
    }
    v
}

fn want(l: &Line) -> Vec<u8> {
    let mut v = vec![0u8; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let k = l.direct(x, y);
            if k > 0 {
                v[(y * W + x) as usize] = 0x10 | k;
            }
        }
    }
    v
}

#[test]
fn rows_exact() {
    for (n, &(ax, ay, bx, by, w)) in lines().iter().enumerate() {
        let l = Line::new(ax, ay, bx, by, w, 1);
        let r = want(&l);
        for (name, f) in SCANS {
            let mut img = vec![0u8; (W * H) as usize];
            f(&l, &mut img);
            assert_eq!(img, r, "{name}, line {n}: ({ax},{ay}) to ({bx},{by}) w {w}");
        }
    }
}

/// The scans, into a frame of W x H: by rows, by columns, by the fewer.
type Scan = fn(&Line, &mut [u8]);
const SCANS: [(&str, Scan); 3] = [
    ("rows", |l, b| l.rows(b, W as usize, H)),
    ("cols", |l, b| l.cols(b, W as usize, H)),
    ("draw", |l, b| l.draw(b, W as usize, H)),
];

/// Lines drawn over each other, in turn, each in a pair of its own: a
/// pixel keeps the higher level, a tie at levels 1 and 2 the line before,
/// at level 3 the newer line (the full part overwritten). Crossings, a
/// polyline's joints, lines on the same track.
#[test]
fn rows_overlap() {
    for (name, f) in SCANS {
        overlap(name, f);
    }
}

fn overlap(name: &str, f: Scan) {
    let mut g = Rng(11);
    for n in 0..1000 {
        // a polyline of 2 to 5 segments, or lines anywhere
        let k = 2 + g.next(4);
        let mut p = (g.next(2 * W), g.next(2 * H));
        let mut img = vec![0u8; (W * H) as usize];
        let mut want = vec![0u8; (W * H) as usize];
        for i in 0..k {
            let q = if n % 2 == 0 { (g.next(2 * W), g.next(2 * H)) } else { (p.0 + g.next(41) - 20, p.1 + g.next(41) - 20) };
            let (a, b) = if n % 2 == 0 { ((g.next(2 * W), g.next(2 * H)), q) } else { (p, q) };
            let l = Line::new(a.0, a.1, b.0, b.1, 1 + g.next(12), 1 + i as u8);
            f(&l, &mut img);
            for y in 0..H {
                for x in 0..W {
                    let v = l.direct(x, y);
                    let o = &mut want[(y * W + x) as usize];
                    if v == 3 || v > *o & 15 {
                        *o = ((1 + i as u8) << 4) | v;
                    }
                }
            }
            p = q;
        }
        assert_eq!(img, want, "{name}, case {n}");
    }
}

#[test]
fn murphy() {
    let (mut lit, mut missing, mut lower, mut lines_short) = (0u64, 0u64, 0u64, 0u32);
    let mut first = None;
    for (n, &(ax, ay, bx, by, w)) in lines().iter().enumerate() {
        let l = Line::new(ax, ay, bx, by, w, 1);
        let mut img = vec![0u8; (W * H) as usize];
        l.murphy(&mut img, W as usize, H);
        let r = want(&l);
        let mut bad = false;
        for (g, t) in img.iter().zip(&r) {
            assert!(*g & 15 <= *t & 15);
            lit += (*t != 0) as u64;
            if *t != 0 && *g == 0 {
                missing += 1;
                bad = true;
            } else if *g != *t {
                lower += 1;
                bad = true;
            }
        }
        if bad {
            lines_short += 1;
            first.get_or_insert(format!("line {n}: ({ax},{ay}) to ({bx},{by}) w {w}"));
        }
    }
    println!("murphy: {lit} pixels lit; {missing} missing, {lower} lower; {lines_short} lines of {} short; the first: {:?}",
        lines().len(), first);
    assert_eq!(missing + lower, 0);
}

/// The levels against 3 × the exact area, 16 × 16 samples a pixel.
#[test]
fn area() {
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0f64, 0u64);
    for &(ax, ay, bx, by, w) in lines().iter().step_by(7) {
        let l = Line::new(ax, ay, bx, by, w, 1);
        let (ax, ay, bx, by) = (ax as f64 / 2.0, ay as f64 / 2.0, bx as f64 / 2.0, by as f64 / 2.0);
        let (ux, uy) = (bx - ax, by - ay);
        let len = (ux * ux + uy * uy).sqrt();
        if len == 0.0 {
            continue;
        }
        for y in 0..H {
            for x in 0..W {
                let mut k = 0;
                for j in 0..16 {
                    for i in 0..16 {
                        let px = x as f64 + (i as f64 + 0.5) / 16.0 - ax;
                        let py = y as f64 + (j as f64 + 0.5) / 16.0 - ay;
                        let s = (ux * py - uy * px) / len;
                        let t = (ux * px + uy * py) / len;
                        k += (s.abs() <= w as f64 / 2.0 && t >= 0.0 && t <= len) as u32;
                    }
                }
                let exact = 3.0 * k as f64 / 256.0;
                let got = l.direct(x, y) as f64;
                if exact > 0.0 || got > 0.0 {
                    let e = (got - exact).abs();
                    worst = worst.max(e);
                    sum += e;
                    n += 1;
                }
            }
        }
    }
    println!("area: {n} pixels; error in levels: worst {worst:.2}, mean {:.3}", sum / n as f64);
    assert!(worst < 1.6);
}

/// Where Murphy's walk misses: along the line (t in pixels from the start,
/// the length L) and across (s), for the misses of all lines.
#[test]
fn murphy_where() {
    let (mut ends, mut sides, mut inner, mut n) = (0u32, 0u32, 0u32, 0u32);
    let mut shown = 0;
    for &(ax, ay, bx, by, w) in lines().iter() {
        let l = Line::new(ax, ay, bx, by, w, 1);
        let mut img = vec![0u8; (W * H) as usize];
        l.murphy(&mut img, W as usize, H);
        let r = want(&l);
        let (fx, fy, gx, gy) = (ax as f64 / 2.0, ay as f64 / 2.0, bx as f64 / 2.0, by as f64 / 2.0);
        let (ux, uy) = (gx - fx, gy - fy);
        let len = (ux * ux + uy * uy).sqrt();
        for y in 0..H {
            for x in 0..W {
                let i = (y * W + x) as usize;
                if r[i] != 0 && img[i] == 0 {
                    let (px, py) = (x as f64 + 0.5 - fx, y as f64 + 0.5 - fy);
                    let s = (ux * py - uy * px) / len;
                    let t = (ux * px + uy * py) / len;
                    n += 1;
                    if t < 1.0 || t > len - 1.0 {
                        ends += 1;
                    } else if s.abs() > w as f64 / 2.0 - 1.0 {
                        sides += 1;
                    } else {
                        inner += 1;
                    }
                    if shown < 8 && t > 1.0 && t < len - 1.0 {
                        println!("({ax},{ay}) to ({bx},{by}) w {w}, L {len:.1}: missed ({x},{y}), t {t:.2}, s {s:.2}, level {}", r[i] & 15);
                        shown += 1;
                    }
                }
            }
        }
    }
    println!("missed {n}: at the ends {ends}, at the sides {sides}, inside {inner}");
}
