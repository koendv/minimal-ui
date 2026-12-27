//! The trace by columns: against a per-pixel reference from the polyline's
//! heights at the column edges, computed on their own; every column
//! between the first sample and the last lit; a flat trace `w` rows of
//! level 3. `cargo test --release --test trace`.
use primitives::trace::{columns, signal};

const W: i32 = 96;
const H: i32 = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// The level at (x, y): the polyline's heights over the column, in 1/64,
/// at the column's edges and its sample, each by its own formula.
fn direct(ys: &[i32], x0: i32, sh: u32, w: i32, x: i32, y: i32) -> u8 {
    let s = 1 << sh;
    let n = ys.len() as i32;
    let c = x - x0;
    if c < 0 || c > (n - 1) * s {
        return 0;
    }
    // the height at edge k of segment i, k = 1..=s
    let at = |i: i32, k: i32| 32 * ys[i as usize] + ((16 * (ys[i as usize + 1] - ys[i as usize]) * (2 * k - 1)) >> sh);
    let (i, k) = (c / s, c % s);
    let mut v = vec![];
    if k == 0 {
        v.push(32 * ys[i as usize]);
        if i > 0 {
            v.push(at(i - 1, s));
        }
        if i < n - 1 {
            v.push(at(i, 1));
        }
    } else {
        v.push(at(i, k));
        v.push(at(i, k + 1));
    }
    let (top, bottom) = (v.iter().min().unwrap() - 32 * w, v.iter().max().unwrap() + 32 * w);
    let c = 64 * y + 32;
    [-21, 0, 21].iter().map(|t| (c >= top + t && c <= bottom - t) as u8).sum()
}

#[test]
fn exact() {
    let mut g = Rng(31);
    let mut lit = [0usize; 4];
    for n in 0..3000 {
        let sh = g.next(4) as u32;
        let len = 1 + g.next(40) as usize;
        let ys: Vec<i32> = (0..len).map(|_| g.next(2 * H + 40) - 20).collect();
        let (x0, w) = (g.next(W) - 20, 1 + g.next(5));
        let mut img = vec![0u8; (W * H) as usize];
        columns(&ys, x0, sh, w, 1, &mut img, W as usize, H);
        for y in 0..H {
            for x in 0..W {
                let k = direct(&ys, x0, sh, w, x, y);
                lit[k as usize] += 1;
                assert_eq!(img[(y * W + x) as usize], if k > 0 { 16 | k } else { 0 }, "case {n} ({x}, {y}): {ys:?} x0 {x0} sh {sh} w {w}");
            }
        }
    }
    assert!(lit[1] > 1000 && lit[2] > 1000 && lit[3] > 10_000, "{lit:?}");
}

#[test]
fn flat_and_lit() {
    for w in 1..6 {
        for y2 in [40, 41, 42, 43] {
            let ys = [y2; 20];
            let mut img = vec![0u8; (W * H) as usize];
            columns(&ys, 0, 2, w, 1, &mut img, W as usize, H);
            let col: Vec<u8> = (0..H).map(|y| img[(y * W + 10) as usize] & 15).collect();
            let sum: u32 = col.iter().map(|&v| v as u32).sum();
            // w pixels: 3w in levels, to a level for the rounding
            assert!((sum as i32 - 3 * w).abs() <= 1, "w {w} y2 {y2}: {col:?}");
        }
    }
    for k in 0..4 {
        let ys: Vec<i32> = (0..W).map(|x| signal(k, x) * H / 240).collect();
        let mut img = vec![0u8; (W * H) as usize];
        columns(&ys, 0, 0, 1, 1, &mut img, W as usize, H);
        for x in 0..W {
            assert!((0..H).any(|y| img[(y * W + x) as usize] != 0), "signal {k}: column {x} empty");
        }
    }
}

/// The vertical lines: column i lit from sample i's row to sample i + 1's,
/// level 3, nothing else.
#[test]
fn vlines_rows() {
    use primitives::trace::vlines;
    let mut g = Rng(33);
    for n in 0..500 {
        let len = 1 + g.next(W + 20) as usize;
        let ys: Vec<i32> = (0..len).map(|_| g.next(2 * H + 40) - 20).collect();
        let x0 = g.next(40) - 20;
        let mut img = vec![0u8; (W * H) as usize];
        vlines(&ys, x0, 1, &mut img, W as usize, H);
        for x in 0..W {
            let i = x - x0;
            for y in 0..H {
                let want = if i >= 0 && (i as usize) < len {
                    let (a, b) = (ys[i as usize], *ys.get(i as usize + 1).unwrap_or(&ys[i as usize]));
                    y >= a.min(b) >> 1 && y <= a.max(b) >> 1
                } else {
                    false
                };
                assert_eq!(img[(y * W + x) as usize], if want { 0x13 } else { 0 }, "case {n} ({x}, {y})");
            }
        }
    }
}

/// The dots: the sample's pixel a column, nothing else.
#[test]
fn dots_only() {
    use primitives::trace::dots;
    let ys = [-3, 0, 1, 50, 159, 160, 200, 7];
    let mut img = vec![0u8; (W * H) as usize];
    dots(&ys, 90, 2, &mut img, W as usize, H);
    let lit: Vec<(i32, i32)> = (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).filter(|&(x, y)| img[(y * W + x) as usize] != 0).collect();
    assert_eq!(lit, vec![(91, 0), (92, 0), (93, 25), (94, 79)]);
    assert!(lit.iter().all(|&(x, y)| img[(y * W + x) as usize] == 0x23));
}
