//! Celis's line, integer only: the port by steps against nano9_raster's own
//! `celis::ThickLineFillAa`, pixel for pixel; the widths across the line by
//! steps and by the true width; the levels of both and of the line module
//! against the exact area of each one's rectangle. `cargo test --release
//! -- --nocapture`.
use primitives::celis::{Width, corners, draw};
use primitives::pixel::put_cov;
use nano9_raster::Plot;
use nano9_raster::celis::ThickLineFillAa;
use primitives::line::Line;

const W: isize = 96;
const H: isize = 80;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: isize) -> isize {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as isize
    }
}

fn lines() -> Vec<((isize, isize), (isize, isize), isize)> {
    let mut g = Rng(11);
    let mut v = Vec::new();
    for k in 0..1500 {
        let a = (g.next(W + 20) - 10, g.next(H + 20) - 10);
        let b = if k % 3 == 0 { (a.0 + g.next(15) - 7, a.1 + g.next(15) - 7) } else { (g.next(W + 20) - 10, g.next(H + 20) - 10) };
        v.push((a, b, 1 + 2 * g.next(9)));
    }
    v
}

fn image(f: impl FnOnce(&mut [u8])) -> Vec<u8> {
    let mut v = vec![0u8; (W * H) as usize];
    f(&mut v);
    v
}

#[test]
fn port_equals_nano9_raster() {
    let mut n = 0;
    for &(a, b, wd) in &lines() {
        for wd in [wd, wd + 1] {
            let ours = image(|f| draw(a, b, wd, Width::Steps, f, W as usize, H, 1));
            let theirs = image(|f| {
                for p in ThickLineFillAa::new(a, b, wd as f32) {
                    match p {
                        Plot::Span(s) => {
                            for x in s.x0..=s.x1 {
                                put_cov(f, W as usize, H as usize, x, s.y, 1, 255);
                            }
                        }
                        Plot::Point(((x, y), c)) => put_cov(f, W as usize, H as usize, x, y, 1, c),
                    }
                }
            });
            assert_eq!(ours, theirs, "{a:?} to {b:?} wd {wd}");
            n += 1;
        }
    }
    println!("port: {n} lines equal to nano9_raster's");
}

/// The width across the line, by the corners: steps against true.
#[test]
fn widths() {
    for wd in [3isize, 9, 17] {
        let mut s = String::new();
        for (deg, end) in [(0, (100, 0)), (30, (87, -50)), (45, (71, -71)), (70, (34, -94))] {
            let mut w = [0.0f64; 2];
            for (k, m) in [Width::Steps, Width::True].into_iter().enumerate() {
                let c = corners((0, 0), end, wd, m);
                let (dx, dy) = (end.0 as f64, end.1 as f64);
                let l = (dx * dx + dy * dy).sqrt();
                let across = |p: (isize, isize)| (dx * p.1 as f64 - dy * p.0 as f64) / l;
                w[k] = (across(c[0]) - across(c[1])).abs() + 1.0;
            }
            s += &format!("  {deg}°: steps {:.2}, true {:.2};", w[0], w[1]);
        }
        println!("width {wd}, across (corner to corner + 1):{s}");
    }
}

/// The levels against 3 × the exact area: Celis's rectangle, `wd` wide
/// (odd), from half a pixel before the start to half a pixel after the end
/// (its end pixels drawn whole); the line module from end to end.
#[test]
fn area() {
    let mut out = Vec::new();
    for k in 0..3 {
        let (mut worst, mut sum, mut n) = (0.0f64, 0.0f64, 0u64);
        for &((ax, ay), (bx, by), wd) in lines().iter().step_by(5) {
            if (ax, ay) == (bx, by) {
                continue;
            }
            let img = image(|f| match k {
                0 => Line::new(2 * ax as i32 + 1, 2 * ay as i32 + 1, 2 * bx as i32 + 1, 2 * by as i32 + 1, wd as i32, 1).rows(f, W as usize, H as i32),
                1 => draw((ax, ay), (bx, by), wd, Width::Steps, f, W as usize, H, 1),
                _ => draw((ax, ay), (bx, by), wd, Width::True, f, W as usize, H, 1),
            });
            let (fx, fy) = (ax as f64 + 0.5, ay as f64 + 0.5);
            let (ux, uy) = ((bx - ax) as f64, (by - ay) as f64);
            let len = (ux * ux + uy * uy).sqrt();
            let ext = if k == 0 { 0.0 } else { 0.5 };
            for y in 0..H {
                for x in 0..W {
                    let mut c = 0;
                    for j in 0..8 {
                        for i in 0..8 {
                            let px = x as f64 + (i as f64 + 0.5) / 8.0 - fx;
                            let py = y as f64 + (j as f64 + 0.5) / 8.0 - fy;
                            let s = (ux * py - uy * px) / len;
                            let t = (ux * px + uy * py) / len;
                            c += (s.abs() <= wd as f64 / 2.0 && t >= -ext && t <= len + ext) as u32;
                        }
                    }
                    let exact = 3.0 * c as f64 / 64.0;
                    let got = (img[(y * W + x) as usize] & 15) as f64;
                    if exact > 0.0 || got > 0.0 {
                        let e = (got - exact).abs();
                        worst = worst.max(e);
                        sum += e;
                        n += 1;
                    }
                }
            }
        }
        out.push(format!("{}: worst {worst:.2}, mean {:.3} ({n} pixels)", ["rows", "Celis by steps", "Celis, true width"][k], sum / n as f64));
    }
    for o in out {
        println!("area: {o}");
    }
}
