//! The dial: the integer atan2 against the exact angle; `paint` against the
//! per-pixel pair; painting only the boxes of a change equals painting the
//! whole screen, for small steps, fast steps, jumps, the ends and touches
//! anywhere; the boxes' sizes printed (`-- --nocapture`); a picture.
use primitives::dial::{self as arc, Box, DEG, Dial, RANGE, Rgb};

const W: i32 = 240;

fn dial() -> Dial {
    Dial::new(240, 240, 120, 16, W, W)
}

fn whole(d: &Dial, fb: &mut [u8]) {
    d.paint(fb, Box { x0: 0, x1: W - 1, y0: 0, y1: W - 1 });
}

#[test]
fn atan2() {
    let mut worst = 0.0f64;
    for y in -240..=240 {
        for x in -240..=240 {
            if x == 0 && y == 0 {
                continue;
            }
            let e = (y as f64).atan2(x as f64).to_degrees().rem_euclid(360.0);
            let a = arc::atan2(y, x) as f64 / DEG as f64;
            let mut d = (a - e).abs();
            if d > 180.0 {
                d = 360.0 - d;
            }
            worst = worst.max(d);
        }
    }
    println!("atan2: worst {worst:.3} degrees");
    assert!(worst < 0.35);
}

#[test]
fn boxes() {
    let mut base = vec![0u8; (W * W) as usize];
    let mut d = dial();
    d.draw_ring(&mut base);
    let lit = base.iter().filter(|&&v| v != 0).count();
    // a sequence of sweeps: slow, fast, jumps, the ends, back
    let mut seq: Vec<i32> = (0..=135).map(|k| k * 2 * DEG).collect();
    seq.extend((0..=22).rev().map(|k| k * 12 * DEG));
    seq.extend([RANGE, 0, RANGE, 100 * DEG, 101 * DEG, 0, 0, 7, RANGE - 3, 180 * DEG, 180 * DEG + 1, 179 * DEG]);
    let mut fb = base.clone();
    whole(&d, &mut fb);
    let (mut px, mut n, mut most) = (0u32, 0u32, 0u32);
    for &s in &seq {
        let old = d.set_sweep(s);
        let mut p = 0;
        d.boxes(old, d.sweep(), |b| {
            d.paint(&mut fb, b);
            p += b.pixels();
        });
        let mut want = base.clone();
        whole(&d, &mut want);
        assert_eq!(fb, want, "sweep {old} to {s}");
        if (s - old).abs() <= 2 * DEG {
            px += p;
            n += 1;
        }
        most = most.max(p);
    }
    // touches anywhere: every 7th pixel of the screen, the dead zone too
    for y in (0..W).step_by(7) {
        for x in (0..W).step_by(11) {
            let old = d.set_point(x, y);
            d.boxes(old, d.sweep(), |b| d.paint(&mut fb, b));
            let mut want = base.clone();
            whole(&d, &mut want);
            assert_eq!(fb, want, "touch {x},{y}");
            for (i, &v) in fb.iter().enumerate() {
                if v & 15 != 0 {
                    assert_eq!(v >> 4, d.pair_at(i as i32 % W, i as i32 / W));
                }
            }
        }
    }
    println!("ring {lit} pixels; a 2° step: {} pixels boxed on average; the most for one change {most}", px / n.max(1));
}

#[test]
fn picture() {
    let clut = arc::clut565(Rgb(16, 18, 24), Rgb(48, 52, 64), Rgb(0, 190, 255));
    let mut out = format!("P6 {} {} 255\n", 2 * W, W).into_bytes();
    let mut frames = Vec::new();
    for s in [100 * DEG + 7, 237 * DEG] {
        let mut fb = vec![0u8; (W * W) as usize];
        let mut d = dial();
        d.draw_ring(&mut fb);
        d.set_sweep(s);
        whole(&d, &mut fb);
        frames.push(fb);
    }
    for y in 0..W as usize {
        for f in &frames {
            for x in 0..W as usize {
                let [h, l] = clut[f[y * W as usize + x] as usize];
                let v = u16::from_be_bytes([h, l]);
                out.extend([((v >> 11) << 3) as u8, (((v >> 5) & 63) << 2) as u8, ((v & 31) << 3) as u8]);
            }
        }
    }
    let dir = std::env::var("PICTURE_DIR").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    std::fs::write(format!("{dir}/dial.ppm"), out).unwrap();
}
