//! Key e: step 3 of the port (CLUT-ENGINE-PLAN.md), the slab of
//! minimal-draw against the primitives' (a byte `pair << 4 | level`, rows
//! only): the cases of ../../slab_cases.rs, the Nucleo's too, each timed
//! over N draws, the stack below the call painted, the levels of cases 0 to
//! 13 compared; then the show at 8 bpp: three sine traces, a slab a
//! segment, widths 1, 2 and 4, in three inks; below them a thick line as a
//! slab, its ends straight, beside the same line by `Line`, its ends
//! square.

use crate::rbox_step::{BLACK, BLUE, ORANGE, Rgb, WHITE, mix, rgb565, send};
use crate::writes::{paint, used};
use crate::{SH, SW, Screen};
use esp_hal::time::Instant;
use esp_println::println;
use minimal_draw::ink::{Frame, Ink};
use minimal_draw::line::Line;
use minimal_draw::slab::{Cut, Slab};

#[allow(dead_code)]
mod cases {
    include!("../../slab_cases.rs");
}

type F<'a, const BPP: u32> = Frame<'a, BPP, 240, 240>;

const NAMES: [&str; cases::SLAB_CASES] = [
    " 0 deg, w  2",
    " 0 deg, w  8",
    " 0 deg, w 16",
    "30 deg, w  2",
    "30 deg, w  8",
    "30 deg, w 16",
    "45 deg, w  2",
    "45 deg, w  8",
    "45 deg, w 16",
    "70 deg, w  2",
    "70 deg, w  8",
    "70 deg, w 16",
    "70 deg, w 8, strips of 16",
    "fan of 24 slabs",
    "traces: slabs, draw",
    "traces: slabs, rows",
    "traces: lines",
    "traces: slabs, strips",
    "traces: lines, strips",
];

/// The four test signals, 240 samples a column apart.
static mut TRACES: [[i32; 240]; 4] = [[0; 240]; 4];

fn hash(b: &[u8], h: u32, old: bool) -> u32 {
    b.iter().fold(h, |h, &b| {
        // the primitives' byte as minimal-draw's index at 8 bpp: level l to 6 - l
        let b = if old && b != 0 { 6 - (b & 15) } else { b };
        (h ^ b as u32).wrapping_mul(16777619)
    })
}

/// Case `c` of way `w` (0 the primitives', 1 at 8 bpp, 2 at 4 bpp): the
/// time of one draw in hundredths of a µs, over `n`; the stack of one; the
/// hash of its levels.
fn time(w: usize, c: usize, fb: &mut [u8]) -> (u64, usize, u32) {
    // SAFETY: filled once in `bench`, read only after
    let ys = unsafe { &*core::ptr::addr_of!(TRACES) };
    let one = |fb: &mut [u8]| match w {
        0 => cases::old(c, ys, fb),
        1 => cases::new::<8>(c, ys, fb),
        _ => cases::new::<4>(c, ys, fb),
    };
    let n: u64 = if (14..cases::SLAB_CASES).contains(&c) { 5 } else { 50 };
    fb.fill(0);
    let top = paint();
    one(fb);
    let stack = used(top);
    let h = hash(fb, 2166136261, w == 0);
    fb.fill(0);
    let t0 = Instant::now();
    for _ in 0..n {
        one(fb);
    }
    ((Instant::now() - t0).as_micros() * 100 / n, stack, h)
}

/// The hash of the bytes of case `c` of way `w`, drawn once.
fn bytes(w: usize, c: usize, fb: &mut [u8]) -> u32 {
    // SAFETY: filled once in `bench`, read only after
    let ys = unsafe { &*core::ptr::addr_of!(TRACES) };
    fb.fill(0);
    match w {
        1 => cases::new::<8>(c, ys, fb),
        _ => cases::new::<4>(c, ys, fb),
    }
    hash(fb, 2166136261, false)
}

/// The inks of the show over black: white, blue, orange.
const INKS: [Ink; 3] = [Ink::aa(1), Ink::aa(4), Ink::aa(7)];

static CLUT: [[u8; 2]; 256] = {
    let mut t = [rgb565(BLACK); 256];
    let inks: [(usize, Rgb); 3] = [(1, WHITE), (4, BLUE), (7, ORANGE)];
    let mut i = 0;
    while i < 3 {
        let (b, c) = inks[i];
        t[b] = rgb565(c);
        t[b + 1] = rgb565(mix(c, BLACK, 1));
        t[b + 2] = rgb565(mix(c, BLACK, 2));
        i += 1;
    }
    t
};

