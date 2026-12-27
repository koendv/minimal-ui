//! The rounded box: the corner's table against its definition for every
//! radius; `rows` against the per-pixel levels, clipped, in strips; boxes
//! over each other; the levels against the area. `cargo test --release
//! --test rbox`.
use primitives::rbox::{Corner, RoundBox};

const W: i32 = 96;
const H: i32 = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// Every radius 0 to 255: per row and level the first column whose centre
/// lies within the circle, in sixths, by brute force.
#[test]
fn table() {
    for r in 0..=255 {
        let c = Corner::<255>::new(r, 600, 600);
        assert_eq!(c.radius(), r);
        let t = c.table();
        assert_eq!(t.len(), r as usize);
        for k in 0..r {
            let dy = 6 * r - 6 * k - 3;
            for j in 0..3 {
                let big = 6 * r + 2 - 2 * j;
                let first = (0..r).find(|i| {
                    let dx = 6 * r - 6 * i - 3;
                    dx * dx + dy * dy <= big * big
                });
                assert_eq!(t[k as usize][j as usize] as i32, first.unwrap_or(r), "r {r} row {k} level {}", j + 1);
            }
        }
    }
}

#[test]
fn cap() {
    assert_eq!(Corner::<32>::new(20, 30, 16).radius(), 8);
    assert_eq!(Corner::<32>::new(20, 15, 40).radius(), 7);
    assert_eq!(Corner::<4>::new(20, 100, 100).radius(), 4);
    assert_eq!(Corner::<32>::new(-1, 100, 100).radius(), 0);
    // a const: nothing computed at run time
    const BUTTON: Corner<8> = Corner::new(8, 224, 32);
    assert_eq!(BUTTON, Corner::<8>::new(8, 224, 32));
}

fn cases() -> Vec<(i32, i32, i32, i32, Corner<64>)> {
    let mut g = Rng(21);
    let mut v = Vec::new();
    for _ in 0..3000 {
        let (x, y) = (g.next(W + 40) - 30, g.next(H + 40) - 30);
        let (w, h) = (g.next(W) + 1, g.next(H) + 1);
        let r = g.next(40);
        v.push((x, y, w, h, Corner::new(r, w, h)));
    }
    v
}

fn want(b: &RoundBox, pair: u8) -> Vec<u8> {
    let mut v = vec![0u8; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let k = b.direct(x, y);
            if k > 0 {
                v[(y * W + x) as usize] = (pair << 4) | k;
            }
        }
    }
    v
}

#[test]
fn rows_exact() {
    let mut lit = [0usize; 4];
    for (n, (x, y, w, h, c)) in cases().iter().enumerate() {
        let b = RoundBox::new(*x, *y, *w, *h, c.table(), 1);
        let mut img = vec![0u8; (W * H) as usize];
        b.rows(&mut img, W as usize, H);
        let r = want(&b, 1);
        for p in &r {
            lit[(p & 15) as usize] += 1;
        }
        assert_eq!(img, r, "box {n}: ({x}, {y}) {w} × {h} r {}", c.radius());
    }
    assert!(lit[1] > 1000 && lit[2] > 1000 && lit[3] > 100_000, "{lit:?}");
}

/// In strips of 1 to 16 rows, the box moved up by the strip's first row:
/// the same frame.
#[test]
fn strips() {
    let mut g = Rng(22);
    for (n, (x, y, w, h, c)) in cases().iter().enumerate().take(500) {
        let b = RoundBox::new(*x, *y, *w, *h, c.table(), 1);
        let mut whole = vec![0u8; (W * H) as usize];
        b.rows(&mut whole, W as usize, H);
        let s = 1 + g.next(16);
        let mut img = vec![0u8; (W * H) as usize];
        let mut y0 = 0;
        while y0 < H {
            let n = s.min(H - y0);
            let mut strip = vec![0u8; (W * n) as usize];
            RoundBox::new(*x, *y - y0, *w, *h, c.table(), 1).rows(&mut strip, W as usize, n);
            img[(y0 * W) as usize..((y0 + n) * W) as usize].copy_from_slice(&strip);
            y0 += n;
        }
        assert_eq!(img, whole, "box {n}, strips of {s}");
    }
}

/// Boxes over each other, each its own pair: level 3 overwrites, levels 1
/// and 2 only a lower level.
#[test]
fn overlap() {
    let all = cases();
    let mut g = Rng(23);
    for n in 0..300 {
        let mut img = vec![0u8; (W * H) as usize];
        let mut want = vec![0u8; (W * H) as usize];
        for i in 0..2 + g.next(4) {
            let (x, y, w, h, c) = &all[g.next(all.len() as i32) as usize];
            let pair = 1 + i as u8;
            let b = RoundBox::new(*x, *y, *w, *h, c.table(), pair);
            b.rows(&mut img, W as usize, H);
            for (o, &p) in want.iter_mut().zip(&self::want(&b, pair)) {
                let v = p & 15;
                if v == 3 || (v != 0 && v > *o & 15) {
                    *o = p;
                }
            }
        }
        assert_eq!(img, want, "case {n}");
    }
}

