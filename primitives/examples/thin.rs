//! A thin circle compared: four panels a row, Wu's circle (floating point,
//! the reference of tests/wu_circle.rs), WuRing of width 1, one circle's
//! tent 1 - |F / 4M| (floating point), and the difference WuRing - Wu (red
//! brighter, blue darker, by one level light, by two full). 3 levels shown
//! as grey. Row 1: r 16 at 12x; row 2: r 60 at 3x. Writes thin.ppm in the
//! directory given, else the current one.
use primitives::wu_ring::WuRing;

fn wu(r: f64, dx: f64, dy: f64) -> f64 {
    let (ax, ay) = (dx.abs(), dy.abs());
    let mut c: f64 = 0.0;
    if ay <= r {
        let xc = (r * r - ay * ay).sqrt();
        if xc >= ay - 0.5 {
            c = c.max(1.0 - (xc - ax).abs());
        }
    }
    if ax <= r {
        let yc = (r * r - ax * ax).sqrt();
        if yc >= ax - 0.5 {
            c = c.max(1.0 - (yc - ay).abs());
        }
    }
    c.max(0.0)
}

fn lv(c: f64) -> i32 {
    (3.0 * c + 0.5).floor() as i32
}

/// The four panels of a circle of radius r: n x n pixels each, levels or,
/// in the fourth, the difference.
fn panels(r: i32) -> (i32, [Vec<i32>; 4]) {
    let n = 2 * r + 4;
    let c2 = n; // the centre on a pixel corner
    let g = WuRing::new(c2, c2, r, 1, 1);
    let mut img = vec![0u8; (n * n) as usize];
    g.draw(&mut img, n as usize, n, true, true);
    let mut p: [Vec<i32>; 4] = Default::default();
    for y in 0..n {
        for x in 0..n {
            let (dx2, v2) = ((2 * x + 1 - c2) as f64, (2 * y + 1 - c2) as f64);
            let want = lv(wu(r as f64, dx2 / 2.0, v2 / 2.0));
            let got = (img[(y * n + x) as usize] & 15) as i32;
            let m = dx2.abs().max(v2.abs());
            let q = 2.0 * r as f64;
            let tent = lv((1.0 - ((q * q - dx2 * dx2 - v2 * v2) / (4.0 * m)).abs()).max(0.0));
            p[0].push(want);
            p[1].push(got);
            p[2].push(tent);
            p[3].push(got - want);
        }
    }
    (n, p)
}

fn main() {
    let rows = [(16, 12), (60, 3)];
    let gap = 8;
    let size = |(r, z): (i32, i32)| (2 * r + 4) * z;
    let pw = rows.iter().map(|&k| size(k)).max().unwrap();
    let (w, h) = (4 * pw + 5 * gap, rows.iter().map(|&k| size(k)).sum::<i32>() + 3 * gap);
    let mut px = vec![[60u8, 60, 60]; (w * h) as usize];
    let mut oy = gap;
    for &(r, z) in &rows {
        let (n, p) = panels(r);
        for (k, pan) in p.iter().enumerate() {
            let ox = gap + k as i32 * (pw + gap);
            for y in 0..n * z {
                for x in 0..n * z {
                    let v = pan[((y / z) * n + x / z) as usize];
                    let c = if k < 3 {
                        let g = (v * 85) as u8;
                        [g, g, g]
                    } else {
                        match v {
                            0 => [0, 0, 0],
                            1 => [140, 30, 30],
                            d if d > 1 => [255, 60, 60],
                            -1 => [30, 30, 140],
                            _ => [60, 60, 255],
                        }
                    };
                    let edge = z >= 6 && (x % z == 0 || y % z == 0);
                    let c = if edge { [c[0].saturating_add(18), c[1].saturating_add(18), c[2].saturating_add(18)] } else { c };
                    px[((oy + y) * w + ox + x) as usize] = c;
                }
            }
        }
        oy += size((r, z)) + gap;
    }
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    out.extend(px.iter().flatten());
    std::fs::write(format!("{dir}/thin.ppm"), out).unwrap();
}
