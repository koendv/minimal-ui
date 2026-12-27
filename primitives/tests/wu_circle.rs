//! A thin circle: `WuRing` of width 1 (edges at r - 1/2 and r + 1/2)
//! against Xiaolin Wu's circle. The reference in floating point: per
//! octant, the curve's exact position along the minor axis, sqrt(r² - d²);
//! the two pixels around it take 1 - frac and frac (a tent of width 2 along
//! the axis); where the two octants meet, the larger; then 3 levels,
//! rounded. Radii 1 to 120, the centre on a pixel and on a corner.
//! `cargo test --release --features levels3 --test wu_circle -- --nocapture`.
use primitives::wu_ring::WuRing;

/// Wu's circle at pixel offset (dx, dy) from the centre: the coverage, 0..1.
fn wu(r: f64, dx: f64, dy: f64) -> f64 {
    let (ax, ay) = (dx.abs(), dy.abs());
    let mut c: f64 = 0.0;
    // the octant near angle 0: a row, the curve at x = sqrt(r² - dy²)
    if ay <= r {
        let xc = (r * r - ay * ay).sqrt();
        if xc >= ay - 0.5 {
            c = c.max(1.0 - (xc - ax).abs());
        }
    }
    // the octant near angle 90: a column
    if ax <= r {
        let yc = (r * r - ax * ax).sqrt();
        if yc >= ax - 0.5 {
            c = c.max(1.0 - (yc - ay).abs());
        }
    }
    c.max(0.0)
}

#[test]
fn width_one_against_wu() {
    let (mut px, mut lit, mut diff, mut most) = (0u64, 0u64, 0u64, 0i32);
    let (mut more, mut less) = (0u64, 0u64);
    let mut worst_r = Vec::new();
    for r in 1..=120 {
        for par in 0..2 {
            let n = 2 * r + 8;
            let c2 = 2 * (n / 2) + par;
            let g = WuRing::new(c2, c2, r, 1, 1);
            let mut img = vec![0u8; (n * n) as usize];
            g.draw(&mut img, n as usize, n, true, true);
            let mut d_r = 0;
            for y in 0..n {
                for x in 0..n {
                    let got = (img[(y * n + x) as usize] & 15) as i32;
                    let dx = (2 * x + 1 - c2) as f64 / 2.0;
                    let dy = (2 * y + 1 - c2) as f64 / 2.0;
                    let want = (3.0 * wu(r as f64, dx, dy) + 0.5).floor() as i32;
                    px += 1;
                    lit += (got > 0 || want > 0) as u64;
                    if got != want {
                        diff += 1;
                        d_r += 1;
                        more += (got > want) as u64;
                        less += (got < want) as u64;
                        most = most.max((got - want).abs());
                    }
                }
            }
            if r <= 3 || r % 30 == 0 {
                worst_r.push(format!("r {r}{}: {d_r}", if par == 1 { " corner" } else { "" }));
            }
        }
    }
    println!("{lit} pixels lit of {px}; {diff} differ ({:.1} %), {more} brighter, {less} darker; the largest difference {most} level(s)",
        100.0 * diff as f64 / lit as f64);
    println!("differing pixels: {}", worst_r.join(", "));
    // brighter only: the ring's width along the axis is 1/cos of the angle
    assert_eq!(less, 0);
    let _ = most;
}

#[test]
fn where_they_differ() {
    let r = 60;
    let n = 2 * r + 8;
    let c2 = 2 * (n / 2);
    let g = WuRing::new(c2, c2, r, 1, 1);
    let mut img = vec![0u8; (n * n) as usize];
    g.draw(&mut img, n as usize, n, true, true);
    let mut hist = [0u32; 10];
    let mut shown = 0;
    for y in 0..n {
        for x in 0..n {
            let got = (img[(y * n + x) as usize] & 15) as i32;
            let dx = (2 * x + 1 - c2) as f64 / 2.0;
            let dy = (2 * y + 1 - c2) as f64 / 2.0;
            let c = wu(r as f64, dx, dy);
            let want = (3.0 * c + 0.5).floor() as i32;
            if got != want {
                let a = dy.abs().atan2(dx.abs()).to_degrees();
                hist[(a / 9.0).min(9.0) as usize] += 1;
                if dx > 0.0 && dy >= 0.0 && shown < 12 {
                    let d = (dx * dx + dy * dy).sqrt();
                    println!("dx {dx} dy {dy}: wu {c:.3} -> {want}, WuRing {got}; distance from the curve {:.3}", d - r as f64);
                    shown += 1;
                }
            }
        }
    }
    println!("differences by angle, 9° bins: {hist:?}");
}

/// The two causes apart: WuRing's model in floating point (the linear
/// coverage ½ + F/4M per edge, the edges subtracted, then rounded) against
/// Wu's tent, and against WuRing's integer levels (each edge rounded).
#[test]
fn the_causes() {
    let (mut lin, mut quant, mut two) = (0u64, 0u64, Vec::new());
    for r in 1..=120 {
        for par in 0..2 {
            let n = 2 * r + 8;
            let c2 = 2 * (n / 2) + par;
            let g = WuRing::new(c2, c2, r, 1, 1);
            let mut img = vec![0u8; (n * n) as usize];
            g.draw(&mut img, n as usize, n, true, true);
            for y in 0..n {
                for x in 0..n {
                    let got = (img[(y * n + x) as usize] & 15) as i32;
                    let (dx2, v2) = ((2 * x + 1 - c2) as f64, (2 * y + 1 - c2) as f64);
                    let m = dx2.abs().max(v2.abs());
                    let cov = |q: f64| (0.5 + (q * q - dx2 * dx2 - v2 * v2) / (4.0 * m)).clamp(0.0, 1.0);
                    let c = cov(2.0 * r as f64 + 1.0) - cov(2.0 * r as f64 - 1.0);
                    let model = (3.0 * c + 0.5).floor() as i32;
                    let want = (3.0 * wu(r as f64, dx2 / 2.0, v2 / 2.0) + 0.5).floor() as i32;
                    lin += (model != want) as u64;
                    quant += (model != got) as u64;
                    if (got - want).abs() > 1 && two.len() < 6 {
                        two.push(format!("r {r} par {par} ({},{}): wu {want} model {model} WuRing {got}", dx2 / 2.0, v2 / 2.0));
                    }
                }
            }
        }
    }
    // the tent of one circle by the same linear distance: 1 - |F / 4M|
    let mut tent = 0u64;
    for r in 1..=120 {
        for par in 0..2 {
            let n = 2 * r + 8;
            let c2 = 2 * (n / 2) + par;
            for y in 0..n {
                for x in 0..n {
                    let (dx2, v2) = ((2 * x + 1 - c2) as f64, (2 * y + 1 - c2) as f64);
                    let m = dx2.abs().max(v2.abs());
                    let q = 2.0 * r as f64;
                    let c = (1.0 - ((q * q - dx2 * dx2 - v2 * v2) / (4.0 * m)).abs()).max(0.0);
                    let a = (3.0 * c + 0.5).floor() as i32;
                    let want = (3.0 * wu(r as f64, dx2 / 2.0, v2 / 2.0) + 0.5).floor() as i32;
                    tent += (a != want) as u64;
                }
            }
        }
    }
    println!("the linear model against Wu: {lin} pixels differ; WuRing's levels against the linear model: {quant}; one circle's tent against Wu: {tent}");
    assert_eq!(quant, 0);
    for t in two {
        println!("{t}");
    }
}
