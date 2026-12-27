//! The feature draw: the primitives of minimal-draw (the port,
//! CLUT-ENGINE-PLAN.md) on the panel. Key b, step 1: a panel, a button
//! filled (focused) and one a frame (not focused) on it, a pill below; each
//! ink blended towards its own background in the CLUT. Key l, step 2: a fan
//! of 24 lines, widths 1 to 12, in three inks over black. Key k, step 3:
//! three sine traces, a slab a segment, widths 1, 2 and 4; below them a
//! line 10 wide as a slab, its ends straight, beside the same by `Line`,
//! its ends square (the Sunton's key e). Key g, step 4: the rings of the
//! bench (r 10 w 2, r 40 w 5, r 100 w 12) round the centre, a ring 1 wide
//! between them, and four small discs and rings, their centres on pixel
//! corners and on mixed ones. Drawn into a
//! frame of 240 x 240 at 8 bpp, expanded through the CLUT and sent; three
//! seconds; the same at 4 bpp. The times on the console.

use embassy_time::{Duration, Instant};
use minimal_draw::arc::Arc;
use minimal_draw::ink::{Frame, Ink};
use minimal_draw::line::Line;
use minimal_draw::rbox::{Corner, RoundBox};
use minimal_draw::slab::{Cut, Slab};
use minimal_ui::{Bus, Display, PixelFormat};

use crate::Fmt;

const BUTTON: Corner<8> = Corner::new(8, 224, 32);
const PILL: Corner<16> = Corner::new(16, 224, 32);
const P12: Corner<16> = Corner::new(12, 200, 120);
const INNER: Corner<8> = Corner::new(6, 176, 28);

const PANEL_INK: Ink = Ink::aa(1);
const FILLED: Ink = Ink::aa(4);
const FRAMED: Ink = Ink::aa(7);
const PILL_INK: Ink = Ink::aa(10);

/// A colour, 8 bits a channel.
#[derive(Clone, Copy)]
struct Rgb(u32, u32, u32);

/// `a` towards `b` by k thirds.
const fn mix(a: Rgb, b: Rgb, k: u32) -> Rgb {
    Rgb((a.0 * (3 - k) + b.0 * k) / 3, (a.1 * (3 - k) + b.1 * k) / 3, (a.2 * (3 - k) + b.2 * k) / 3)
}

const BLACK: Rgb = Rgb(0, 0, 0);
const GREY: Rgb = Rgb(70, 76, 86);
const BLUE: Rgb = Rgb(40, 120, 230);
const WHITE: Rgb = Rgb(235, 235, 235);
const ORANGE: Rgb = Rgb(250, 150, 30);

/// The boxes' inks: the panel over black, the buttons over the panel, the
/// pill over black.
const BOX_INKS: [(usize, Rgb, Rgb); 4] = [(1, GREY, BLACK), (4, BLUE, GREY), (7, WHITE, GREY), (10, ORANGE, BLACK)];
/// The lines' inks, over black.
const LINE_INKS: [(usize, Rgb, Rgb); 4] = [(1, WHITE, BLACK), (4, BLUE, BLACK), (7, ORANGE, BLACK), (10, ORANGE, BLACK)];

/// The CLUT of `inks`, 16 colours, as RGB565 and as RGB444 (12 bits).
const fn clut(inks: [(usize, Rgb, Rgb); 4], c565: bool) -> [u16; 16] {
    let mut t = [0u16; 16];
    let mut i = 0;
    while i < 4 {
        let (b, c, bg) = inks[i];
        let mut k = 0;
        while k < 3 {
            let m = mix(c, bg, k);
            t[b + k as usize] = if c565 {
                (((m.0 >> 3) << 11) | ((m.1 >> 2) << 5) | (m.2 >> 3)) as u16
            } else {
                (((m.0 >> 4) << 8) | ((m.1 >> 4) << 4) | (m.2 >> 4)) as u16
            };
            k += 1;
        }
        i += 1;
    }
    t
}

static BOXES: [[u16; 16]; 2] = [clut(BOX_INKS, false), clut(BOX_INKS, true)];
static LINES: [[u16; 16]; 2] = [clut(LINE_INKS, false), clut(LINE_INKS, true)];