/// The level against the corner pixel's area, 64 × 64 samples: never more
/// than a level off, and the same as round(3 × area) at most pixels.
#[test]
fn area() {
    let (mut same, mut all) = (0, 0);
    for r in 1..=40 {
        let c = Corner::<40>::new(r, 2 * r, 2 * r);
        let b = RoundBox::new(0, 0, 2 * r, 2 * r, c.table(), 1);
        for y in 0..r {
            for x in 0..r {
                let mut n = 0;
                for sy in 0..64 {
                    for sx in 0..64 {
                        let (px, py) = (x as f64 + (sx as f64 + 0.5) / 64.0, y as f64 + (sy as f64 + 0.5) / 64.0);
                        let (dx, dy) = (r as f64 - px, r as f64 - py);
                        n += (dx * dx + dy * dy <= (r * r) as f64) as i32;
                    }
                }
                let want = (3.0 * n as f64 / 4096.0).round() as i32;
                let got = b.direct(x, y) as i32;
                assert!((got - want).abs() <= 1, "r {r} ({x}, {y}): {got} against {want}");
                same += (got == want) as i32;
                all += 1;
            }
        }
    }
    println!("rounded box: the level round(3 × area) at {same} of {all} corner pixels");
    assert!(same * 100 >= all * 95, "{same} of {all}");
}

/// Frames 1 to 12 pixels thick, the inner corner of radius r − t: exact
/// against the per-pixel levels, clipped, in strips.
#[test]
fn frame_exact() {
    let mut g = Rng(24);
    let mut lit = [0usize; 4];
    for (n, (x, y, w, h, c)) in cases().iter().enumerate() {
        let t = 1 + g.next(12);
        let inner = Corner::<64>::new(c.radius() - t, w - 2 * t, h - 2 * t);
        let f = RoundBox::new(*x, *y, *w, *h, c.table(), 1).frame(t, inner.table());
        let mut want = vec![0u8; (W * H) as usize];
        for yy in 0..H {
            for xx in 0..W {
                let k = f.direct(xx, yy);
                if k > 0 {
                    want[(yy * W + xx) as usize] = 16 | k;
                }
                lit[k as usize] += 1;
            }
        }
        let mut img = vec![0u8; (W * H) as usize];
        f.rows(&mut img, W as usize, H);
        assert_eq!(img, want, "frame {n}: ({x}, {y}) {w} × {h} r {} t {t}", c.radius());
        // in strips
        let s = 1 + g.next(16);
        let mut img = vec![0u8; (W * H) as usize];
        let mut y0 = 0;
        while y0 < H {
            let m = s.min(H - y0);
            let mut strip = vec![0u8; (W * m) as usize];
            RoundBox::new(*x, *y - y0, *w, *h, c.table(), 1).frame(t, inner.table()).rows(&mut strip, W as usize, m);
            img[(y0 * W) as usize..((y0 + m) * W) as usize].copy_from_slice(&strip);
            y0 += m;
        }
        assert_eq!(img, want, "frame {n} in strips of {s}");
    }
    assert!(lit[1] > 1000 && lit[2] > 1000 && lit[3] > 50_000, "{lit:?}");
}

/// The inner box within the outer box's full part, so the frame's two
/// groups of runs per row nested and apart; the frame the outer box less 3
/// minus the inner.
#[test]
fn frame_and_inside() {
    let mut g = Rng(25);
    for (n, (x, y, w, h, c)) in cases().iter().enumerate() {
        let t = 1 + g.next(12);
        let inner = Corner::<64>::new(c.radius() - t, w - 2 * t, h - 2 * t);
        let b = RoundBox::new(*x, *y, *w, *h, c.table(), 1);
        let f = b.frame(t, inner.table());
        let i = RoundBox::new(x + t, y + t, w - 2 * t, h - 2 * t, inner.table(), 2);
        for yy in -2..H {
            for xx in -2..W {
                let (fl, il, bl) = (f.direct(xx, yy), i.direct(xx, yy), b.direct(xx, yy));
                // the frame where the inner box is not
                assert_eq!(fl, bl.min(3 - il), "case {n} ({xx}, {yy})");
                if il > 0 {
                    assert_eq!(bl, 3, "case {n} ({xx}, {yy}): the inner box within the outer's full part");
                }
            }
        }
    }
}

/// No pixel's centre on a threshold circle: in sixths a centre's squared
/// distance 18 modulo 36, the radii's squares never; so 3 less a level is
/// the level of the outside, exactly.
#[test]
fn no_ties() {
    for r in 1..=256 {
        for big in [6 * r - 2, 6 * r, 6 * r + 2] {
            assert_ne!((big * big) % 36, 18, "r {r}");
        }
    }
    for dx in (3..1600).step_by(6) {
        for dy in (3..1600).step_by(6) {
            assert_eq!((dx * dx + dy * dy) % 36, 18);
        }
    }
}