/// The show: three sines across the round panel's middle, a sample every
/// 6 columns, 12°, 18° and 24° a sample, a slab a segment cut at the samples' columns, widths 1, 2,
/// 4; below, a line 10 wide at 35°, as a slab and by `Line`.
fn scene<const BPP: u32, const H: usize>(f: &mut Frame<'_, BPP, 240, H>) {
    for (k, w) in [1, 2, 4].into_iter().enumerate() {
        // 12°, 18°, 24° a sample, `sin` in quarter degrees
        let y = |i: i32| 2 * (60 + 30 * k as i32) + 1 - (36 * primitives::math::sin(i * 24 * (k as i32 + 2)) / 32768) * 2;
        for i in 2..37 {
            let (xa, xb) = (6 * i, 6 * i + 6);
            Slab::new(2 * xa + 1, y(i), 2 * xb + 1, y(i + 1), w, Cut::X(xa, xb)).draw(f, &INKS[k]);
        }
    }
    Slab::line(2 * 40, 2 * 200, 2 * 110, 2 * 151, 10).draw(f, &INKS[2]);
    Line::new(2 * 130, 2 * 200, 2 * 200, 2 * 151, 10).draw(f, &INKS[1]);
}

pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    let fb = &mut fb[..(SW * SH) as usize];
    // SAFETY: the main loop's alone, before any read
    let t = unsafe { &mut *core::ptr::addr_of_mut!(TRACES) };
    *t = primitives::trace::signals(240, 0);
    println!("slab: us a draw (of 50, the traces 5), stack bytes: the primitives', minimal-draw at 8 bpp, at 4 bpp; levels of 0 to 13 equal (the primitives', 8 bpp)");
    for (c, name) in NAMES.iter().enumerate() {
        let r: [(u64, usize, u32); 3] = core::array::from_fn(|w| time(w, c, fb));
        println!(
            "slab: {:26} {:6}.{:02} {:6}.{:02} {:6}.{:02}   stack {} {} {}   {}",
            name,
            r[0].0 / 100,
            r[0].0 % 100,
            r[1].0 / 100,
            r[1].0 % 100,
            r[2].0 / 100,
            r[2].0 % 100,
            r[0].1,
            r[1].1,
            r[2].1,
            if c >= 14 { "-" } else if r[0].2 == r[1].2 { "equal" } else { "DIFFER" }
        );
    }
    // the line cases by rows and by columns: the crossover of `draw`'s rule
    println!("slab: the line cases, us a draw (of 50): rows, cols at 8 bpp, then at 4 bpp; rows = cols = draw, the bytes (draw's choice in its time above)");
    for (c, name) in NAMES.iter().enumerate().take(12) {
        let r: [(u64, usize, u32); 6] = core::array::from_fn(|k| time(1 + k / 3, [cases::SLAB_CASES + c, cases::SLAB_CASES + 12 + c, c][k % 3], fb));
        let raw: [u32; 6] = core::array::from_fn(|k| bytes(1 + k / 3, [cases::SLAB_CASES + c, cases::SLAB_CASES + 12 + c, c][k % 3], fb));
        println!(
            "slab: {:14} {:5}.{:02} {:5}.{:02}   {:5}.{:02} {:5}.{:02}   {}",
            name,
            r[0].0 / 100,
            r[0].0 % 100,
            r[1].0 / 100,
            r[1].0 % 100,
            r[3].0 / 100,
            r[3].0 % 100,
            r[4].0 / 100,
            r[4].0 % 100,
            if raw[0] == raw[1] && raw[1] == raw[2] && raw[3] == raw[4] && raw[4] == raw[5] { "equal" } else { "DIFFER" }
        );
    }
    // the traces: by draw = by rows, strips = whole
    let t = |c: usize, fb: &mut [u8]| bytes(1, c, fb);
    println!("slab: traces, the bytes: draw = rows {}, slabs in strips = whole {}, lines in strips = whole {}", t(14, fb) == t(15, fb), t(17, fb) == t(14, fb), t(18, fb) == t(16, fb));
    // the show at 8 bpp; in strips of 16 too, the same bytes
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut F::<8>::new(fb));
    let t8 = t0.elapsed().as_micros();
    let whole = fb.iter().fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    let mut strip = [0u8; 240 * 16];
    let mut hs = 2166136261u32;
    let t0 = Instant::now();
    for k in 0..15 {
        strip.fill(0);
        scene(&mut Frame::<8, 240, 16>::strip(&mut strip, 16 * k));
        hs = strip.iter().fold(hs, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    }
    let ts = t0.elapsed().as_micros();
    let t0 = Instant::now();
    send::<8>(screen, fb, &CLUT);
    let s8 = t0.elapsed().as_micros();
    println!("slab: the show at 8 bpp: drawn {t8} us, in strips of 16 {ts} us (the hash included), expanded and sent {s8} us; strips of 16 = whole: {}", hs == whole);
}
