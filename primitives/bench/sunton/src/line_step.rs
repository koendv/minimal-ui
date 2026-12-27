//! Key y: step 2 of the port (CLUT-ENGINE-PLAN.md), the thick line of
//! minimal-draw against the primitives' (a byte `pair << 4 | level`): the
//! cases of the Nucleo's bench (../nucleo/line2_bench.c), the same
//! coordinates, all by `draw`, each timed over N draws, the stack below the
//! call painted, the levels compared; then the screen at 8 bpp, three
//! seconds, and at 4 bpp: a fan of 24 lines, widths 1 to 12, in three
//! inks.

use crate::rbox_step::{BLACK, BLUE, ORANGE, Rgb, WHITE, mix, rgb565, send};
use crate::writes::{paint, used};
use crate::{SH, SW, Screen};
use esp_hal::time::Instant;
use esp_println::println;
use minimal_draw::ink::{Frame, Ink};
use minimal_draw::line::Line;

const N: u64 = 50;
type F<'a, const BPP: u32> = Frame<'a, BPP, 240, 240>;

const NAMES: [&str; 15] = [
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
    "fan of 24 lines",
    "70 deg, w 8, strips, rows",
];

/// The ends of case `c`, doubled; its width.
fn case(c: usize) -> (i32, i32, i32, i32, i32) {
    const ENDS: [(i32, i32); 4] = [(441, 241), (414, 141), (382, 100), (309, 53)];
    let (ex, ey) = ENDS[c / 3];
    (241, 241, ex, ey, [2, 8, 16][c % 3])
}

/// Line `k` of the fan: every 15°, from radius 24 to 112, widths 1, 2, 3,
/// 5, 8, 12; doubled.
fn fan(k: i32) -> (i32, i32, i32, i32, i32) {
    let (s, c) = (primitives::math::sin(60 * k), primitives::math::cos(60 * k));
    let at = |r: i32| (240 + (2 * r * c + 16384) / 32768, 240 - (2 * r * s + 16384) / 32768);
    let ((ax, ay), (bx, by)) = (at(24), at(112));
    (ax, ay, bx, by, [1, 2, 3, 5, 8, 12][k as usize % 6])
}

#[inline(never)]
fn old(c: usize, fb: &mut [u8]) {
    let (s, h) = (SW as usize, SH);
    if c == 13 {
        for k in 0..24 {
            let (ax, ay, bx, by, w) = fan(k);
            primitives::line::Line::new(ax, ay, bx, by, w, 3).draw(fb, s, h);
        }
        return;
    }
    let (ax, ay, bx, by, w) = case(if c >= 12 { 10 } else { c });
    let l = primitives::line::Line::new(ax, ay, bx, by, w, 3);
    if c == 14 { l.rows(fb, s, h) } else { l.draw(fb, s, h) }
}

const INK: Ink = Ink::aa(3);

#[inline(never)]
fn new<const BPP: u32>(c: usize, fb: &mut [u8]) {
    match c {
        13 => new_fan::<BPP>(fb),
        12 | 14 => new_strips::<BPP>(c == 14, fb),
        _ => new_one::<BPP>(c, fb),
    }
}

#[inline(never)]
fn new_one<const BPP: u32>(c: usize, fb: &mut [u8]) {
    let (ax, ay, bx, by, w) = case(c);
    Line::new(ax, ay, bx, by, w).draw(&mut F::<BPP>::new(fb), &INK);
}

#[inline(never)]
fn new_fan<const BPP: u32>(fb: &mut [u8]) {
    let f = &mut F::<BPP>::new(fb);
    for k in 0..24 {
        let (ax, ay, bx, by, w) = fan(k);
        Line::new(ax, ay, bx, by, w).draw(f, &INK);
    }
}

