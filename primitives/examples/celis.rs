//! The three bands of the Sunton's key k, zoomed 4 times: the line module's rows
//! at the top, Celis by steps in the middle, Celis by the true width at the
//! bottom; the levels as grey. Writes celis.ppm in the directory given.
use primitives::celis::{Width, draw};

fn main() {
    let (w, h, z) = (240usize, 192usize, 4usize);
    let mut fb = vec![0u8; w * h];
    for k in 0..3 {
        let y = 32 + 64 * k as isize;
        let one = |fb: &mut [u8], a: (isize, isize), b: (isize, isize), wd: isize| {
            if k == 0 {
                primitives::line::Line::new(2 * a.0 as i32 + 1, 2 * a.1 as i32 + 1, 2 * b.0 as i32 + 1, 2 * b.1 as i32 + 1, wd as i32, 1).rows(fb, w, h as i32);
            } else {
                draw(a, b, wd, if k == 1 { Width::Steps } else { Width::True }, fb, w, h as isize, 1);
            }
        };
        one(&mut fb, (30, y + 12), (110, y - 9), 9);
        one(&mut fb, (122, y + 24), (146, y - 18), 5);
        one(&mut fb, (160, y + 14), (212, y - 22), 3);
    }
    let mut out = format!("P6 {} {} 255\n", w * z, h * z).into_bytes();
    for y in 0..h * z {
        for x in 0..w * z {
            let g = (fb[(y / z) * w + x / z] & 15) * 85;
            let g = if (y / z) % 64 == 0 { 70 } else { g };
            out.extend([g, g, g]);
        }
    }
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::write(format!("{dir}/celis.ppm"), out).unwrap();
}
