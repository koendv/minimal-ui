// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The dial on the Sunton ESP32-2424S012 (ESP32-C3, 160 MHz, the round
//! GC9A01 240 x 240, the CST816D touch): a ring of outer radius R_OUT and
//! width W, drawn once into a frame buffer of a byte a pixel (primitives'
//! arc.rs: the colour pair and the level); the arc from 135° clockwise to
//! the finger. A change rewrites the pairs in boxes around it only, expands
//! the boxes through the colour table and sends them, each in its window.
//!
//! The board's pins and clocks, as boards/esp32c3: SPI2 SCK GPIO6, MOSI
//! GPIO7, CS GPIO10 (held low), DC GPIO2, backlight GPIO3 (LEDC, 50%); SPI2
//! at 40 MHz, by DMA, two buffers in ping-pong. RGB565. The touch: I2C0, SDA
//! GPIO4, SCL GPIO5, 100 kHz; INT GPIO0, RST GPIO1; its report interval
//! SCAN x 10 ms (the environment at build time, default 1).
//!
//! STEPS (the environment at build time): the dial's values; the arc shows
//! the value, its end at the value's angle; 0 (default): the finger's angle.
//!
//! The console (USB Serial/JTAG, /dev/ttyACM*): a line a touch report that
//! changes the arc, the times of its parts; keys, the same update without a
//! finger: s slow drag (2° steps), f fast drag (12°), j jumps across the
//! dial, v the steps of 100 values (2.7°), t the time of a touch read; each
//! a summary. c: the thin circles, r 12 to 108 by 12, in white: a tap or
//! c again the next model, Wu's circle (by an integer square root), WuRing
//! of width 1, one circle's tent 1 - |F / 4M|; 1 to 3 dots at the centre
//! name the model. d: the dial again. l: the thick line timed, by rows, by
//! columns and by Murphy's walk (primitives' line.rs), then a fan of lines
//! shown, each by the fewer scan lines. r: the rounded box timed
//! (primitives' rbox.rs: a button, a pill, a panel; the corner a const or
//! made at run time; the frames; a focus move), then shown. o: four
//! traces (primitives' trace.rs: a sine, a sine with noise, a square wave,
//! a chirp) timed by thick lines, slabs, columns, the polyline and the
//! vertical lines and the dots (240 samples only, a pixel wide), 240 and
//! 60 samples;
//! then shown 2 wide, each o the next way. a: the live trace (live.rs):
//! per column a moving average, a dot moved where it changes; the frames
//! timed, sent a window a pixel, a window a column, whole. k:
//! the thick line by rows against Celis's (primitives::celis: by steps, by the true
//! width), timed, then the three shown: rows at the top, Celis by steps in
//! the middle, Celis by the true width at the bottom. b: nano9_raster's
//! integer quadratic Bézier, as written (i128), at i64 and at i32
//! (primitives::bezier), timed on four curves, aliased and anti-aliased; then the
//! four curves shown, anti-aliased. m: the focus of a menu at 8 bpp, by
//! drawing the two rows again or by writing the colour table (menu.rs),
//! timed; the rows shown. g: minimal-draw's arc set by the finger
//! (ring_drag.rs), from 135° clockwise to it, drawn whole and sent. n:
//! minimal-draw's text against minimal-ui's Canvas, timed, then shown at 8
//! and 4 bpp (text_step.rs). q: minimal-draw's arc before and after it
//! was replaced, watch-like cases (arcw_step.rs), timed.

#![no_std]
#![no_main]

mod arcw_step;
mod dma_bus;
mod live;
mod menu;
mod line_step;
mod rbox_step;
mod ring_drag;
mod slab_step;
mod text_step;
mod writes;

