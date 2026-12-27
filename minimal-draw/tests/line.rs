//! The thick line: `rows`, `cols` and `draw` against the per-pixel levels
//! at 4 and 8 bpp, exactly; in strips; lines over each other by the rule
//! of the inks; the levels against the area. `cargo test --release --test
//! line`.
use minimal_draw::ink::{Frame, Ink, get, row_bytes};
use minimal_draw::line::Line;

const W: usize = 96;
const H: usize = 80;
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

/// Lines: end points anywhere, off the screen too, on pixel centres or
/// corners; widths 1 to 16; axis-parallel and diagonal ones.
fn lines() -> Vec<(i32, i32, i32, i32, i32)> {
    let mut g = Rng(7);
    let mut v = Vec::new();
    for k in 0..3000 {
        let (ax, ay) = (g.next(2 * WI + 40) - 20, g.next(2 * HI + 40) - 20);
        let (bx, by) = if k % 3 == 0 {
            // short ones
            (ax + g.next(21) - 10, ay + g.next(21) - 10)
        } else {
            (g.next(2 * WI + 40) - 20, g.next(2 * HI + 40) - 20)
        };
        let (ax, ay, bx, by) = if k % 2 == 0 { (ax | 1, ay | 1, bx | 1, by | 1) } else { (ax, ay, bx, by) };
        v.push((ax, ay, bx, by, 1 + g.next(16)));
    }
    for w in [1, 2, 3, 8, 16] {
        v.push((21, 81, 171, 81, w));
        v.push((81, 21, 81, 141, w));
        v.push((21, 21, 141, 141, w));
        v.push((141, 21, 21, 141, w));
        v.push((20, 80, 170, 80, w));
    }
    v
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

/// The levels by `direct`, every pixel.
fn want(l: &Line) -> Vec<u8> {
    (0..HI).flat_map(|y| (0..WI).map(move |x| (x, y))).map(|(x, y)| l.direct(x, y)).collect()
}

/// The scans: by rows, by columns, by the fewer.
fn scan<const BPP: u32, const S: usize>(how: usize, l: &Line, f: &mut Frame<BPP, W, S>, ink: &Ink) {
    match how {
        0 => l.rows(f, ink),
        1 => l.cols(f, ink),
        _ => l.draw(f, ink),
    }
}
const HOW: [&str; 3] = ["rows", "cols", "draw"];

/// Into a whole frame, and into strips of `S` rows: the bytes.
fn whole<const BPP: u32>(how: usize, l: &Line) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    scan(how, l, &mut Frame::<BPP, W, H>::new(&mut buf), &INK);
    buf
}

fn strips<const BPP: u32, const S: usize>(how: usize, l: &Line) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    for (k, s) in buf.chunks_mut(Frame::<BPP, W, S>::LEN).enumerate() {
        scan(how, l, &mut Frame::<BPP, W, S>::strip(s, (k * S) as i32), &INK);
    }
    buf
}

fn exact_at<const BPP: u32>() {
    let mut lit = [0usize; 4];
    for (n, &(ax, ay, bx, by, w)) in lines().iter().enumerate() {
        let l = Line::new(ax, ay, bx, by, w);
        let r = want(&l);
        r.iter().for_each(|&v| lit[v as usize] += 1);
        for (how, name) in HOW.iter().enumerate() {
            assert_eq!(levels::<BPP>(&whole::<BPP>(how, &l)), r, "bpp {BPP}, {name}, line {n}: ({ax},{ay}) to ({bx},{by}) w {w}");
        }
    }
    assert!(lit[1] > 10_000 && lit[2] > 10_000 && lit[3] > 100_000, "{lit:?}");
}

#[test]
fn exact() {
    exact_at::<8>();
    exact_at::<4>();
}

/// In strips of 1, 5 and 16 rows, the screen's coordinates: the same bytes
/// as the whole frame, by rows, by columns and by `draw`.
fn strips_at<const BPP: u32>() {
    for (n, &(ax, ay, bx, by, w)) in lines().iter().enumerate().step_by(3) {
        let l = Line::new(ax, ay, bx, by, w);
        for (how, name) in HOW.iter().enumerate() {
            let all = whole::<BPP>(how, &l);
            assert_eq!(strips::<BPP, 1>(how, &l), all, "bpp {BPP}, {name}, line {n}, strips of 1");
            assert_eq!(strips::<BPP, 5>(how, &l), all, "bpp {BPP}, {name}, line {n}, strips of 5");
            assert_eq!(strips::<BPP, 16>(how, &l), all, "bpp {BPP}, {name}, line {n}, strips of 16");
        }
    }
}

#[test]
fn line_strips() {
    strips_at::<8>();
    strips_at::<4>();
}

/// Lines over each other, each in an anti-aliased ink, the same ink now
/// and then: by the rule of the inks, between inks the last write wins,
/// within an ink the higher level. Crossings, a polyline's joints, lines
/// on the same track.
fn overlap_at<const BPP: u32>() {
    let mut g = Rng(11);
    let s = row_bytes::<BPP>(W);
    for n in 0..1000 {
        let how = n % 3;
        let k = 2 + g.next(4);
        let mut p = (g.next(2 * WI), g.next(2 * HI));
        let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
        let mut want = vec![0u8; W * H];
        for i in 0..k {
            let q = if n % 2 == 0 { (g.next(2 * WI), g.next(2 * HI)) } else { (p.0 + g.next(41) - 20, p.1 + g.next(41) - 20) };
            let (a, b) = if n % 2 == 0 { ((g.next(2 * WI), g.next(2 * HI)), q) } else { (p, q) };
            let l = Line::new(a.0, a.1, b.0, b.1, 1 + g.next(12));
            let base = 1 + 3 * (i as u8 % 3);
            scan(how, &l, &mut Frame::<BPP, W, H>::new(&mut buf), &Ink::aa(base));
            for (j, o) in want.iter_mut().enumerate() {
                let v = l.direct((j % W) as i32, (j / W) as i32);
                let mine = (base..=base + 3 - v.max(1)).contains(o);
                if v == 3 || (v > 0 && !mine) {
                    *o = base + 3 - v;
                }
            }
            p = q;
        }
        let got: Vec<u8> = (0..W * H).map(|j| get::<BPP>(&buf[(j / W) * s..], j % W)).collect();
        assert_eq!(got, want, "bpp {BPP}, {}, case {n}", HOW[how]);
    }
}

#[test]
fn overlap() {
    overlap_at::<8>();
    overlap_at::<4>();
}

/// The levels against 3 × the exact area, 16 × 16 samples a pixel.
#[test]
fn area() {
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0f64, 0u64);
    for &(ax, ay, bx, by, w) in lines().iter().step_by(7) {
        let l = Line::new(ax, ay, bx, by, w);
        let (ax, ay, bx, by) = (ax as f64 / 2.0, ay as f64 / 2.0, bx as f64 / 2.0, by as f64 / 2.0);
        let (ux, uy) = (bx - ax, by - ay);
        let len = (ux * ux + uy * uy).sqrt();
        if len == 0.0 {
            continue;
        }
        for y in 0..HI {
            for x in 0..WI {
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