/// The fan: every 15°, from radius 24 to 112 around the centre, widths 1,
/// 2, 3, 5, 8, 12; doubled coordinates (primitives' fan, the Sunton's key
/// y).
const FAN: [(i32, i32, i32, i32, i32); 24] = [
    (288, 240, 464, 240, 1), (286, 228, 456, 182, 2), (282, 216, 434, 128, 3), (274, 206, 398, 82, 5),
    (264, 198, 352, 46, 8), (252, 194, 298, 24, 12), (240, 192, 240, 16, 1), (229, 194, 183, 24, 2),
    (217, 198, 129, 46, 3), (207, 206, 83, 82, 5), (199, 216, 47, 128, 8), (195, 228, 25, 182, 12),
    (193, 240, 17, 240, 1), (195, 251, 25, 297, 2), (199, 263, 47, 351, 3), (207, 273, 83, 397, 5),
    (217, 281, 129, 433, 8), (229, 285, 183, 455, 12), (240, 287, 240, 463, 1), (252, 285, 298, 455, 2),
    (264, 281, 352, 433, 3), (274, 273, 398, 397, 5), (282, 263, 434, 351, 8), (286, 251, 456, 297, 12),
];

fn fan<const BPP: u32>(f: &mut Frame<'_, BPP, 240, 240>) {
    const INKS: [Ink; 3] = [Ink::aa(1), Ink::aa(4), Ink::aa(7)];
    for (k, &(ax, ay, bx, by, w)) in FAN.iter().enumerate() {
        Line::new(ax, ay, bx, by, w).draw(f, &INKS[k % 3]);
    }
}

/// sin(d°) × 36 for d in 0..360, Bhaskara's approximation: integers, at
/// build time.
const fn sin36(d: i32) -> i32 {
    let (d, s) = if d % 360 < 180 { (d % 360, 1) } else { (d % 360 - 180, -1) };
    s * 36 * 4 * d * (180 - d) / (40500 - d * (180 - d))
}

/// The show's three sines, doubled y: a sample every 6 columns, from
/// column 12 to 228, 12°, 18° and 24° a sample, as the Sunton's.
const SINES: [[i32; 38]; 3] = {
    let mut t = [[0; 38]; 3];
    let mut k = 0;
    while k < 3 {
        let mut i = 0;
        while i < 38 {
            t[k][i] = 2 * (60 + 30 * k as i32) + 1 - 2 * sin36(i as i32 * 6 * (k as i32 + 2));
            i += 1;
        }
        k += 1;
    }
    t
};

fn slabs<const BPP: u32>(f: &mut Frame<'_, BPP, 240, 240>) {
    const INKS: [Ink; 3] = [Ink::aa(1), Ink::aa(4), Ink::aa(7)];
    for (k, w) in [1, 2, 4].into_iter().enumerate() {
        let y = &SINES[k];
        for i in 2..37 {
            let (xa, xb) = (6 * i as i32, 6 * i as i32 + 6);
            Slab::new(2 * xa + 1, y[i], 2 * xb + 1, y[i + 1], w, Cut::X(xa, xb)).draw(f, &INKS[k]);
        }
    }
    Slab::line(2 * 40, 2 * 200, 2 * 110, 2 * 151, 10).draw(f, &INKS[2]);
    Line::new(2 * 130, 2 * 200, 2 * 200, 2 * 151, 10).draw(f, &INKS[1]);
}

fn rings<const BPP: u32>(f: &mut Frame<'_, BPP, 240, 240>) {
    const INKS: [Ink; 3] = [Ink::aa(1), Ink::aa(4), Ink::aa(7)];
    Arc::ring(241, 241, 100, 12).draw(f, &INKS[0]);
    Arc::ring(241, 241, 70, 1).draw(f, &INKS[1]);
    Arc::ring(241, 241, 40, 5).draw(f, &INKS[2]);
    Arc::ring(241, 241, 10, 2).draw(f, &INKS[0]);
    Arc::ring(40, 40, 8, 16).draw(f, &INKS[1]);
    Arc::ring(441, 40, 12, 4).draw(f, &INKS[2]);
    Arc::ring(40, 441, 12, 2).draw(f, &INKS[2]);
    Arc::ring(440, 440, 10, 20).draw(f, &INKS[1]);
}

/// Arc 73 of minimal-draw's arc test, (9, 1) to (9, 2), r 37 w 5, moved
/// by (72, 44) pixels: the same pixels.
fn arc3<const BPP: u32>(f: &mut Frame<'_, BPP, 240, 240>) {
    Arc::new(95 + 144, 152 + 88, 37, 5, 9, 1, 9, 2).draw(f, &Ink::aa(1));
}

/// The frame buffer: 240 x 240 at 8 bpp, half of it at 4 bpp.
static mut FB: [u8; 240 * 240] = [0; 240 * 240];

