//! The ring's checks: 152 images (radius 1 to 40, w 1 to 9, the centre on a
//! pixel and on a corner; clipped at the four edges; in strips; started
//! late) against the frozen images of the C version (`ref15.txt`,
//! `ref3.txt`, a checksum an image); the row walk against the per-pixel
//! formula; the error against an exact annulus. With `--features levels3`
//! the 3 levels. `cargo test --release -- --nocapture` prints the errors.
use primitives::ring::{LEVELS, Ring};

const W: usize = 96;
const H: usize = 96;

fn draw(g: &mut Ring, img: &mut [u8], y0: usize, y1: usize) {
    for y in y0..y1 {
        g.row(y as i32, &mut img[y * W..(y + 1) * W]);
    }
}

fn fnv(img: &[u8]) -> u64 {
    img.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The exact coverage of pixel (x, y) by the annulus, 16 x 16 samples.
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

/// The images in the order of the frozen checksums; the errors checked on
/// the way.
fn images() -> Vec<Vec<u8>> {
    let mut images = Vec::new();
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0, 0u32);
    println!("  r  w  centre   max err  mean err  area ratio  (levels of 15, edge pixels)");
    for r in [1, 2, 3, 4, 6, 10, 20, 40] {
        for w in 1..=9 {
            for par in 0..2 {
                let (cx2, cy2) = (2 * (W as i32 / 2) + par, 2 * (H as i32 / 2) + par);
                let mut img = vec![0u8; W * H];
                let mut g = Ring::new(cx2, cy2, r, w, 3);
                draw(&mut g, &mut img, 0, H);
                let (ro, ri) = (r as f64 + w as f64 / 2.0, (r as f64 - w as f64 / 2.0).max(0.0));
                let (mut mx, mut sa, mut area, mut k) = (0.0f64, 0.0, 0.0, 0u32);
                for y in 0..H {
                    for x in 0..W {
                        let v = img[y * W + x];
                        assert_eq!((v & 15) as i32, g.direct(x as i32, y as i32), "the walk, r {r} w {w} at {x},{y}");
                        assert!(v == 0 || v >> 4 == 3, "the pair");
                        let e = exact(cx2 as f64 / 2.0, cy2 as f64 / 2.0, ri, ro, x, y) * 15.0;
                        let got = (v & 15) as f64 * 15.0 / LEVELS as f64;
                        area += got / 15.0;
                        if (e > 0.0 && e < 15.0) || (got > 0.0 && got < 15.0) {
                            mx = mx.max((got - e).abs());
                            sa += (got - e).abs();
                            k += 1;
                        }
                    }
                }
                if r >= 3 {
                    worst = worst.max(mx);
                }
                sum += sa;
                n += k;
                if w <= 2 || w == 5 || w >= 2 * r {
                    let ratio = area / (core::f64::consts::PI * (ro * ro - ri * ri));
                    let c = if par == 1 { "pixel " } else { "corner" };
                    println!("{r:3} {w:2}  {c}  {mx:7.2}  {:8.2}  {ratio:10.3}", if k > 0 { sa / k as f64 } else { 0.0 });
                }
                images.push(img);
            }
        }
    }
    let mean = sum / n as f64;
    println!("all: worst {worst:.2} levels (r >= 3), mean {mean:.2} over {n} edge pixels");
    // the C version's figures, kept as bounds
    let (w_max, m_max) = if LEVELS == 15 { (4.96, 0.38) } else { (6.96, 1.22) };
    assert!(worst <= w_max && mean <= m_max, "the error grew: worst {worst:.2}, mean {mean:.2}");
    for c in 0..4 {
        let cx2 = if c & 1 != 0 { 2 * W as i32 - 11 } else { 9 };
        let cy2 = if c & 2 != 0 { 2 * H as i32 - 7 } else { 5 };
        let mut img = vec![0u8; W * H];
        let mut g = Ring::new(cx2, cy2, 30, 5, 1);
        draw(&mut g, &mut img, 0, H);
        for (i, &v) in img.iter().enumerate() {
            assert_eq!((v & 15) as i32, g.direct((i % W) as i32, (i / W) as i32), "clipped, case {c}");
        }
        let mut strips = vec![0u8; W * H];
        let mut g = Ring::new(cx2, cy2, 30, 5, 1);
        for s in (0..H).step_by(8) {
            draw(&mut g, &mut strips, s, s + 8);
        }
        assert_eq!(strips, img, "strips, case {c}");
        images.push(img.clone());
        let mut late = vec![0u8; W * H];
        let mut g = Ring::new(cx2, cy2, 30, 5, 1);
        draw(&mut g, &mut late, 40, H);
        assert_eq!(late[40 * W..], img[40 * W..], "late start, case {c}");
        images.push(late);
    }
    images
}

#[test]
fn rings() {
    let frozen = if LEVELS == 15 { include_str!("ref15.txt") } else { include_str!("ref3.txt") };
    let frozen: Vec<u64> =
        frozen.lines().filter(|l| !l.starts_with('#')).map(|l| u64::from_str_radix(l, 16).unwrap()).collect();
    let images = images();
    assert_eq!(images.len(), frozen.len(), "the number of images");
    for (i, (img, &h)) in images.iter().zip(&frozen).enumerate() {
        assert_eq!(fnv(img), h, "image {i} differs from the frozen image");
    }
}
