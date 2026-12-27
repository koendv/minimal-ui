//! The thick polyline: against the distance to the polyline, in floating
//! point; in strips; round ends. `cargo test --release --test polyline`.
use primitives::polyline::draw;

const W: i32 = 96;
const H: i32 = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// The level at (x, y) by the distance of its centre to the polyline.
fn exact(ys: &[i32], x0: i32, sh: u32, w: i32, x: i32, y: i32) -> u8 {
    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
    let pt = |i: usize| ((x0 + ((i as i32) << sh)) as f64 + 0.5, ys[i] as f64 / 2.0);
    let mut d = f64::MAX;
    for i in 0..ys.len() {
        let (ax, ay) = pt(i);
        d = d.min(((px - ax).powi(2) + (py - ay).powi(2)).sqrt());
        if i + 1 < ys.len() {
            let (bx, by) = pt(i + 1);
            let (ux, uy) = (bx - ax, by - ay);
            let t = ((px - ax) * ux + (py - ay) * uy) / (ux * ux + uy * uy);
            if (0.0..=1.0).contains(&t) {
                d = d.min(((px - ax) * uy - (py - ay) * ux).abs() / (ux * ux + uy * uy).sqrt());
            }
        }
    }
    let r = w as f64 / 2.0;
    [r + 1.0 / 3.0, r, r - 1.0 / 3.0].iter().map(|&t| (d <= t) as u8).sum()
}

fn case(g: &mut Rng) -> (Vec<i32>, i32, u32, i32) {
    let sh = g.next(3) as u32;
    let len = 2 + g.next(40) as usize;
    let steep = g.next(3);
    let mut y = g.next(2 * H);
    let ys = (0..len)
        .map(|_| {
            y = match steep {
                0 => g.next(2 * H + 40) - 20,
                _ => (y + g.next(41) - 20).clamp(-20, 2 * H + 20),
            };
            y
        })
        .collect();
    (ys, g.next(W) - 20, sh, 1 + g.next(8))
}

#[test]
fn against_the_distance() {
    let mut g = Rng(41);
    let (mut same, mut all, mut lit) = (0u64, 0u64, 0u64);
    for n in 0..2000 {
        let (ys, x0, sh, w) = case(&mut g);
        let mut img = vec![0u8; (W * H) as usize];
        draw(&ys, x0, sh, w, 1, &mut img, W as usize, H);
        for y in 0..H {
            for x in 0..W {
                let (got, want) = (img[(y * W + x) as usize], exact(&ys, x0, sh, w, x, y));
                let l = got & 15;
                assert!(got == 0 || got >> 4 == 1);
                assert!((l as i32 - want as i32).abs() <= 1, "case {n} ({x}, {y}): {l} against {want}; {ys:?} x0 {x0} sh {sh} w {w}");
                if want > 0 || l > 0 {
                    all += 1;
                    same += (l == want) as u64;
                    lit += (l > 0) as u64;
                }
            }
        }
    }
    println!("polyline: the level of the distance at {same} of {all} pixels near the polyline");
    assert!(lit > 100_000);
    assert!(same * 100 >= all * 98, "{same} of {all}");
}

#[test]
fn strips() {
    let mut g = Rng(42);
    for n in 0..500 {
        let (ys, x0, sh, w) = case(&mut g);
        let mut whole = vec![0u8; (W * H) as usize];
        draw(&ys, x0, sh, w, 1, &mut whole, W as usize, H);
        let s = 1 + g.next(16);
        let mut img = vec![0u8; (W * H) as usize];
        let mut y0 = 0;
        while y0 < H {
            let m = s.min(H - y0);
            let mut strip = vec![0u8; (W * m) as usize];
            let shifted: Vec<i32> = ys.iter().map(|y| y - 2 * y0).collect();
            draw(&shifted, x0, sh, w, 1, &mut strip, W as usize, m);
            img[(y0 * W) as usize..((y0 + m) * W) as usize].copy_from_slice(&strip);
            y0 += m;
        }
        assert_eq!(img, whole, "case {n}, strips of {s}");
    }
}

/// A flat polyline: `w` rows of level 3 across, the ends round: the end
/// columns lower.
#[test]
fn flat_round_ends() {
    for w in [2, 4, 8] {
        // y 40.0, on a row edge: an even width whole rows
        let ys = [80; 20];
        let mut img = vec![0u8; (W * H) as usize];
        draw(&ys, 10, 1, w, 1, &mut img, W as usize, H);
        let full = |x: i32| (0..H).filter(|&y| img[(y * W + x) as usize] & 15 == 3).count() as i32;
        assert_eq!(full(40), w, "w {w}");
        assert!(full(10 + 38 + w / 2) < w, "w {w}: the end not round");
        assert!(full(10 - w / 2) < w, "w {w}: the start not round");
    }
}