use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::dma_tx_buffer;
use esp_hal::gpio::{DriveMode, Input, InputConfig, Level as PinLevel, Output, OutputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::main;
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::{Instant, Rate};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_println::println;
use minimal_ui::{Bus, Display, Orientation, Panel};
use primitives::dial::{self as arc, Box, DEG, Dial, RANGE, Rgb};
use primitives::math;

esp_bootloader_esp_idf::esp_app_desc!();

/// the ring: its outer radius and its width
const R_OUT: i32 = 120;
const W: i32 = 16;
/// the screen
const SW: i32 = 240;
const SH: i32 = 240;
/// SPI2 in MHz, as boards/esp32c3
const SPI_MHZ: u32 = 40;
/// pixel rows of 240 a DMA transfer
const CHUNK_ROWS: usize = 4;

const fn parse(s: &str) -> i32 {
    let b = s.as_bytes();
    let (mut i, mut v) = (0, 0);
    while i < b.len() {
        v = v * 10 + (b[i] - b'0') as i32;
        i += 1;
    }
    v
}

/// the dial's values; 0: the finger's angle
const STEPS: i32 = match option_env!("STEPS") {
    Some(s) => parse(s),
    None => 0,
};
/// the touch report interval in 10 ms
const SCAN: i32 = match option_env!("SCAN") {
    Some(s) => parse(s),
    None => 1,
};

/// the colours: the background, the track, the arc
static CLUT: [[u8; 2]; 256] = arc::clut565(Rgb(16, 18, 24), Rgb(48, 52, 64), Rgb(0, 190, 255));

/// the thin circles: white on black
static GREY: [[u8; 2]; 256] = arc::clut565(Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(255, 255, 255));

/// the frame buffer: a byte a pixel
static mut FB: [u8; (SW * SH) as usize] = [0; (SW * SH) as usize];

const PANEL: Panel = Panel::new(&minimal_ui::display::GC9A01, 240, 240, 0, 0, Orientation::Normal);

type Screen<'d> = Display<dma_bus::DmaBus<'d>, minimal_ui::Rgb565>;

/// The times of one update, in microseconds, and its pixels.
#[derive(Clone, Copy, Default)]
struct Times {
    paint: u32,
    send: u32,
    pixels: u32,
    boxes: u32,
}

/// The box's pixels through the colour table to the display, in its window.
fn send_box(screen: &mut Screen<'_>, fb: &[u8], b: Box) {
    send_with(screen, fb, b, &CLUT);
}

fn send_with(screen: &mut Screen<'_>, fb: &[u8], b: Box, clut: &[[u8; 2]; 256]) {
    screen.window(b.x0 as u16, b.x1 as u16, b.y0 as u16, b.y1 as u16).unwrap();
    let n = (b.x1 - b.x0 + 1) as usize;
    for y in b.y0..=b.y1 {
        let o = (y * SW + b.x0) as usize;
        let dst = &mut screen.bus.buffer()[..2 * n];
        arc::expand(&fb[o..o + n], dst, clut);
        screen.bus.send(2 * n).unwrap();
    }
}

/// The arc changed from the sweep `old`: the boxes of the change painted,
/// then sent; until the last byte is out.
fn update(screen: &mut Screen<'_>, fb: &mut [u8], dial: &Dial, old: i32) -> Times {
    let mut t = Times::default();
    if old == dial.sweep() {
        return t;
    }
    let mut boxes = [Box { x0: 0, x1: 0, y0: 0, y1: 0 }; 24];
    let mut n = 0;
    let t0 = Instant::now();
    dial.boxes(old, dial.sweep(), |b| {
        dial.paint(fb, b);
        boxes[n] = b;
        n += 1;
    });
    let t1 = Instant::now();
    for b in &boxes[..n] {
        send_box(screen, fb, *b);
        t.pixels += b.pixels();
    }
    screen.bus.flush().unwrap();
    t.paint = (t1 - t0).as_micros() as u32;
    t.send = t1.elapsed().as_micros() as u32;
    t.boxes = n as u32;
    t
}

/// The sweep shown for the sweep of the finger: the value's angle with
/// STEPS values, else the finger's.
fn shown(sweep: i32) -> i32 {
    if STEPS <= 0 {
        return sweep;
    }
    let v = (sweep * STEPS + RANGE / 2) / RANGE;
    v * RANGE / STEPS
}

/// A summary of a run of updates: the smallest, the mean and the largest.
struct Sum {
    n: u32,
    total: [u32; 3],
    paint: [u32; 3],
    send: [u32; 3],
    pixels: [u32; 3],
}

impl Sum {
    fn new() -> Self {
        Sum { n: 0, total: [u32::MAX, 0, 0], paint: [u32::MAX, 0, 0], send: [u32::MAX, 0, 0], pixels: [u32::MAX, 0, 0] }
    }
    fn add(&mut self, t: Times) {
        if t.boxes == 0 {
            return;
        }
        self.n += 1;
        for (a, v) in [(&mut self.total, t.paint + t.send), (&mut self.paint, t.paint), (&mut self.send, t.send), (&mut self.pixels, t.pixels)] {
            a[0] = a[0].min(v);
            a[1] += v;
            a[2] = a[2].max(v);
        }
    }
    fn print(&self, name: &str) {
        let n = self.n.max(1);
        let f = |a: &[u32; 3]| (a[0], a[1] / n, a[2]);
        let (t, p, s, x) = (f(&self.total), f(&self.paint), f(&self.send), f(&self.pixels));
        println!("{name}: {} updates; us min/mean/max: total {}/{}/{}, paint {}/{}/{}, expand+send {}/{}/{}; pixels {}/{}/{}",
            self.n, t.0, t.1, t.2, p.0, p.1, p.2, s.0, s.1, s.2, x.0, x.1, x.2);
    }
}

/// A drag without a finger: the sweeps from..to by step, there and back.
fn drag(screen: &mut Screen<'_>, fb: &mut [u8], dial: &mut Dial, step: i32, name: &str) {
    let mut sum = Sum::new();
    let mut s = 0;
    while s <= RANGE {
        let old = dial.set_sweep(s);
        sum.add(update(screen, fb, dial, old));
        s += step;
    }
    while s >= step {
        s -= step;
        let old = dial.set_sweep(s);
        sum.add(update(screen, fb, dial, old));
    }
    sum.print(name);
}

fn isqrt(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

/// Wu's circle of radius r at the pixel (dx2, v2), doubled offsets: the
/// level of 3. In 1/1024 pixel: the curve sqrt(r² - d²) along each axis,
/// the tent 1 - |curve - offset|, the larger of the two octants.
fn wu_level(r: i32, dx2: i32, v2: i32) -> u8 {
    const U: i64 = 1024;
    let (ax, ay) = (dx2.unsigned_abs() as i64 * U / 2, v2.unsigned_abs() as i64 * U / 2);
    let ru = r as i64 * U;
    let mut c = 0;
    for (a, b) in [(ax, ay), (ay, ax)] {
        if b <= ru {
            let xc = isqrt(ru * ru - b * b);
            if xc >= b - U / 2 {
                c = c.max(U - (xc - a).abs());
            }
        }
    }
    if c <= 0 { 0 } else { ((3 * c + U / 2) / U) as u8 }
}

/// One circle's tent at (dx2, v2): 1 - |F / 4M|, rounded to 3 levels.
fn tent_level(r: i32, dx2: i32, v2: i32) -> u8 {
    let m = dx2.abs().max(v2.abs());
    let f = (4 * r * r - dx2 * dx2 - v2 * v2).abs();
    if f >= 4 * m { 0 } else { ((3 * (4 * m - f) + 2 * m) / (4 * m)) as u8 }
}

/// The thin circles of model k (0 Wu, 1 WuRing, 2 the tent) into fb, the
/// screen sent.
fn circles(screen: &mut Screen<'_>, fb: &mut [u8], k: u32) {
    fb.fill(0);
    let c2 = SW; // the centre on a pixel corner
    for r in (12..=108).step_by(12) {
        if k == 1 {
            primitives::wu_ring::WuRing::new(c2, c2, r, 1, arc::TRACK).draw(fb, SW as usize, SH, true, true);
            continue;
        }
        for y in 0..SH {
            let v2 = 2 * y + 1 - c2;
            if v2.abs() > 2 * r + 4 {
                continue;
            }
            for x in 0..SW {
                let dx2 = 2 * x + 1 - c2;
                if dx2.abs() > 2 * r + 4 {
                    continue;
                }
                let l = if k == 0 { wu_level(r, dx2, v2) } else { tent_level(r, dx2, v2) };
                if l > 0 {
                    fb[(y * SW + x) as usize] = (arc::TRACK << 4) | l;
                }
            }
        }
    }
    for i in 0..=k as i32 {
        let x0 = 120 - 4 * k as i32 + 8 * i - 1;
        for y in 118..121 {
            for x in x0..x0 + 3 {
                fb[(y * SW + x) as usize] = (arc::TRACK << 4) | 3;
            }
        }
    }
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &GREY);
    screen.bus.flush().unwrap();
    println!("circles: {}", ["Wu's circle", "WuRing, width 1", "one circle's tent"][k as usize]);
}

fn hash(p: &[u8]) -> u32 {
    p.iter().fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619))
}

