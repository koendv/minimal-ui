//! The slab: `rows`, `cols` and `draw` against the per-pixel levels at 4
//! and 8 bpp, exactly, both cuts, clipped; in strips; slabs over each
//! other by the rule of the inks; a trace's segments tile; a thick line as
//! a slab the same as `Line` away from its ends. `cargo test --release
//! --test slab`.
use minimal_draw::ink::{Frame, Ink, get, row_bytes};
use minimal_draw::line::Line;
use minimal_draw::slab::{Cut, Slab};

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

/// A slab's arguments: the points, the width, the cut; `None` a thick
/// line ([`Slab::line`]).
#[derive(Clone, Copy, Debug)]
struct Case(i32, i32, i32, i32, i32, Option<Cut>);

impl Case {
    fn slab(&self) -> Slab {
        let Case(ax, ay, bx, by, w, cut) = *self;
        match cut {
            Some(c) => Slab::new(ax, ay, bx, by, w, c),
            None => Slab::line(ax, ay, bx, by, w),
        }
    }
}

/// Slabs: points anywhere, off the screen too, on pixel centres or
/// corners; widths 1 to 16; cut by columns or rows, ranges anywhere; and
/// thick lines as slabs; axis-parallel and diagonal ones.
fn cases() -> Vec<Case> {
    let mut g = Rng(9);
    let mut v = Vec::new();
    for k in 0..3000 {
        let (ax, ay) = (g.next(2 * WI + 40) - 20, g.next(2 * HI + 40) - 20);
        let (bx, by) =
            if k % 3 == 0 { (ax + g.next(21) - 10, ay + g.next(21) - 10) } else { (g.next(2 * WI + 40) - 20, g.next(2 * HI + 40) - 20) };
        let (ax, ay, bx, by) = if k % 2 == 0 { (ax | 1, ay | 1, bx | 1, by | 1) } else { (ax, ay, bx, by) };
        let w = 1 + g.next(16);
        let (a, b) = (g.next(WI + 20) - 10, g.next(WI + 20) - 10);
        let cut = match k % 3 {
            0 => None,
            1 => Some(Cut::X(a.min(b), a.max(b))),
            _ => Some(Cut::Y(a.min(b) * HI / WI, a.max(b) * HI / WI)),
        };
        v.push(Case(ax, ay, bx, by, w, cut));
    }
    for w in [1, 2, 3, 8, 16] {
        for (ax, ay, bx, by) in [(21, 81, 171, 81), (81, 21, 81, 141), (21, 21, 141, 141), (141, 21, 21, 141), (20, 80, 170, 80)] {
            v.push(Case(ax, ay, bx, by, w, None));
        }
        // a trace's segments: a column or a few wide, steep
        v.push(Case(41, 3, 43, 151, w, Some(Cut::X(20, 21))));
        v.push(Case(41, 151, 49, 3, w, Some(Cut::X(20, 24))));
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
fn want(s: &Slab) -> Vec<u8> {
    (0..HI).flat_map(|y| (0..WI).map(move |x| (x, y))).map(|(x, y)| s.direct(x, y)).collect()
}

/// The scans: by rows, by columns, by the fewer.
fn scan<const BPP: u32, const S: usize>(how: usize, s: &Slab, f: &mut Frame<BPP, W, S>, ink: &Ink) {
    match how {
        0 => s.rows(f, ink),
        1 => s.cols(f, ink),
        _ => s.draw(f, ink),
    }
}
const HOW: [&str; 3] = ["rows", "cols", "draw"];

/// Into a whole frame, and into strips of `S` rows: the bytes.
fn whole<const BPP: u32>(how: usize, s: &Slab) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    scan(how, s, &mut Frame::<BPP, W, H>::new(&mut buf), &INK);
    buf
}

fn strips<const BPP: u32, const S: usize>(how: usize, s: &Slab) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    for (k, b) in buf.chunks_mut(Frame::<BPP, W, S>::LEN).enumerate() {
        scan(how, s, &mut Frame::<BPP, W, S>::strip(b, (k * S) as i32), &INK);
    }
    buf
}

