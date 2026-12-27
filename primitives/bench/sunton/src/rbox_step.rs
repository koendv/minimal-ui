//! Key x: step 1 of the port (CLUT-ENGINE-PLAN.md), the rounded box of
//! minimal-draw against the primitives' (a byte `pair << 4 | level`): the
//! cases of the Nucleo's bench (../nucleo/rbox2_bench.c), the same
//! coordinates, each timed over N draws, the stack below the call painted;
//! then the screen at 8 bpp, three seconds, and at 4 bpp: a panel, a
//! button filled (focused) and one a frame (not focused) on it, a pill
//! below, each ink blended towards its own background in the CLUT.

use crate::writes::{paint, used};
use crate::{SH, SW, Screen};
use core::hint::black_box;
use esp_hal::time::Instant;
use esp_println::println;
use minimal_draw::ink::{Frame, Ink};
use minimal_draw::rbox::{Corner, RoundBox};
use minimal_ui::Bus;

const N: u64 = 50;
const BUTTON: Corner<8> = Corner::new(8, 224, 32);
const PILL: Corner<16> = Corner::new(16, 224, 32);
const PANEL: Corner<16> = Corner::new(16, 200, 120);
const INNER2: Corner<8> = Corner::new(6, 220, 28);
const INNER1: Corner<8> = Corner::new(7, 222, 30);

const NAMES: [&str; 11] = [
    "button r8",
    "button, table at run time",
    "pill r16",
    "panel r16",
    "panel, table at run time",
    "plain box",
    "corner table r16 alone",
    "corner table r255 alone",
    "frame t2",
    "frame t1",
    "focus move",
];

#[inline(never)]
fn old(c: usize, fb: &mut [u8]) {
    use primitives::rbox::RoundBox;
    let (s, h, p) = (SW as usize, SH, 3);
    match c {
        0 => RoundBox::new(8, 104, 224, 32, BUTTON_OLD.table(), p).rows(fb, s, h),
        1 => old_button(fb),
        2 => RoundBox::new(8, 104, 224, 32, PILL_OLD.table(), p).rows(fb, s, h),
        3 => RoundBox::new(20, 60, 200, 120, PANEL_OLD.table(), p).rows(fb, s, h),
        4 => old_panel(fb),
        5 => RoundBox::new(8, 104, 224, 32, &[], p).rows(fb, s, h),
        6 => corner16(),
        7 => corner255(),
        8 => RoundBox::new(8, 104, 224, 32, BUTTON_OLD.table(), p).frame(2, INNER2_OLD.table()).rows(fb, s, h),
        9 => RoundBox::new(8, 104, 224, 32, BUTTON_OLD.table(), p).frame(1, INNER1_OLD.table()).rows(fb, s, h),
        _ => {
            for y in 64..136 {
                fb[y * s + 8..y * s + 232].fill(0);
            }
            RoundBox::new(8, 64, 224, 32, BUTTON_OLD.table(), p).frame(2, INNER2_OLD.table()).rows(fb, s, h);
            RoundBox::new(8, 104, 224, 32, BUTTON_OLD.table(), p).rows(fb, s, h);
        }
    }
}

static BUTTON_OLD: primitives::rbox::Corner<8> = primitives::rbox::Corner::new(8, 224, 32);
static PILL_OLD: primitives::rbox::Corner<16> = primitives::rbox::Corner::new(16, 224, 32);
static PANEL_OLD: primitives::rbox::Corner<16> = primitives::rbox::Corner::new(16, 200, 120);
static INNER2_OLD: primitives::rbox::Corner<8> = primitives::rbox::Corner::new(6, 220, 28);
static INNER1_OLD: primitives::rbox::Corner<8> = primitives::rbox::Corner::new(7, 222, 30);

#[inline(never)]
fn old_button(fb: &mut [u8]) {
    use primitives::rbox::{Corner, RoundBox};
    let k = Corner::<8>::new(black_box(8), 224, 32);
    RoundBox::new(8, 104, 224, 32, k.table(), 3).rows(fb, SW as usize, SH)
}

#[inline(never)]
fn old_panel(fb: &mut [u8]) {
    use primitives::rbox::{Corner, RoundBox};
    let k = Corner::<16>::new(black_box(16), 200, 120);
    RoundBox::new(20, 60, 200, 120, k.table(), 3).rows(fb, SW as usize, SH)
}