/// The thick line: a line of 100 pixels from the centre at 0, 30, 45 and 70
/// degrees, 2, 8 and 16 wide, by rows and by Murphy's walk, each drawn N
/// times; then a fan of lines on the screen.
fn lines(screen: &mut Screen<'_>, fb: &mut [u8]) {
    use primitives::line::Line;
    const N: u32 = 50;
    const ENDS: [(i32, i32); 4] = [(441, 241), (414, 141), (382, 100), (309, 53)];
    println!("lines: us a line (of {N}): angle, width, rows, cols, slab, Murphy, cols / rows, slab / rows, Murphy / rows, frames equal (rows, cols, Murphy; the slab's ends differ)");
    for (k, &(ex, ey)) in ENDS.iter().enumerate() {
        for w in [2, 8, 16] {
            let l = Line::new(241, 241, ex, ey, w, arc::TRACK);
            let s = primitives::slab::Slab::line(241, 241, ex, ey, w, arc::TRACK);
            let mut t = [0u64; 4];
            let mut h = [0u32; 4];
            for m in 0..4 {
                fb.fill(0);
                let t0 = Instant::now();
                for _ in 0..N {
                    match m {
                        0 => l.rows(fb, SW as usize, SH),
                        1 => l.cols(fb, SW as usize, SH),
                        2 => l.murphy(fb, SW as usize, SH),
                        _ => s.rows(fb, SW as usize, SH),
                    }
                }
                t[m] = t0.elapsed().as_micros();
                h[m] = hash(fb);
            }
            let (r, c, m, sl) = (t[0] * 100 / N as u64, t[1] * 100 / N as u64, t[2] * 100 / N as u64, t[3] * 100 / N as u64);
            let ratio = |a: u64| (a * 100 / r.max(1) / 100, a * 100 / r.max(1) % 100);
            println!(
                "lines: {:2}° w {:2}: rows {}.{:02} us, cols {}.{:02} us, slab {}.{:02} us, Murphy {}.{:02} us, {}.{:02}, {}.{:02}, {}.{:02}, {}",
                [0, 30, 45, 70][k],
                w,
                r / 100,
                r % 100,
                c / 100,
                c % 100,
                sl / 100,
                sl % 100,
                m / 100,
                m % 100,
                ratio(c).0,
                ratio(c).1,
                ratio(sl).0,
                ratio(sl).1,
                ratio(m).0,
                ratio(m).1,
                if h[0] == h[1] && h[0] == h[2] { "equal" } else { "DIFFER" }
            );
        }
    }
    // the fan: every 15°, from radius 24 to 112, widths 1, 2, 3, 5, 8, 12
    fb.fill(0);
    let t0 = Instant::now();
    for k in 0..24 {
        let (s, c) = (math::sin(60 * k), math::cos(60 * k));
        let w = [1, 2, 3, 5, 8, 12][k as usize % 6];
        let at = |r: i32| (240 + (2 * r * c + 16384) / 32768, 240 - (2 * r * s + 16384) / 32768);
        let ((ax, ay), (bx, by)) = (at(24), at(112));
        Line::new(ax, ay, bx, by, w, arc::TRACK).draw(fb, SW as usize, SH);
    }
    let drawn = t0.elapsed().as_micros();
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &GREY);
    screen.bus.flush().unwrap();
    println!("lines: the fan, 24 lines by draw (rows or columns), drawn {drawn} us");
}

