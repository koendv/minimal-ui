//! The ring as two Wu circles: the frame against the per-pixel formula,
//! the halves drawn apart against the mirrored frame, clipping; the error
//! against an exact annulus; with `--features levels3` the difference from
//! `Ring`. `cargo test --release --features levels3 --test wu -- --nocapture`.
use primitives::ring::{LEVELS, Ring};
use primitives::wu_ring::WuRing;

const W: usize = 96;
const H: usize = 96;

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

#[test]
fn wu_rings() {
    let (mut worst, mut sum, mut n) = (0.0f64, 0.0, 0u32);
    let (mut rworst, mut rsum) = (0.0f64, 0.0);
    let (mut differ, mut maxdiff, mut lit) = (0u32, 0i32, 0u32);
    for r in [1, 2, 3, 4, 6, 10, 20, 40] {
        for w in 1..=9 {
            for par in 0..2 {
                let (cx2, cy2) = (2 * (W as i32 / 2) + par, 2 * (H as i32 / 2) + par);
                let g = WuRing::new(cx2, cy2, r, w, 3);
                let mut img = vec![0u8; W * H];
                g.draw(&mut img, W, H as i32, true, true);
                let mut halves = vec![0u8; W * H];
                g.draw(&mut halves, W, H as i32, true, false);
                g.draw(&mut halves, W, H as i32, false, true);
                assert_eq!(halves, img, "halves, r {r} w {w}");
                let mut ring = vec![0u8; W * H];
                let mut rg = Ring::new(cx2, cy2, r, w, 3);
                for y in 0..H {
                    rg.row(y as i32, &mut ring[y * W..(y + 1) * W]);
                }
                let (ro, ri) = (r as f64 + w as f64 / 2.0, (r as f64 - w as f64 / 2.0).max(0.0));
                for y in 0..H {
                    for x in 0..W {
                        let v = img[y * W + x];
                        assert_eq!((v & 15) as i32, g.direct(x as i32, y as i32), "r {r} w {w} par {par} at {x},{y}");
                        assert!(v == 0 || v >> 4 == 3);
                        let e = exact(cx2 as f64 / 2.0, cy2 as f64 / 2.0, ri, ro, x, y) * 15.0;
                        let got = (v & 15) as f64 * 5.0;
                        let rv = (ring[y * W + x] & 15) as f64 * 15.0 / LEVELS as f64;
                        if (e > 0.0 && e < 15.0) || (got > 0.0 && got < 15.0) {
                            if r >= 3 {
                                worst = worst.max((got - e).abs());
                                rworst = rworst.max((rv - e).abs());
                            }
                            sum += (got - e).abs();
                            rsum += (rv - e).abs();
                            n += 1;
                        }
                        if LEVELS == 3 {
                            let d = (v & 15) as i32 - (ring[y * W + x] & 15) as i32;
                            differ += (d != 0) as u32;
                            maxdiff = maxdiff.max(d.abs());
                            lit += (v != 0 || ring[y * W + x] != 0) as u32;
                        }
                    }
                }
            }
        }
    }
    println!("against an exact annulus, levels of 15, edge pixels {n}:");
    println!("  two Wu circles:  worst {worst:.2} (r >= 3), mean {:.2}", sum / n as f64);
    println!("  Ring ({LEVELS} levels): worst {rworst:.2} (r >= 3), mean {:.2}", rsum / n as f64);
    if LEVELS == 3 {
        println!("against Ring at 3 levels: {differ} of {lit} lit pixels differ, by at most {maxdiff} level(s)");
    }
    // clipped at the four edges
    for c in 0..4 {
        let cx2 = if c & 1 != 0 { 2 * W as i32 - 11 } else { 9 };
        let cy2 = if c & 2 != 0 { 2 * H as i32 - 7 } else { 5 };
        let g = WuRing::new(cx2, cy2, 30, 5, 1);
        let mut img = vec![0u8; W * H];
        g.draw(&mut img, W, H as i32, true, true);
        for (i, &v) in img.iter().enumerate() {
            assert_eq!((v & 15) as i32, g.direct((i % W) as i32, (i / W) as i32), "clipped, case {c} at {i}");
        }
    }
}

/// `with_outer(r_out, w)` is `new(r_out - w/2, w)` for even w.
#[test]
fn with_outer() {
    for (r, w) in [(20, 2), (40, 8), (45, 16)] {
        let (a, b) = (WuRing::with_outer(97, 97, r, w, 1), WuRing::new(97, 97, r - w / 2, w, 1));
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                assert_eq!(a.direct(x, y), b.direct(x, y));
            }
        }
    }
}
