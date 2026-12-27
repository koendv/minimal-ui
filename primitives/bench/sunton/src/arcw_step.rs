//! Key q: the arc replaced (CLUT-ENGINE-PLAN.md), the Nucleo's bench
//! (../../nucleo/arcw_bench.c) on the ESP32-C3: minimal-draw's arc before
//! (../../arc_old.rs) and after, the cases of ../../arc_watch_cases.rs,
//! into a frame of 240 x 240. Each case timed over 20 draws, the best of 3,
//! the buffer cleared before, not timed; the stack below the call painted;
//! the checksums of the bytes of every case but the half turn, 12, and of
//! all frames, the same as the Nucleo's.

use crate::writes::{paint, used};
use esp_hal::time::Instant;
use esp_println::println;

#[allow(dead_code)]
mod arcw {
    include!("../../arc_old.rs");
    include!("../../arc_watch_cases.rs");
}

const VARS: [&str; 4] = ["the old arc, 8 bpp", "the old arc, 4 bpp", "the new arc, 8 bpp", "the new arc, 4 bpp"];
const NAMES: [&str; arcw::ARCW_CASES] = [
    "ring r  10 w  2",
    "ring r  40 w  6",
    "ring r 100 w 12",
    "ring r  30 w 60",
    "dial r  10 w  2",
    "dial r  40 w  6",
    "dial r 100 w 12",
    "dial r  30 w 60",
    "track r 112 w 16",
    "gauge  45 deg",
    "gauge  90 deg",
    "gauge 135 deg",
    "gauge 180 deg",
    "gauge 225 deg",
    "gauge 270 deg",
];

/// Case `c` of variant `v`, as rs_arcw_step.
fn run(v: usize, c: usize, fb: &mut [u8]) {
    match v {
        0 => arcw::old::<8>(c, fb),
        1 => arcw::old::<4>(c, fb),
        2 => arcw::new::<8>(c, fb),
        _ => arcw::new::<4>(c, fb),
    }
}

fn hash(b: &[u8], h: u32) -> u32 {
    b.iter().fold(h, |h, &b| (h ^ b as u32).wrapping_mul(16777619))
}

pub fn bench(fb: &mut [u8]) {
    let fb = &mut fb[..240 * 240];
    println!("arcw: us a draw (of 20), the best of 3; stack bytes; checksums but the half turn and of all frames (as the Nucleo's)");
    for (v, name) in VARS.iter().enumerate() {
        let (mut most, mut all, mut stack) = (2166136261u32, 2166136261u32, 0);
        let mut t = [0u64; arcw::ARCW_CASES];
        for c in 0..arcw::ARCW_CASES {
            fb.fill(0);
            let top = paint();
            run(v, c, fb);
            stack = stack.max(used(top));
            if c != 12 {
                most = hash(fb, most);
            }
            all = hash(fb, all);
            let mut best = u64::MAX;
            for _ in 0..3 {
                let mut sum = 0;
                for _ in 0..20 {
                    fb.fill(0);
                    let t0 = Instant::now();
                    run(v, c, fb);
                    sum += (Instant::now() - t0).as_micros();
                }
                best = best.min(sum * 5);
            }
            t[c] = best;
        }
        println!("arcw: {name}: bytes but the half turn {most:08x}, all {all:08x}; stack {stack} bytes");
        for c in 0..arcw::ARCW_CASES {
            println!("arcw:     {:18} {:7}.{:02} us", NAMES[c], t[c] / 100, t[c] % 100);
        }
    }
    println!("arcw: done");
}