/// The rounded box: a button 224 x 32 radius 8, a pill 224 x 32, a panel
/// 200 x 120 radius 16, a plain box, each drawn N times; the corner a const
/// or made at run time; then the three on the screen.
fn rboxes(screen: &mut Screen<'_>, fb: &mut [u8]) {
    use core::hint::black_box;
    use primitives::rbox::{Corner, RoundBox};
    const N: u32 = 50;
    const BUTTON: Corner<8> = Corner::new(8, 224, 32);
    const PILL: Corner<16> = Corner::new(16, 224, 32);
    const PANEL: Corner<16> = Corner::new(16, 200, 120);
    const INNER2: Corner<8> = Corner::new(6, 220, 28);
    const INNER1: Corner<8> = Corner::new(7, 222, 30);
    let p = arc::TRACK;
    let cases: [(&str, &dyn Fn(&mut [u8])); 11] = [
        ("button 224x32 r8, const", &|fb| RoundBox::new(8, 104, 224, 32, BUTTON.table(), p).rows(fb, SW as usize, SH)),
        ("button 224x32 r8, run time", &|fb| {
            let k = Corner::<8>::new(black_box(8), 224, 32);
            RoundBox::new(8, 104, 224, 32, k.table(), p).rows(fb, SW as usize, SH)
        }),
        ("pill 224x32 r16, const", &|fb| RoundBox::new(8, 104, 224, 32, PILL.table(), p).rows(fb, SW as usize, SH)),
        ("panel 200x120 r16, const", &|fb| RoundBox::new(20, 60, 200, 120, PANEL.table(), p).rows(fb, SW as usize, SH)),
        ("panel 200x120 r16, run time", &|fb| {
            let k = Corner::<16>::new(black_box(16), 200, 120);
            RoundBox::new(20, 60, 200, 120, k.table(), p).rows(fb, SW as usize, SH)
        }),
        ("plain box 224x32", &|fb| RoundBox::new(8, 104, 224, 32, &[], p).rows(fb, SW as usize, SH)),
        ("the corner alone, r16", &|_| {
            black_box(Corner::<16>::new(black_box(16), 200, 120));
        }),
        ("the corner alone, r255", &|_| {
            black_box(Corner::<255>::new(black_box(255), 510, 510));
        }),
        ("button frame t2", &|fb| RoundBox::new(8, 104, 224, 32, BUTTON.table(), p).frame(2, INNER2.table()).rows(fb, SW as usize, SH)),
        ("button frame t1", &|fb| RoundBox::new(8, 104, 224, 32, BUTTON.table(), p).frame(1, INNER1.table()).rows(fb, SW as usize, SH)),
        ("focus move: clear 2, frame + fill", &|fb| {
            let s = SW as usize;
            for y in 64..136 {
                fb[y * s + 8..y * s + 232].fill(0);
            }
            RoundBox::new(8, 64, 224, 32, BUTTON.table(), p).frame(2, INNER2.table()).rows(fb, s, SH);
            RoundBox::new(8, 104, 224, 32, BUTTON.table(), p).rows(fb, s, SH);
        }),
    ];
    let mut h = [0u32; 11];
    for (i, (name, f)) in cases.iter().enumerate() {
        fb.fill(0);
        let t0 = Instant::now();
        for _ in 0..N {
            f(fb);
        }
        let t = t0.elapsed().as_micros() * 100 / N as u64;
        h[i] = hash(fb);
        println!("rbox: {name:34} {}.{:02} us", t / 100, t % 100);
    }
    println!("rbox: const = run time: button {}, panel {}", h[0] == h[1], h[3] == h[4]);
    fb.fill(0);
    let k = Corner::<16>::new(12, 200, 120);
    RoundBox::new(20, 36, 200, 120, k.table(), p).rows(fb, SW as usize, SH);
    let inner = Corner::<8>::new(6, 176, 28);
    RoundBox::new(30, 46, 180, 32, BUTTON.table(), 0).rows(fb, SW as usize, SH);
    RoundBox::new(30, 82, 180, 32, BUTTON.table(), 0).frame(2, inner.table()).rows(fb, SW as usize, SH);
    RoundBox::new(30, 162, 180, 32, PILL.table(), p).rows(fb, SW as usize, SH);
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &GREY);
    screen.bus.flush().unwrap();
}

