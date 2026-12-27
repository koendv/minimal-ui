//! Key g: the arc of minimal-draw (step 4 of the port) set by the finger,
//! from 135° clockwise to the finger's direction, the dial's ring (outer
//! radius R_OUT, width W); each touch the frame cleared, the arc drawn at
//! 8 bpp, the whole screen expanded and sent; the times on the console.
use esp_hal::time::Instant;
use esp_println::println;
use minimal_draw::arc::Arc;
use minimal_draw::ink::{Frame, Ink};
use minimal_ui::Bus;
use primitives::dial::Box;

use super::{R_OUT, SH, SW, Screen, W, send_with};

/// The arc's colour, at 3, 2 and 1 thirds over the background.
const fn clut() -> [[u8; 2]; 256] {
    let (bg, c) = ((16u32, 18u32, 24u32), (0u32, 190u32, 255u32));
    let mut t = [[0u8; 2]; 256];
    let mut i = 0;
    while i < 4 {
        // index 0 the background, 1 + k the level 3 - k
        let l = if i == 0 { 0 } else { 4 - i as u32 };
        let (r, g, b) = (mix(bg.0, c.0, l), mix(bg.1, c.1, l), mix(bg.2, c.2, l));
        let v = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
        t[i] = [(v >> 8) as u8, v as u8];
        i += 1;
    }
    t
}

/// `a` towards `b` by `l` thirds.
const fn mix(a: u32, b: u32, l: u32) -> u32 {
    (a * (3 - l) + b * l) / 3
}

static CLUT: [[u8; 2]; 256] = clut();

/// The arc to the finger at (x, y), drawn and sent.
pub fn show(screen: &mut Screen<'_>, fb: &mut [u8], x: i32, y: i32) {
    let (ux, uy) = (2 * x + 1 - SW, 2 * y + 1 - SH);
    let t0 = Instant::now();
    fb.fill(0);
    let t1 = Instant::now();
    Arc::new(SW, SH, R_OUT - W / 2, W, -1, 1, ux, uy).draw(&mut Frame::<8, 240, 240>::new(fb), &Ink::aa(1));
    let t2 = Instant::now();
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &CLUT);
    screen.bus.flush().unwrap();
    println!(
        "ring: to {x},{y}: cleared {} us, drawn {} us, expanded and sent {} us",
        (t1 - t0).as_micros(),
        (t2 - t1).as_micros(),
        t2.elapsed().as_micros()
    );
}