fn boxes<const BPP: u32>(f: &mut Frame<'_, BPP, 240, 240>) {
    RoundBox::new(20, 36, 200, 120, P12.table()).rows(f, &PANEL_INK);
    RoundBox::new(30, 46, 180, 32, BUTTON.table()).rows(f, &FILLED);
    RoundBox::new(30, 82, 180, 32, BUTTON.table()).frame(2, INNER.table()).rows(f, &FRAMED);
    RoundBox::new(30, 162, 180, 32, PILL.table()).rows(f, &PILL_INK);
}

/// Pixel x of a row at `BPP`.
#[inline(always)]
fn pixel<const BPP: u32>(row: &[u8], x: usize) -> usize {
    if BPP == 8 { row[x] as usize } else { ((row[x >> 1] >> (4 - 4 * (x & 1))) & 15) as usize }
}

/// The frame through `clut` (RGB444, RGB565) to the panel, row by row.
fn send<const BPP: u32, B: Bus>(d: &mut Display<B, Fmt>, fb: &[u8], clut: &[[u16; 16]; 2]) {
    let stride = Frame::<BPP, 240, 240>::STRIDE;
    d.window(0, 239, 0, 239).ok();
    for row in fb[..stride * 240].chunks_exact(stride) {
        let n = 240 * Fmt::PAIR_BYTES / 2;
        let out = &mut d.bus.buffer()[..n];
        for x in (0..240).step_by(2) {
            let (a, b) = (pixel::<BPP>(row, x), pixel::<BPP>(row, x + 1));
            if Fmt::PAIR_BYTES == 4 {
                let (a, b) = (clut[1][a], clut[1][b]);
                out[2 * x..2 * x + 4].copy_from_slice(&[(a >> 8) as u8, a as u8, (b >> 8) as u8, b as u8]);
            } else {
                let (a, b) = (clut[0][a], clut[0][b]);
                let o = x / 2 * 3;
                out[o..o + 3].copy_from_slice(&[(a >> 4) as u8, ((a << 4) | (b >> 8)) as u8, b as u8]);
            }
        }
        d.bus.send(n).ok();
    }
    d.bus.flush().ok();
}

/// A scene at `BPP`: drawn, sent, the times on the console.
fn one<const BPP: u32, B: Bus>(d: &mut Display<B, Fmt>, name: &str, scene: fn(&mut Frame<'_, BPP, 240, 240>), clut: &[[u16; 16]; 2]) {
    #[allow(static_mut_refs)]
    // SAFETY: the main loop's alone, one call at a time
    let fb = unsafe { &mut FB };
    fb.fill(0);
    let t0 = Instant::now();
    scene(&mut Frame::<BPP, 240, 240>::new(fb));
    let drawn = t0.elapsed().as_micros();
    let t0 = Instant::now();
    send::<BPP, B>(d, fb, clut);
    let sent = t0.elapsed().as_micros();
    say!(name, ": ", BPP, " bpp: drawn ", drawn as u32, " us, expanded and sent ", sent as u32, " us\n");
}

/// Key b: the rounded boxes.
pub fn show_boxes<B: Bus>(d: &mut Display<B, Fmt>) {
    one::<8, B>(d, "rbox", boxes::<8>, &BOXES);
    wait();
    one::<4, B>(d, "rbox", boxes::<4>, &BOXES);
}

/// Key l: the fan of lines.
pub fn show_lines<B: Bus>(d: &mut Display<B, Fmt>) {
    one::<8, B>(d, "line", fan::<8>, &LINES);
    wait();
    one::<4, B>(d, "line", fan::<4>, &LINES);
}

/// Key k: the slabs.
pub fn show_slabs<B: Bus>(d: &mut Display<B, Fmt>) {
    one::<8, B>(d, "slab", slabs::<8>, &LINES);
    wait();
    one::<4, B>(d, "slab", slabs::<4>, &LINES);
}

/// Key g: the rings.
pub fn show_rings<B: Bus>(d: &mut Display<B, Fmt>) {
    one::<8, B>(d, "ring", rings::<8>, &LINES);
    wait();
    one::<4, B>(d, "ring", rings::<4>, &LINES);
}

/// Key a: an arc of the arc test.
pub fn show_arc3<B: Bus>(d: &mut Display<B, Fmt>) {
    one::<8, B>(d, "arc3", arc3::<8>, &LINES);
    wait();
    one::<4, B>(d, "arc3", arc3::<4>, &LINES);
}

/// Three seconds, the firmware's loop blocking.
fn wait() {
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {}
}
