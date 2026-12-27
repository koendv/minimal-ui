//! Key w: minimal-draw's writes (step 0 of the port, CLUT-ENGINE-PLAN.md),
//! the cases of ../../ink_cases.rs, as on the Nucleo (../nucleo/ink_bench.c):
//! each the best of 3, the frame prepared before each, not timed; the
//! stack below the call painted and scanned.

use esp_hal::time::Instant;
use esp_println::println;

mod ink {
    include!("../../ink_cases.rs");
}

/// The words painted below the stack pointer.
const PAINT: usize = 1024;
const MARK: u32 = 0xA5A5_A5A5;

/// The stack pointer.
#[inline(always)]
fn sp() -> usize {
    let sp: usize;
    // SAFETY: reads a register
    unsafe { core::arch::asm!("mv {}, sp", out(reg) sp) };
    sp
}

/// Paint `PAINT` words below the stack pointer, 16 bytes of room left, the
/// frame of `paint` itself below the caller's: the bytes `used` counts are
/// those below the caller's stack pointer less 16 and `paint`'s frame.
#[inline(never)]
pub fn paint() -> usize {
    let top = sp() - 16;
    let low = top - PAINT * 4;
    // SAFETY: the stack below sp, unused, inside the stack's region
    unsafe { core::slice::from_raw_parts_mut(low as *mut u32, PAINT).fill(MARK) };
    top
}

/// The bytes used below `top` since `paint`.
pub fn used(top: usize) -> usize {
    let low = top - PAINT * 4;
    // SAFETY: as in paint
    let s = unsafe { core::slice::from_raw_parts(low as *const u32, PAINT) };
    let free = s.iter().take_while(|&&w| w == MARK).count();
    (PAINT - free) * 4
}

pub fn bench(fb: &mut [u8]) {
    let fb = &mut fb[..ink::INK_FRAME];
    let (fr, ik) = ink::ink_ram();
    println!("writes: frame {} bytes, ink {} bytes; short runs {} pixels", fr, ik, ink::ink_pixels(2));
    let mut nop = u64::MAX;
    for _ in 0..3 {
        let t0 = Instant::now();
        ink::INK_FNS[22](fb);
        nop = nop.min((Instant::now() - t0).as_micros());
    }
    for c in 0..ink::INK_CASES - 1 {
        let mut best = u64::MAX;
        let mut stack = 0;
        for _ in 0..3 {
            ink::ink_prep(c, fb);
            let top = paint();
            let t0 = Instant::now();
            ink::INK_FNS[c](fb);
            let t = (Instant::now() - t0).as_micros();
            stack = stack.max(used(top));
            best = best.min(t);
        }
        let px = ink::ink_pixels(c) as u64;
        let ns = (best - nop.min(best)) * 1000 * 1000 / px;
        println!("writes: {:24} {:6} us {:4}.{:03} ns/pixel, {:3} cycles/pixel, stack {} bytes", ink::INK_NAMES[c], best, ns / 1000, ns % 1000, ns * 160 / 1_000_000, stack);
    }
    println!("writes: done");
}