#[inline(never)]
fn new_strips<const BPP: u32>(rows: bool, fb: &mut [u8]) {
    let (ax, ay, bx, by, w) = case(10);
    let l = Line::new(ax, ay, bx, by, w);
    for (k, s) in fb.chunks_mut(Frame::<BPP, 240, 16>::LEN).take(15).enumerate() {
        let f = &mut Frame::<BPP, 240, 16>::strip(s, 16 * k as i32);
        if rows { l.rows(f, &INK) } else { l.draw(f, &INK) }
    }
}

fn hash(b: &[u8], h: u32, old: bool) -> u32 {
    b.iter().fold(h, |h, &b| {
        // the primitives' byte as minimal-draw's index at 8 bpp: level l to 6 - l
        let b = if old && b != 0 { 6 - (b & 15) } else { b };
        (h ^ b as u32).wrapping_mul(16777619)
    })
}

/// Case `c` of way `w` (0 the primitives', 1 at 8 bpp, 2 at 4 bpp): the
/// time of one draw in hundredths of a µs, over N; the stack of one; the
/// hash of its levels.
fn time(w: usize, c: usize, fb: &mut [u8]) -> (u64, usize, u32) {
    let one = |fb: &mut [u8]| match w {
        0 => old(c, fb),
        1 => new::<8>(c, fb),
        _ => new::<4>(c, fb),
    };
    fb.fill(0);
    let top = paint();
    one(fb);
    let stack = used(top);
    let h = hash(fb, 2166136261, w == 0);
    fb.fill(0);
    let t0 = Instant::now();
    for _ in 0..N {
        one(fb);
    }
    ((Instant::now() - t0).as_micros() * 100 / N, stack, h)
}

/// The inks of the fan over black: white, blue, orange.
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

/// The screen into `f`, any depth, any strip.
fn scene<const BPP: u32, const H: usize>(f: &mut Frame<'_, BPP, 240, H>) {
    for k in 0..24 {
        let (ax, ay, bx, by, w) = fan(k);
        Line::new(ax, ay, bx, by, w).draw(f, &INKS[k as usize % 3]);
    }
}

pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    let fb = &mut fb[..(SW * SH) as usize];
    println!("line2: us a draw (of {N}), stack bytes: the primitives', minimal-draw at 8 bpp, at 4 bpp; levels equal (the primitives', 8 bpp)");
    for (c, name) in NAMES.iter().enumerate() {
        let r: [(u64, usize, u32); 3] = core::array::from_fn(|w| time(w, c, fb));
        println!(
            "line2: {:26} {:5}.{:02} {:5}.{:02} {:5}.{:02}   stack {} {} {}   {}",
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
            if r[0].2 == r[1].2 { "equal" } else { "DIFFER" }
        );
    }
    // the screen: at 8 bpp, then at 4 bpp; at 4 bpp in strips of 16 too
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut F::<8>::new(fb));
    let t8 = t0.elapsed().as_micros();
    let t0 = Instant::now();
    send::<8>(screen, fb, &CLUT);
    let s8 = t0.elapsed().as_micros();
    println!("line2: the screen at 8 bpp: drawn {t8} us, expanded and sent {s8} us");
    esp_hal::delay::Delay::new().delay_millis(3000);
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut F::<4>::new(fb));
    let t4 = t0.elapsed().as_micros();
    let whole: u32 = fb[..F::<4>::LEN].iter().fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    let mut strips = [0u8; 120 * 16];
    let mut hs = 2166136261u32;
    let t0 = Instant::now();
    for k in 0..15 {
        strips.fill(0);
        scene(&mut Frame::<4, 240, 16>::strip(&mut strips, 16 * k));
        hs = strips.iter().fold(hs, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    }
    let ts = t0.elapsed().as_micros();
    let t0 = Instant::now();
    send::<4>(screen, fb, &CLUT);
    let s4 = t0.elapsed().as_micros();
    println!("line2: the screen at 4 bpp: drawn {t4} us, in strips of 16 {ts} us (the hash included), expanded and sent {s4} us; strips of 16 = whole: {}", hs == whole);
}