static SCOPE: [[u8; 2]; 256] = arc::clut565(Rgb(0, 0, 0), Rgb(255, 220, 0), Rgb(0, 200, 255));

/// The four traces: each way at 240 and 60 samples, widths 1 to 3, a frame
/// N times, the buffer cleared before each, not timed; then way `show` on
/// the screen, 240 samples, 2 wide.
fn traces(screen: &mut Screen<'_>, fb: &mut [u8], show: u8) {
    use primitives::trace::{frame, signals};
    const N: u32 = 5;
    let sets = [(signals(240, 0), 240, 0), (signals(60, 2), 60, 2)];
    println!("trace: us a frame of four traces (of {N}): samples, width, lines, slabs, columns, polyline, vertical lines, dots; pixels lit");
    for (ys, n, sh) in &sets {
        for w in 1..=3 {
            let mut t = [0u64; 6];
            let mut lit = [0usize; 6];
            for (m, how) in [0u8, 1, 2, 5, 6, 7].into_iter().enumerate() {
                for _ in 0..N {
                    fb.fill(0);
                    let t0 = Instant::now();
                    frame(ys, *n, *sh, w, how, fb, SW as usize, SH);
                    t[m] += t0.elapsed().as_micros();
                }
                lit[m] = fb.iter().filter(|&&p| p != 0).count();
            }
            let n4 = N as u64;
            println!(
                "trace: {n:3} w {w}: lines {} us, slabs {} us, columns {} us, polyline {} us, vertical lines {} us, dots {} us; lit {} {} {} {} {} {}",
                t[0] / n4,
                t[1] / n4,
                t[2] / n4,
                t[3] / n4,
                t[4] / n4,
                t[5] / n4,
                lit[0],
                lit[1],
                lit[2],
                lit[3],
                lit[4],
                lit[5]
            );
        }
    }
    fb.fill(0);
    frame(&sets[0].0, 240, 0, 2, [0, 1, 2, 5, 6, 7][show as usize], fb, SW as usize, SH);
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &SCOPE);
    screen.bus.flush().unwrap();
    println!("trace: shown {}, 240 samples, 2 wide", ["thick lines", "slabs", "columns", "the polyline", "the vertical lines", "the dots"][show as usize]);
}

