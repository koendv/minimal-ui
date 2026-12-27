//! The rounded box: the corner's table against its definition for every
//! radius; `rows` against the per-pixel levels at 4 and 8 bpp, clipped, in
//! strips; boxes over each other by the rule of the inks; the levels
//! against the area. `cargo test --release --test rbox`.
use minimal_draw::ink::{Frame, Ink, get, row_bytes};
use minimal_draw::rbox::{Corner, RoundBox, RoundFrame};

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
        let (x, y) = (g.next(WI + 40) - 30, g.next(HI + 40) - 30);
        let (w, h) = (g.next(WI) + 1, g.next(HI) + 1);
        let r = g.next(40);
        v.push((x, y, w, h, Corner::new(r, w, h)));
    }
    v
}

/// The levels of a frame drawn in `INK` over the background 0.
fn levels<const BPP: u32>(buf: &[u8]) -> Vec<u8> {
    let s = row_bytes::<BPP>(W);
    let mut v = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let i = get::<BPP>(&buf[y * s..], x);
            v.push(if i == 0 { 0 } else { 4 - i });
        }
    }
    v
}

/// The levels by `direct`, every pixel.
fn want(direct: impl Fn(i32, i32) -> u8) -> Vec<u8> {
    (0..HI).flat_map(|y| (0..WI).map(move |x| (x, y))).map(|(x, y)| direct(x, y)).collect()
}

/// A drawing into a whole frame, and into strips of `S` rows: the bytes.
fn draw<const BPP: u32>(d: &dyn Fn(&mut Frame<BPP, W, H>)) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    d(&mut Frame::new(&mut buf));
    buf
}

fn strips<const BPP: u32, const S: usize>(d: &dyn Fn(&mut Frame<BPP, W, S>)) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    for (k, s) in buf.chunks_mut(Frame::<BPP, W, S>::LEN).enumerate() {
        d(&mut Frame::strip(s, (k * S) as i32));
    }
    buf
}

fn rows_exact_at<const BPP: u32>() {
    let mut lit = [0usize; 4];
    for (n, (x, y, w, h, c)) in cases().iter().enumerate() {
        let b = RoundBox::new(*x, *y, *w, *h, c.table());
        let got = levels::<BPP>(&draw::<BPP>(&|f| b.rows(f, &INK)));
        let r = want(|x, y| b.direct(x, y));
        r.iter().for_each(|&l| lit[l as usize] += 1);
        assert_eq!(got, r, "bpp {BPP}, box {n}: ({x}, {y}) {w} × {h} r {}", c.radius());
    }
    assert!(lit[1] > 1000 && lit[2] > 1000 && lit[3] > 100_000, "{lit:?}");
}

#[test]
fn rows_exact() {
    rows_exact_at::<8>();
    rows_exact_at::<4>();
}

/// In strips of 1, 5 and 16 rows, the screen's coordinates: the same bytes
/// as the whole frame.
fn strips_at<const BPP: u32>() {
    for (n, (x, y, w, h, c)) in cases().iter().enumerate().take(500) {
        let b = RoundBox::new(*x, *y, *w, *h, c.table());
        let whole = draw::<BPP>(&|f| b.rows(f, &INK));
        assert_eq!(strips::<BPP, 1>(&|f| b.rows(f, &INK)), whole, "bpp {BPP}, box {n}, strips of 1");
        assert_eq!(strips::<BPP, 5>(&|f| b.rows(f, &INK)), whole, "bpp {BPP}, box {n}, strips of 5");
        assert_eq!(strips::<BPP, 16>(&|f| b.rows(f, &INK)), whole, "bpp {BPP}, box {n}, strips of 16");
    }
}

#[test]
fn box_strips() {
    strips_at::<8>();
    strips_at::<4>();
}