fn exact_at<const BPP: u32>() {
    let mut lit = [0usize; 4];
    for (n, c) in cases().iter().enumerate() {
        let s = c.slab();
        let r = want(&s);
        r.iter().for_each(|&v| lit[v as usize] += 1);
        for (how, name) in HOW.iter().enumerate() {
            assert_eq!(levels::<BPP>(&whole::<BPP>(how, &s)), r, "bpp {BPP}, {name}, slab {n}: {c:?}");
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
    for (n, c) in cases().iter().enumerate().step_by(3) {
        let s = c.slab();
        for (how, name) in HOW.iter().enumerate() {
            let all = whole::<BPP>(how, &s);
            assert_eq!(strips::<BPP, 1>(how, &s), all, "bpp {BPP}, {name}, slab {n}, strips of 1");
            assert_eq!(strips::<BPP, 5>(how, &s), all, "bpp {BPP}, {name}, slab {n}, strips of 5");
            assert_eq!(strips::<BPP, 16>(how, &s), all, "bpp {BPP}, {name}, slab {n}, strips of 16");
        }
    }
}

#[test]
fn slab_strips() {
    strips_at::<8>();
    strips_at::<4>();
}

/// Slabs over each other, each in an anti-aliased ink, the same ink now
/// and then: by the rule of the inks, between inks the last write wins,
/// within an ink the higher level.
fn overlap_at<const BPP: u32>() {
    let all = cases();
    let mut g = Rng(12);
    let st = row_bytes::<BPP>(W);
    for n in 0..1000 {
        let how = n % 3;
        let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
        let mut want = vec![0u8; W * H];
        for i in 0..2 + g.next(4) {
            let s = all[g.next(all.len() as i32) as usize].slab();
            let base = 1 + 3 * (i as u8 % 3);
            scan(how, &s, &mut Frame::<BPP, W, H>::new(&mut buf), &Ink::aa(base));
            for (j, o) in want.iter_mut().enumerate() {
                let v = s.direct((j % W) as i32, (j / W) as i32);
                let mine = (base..=base + 3 - v.max(1)).contains(o);
                if v == 3 || (v > 0 && !mine) {
                    *o = base + 3 - v;
                }
            }
        }
        let got: Vec<u8> = (0..W * H).map(|j| get::<BPP>(&buf[(j / W) * st..], j % W)).collect();
        assert_eq!(got, want, "bpp {BPP}, {}, case {n}", HOW[how]);
    }
}

#[test]
fn overlap() {
    overlap_at::<8>();
    overlap_at::<4>();
}

/// A trace: a segment a sample to the next, cut at the samples' columns,
/// by `draw`: no pixel drawn by two segments, the columns between the
/// first sample and the last all drawn.
#[test]
fn trace_tiles() {
    let mut g = Rng(13);
    for n in 0..200 {
        let w = 1 + g.next(6);
        let step = 1 + g.next(8);
        let ys: Vec<i32> = (0..=WI / step).map(|_| g.next(HI)).collect();
        let mut count = vec![0u8; W * H];
        for i in 0..ys.len() - 1 {
            let (x0, x1) = (i as i32 * step, (i as i32 + 1) * step);
            let s = Slab::new(2 * x0 + 1, 2 * ys[i] + 1, 2 * x1 + 1, 2 * ys[i + 1] + 1, w, Cut::X(x0, x1));
            for (c, &v) in count.iter_mut().zip(&levels::<8>(&whole::<8>(2, &s))) {
                *c += (v != 0) as u8;
            }
        }
        assert!(count.iter().all(|&c| c <= 1), "case {n}: a pixel drawn twice");
        let last = (ys.len() as i32 - 1) * step;
        for x in 0..last.min(WI) {
            assert!((0..HI).any(|y| count[(y * WI + x) as usize] == 1), "case {n}: column {x} empty");
        }
    }
}

/// A thick line as a slab: the same levels as `Line` where the pixel's
/// centre lies more than the width plus 2 pixels from either end along the
/// line; only the ends differ.
#[test]
fn line_away_from_the_ends() {
    let mut g = Rng(14);
    let mut checked = 0u64;
    for _ in 0..2000 {
        let (ax, ay, bx, by) = (g.next(2 * WI) | 1, g.next(2 * HI) | 1, g.next(2 * WI) | 1, g.next(2 * HI) | 1);
        let w = 1 + g.next(12);
        let (l, s) = (Line::new(ax, ay, bx, by, w), Slab::line(ax, ay, bx, by, w));
        let (fx, fy, ux, uy) = (ax as f64 / 2.0, ay as f64 / 2.0, (bx - ax) as f64 / 2.0, (by - ay) as f64 / 2.0);
        let len = (ux * ux + uy * uy).sqrt();
        if len == 0.0 {
            continue;
        }
        for y in 0..HI {
            for x in 0..WI {
                let t = ((x as f64 + 0.5 - fx) * ux + (y as f64 + 0.5 - fy) * uy) / len;
                if t > w as f64 + 2.0 && t < len - w as f64 - 2.0 {
                    assert_eq!(l.direct(x, y), s.direct(x, y), "({ax},{ay}) to ({bx},{by}) w {w}: ({x}, {y})");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100_000);
}

/// The levels against 3 × the exact area, 16 × 16 samples a pixel: the
/// band `|s| ≤ w/2` within the cut, the cut whole pixels.
#[test]
fn area() {
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0f64, 0u64);
    for c in cases().iter().step_by(7) {
        let s = c.slab();
        let Case(ax, ay, bx, by, w, cut) = *c;
        // a thick line's cut, as `Slab::line`
        let cut = cut.unwrap_or(if (by - ay).abs() > (bx - ax).abs() {
            Cut::Y(centre(ay.min(by)), centre_end(ay.max(by)))
        } else {
            Cut::X(centre(ax.min(bx)), centre_end(ax.max(bx)))
        });
        // a cut along the line: empty by definition
        if matches!(cut, Cut::X(..)) && ax == bx || matches!(cut, Cut::Y(..)) && ay == by {
            continue;
        }
        let (ax, ay, bx, by) = (ax as f64 / 2.0, ay as f64 / 2.0, bx as f64 / 2.0, by as f64 / 2.0);
        let (ux, uy) = (bx - ax, by - ay);
        let len = (ux * ux + uy * uy).sqrt();
        if len == 0.0 {
            continue;
        }
        for y in 0..HI {
            for x in 0..WI {
                let inside = match cut {
                    Cut::X(a, b) => (a..b).contains(&x),
                    Cut::Y(a, b) => (a..b).contains(&y),
                };
                let mut k = 0;
                if inside {
                    for j in 0..16 {
                        for i in 0..16 {
                            let px = x as f64 + (i as f64 + 0.5) / 16.0 - ax;
                            let py = y as f64 + (j as f64 + 0.5) / 16.0 - ay;
                            k += (((ux * py - uy * px) / len).abs() <= w as f64 / 2.0) as u32;
                        }
                    }
                }
                let exact = 3.0 * k as f64 / 256.0;
                let got = s.direct(x, y) as f64;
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

/// The first pixel whose centre `2p + 1` is at or past doubled `a`, as
/// `Slab::line` cuts.
fn centre(a: i32) -> i32 {
    (a - 1).div_euclid(2) + ((a - 1).rem_euclid(2) != 0) as i32
}

/// Past the last pixel whose centre is at or before doubled `b`.
fn centre_end(b: i32) -> i32 {
    (b - 1).div_euclid(2) + 1
}