/// One line of kind k: 0 rows, 1 Celis by steps, 2 Celis by the true
/// width; pixel ends.
fn line3(k: usize, a: (i32, i32), b: (i32, i32), w: i32, fb: &mut [u8]) {
    if k == 0 {
        primitives::line::Line::new(2 * a.0 + 1, 2 * a.1 + 1, 2 * b.0 + 1, 2 * b.1 + 1, w, arc::TRACK).rows(fb, SW as usize, SH);
    } else {
        let m = if k == 1 { primitives::celis::Width::Steps } else { primitives::celis::Width::True };
        primitives::celis::draw((a.0 as isize, a.1 as isize), (b.0 as isize, b.1 as isize), w as isize, m, fb, SW as usize, SH as isize, arc::TRACK);
    }
}

/// Rows against Celis's: a line of 100 pixels from (120, 120) at 0, 30, 45
/// and 70 degrees, 3, 9 and 17 wide, each drawn N times; then shown.
fn celis(screen: &mut Screen<'_>, fb: &mut [u8]) {
    const N: u32 = 50;
    const ENDS: [(i32, i32); 4] = [(220, 120), (207, 70), (191, 49), (154, 26)];
    println!("celis: us a line (of {N}): angle, width; rows, Celis by steps, Celis true; Celis / rows");
    for (e, &end) in ENDS.iter().enumerate() {
        for w in [3, 9, 17] {
            let mut t = [0u64; 3];
            for (k, tk) in t.iter_mut().enumerate() {
                fb.fill(0);
                let t0 = Instant::now();
                for _ in 0..N {
                    line3(k, (120, 120), end, w, fb);
                }
                *tk = t0.elapsed().as_micros() * 100 / N as u64;
            }
            let f = |v: u64| (v / 100, v % 100);
            let (r, s, u) = (f(t[0]), f(t[1]), f(t[2]));
            println!(
                "celis: {:2}° w {:2}: rows {}.{:02} us, Celis {}.{:02} us, Celis true {}.{:02} us; {}.{:01}, {}.{:01}",
                [0, 30, 45, 70][e], w, r.0, r.1, s.0, s.1, u.0, u.1,
                t[1] / t[0].max(1), t[1] * 10 / t[0].max(1) % 10, t[2] / t[0].max(1), t[2] * 10 / t[0].max(1) % 10
            );
        }
    }
    // the three: bands at y 56, 120, 184; in each a line at 15° w 9, at 60°
    // w 5, at 35° w 3
    fb.fill(0);
    for k in 0..3 {
        let y = 56 + 64 * k as i32;
        line3(k, (30, y + 12), (110, y - 9), 9, fb);
        line3(k, (122, y + 24), (146, y - 18), 5, fb);
        line3(k, (160, y + 14), (212, y - 22), 3, fb);
    }
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &GREY);
    screen.bus.flush().unwrap();
    println!("celis: shown, rows at the top, Celis by steps, Celis true at the bottom");
}

/// The quadratic Bézier three ways: four curves, aliased and anti-aliased,
/// each drawn N times.
fn bezier(screen: &mut Screen<'_>, fb: &mut [u8]) {
    const N: u32 = 20;
    const CURVES: [(&str, [(isize, isize); 3]); 4] = [
        ("gentle arc", [(20, 180), (120, 120), (220, 180)]),
        ("strong arch", [(20, 220), (120, -180), (220, 220)]),
        ("sharp turn", [(40, 40), (220, 120), (40, 200)]),
        ("small curve", [(100, 100), (140, 80), (150, 130)]),
    ];
    println!("bezier: us a curve (of {N}): i128, i64, i32; i128 / i32");
    for (name, [a, b, c]) in CURVES {
        for aa in [false, true] {
            let mut t = [0u64; 3];
            for (k, tk) in t.iter_mut().enumerate() {
                fb.fill(0);
                let t0 = Instant::now();
                for _ in 0..N {
                    primitives::bezier::draw(k as u32, a, b, c, aa, fb, SW as usize, SH as usize, 1);
                }
                *tk = t0.elapsed().as_micros() * 10 / N as u64;
            }
            println!(
                "bezier: {name:11} {:5}: i128 {}.{} us, i64 {}.{} us, i32 {}.{} us; {}.{}",
                if aa { "aa" } else { "alias" },
                t[0] / 10, t[0] % 10, t[1] / 10, t[1] % 10, t[2] / 10, t[2] % 10,
                t[0] / t[2].max(1), t[0] * 10 / t[2].max(1) % 10
            );
        }
    }
    println!("bezier: the split of i32, ns a curve: samples, + chords set up, + the walk, + the writes");
    for (name, [a, b, c]) in CURVES {
        for aa in [false, true] {
            let mut t = [0u64; 4];
            for (st, ts) in t.iter_mut().enumerate() {
                fb.fill(0);
                let t0 = Instant::now();
                let mut sink = 0i64;
                for _ in 0..N {
                    sink ^= primitives::bezier::split(st as u32, a, b, c, aa, fb, SW as usize, SH as usize);
                }
                core::hint::black_box(sink);
                *ts = t0.elapsed().as_micros() * 1000 / N as u64;
            }
            println!(
                "bezier: split {name:11} {:5}: samples {} ns, chords {} ns, walk {} ns, writes {} ns",
                if aa { "aa" } else { "alias" },
                t[0],
                t[1].saturating_sub(t[0]),
                t[2].saturating_sub(t[1]),
                t[3].saturating_sub(t[2])
            );
        }
    }
    fb.fill(0);
    for (_, [a, b, c]) in CURVES {
        primitives::bezier::draw(2, a, b, c, true, fb, SW as usize, SH as usize, arc::TRACK);
    }
    send_with(screen, fb, Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 }, &GREY);
    screen.bus.flush().unwrap();
    println!("bezier: shown, the four curves, i32, anti-aliased");
}