#[inline(never)]
fn corner16() {
    black_box(Corner::<16>::new(black_box(16), 200, 120));
}

#[inline(never)]
fn corner255() {
    black_box(Corner::<255>::new(black_box(255), 510, 510));
}

type F<'a, const BPP: u32> = Frame<'a, BPP, 240, 240>;

#[inline(never)]
fn new<const BPP: u32>(c: usize, f: &mut F<'_, BPP>) {
    const INK: Ink = Ink::aa(3);
    const BG: Ink = Ink::solid(0);
    match c {
        0 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).rows(f, &INK),
        1 => new_button(f),
        2 => RoundBox::new(8, 104, 224, 32, PILL.table()).rows(f, &INK),
        3 => RoundBox::new(20, 60, 200, 120, PANEL.table()).rows(f, &INK),
        4 => new_panel(f),
        5 => RoundBox::new(8, 104, 224, 32, &[]).rows(f, &INK),
        6 => corner16(),
        7 => corner255(),
        8 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).frame(2, INNER2.table()).rows(f, &INK),
        9 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).frame(1, INNER1.table()).rows(f, &INK),
        _ => {
            for y in 64..136 {
                f.fill(y, 8, 231, &BG);
            }
            RoundBox::new(8, 64, 224, 32, BUTTON.table()).frame(2, INNER2.table()).rows(f, &INK);
            RoundBox::new(8, 104, 224, 32, BUTTON.table()).rows(f, &INK);
        }
    }
}

#[inline(never)]
fn new_button<const BPP: u32>(f: &mut F<'_, BPP>) {
    let k = Corner::<8>::new(black_box(8), 224, 32);
    RoundBox::new(8, 104, 224, 32, k.table()).rows(f, &Ink::aa(3))
}

#[inline(never)]
fn new_panel<const BPP: u32>(f: &mut F<'_, BPP>) {
    let k = Corner::<16>::new(black_box(16), 200, 120);
    RoundBox::new(20, 60, 200, 120, k.table()).rows(f, &Ink::aa(3))
}

/// Case `c` of way `w` (0 the primitives', 1 at 8 bpp, 2 at 4 bpp): the
/// time of one draw in hundredths of a µs, over N; the stack of one.
fn time(w: usize, c: usize, fb: &mut [u8]) -> (u64, usize) {
    let one = |fb: &mut [u8]| match w {
        0 => old(c, fb),
        1 => new::<8>(c, &mut F::<8>::new(fb)),
        _ => new::<4>(c, &mut F::<4>::new(fb)),
    };
    fb.fill(0);
    let top = paint();
    one(fb);
    let stack = used(top);
    fb.fill(0);
    let t0 = Instant::now();
    for _ in 0..N {
        one(fb);
    }
    ((Instant::now() - t0).as_micros() * 100 / N, stack)
}

/// A colour, 8 bits a channel.
#[derive(Clone, Copy)]
pub(crate) struct Rgb(pub u32, pub u32, pub u32);

/// `a` towards `b` by k thirds.
pub(crate) const fn mix(a: Rgb, b: Rgb, k: u32) -> Rgb {
    Rgb((a.0 * (3 - k) + b.0 * k) / 3, (a.1 * (3 - k) + b.1 * k) / 3, (a.2 * (3 - k) + b.2 * k) / 3)
}

pub(crate) const fn rgb565(c: Rgb) -> [u8; 2] {
    let v = ((c.0 >> 3) << 11) | ((c.1 >> 2) << 5) | (c.2 >> 3);
    [(v >> 8) as u8, v as u8]
}

pub(crate) const BLACK: Rgb = Rgb(0, 0, 0);
pub(crate) const GREY: Rgb = Rgb(70, 76, 86);
pub(crate) const BLUE: Rgb = Rgb(40, 120, 230);
pub(crate) const WHITE: Rgb = Rgb(235, 235, 235);
pub(crate) const ORANGE: Rgb = Rgb(250, 150, 30);

/// The inks of the screen: the panel over black, the two buttons over the
/// panel, the pill over black; 13 of the 16 entries.
const PANEL_INK: Ink = Ink::aa(1);
const FILLED: Ink = Ink::aa(4);
const FRAMED: Ink = Ink::aa(7);
const PILL_INK: Ink = Ink::aa(10);

