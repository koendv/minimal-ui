//! The picture: rings of radius 3 to 50 and width 1 to 12, a disc clipped at
//! two edges; `ring15.ppm`, or `ring3.ppm` with `--features levels3`, scaled
//! 4 times; with `wu`, the two Wu circles, `wu3.ppm`.
//! `cargo run --release --example picture [DIR [wu]]`.
use primitives::ring::{LEVELS, Ring};
use primitives::wu_ring::WuRing;

fn main() {
    const PW: usize = 320;
    const PH: usize = 200;
    const S: usize = 4;
    let mut pic = vec![0u8; PW * PH];
    let rings = [
        (12, 12, 3, 1), (32, 12, 5, 2), (60, 14, 8, 3), (96, 16, 10, 5), (134, 18, 12, 8),
        (175, 22, 16, 1), (222, 24, 18, 2), (275, 26, 22, 4),
        (50, 100, 40, 1), (150, 110, 45, 6), (255, 120, 50, 12), (30, 170, 20, 41),
    ];
    let wu = std::env::args().nth(2).as_deref() == Some("wu");
    let levels = if wu { 3 } else { LEVELS };
    for (k, &(cx, cy, r, w)) in rings.iter().enumerate() {
        let p = (k & 1) as i32;
        if wu {
            WuRing::new(2 * cx + p, 2 * cy + p, r, w, 1).draw(&mut pic, PW, PH as i32, true, true);
            continue;
        }
        let mut g = Ring::new(2 * cx + p, 2 * cy + p, r, w, 1);
        for y in 0..PH {
            g.row(y as i32, &mut pic[y * PW..(y + 1) * PW]);
        }
    }
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let path = if wu { format!("{dir}/wu3.ppm") } else { format!("{dir}/ring{LEVELS}.ppm") };
    let mut out = format!("P6 {} {} 255\n", PW * S, PH * S).into_bytes();
    for y in 0..PH * S {
        for x in 0..PW * S {
            let i = (pic[(y / S) * PW + x / S] & 15) as i32 * 15 / levels;
            let mix = |a: i32, b: i32| (a + (b - a) * i / 15) as u8;
            out.extend([mix(24, 240), mix(26, 200), mix(32, 60)]);
        }
    }
    std::fs::write(&path, out).unwrap();
    println!("{path}");
}