/// The dial drawn anew, at its sweep.
fn dial_screen(screen: &mut Screen<'_>, fb: &mut [u8], dial: &Dial) {
    fb.fill(0);
    dial.draw_ring(fb);
    let whole = Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 };
    dial.paint(fb, whole);
    send_box(screen, fb, whole);
    screen.bus.flush().unwrap();
}

#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz));

    // the backlight: LEDC, 50%
    let mut ledc = Ledc::new(p.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut lstimer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty10Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_khz(20),
        })
        .unwrap();
    let mut backlight = ledc.channel(channel::Number::Channel0, p.GPIO3);
    backlight.configure(channel::config::Config { timer: &lstimer, duty_pct: 50, drive_mode: DriveMode::PushPull }).unwrap();

    let (mut rx, _tx) = UsbSerialJtag::new(p.USB_DEVICE).split();

    // the touch: the CST816 reset, its I2C, its INT
    let mut rst = Output::new(p.GPIO1, PinLevel::High, OutputConfig::default());
    cst816t::reset(&mut rst, &mut Delay::new()).unwrap();
    let i2c = I2c::new(p.I2C0, I2cConfig::default().with_frequency(Rate::from_khz(100))).unwrap().with_sda(p.GPIO4).with_scl(p.GPIO5);
    let int = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));
    let mut touch = cst816t::Cst816t::new(i2c, cst816t::Config { width: 240, height: 240, scan_period: SCAN as u8, ..cst816t::Config::DEFAULT });

    // the display: SPI2 by DMA, CS held low
    let spi = Spi::new(p.SPI2, SpiConfig::default().with_frequency(Rate::from_mhz(SPI_MHZ)).with_mode(Mode::_0))
        .unwrap()
        .with_sck(p.GPIO6)
        .with_mosi(p.GPIO7);
    let _cs = Output::new(p.GPIO10, PinLevel::Low, OutputConfig::default());
    let dc = Output::new(p.GPIO2, PinLevel::Low, OutputConfig::default());
    let a = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
    let b = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
    let cmd = dma_tx_buffer!(32).unwrap();
    let bus = dma_bus::DmaBus::new(spi.with_dma(p.DMA_CH0), dc, a, b, cmd, CHUNK_ROWS);
    let mut screen: Screen = Display::new(bus, PANEL, minimal_ui::Rgb565);
    let mut d = Delay::new();
    screen.init(minimal_ui::display::GC9A01_ADAFRUIT, &mut d).unwrap();
    screen.clear().unwrap();
    screen.on(&mut d).unwrap();

    // the ring, once; the whole screen sent
    // SAFETY: the only reference to FB
    let fb: &mut [u8] = unsafe { &mut *(&raw mut FB) };
    let mut dial = Dial::new(240, 240, R_OUT, W, SW, SH);
    let t0 = Instant::now();
    dial.draw_ring(fb);
    let t1 = Instant::now();
    let whole = Box { x0: 0, x1: SW - 1, y0: 0, y1: SH - 1 };
    dial.paint(fb, whole);
    let t2 = Instant::now();
    send_box(&mut screen, fb, whole);
    screen.bus.flush().unwrap();
    println!(
        "dial: ring r {R_OUT} w {W}: drawn {} us, painted {} us, the screen sent {} us; SPI {SPI_MHZ} MHz RGB565; touch every {} ms; {}",
        (t1 - t0).as_micros(),
        (t2 - t1).as_micros(),
        t2.elapsed().as_micros(),
        SCAN * 10,
        if STEPS > 0 { "values" } else { "the finger's angle" }
    );
    if STEPS > 0 {
        println!("dial: {STEPS} values");
    }
    match touch.init() {
        Ok(chip) => println!("touch: {chip:?}"),
        Err(e) => println!("touch: {e:?}"),
    }

    let mut last_report: Option<Instant> = None;
    // the thin circles shown: the model, else None
    let mut thin: Option<u32> = None;
    let mut scope = 0u8;
    let mut was_down = false;
    // key g: the finger sets minimal-draw's arc
    let mut ring = false;
    let mut drag_sum = Sum::new();
    loop {
        if int.is_low() {
            let t0 = Instant::now();
            let s = touch.task(true);
            let read = t0.elapsed().as_micros() as u32;
            let gap = last_report.map_or(0, |l| (t0 - l).as_millis() as u32);
            last_report = Some(t0);
            while int.is_low() {}
            let Some(s) = s else { continue };
            if let Some(k) = thin {
                if s.down && !was_down {
                    let k = (k + 1) % 3;
                    thin = Some(k);
                    circles(&mut screen, fb, k);
                }
                was_down = s.down;
                continue;
            }
            if ring {
                if s.down {
                    ring_drag::show(&mut screen, fb, s.x as i32, s.y as i32);
                }
                continue;
            }
            if !s.down {
                drag_sum.print("finger");
                drag_sum = Sum::new();
                last_report = None;
                continue;
            }
            let t1 = Instant::now();
            let old = dial.sweep();
            if STEPS > 0 {
                let (ux, uy) = (2 * s.x as i32 + 1 - 240, 2 * s.y as i32 + 1 - 240);
                let sw = shown(arc::sweep_of(arc::atan2(uy, ux)));
                if sw == old {
                    continue;
                }
                dial.set_sweep(sw);
            } else {
                dial.set_point(s.x as i32, s.y as i32);
            }
            let angle = t1.elapsed().as_micros() as u32;
            let t = update(&mut screen, fb, &dial, old);
            drag_sum.add(t);
            println!(
                "touch {},{} gap {gap} ms: read {read} us, angle {angle} us, paint {} us, expand+send {} us ({} px, {} boxes); sweep {}.{}",
                s.x,
                s.y,
                t.paint,
                t.send,
                t.pixels,
                t.boxes,
                dial.sweep() / DEG,
                (dial.sweep() % DEG) * 10 / DEG
            );
            continue;
        }
        let Ok(c) = rx.read_byte() else { continue };
        match c {
            b'c' => {
                let k = thin.map_or(0, |k| (k + 1) % 3);
                thin = Some(k);
                circles(&mut screen, fb, k);
            }
            b'b' => {
                thin = Some(0);
                bezier(&mut screen, fb);
            }
            b'k' => {
                thin = Some(0);
                celis(&mut screen, fb);
            }
            b'l' => {
                thin = Some(0);
                lines(&mut screen, fb);
            }
            b'a' => {
                thin = Some(0);
                live::bench(&mut screen, fb);
            }
            b'o' => {
                thin = Some(0);
                traces(&mut screen, fb, scope);
                scope = (scope + 1) % 6;
            }
            b'r' => {
                thin = Some(0);
                rboxes(&mut screen, fb);
            }
            b'm' => {
                thin = Some(0);
                menu::bench(&mut screen, fb);
            }
            b'w' => {
                thin = Some(0);
                writes::bench(fb);
            }
            b'y' => {
                line_step::bench(&mut screen, fb);
            }
            b'e' => {
                slab_step::bench(&mut screen, fb);
            }
            b'x' => {
                thin = Some(0);
                rbox_step::bench(&mut screen, fb);
            }
            b'n' => {
                thin = Some(0);
                text_step::bench(&mut screen, fb);
            }
            b'q' => {
                thin = Some(0);
                arcw_step::bench(fb);
            }
            b'g' => {
                thin = None;
                ring = true;
                ring_drag::show(&mut screen, fb, 239, 120);
            }
            b'd' => {
                ring = false;
                thin = None;
                dial_screen(&mut screen, fb, &dial);
            }
            _ if thin.is_some() => {}
            b's' => drag(&mut screen, fb, &mut dial, 2 * DEG, "slow, 2°"),
            b'f' => drag(&mut screen, fb, &mut dial, 12 * DEG, "fast, 12°"),
            b'v' => drag(&mut screen, fb, &mut dial, RANGE / 100, "values, 2.7°"),
            b'j' => {
                let mut sum = Sum::new();
                for k in 0..10 {
                    let old = dial.set_sweep(if k % 2 == 0 { RANGE } else { 0 });
                    sum.add(update(&mut screen, fb, &dial, old));
                }
                sum.print("jumps, 270°");
            }
            b't' => {
                let t0 = Instant::now();
                for _ in 0..20 {
                    let _ = touch.task(true);
                }
                println!("touch read: {} us", t0.elapsed().as_micros() / 20);
            }
            _ => {}
        }
    }
}