/// The CLUT, 16 entries used at either depth: each anti-aliased ink its
/// colour, two thirds and a third of it over its background.
static CLUT: [[u8; 2]; 256] = {
    let mut t = [rgb565(BLACK); 256];
    let inks = [(1, GREY, BLACK), (4, BLUE, GREY), (7, WHITE, GREY), (10, ORANGE, BLACK)];
    let mut i = 0;
    while i < 4 {
        let (b, c, bg) = inks[i];
        t[b] = rgb565(c);
        t[b + 1] = rgb565(mix(c, bg, 1));
        t[b + 2] = rgb565(mix(c, bg, 2));
        i += 1;
    }
    t
};

/// The screen into `f`, any depth, any strip.
fn scene<const BPP: u32, const H: usize>(f: &mut Frame<'_, BPP, 240, H>) {
    const P12: Corner<16> = Corner::new(12, 200, 120);
    const INNER: Corner<8> = Corner::new(6, 176, 28);
    RoundBox::new(20, 36, 200, 120, P12.table()).rows(f, &PANEL_INK);
    RoundBox::new(30, 46, 180, 32, BUTTON.table()).rows(f, &FILLED);
    RoundBox::new(30, 82, 180, 32, BUTTON.table()).frame(2, INNER.table()).rows(f, &FRAMED);
    RoundBox::new(30, 162, 180, 32, PILL.table()).rows(f, &PILL_INK);
}

/// The frame at `BPP` through `clut` to the panel, row by row.
pub(crate) fn send<const BPP: u32>(screen: &mut Screen<'_>, fb: &[u8], clut: &[[u8; 2]; 256]) {
    screen.window(0, SW as u16 - 1, 0, SH as u16 - 1).unwrap();
    let stride = F::<BPP>::STRIDE;
    for row in fb[..stride * SH as usize].chunks_exact(stride) {
        let dst = &mut screen.bus.buffer()[..2 * SW as usize];
        if BPP == 8 {
            for (d, &p) in dst.chunks_exact_mut(2).zip(row) {
                d.copy_from_slice(&clut[p as usize]);
            }
        } else {
            for (d, &p) in dst.chunks_exact_mut(4).zip(row) {
                d[..2].copy_from_slice(&clut[(p >> 4) as usize]);
                d[2..].copy_from_slice(&clut[(p & 15) as usize]);
            }
        }
        screen.bus.send(2 * SW as usize).unwrap();
    }
    screen.bus.flush().unwrap();
}

pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    let fb = &mut fb[..(SW * SH) as usize];
    println!("rbox2: us a draw (of {N}), stack bytes: the primitives', minimal-draw at 8 bpp, at 4 bpp");
    for (c, name) in NAMES.iter().enumerate() {
        let r: [(u64, usize); 3] = core::array::from_fn(|w| time(w, c, fb));
        println!(
            "rbox2: {:28} {:4}.{:02} {:4}.{:02} {:4}.{:02}   stack {} {} {}",
            name,
            r[0].0 / 100,
            r[0].0 % 100,
            r[1].0 / 100,
            r[1].0 % 100,
            r[2].0 / 100,
            r[2].0 % 100,
            r[0].1,
            r[1].1,
            r[2].1
        );
    }
    // the screen: at 8 bpp, then at 4 bpp, drawn whole and in strips of 16
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut F::<8>::new(fb));
    let t8 = t0.elapsed().as_micros();
    let t0 = Instant::now();
    send::<8>(screen, fb, &CLUT);
    let s8 = t0.elapsed().as_micros();
    println!("rbox2: the screen at 8 bpp: drawn {t8} us, expanded and sent {s8} us");
    let d = esp_hal::delay::Delay::new();
    d.delay_millis(3000);
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut F::<4>::new(fb));
    let t4 = t0.elapsed().as_micros();
    // strips of 16 rows, the same bytes as the whole frame
    let whole: u32 = fb[..F::<4>::LEN].iter().fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    let mut strips = [0u8; 120 * 16];
    let mut hs = 2166136261u32;
    for k in 0..15 {
        strips.fill(0);
        scene(&mut Frame::<4, 240, 16>::strip(&mut strips, 16 * k));
        hs = strips.iter().fold(hs, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
    }
    let t0 = Instant::now();
    send::<4>(screen, fb, &CLUT);
    let s4 = t0.elapsed().as_micros();
    println!("rbox2: the screen at 4 bpp: drawn {t4} us, expanded and sent {s4} us; strips of 16 = whole: {}", hs == whole);
}