/// Boxes over each other, each its own anti-aliased ink: by the rule of the
/// inks, between inks the last write wins, within an ink the higher level.
/// (Before the inks every box kept the higher level, whatever its colour.)
fn overlap_at<const BPP: u32>() {
    let all = cases();
    let mut g = Rng(23);
    let s = row_bytes::<BPP>(W);
    for n in 0..300 {
        let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
        let mut want = vec![0u8; W * H];
        for i in 0..2 + g.next(4) {
            let (x, y, w, h, c) = &all[g.next(all.len() as i32) as usize];
            // the same ink twice now and then
            let base = 1 + 3 * (i as u8 % 3);
            let b = RoundBox::new(*x, *y, *w, *h, c.table());
            b.rows(&mut Frame::<BPP, W, H>::new(&mut buf), &Ink::aa(base));
            for (p, o) in want.iter_mut().enumerate() {
                let v = b.direct((p % W) as i32, (p / W) as i32);
                let mine = (base..=base + 3 - v.max(1)).contains(o);
                if v == 3 || (v > 0 && !mine) {
                    *o = base + 3 - v;
                }
            }
        }
        let got: Vec<u8> = (0..W * H).map(|p| get::<BPP>(&buf[(p / W) * s..], p % W)).collect();
        assert_eq!(got, want, "bpp {BPP}, case {n}");
    }
}

#[test]
fn overlap() {
    overlap_at::<8>();
    overlap_at::<4>();
}

/// The level against the corner pixel's area, 64 × 64 samples: never more
/// than a level off, and the same as round(3 × area) at most pixels.
#[test]
fn area() {
    let (mut same, mut all) = (0, 0);
    for r in 1..=40 {
        let c = Corner::<40>::new(r, 2 * r, 2 * r);
        let b = RoundBox::new(0, 0, 2 * r, 2 * r, c.table());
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

/// A frame of the cases: its number, x, y, w, h, the corner, the
/// thickness, the inner corner.
type Case = (usize, i32, i32, i32, i32, Corner<64>, i32, Corner<64>);

/// The frames of the cases, 1 to 12 pixels thick, the inner corner of
/// radius r − t.
fn frames() -> Vec<Case> {
    let mut g = Rng(24);
    cases()
        .into_iter()
        .enumerate()
        .map(|(n, (x, y, w, h, c))| {
            let t = 1 + g.next(12);
            let inner = Corner::<64>::new(c.radius() - t, w - 2 * t, h - 2 * t);
            (n, x, y, w, h, c, t, inner)
        })
        .collect()
}

/// Exact against the per-pixel levels, clipped, at both depths; in strips
/// the same bytes.
fn frame_exact_at<const BPP: u32>() {
    let mut lit = [0usize; 4];
    for (n, x, y, w, h, c, t, inner) in frames() {
        let f: RoundFrame = RoundBox::new(x, y, w, h, c.table()).frame(t, inner.table());
        let r = want(|x, y| f.direct(x, y));
        r.iter().for_each(|&l| lit[l as usize] += 1);
        let whole = draw::<BPP>(&|fr| f.rows(fr, &INK));
        assert_eq!(levels::<BPP>(&whole), r, "bpp {BPP}, frame {n}: ({x}, {y}) {w} × {h} r {} t {t}", c.radius());
        if n < 500 {
            assert_eq!(strips::<BPP, 1>(&|fr| f.rows(fr, &INK)), whole, "bpp {BPP}, frame {n}, strips of 1");
            assert_eq!(strips::<BPP, 16>(&|fr| f.rows(fr, &INK)), whole, "bpp {BPP}, frame {n}, strips of 16");
        }
    }
    assert!(lit[1] > 1000 && lit[2] > 1000 && lit[3] > 50_000, "{lit:?}");
}

#[test]
fn frame_exact() {
    frame_exact_at::<8>();
    frame_exact_at::<4>();
}

/// The inner box within the outer box's full part, so the frame's two
/// groups of runs per row nested and apart; the frame the outer box less 3
/// minus the inner.
#[test]
fn frame_and_inside() {
    for (n, x, y, w, h, c, t, inner) in frames() {
        let b = RoundBox::new(x, y, w, h, c.table());
        let f = b.frame(t, inner.table());
        let i = RoundBox::new(x + t, y + t, w - 2 * t, h - 2 * t, inner.table());
        for yy in -2..HI {
            for xx in -2..WI {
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
