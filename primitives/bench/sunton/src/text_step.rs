//! Key n: step 2 of the port (CLUT-ENGINE-PLAN.md), text of minimal-draw
//! against minimal-ui's `Canvas` at 2 bpp: the cases of
//! ../../text_cases.rs, the Nucleo's too, each timed over N draws, the
//! stack below the call painted, the levels of the three compared; then
//! the show, at 8 bpp, then at 4 bpp, in strips of 16 too: the ring, a
//! title and a line across the ring in white, a box with a label and a
//! value in orange, its ink blended towards the box.

use crate::rbox_step::{GREY, ORANGE, Rgb, WHITE, mix, rgb565, send};
use crate::writes::{paint, used};
use crate::{R_OUT, SH, SW, Screen, W};
use esp_hal::time::Instant;
use esp_println::println;
use minimal_draw::arc::Arc;
use minimal_draw::font::Font;
use minimal_draw::ink::{Frame, Ink, get};
use minimal_draw::text::text;

#[allow(dead_code)]
mod cases {
    use crate::menu::TEXT;
    include!("../../text_cases.rs");
}

type F<'a, const BPP: u32> = Frame<'a, BPP, 240, 240>;

const N: u64 = 20;
const NAMES: [&str; cases::TEXT_CASES] = ["one line", "the menu"];

/// The levels of way `w`'s frame (0 the Canvas's codes, 1 and 2 the
/// indices of the inks 1 and 4 at 8 and 4 bpp), hashed.
fn hash(w: usize, fb: &[u8]) -> u32 {
    let mut h = 2166136261u32;
    for i in 0..(SW * SH) as usize {
        let l = match w {
            0 => (fb[i >> 2] >> (6 - 2 * (i & 3))) & 3,
            _ => {
                let x = if w == 1 { get::<8>(fb, i) } else { get::<4>(fb, i) };
                if x == 0 { 0 } else { 3 - (x - 1) % 3 }
            }
        };
        h = (h ^ l as u32).wrapping_mul(16777619);
    }
    h
}

/// Case `c` of way `w` (0 the Canvas, 1 at 8 bpp, 2 at 4 bpp): the time of
/// one draw in hundredths of a µs, over N; the stack of one; the hash of
/// its levels.
fn time(w: usize, c: usize, fb: &mut [u8]) -> (u64, usize, u32) {
    let one = |fb: &mut [u8]| match w {
        0 => cases::old(c, fb),
        1 => cases::new::<8>(c, fb),
        _ => cases::new::<4>(c, fb),
    };
    fb.fill(0);
    let top = paint();
    one(fb);
    let stack = used(top);
    let h = hash(w, fb);
    fb.fill(0);
    let t0 = Instant::now();
    for _ in 0..N {
        one(fb);
    }
    ((Instant::now() - t0).as_micros() * 100 / N, stack, h)
}

const BG: Rgb = Rgb(16, 18, 24);
const CYAN: Rgb = Rgb(0, 190, 255);

/// The ring cyan over the background; the box grey, solid; white over the
/// background; orange over the box. 12 of the 16 entries.
const RING: Ink = Ink::aa(1);
const BOX: Ink = Ink::solid(4);
const LIGHT: Ink = Ink::aa(5);
const ON_BOX: Ink = Ink::aa(8);

static CLUT: [[u8; 2]; 256] = {
    let mut t = [rgb565(BG); 256];
    t[4] = rgb565(GREY);
    let inks: [(usize, Rgb, Rgb); 3] = [(1, CYAN, BG), (5, WHITE, BG), (8, ORANGE, GREY)];
    let mut i = 0;
    while i < 3 {
        let (b, c, under) = inks[i];
        t[b] = rgb565(c);
        t[b + 1] = rgb565(mix(c, under, 1));
        t[b + 2] = rgb565(mix(c, under, 2));
        i += 1;
    }
    t
};

const FONT: Font = Font(&crate::menu::TEXT);

/// The screen into `f`, any depth, any strip.
fn scene<const BPP: u32, const H: usize>(f: &mut Frame<'_, BPP, 240, H>) {
    Arc::ring(SW, SH, R_OUT - W / 2, W).draw(f, &RING);
    let title = "minimal-draw";
    text(f, FONT, 120 - FONT.text_width(title) / 2, 64, title, &LIGHT);
    for y in 92..=130 {
        f.fill(y, 24, 215, &BOX);
    }
    text(f, FONT, 32, 119, "Baud rate", &ON_BOX);
    text(f, FONT, 208 - FONT.text_width("115200"), 119, "115200", &ON_BOX);
    text(f, FONT, 6, 170, "The quick brown fox", &LIGHT);
}

pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    let fb = &mut fb[..(SW * SH) as usize];
    println!("text: us a draw (of {N}), stack bytes: minimal-ui's Canvas at 2 bpp, minimal-draw at 8 bpp, at 4 bpp; levels equal");
    for (c, name) in NAMES.iter().enumerate() {
        let r: [(u64, usize, u32); 3] = core::array::from_fn(|w| time(w, c, fb));
        println!(
            "text: {:10} {:5}.{:02} {:5}.{:02} {:5}.{:02}   stack {} {} {}   {}",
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
            if r[0].2 == r[1].2 && r[1].2 == r[2].2 { "equal" } else { "DIFFER" }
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
    println!("text: the screen at 8 bpp: drawn {t8} us, expanded and sent {s8} us");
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
    println!("text: the screen at 4 bpp: drawn {t4} us, in strips of 16 {ts} us (the hash included), expanded and sent {s4} us; strips of 16 = whole: {}", hs == whole);
}
