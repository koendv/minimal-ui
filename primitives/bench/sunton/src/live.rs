//! The live trace: four channels, each a sine and a harmonic, the
//! harmonic's phase moving frame by frame, noise added; per column and
//! channel a moving average,
//! `avg += (new − avg) >> k`, in 1/256 pixel; where its row changes, the
//! old dot erased and the new one put. Sent three ways: a window a pixel
//! (the old dot, the new), a window a column (from the old row to the new),
//! the whole frame. Per way and k, F frames: the columns changed, the
//! drawing (the signal's sines included) and the sending in
//! microseconds. Then SHOW frames on the screen, the whole frame sent.
use esp_hal::time::Instant;
use esp_println::println;
use minimal_ui::Bus;
use primitives::dial::Box;
use primitives::math::{ONE, sin};

use super::{Screen, SCOPE, SH, SW, send_with};

const N: usize = 240;
const F: u32 = 100;
const SHOW: u32 = 400;

/// Channel c at column x in frame f, doubled y: the sine of c + 1 periods
/// across, 30 pixels, and its harmonic 2, 3, 2, 3, 12 pixels, its phase 6°
/// a frame (7°, 8°, 9° the other channels); about row 60 + 40c.
fn signal(c: usize, x: i32, f: i32) -> i32 {
    let c1 = c as i32;
    let t = 6 * (c1 + 1) * x;
    let h = [2, 3, 2, 3][c];
    let v = 30 * sin(t) + 12 * sin(h * t + 4 * (6 + c1) * f);
    2 * (60 + 40 * c1) - (2 * v + ONE / 2).div_euclid(ONE)
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// A change: the column, the old row (255 none), the new.
#[derive(Clone, Copy, Default)]
struct Change {
    x: u8,
    old: u8,
    new: u8,
}

pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    println!("live: k, way; a frame: columns changed, drawing us, sending us (of {F} frames)");
    // the whole frame sent, once a frame (agreed); a window a pixel or a
    // column by the ways 0 and 1
    for (k, way, frames) in [(2u32, 2, F), (3, 2, F), (2, 2, SHOW)] {
        {
            let mut rng = Rng(12345);
            // the averages in 1/256 pixel from doubled y; the rows drawn
            let mut avg = [[0i32; N]; 4];
            let mut row = [[255u8; N]; 4];
            fb.fill(0);
            for c in 0..4 {
                for x in 0..N {
                    avg[c][x] = signal(c, x as i32, 0) * 128;
                    let r = (avg[c][x] >> 8).clamp(0, SH - 1) as u8;
                    row[c][x] = r;
                    fb[r as usize * SW as usize + x] = ((c as u8 + 1) << 4) | 3;
                }
            }
            send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &SCOPE);
            screen.bus.flush().unwrap();
            let (mut changed, mut draw, mut send) = (0u32, 0u64, 0u64);
            let mut ch = [Change::default(); 4 * N];
            for f in 0..frames as i32 {
                let t0 = Instant::now();
                let mut n = 0;
                for c in 0..4 {
                    let v = ((c as u8 + 1) << 4) | 3;
                    for x in 0..N {
                        // noise of ±2 doubled units, ±1 pixel
                        let noise = (rng.next() % 5) as i32 - 2;
                        let new = (signal(c, x as i32, f) + noise) * 128;
                        avg[c][x] += (new - avg[c][x]) >> k;
                        let r = (avg[c][x] >> 8).clamp(0, SH - 1) as u8;
                        let old = row[c][x];
                        if r == old {
                            continue;
                        }
                        // the old dot: another channel's there, or the background
                        let o = old as usize * SW as usize + x;
                        fb[o] = (0..4).find(|&d| d != c && row[d][x] == old).map_or(0, |d| ((d as u8 + 1) << 4) | 3);
                        fb[r as usize * SW as usize + x] = v;
                        row[c][x] = r;
                        ch[n] = Change { x: x as u8, old, new: r };
                        n += 1;
                    }
                }
                let t1 = Instant::now();
                for c in &ch[..n] {
                    let x = c.x as i32;
                    match way {
                        0 => {
                            send_with(screen, fb, Box { x0: x, x1: x, y0: c.old as i32, y1: c.old as i32 }, &SCOPE);
                            send_with(screen, fb, Box { x0: x, x1: x, y0: c.new as i32, y1: c.new as i32 }, &SCOPE);
                        }
                        1 => {
                            let (a, b) = (c.old.min(c.new) as i32, c.old.max(c.new) as i32);
                            send_with(screen, fb, Box { x0: x, x1: x, y0: a, y1: b }, &SCOPE);
                        }
                        _ => {}
                    }
                }
                if way == 2 {
                    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &SCOPE);
                }
                screen.bus.flush().unwrap();
                changed += n as u32;
                draw += (t1 - t0).as_micros();
                send += t1.elapsed().as_micros();
            }
            let frame = (draw + send) / frames as u64;
            println!(
                "live: k {k}, {:22}: {} frames, {} columns, drawing {} us, sending {} us, a frame {} us, {}.{} frames a second",
                ["a window a pixel", "a window a column", "the whole frame"][way],
                frames,
                changed / frames,
                draw / frames as u64,
                send / frames as u64,
                frame,
                1_000_000 / frame,
                10_000_000 / frame % 10
            );
        }
    }
}
