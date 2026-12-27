//! The slab: `rows` against the per-pixel levels, exactly, both cuts,
//! clipped; slabs over each other; a trace's segments tile; a thick line
//! as a slab the same as `Line` away from its ends. `cargo test --release
//! --features levels3 --test slab`.
use primitives::line::Line;
use primitives::slab::{Cut, Slab};

const W: i32 = 96;
const H: i32 = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// Slabs: points anywhere, off the screen too, on pixel centres or
/// corners; widths 1 to 16; cut by columns or rows, ranges anywhere; and
/// thick lines as slabs.
fn slabs() -> Vec<Slab> {
    let mut g = Rng(9);
    let mut v = Vec::new();
    for k in 0..3000 {
        let (ax, ay) = (g.next(2 * W + 40) - 20, g.next(2 * H + 40) - 20);
        let (bx, by) = if k % 3 == 0 { (ax + g.next(21) - 10, ay + g.next(21) - 10) } else { (g.next(2 * W + 40) - 20, g.next(2 * H + 40) - 20) };
        let (ax, ay, bx, by) = if k % 2 == 0 { (ax | 1, ay | 1, bx | 1, by | 1) } else { (ax, ay, bx, by) };
        let w = 1 + g.next(16);
        let (a, b) = (g.next(W + 20) - 10, g.next(W + 20) - 10);
        v.push(match k % 3 {
            0 => Slab::line(ax, ay, bx, by, w, 1),
            1 => Slab::new(ax, ay, bx, by, w, 1, Cut::X(a.min(b), a.max(b))),
            _ => Slab::new(ax, ay, bx, by, w, 1, Cut::Y(a.min(b) * H / W, a.max(b) * H / W)),
        });
    }
    // axis-parallel and diagonal ones
    for w in [1, 2, 3, 8, 16] {
        for (ax, ay, bx, by) in [(21, 81, 171, 81), (81, 21, 81, 141), (21, 21, 141, 141), (141, 21, 21, 141), (20, 80, 170, 80)] {
            v.push(Slab::line(ax, ay, bx, by, w, 1));
        }
    }
    v
}

fn want(s: &Slab, pair: u8) -> Vec<u8> {
    let mut v = vec![0u8; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let k = s.direct(x, y);
            if k > 0 {
                v[(y * W + x) as usize] = (pair << 4) | k;
            }
        }
    }
    v
}

#[test]
fn rows_exact() {
    let mut lit = 0;
    for (n, s) in slabs().iter().enumerate() {
        let mut img = vec![0u8; (W * H) as usize];
        s.rows(&mut img, W as usize, H);
        let r = want(s, 1);
        lit += r.iter().filter(|&&p| p != 0).count();
        assert_eq!(img, r, "slab {n}");
    }
    assert!(lit > 100_000, "{lit} pixels lit");
}

/// Slabs drawn over each other, each in a pair of its own: a pixel keeps
/// the higher level, a tie at levels 1 and 2 the slab before, at level 3
/// the newer one; as `Line::rows`.
#[test]
fn overlap() {
    let all = slabs();
    let mut g = Rng(12);
    for n in 0..300 {
        let mut img = vec![0u8; (W * H) as usize];
        let mut want = vec![0u8; (W * H) as usize];
        for i in 0..2 + g.next(4) {
            let s = &all[g.next(all.len() as i32) as usize];
            let pair = 1 + i as u8;
            let mut one = vec![0u8; (W * H) as usize];
            s.rows(&mut one, W as usize, H);
            s.rows(&mut img, W as usize, H);
            // the pair of this draw: the levels of `one`, the pair replaced
            for (o, &p) in want.iter_mut().zip(&one) {
                let v = p & 15;
                if v == 3 || (v != 0 && v > *o & 15) {
                    *o = (pair << 4) | v;
                }
            }
            // the image drawn in pair 1 throughout: compare the levels
        }
        let levels = |v: &[u8]| v.iter().map(|p| p & 15).collect::<Vec<_>>();
        assert_eq!(levels(&img), levels(&want), "case {n}");
    }
}

/// A trace: a segment a sample to the next, cut at the samples' columns:
/// no pixel drawn by two segments, the columns between the first sample and
/// the last all drawn.
#[test]
fn trace_tiles() {
    let mut g = Rng(13);
    for n in 0..200 {
        let w = 1 + g.next(6);
        let step = 1 + g.next(8);
        let ys: Vec<i32> = (0..=W / step).map(|_| g.next(H)).collect();
        let mut count = vec![0u8; (W * H) as usize];
        for i in 0..ys.len() - 1 {
            let (x0, x1) = (i as i32 * step, (i as i32 + 1) * step);
            let s = Slab::new(2 * x0 + 1, 2 * ys[i] + 1, 2 * x1 + 1, 2 * ys[i + 1] + 1, w, 1, Cut::X(x0, x1));
            let mut one = vec![0u8; (W * H) as usize];
            s.rows(&mut one, W as usize, H);
            for (c, &p) in count.iter_mut().zip(&one) {
                *c += (p != 0) as u8;
            }
        }
        assert!(count.iter().all(|&c| c <= 1), "case {n}: a pixel drawn twice");
        let last = (ys.len() as i32 - 1) * step;
        for x in 0..last.min(W) {
            assert!((0..H).any(|y| count[(y * W + x) as usize] == 1), "case {n}: column {x} empty");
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
        let (ax, ay, bx, by) = (g.next(2 * W) | 1, g.next(2 * H) | 1, g.next(2 * W) | 1, g.next(2 * H) | 1);
        let w = 1 + g.next(12);
        let (l, s) = (Line::new(ax, ay, bx, by, w, 1), Slab::line(ax, ay, bx, by, w, 1));
        let (fx, fy, ux, uy) = (ax as f64 / 2.0, ay as f64 / 2.0, (bx - ax) as f64 / 2.0, (by - ay) as f64 / 2.0);
        let len = (ux * ux + uy * uy).sqrt();
        if len == 0.0 {
            continue;
        }
        for y in 0..H {
            for x in 0..W {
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
