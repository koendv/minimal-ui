// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The focus of a menu at 8 bpp, two ways, timed (key m): two rows of 32
//! pixels, "Baud rate 115200" and "Stop bits 2", in the round demo's font of
//! 24 pixels, each a bar of 224 pixels with corners of 8.
//!
//! - redraw: the two rows drawn again, the old one in the content role, the
//!   new one in the focus role, then sent.
//! - clut: each row drawn once with indices of its own, a block of 4 for its
//!   text and a block of 4 for its corners; a focus move writes the focus
//!   colours into the new row's blocks, the content colours into the old
//!   row's (16 entries), then sends the two rows.
//!
//! The send the same in both: the two rows, 240 x 64, through the colour
//! table, by DMA at 40 MHz, RGB565.

use crate::Screen;
use minimal_ui::Bus;
use esp_hal::time::Instant;
use esp_println::println;
use minimal_ui::Font;
use primitives::dial::Box;

include!("menu_font.rs");
const FONT: Font = Font(&TEXT);

const SW: usize = 240;
/// the rows: top, height; the bar's x and width; the corner
const ROWS: [i32; 2] = [88, 120];
const RH: i32 = 32;
const BX: i32 = 8;
const BW: i32 = 224;
const C: i32 = 8;
/// the texts: label, value
const TEXTS: [(&str, &str); 2] = [("Baud rate", "115200"), ("Stop bits", "2")];

/// the colours, RGB888: the screen, content text, the focus bar, its text
const SCREEN: (u8, u8, u8) = (0, 0, 0);
const TEXT_FG: (u8, u8, u8) = (255, 255, 255);
const FOCUS: (u8, u8, u8) = (0x00, 0x77, 0xEE);

/// the indices: the screen 0; the redraw's roles, content at 16, focus at
/// 24 (text block, then corner block); the clut way's rows at 32 and 40
const CONTENT: u8 = 16;
const FOCUSED: u8 = 24;
const ROW_BASE: [u8; 2] = [32, 40];

const fn rgb565(c: (u8, u8, u8)) -> [u8; 2] {
    let v = ((c.0 as u16 >> 3) << 11) | ((c.1 as u16 >> 2) << 5) | (c.2 as u16 >> 3);
    [(v >> 8) as u8, v as u8]
}

/// a blend, k thirds of b over a
const fn mix(a: (u8, u8, u8), b: (u8, u8, u8), k: u16) -> (u8, u8, u8) {
    (m(a.0, b.0, k), m(a.1, b.1, k), m(a.2, b.2, k))
}
const fn m(x: u8, y: u8, k: u16) -> u8 {
    ((x as u16 * (3 - k) + y as u16 * k) / 3) as u8
}

/// a role's 8 entries: text on bar (bar, 1/3, 2/3, text), corner (screen,
/// 1/3, 2/3, bar)
const fn role(bar: (u8, u8, u8), text: (u8, u8, u8)) -> [[u8; 2]; 8] {
    [
        rgb565(bar),
        rgb565(mix(bar, text, 1)),
        rgb565(mix(bar, text, 2)),
        rgb565(text),
        rgb565(SCREEN),
        rgb565(mix(SCREEN, bar, 1)),
        rgb565(mix(SCREEN, bar, 2)),
        rgb565(bar),
    ]
}
const REST: [[u8; 2]; 8] = role(SCREEN, TEXT_FG);
const FOCUS_ROLE: [[u8; 2]; 8] = role(FOCUS, TEXT_FG);

/// the corner's coverage, levels 0..3, the top left 8 x 8: a quarter disc of
/// radius 8
const CORNER: [[u8; 8]; 8] = {
    let mut t = [[0u8; 8]; 8];
    let mut y = 0;
    while y < 8 {
        let mut x = 0;
        while x < 8 {
            // 4 x 4 samples a pixel against the circle around (8, 8)
            let mut n = 0;
            let mut sy = 0;
            while sy < 4 {
                let mut sx = 0;
                while sx < 4 {
                    let dx = 64 - (x * 8 + sx * 2 + 1);
                    let dy = 64 - (y * 8 + sy * 2 + 1);
                    if dx * dx + dy * dy <= 64 * 64 {
                        n += 1;
                    }
                    sx += 1;
                }
                sy += 1;
            }
            t[y][x] = ((n * 3 + 8) / 16) as u8;
            x += 1;
        }
        y += 1;
    }
    t
};

/// the colour table in RAM, 256 entries
static mut CLUT: [[u8; 2]; 256] = {
    let mut c = [rgb565(SCREEN); 256];
    let mut i = 0;
    while i < 8 {
        c[CONTENT as usize + i] = REST[i];
        c[FOCUSED as usize + i] = FOCUS_ROLE[i];
        c[ROW_BASE[0] as usize + i] = REST[i];
        c[ROW_BASE[1] as usize + i] = REST[i];
        i += 1;
    }
    c
};

/// Row k drawn with the indices from base: the screen cleared, the bar, its
/// corners, the label at x 24 and the value right-aligned at x 216, on the
/// baseline 24 pixels below the row's top.
fn draw_row(fb: &mut [u8], k: usize, base: u8) {
    let top = ROWS[k];
    for y in top..top + RH {
        let r = y as usize * SW;
        fb[r..r + SW].fill(0);
        fb[r + BX as usize..(r + (BX + BW) as usize)].fill(base);
    }
    // the corners: the screen, then the bar by coverage
    for i in 0..C {
        for j in 0..C {
            let v = CORNER[i as usize][j as usize];
            let px = base + 4 + v;
            for (x, y) in [
                (BX + j, top + i),
                (BX + BW - 1 - j, top + i),
                (BX + j, top + RH - 1 - i),
                (BX + BW - 1 - j, top + RH - 1 - i),
            ] {
                fb[y as usize * SW + x as usize] = px;
            }
        }
    }
    let (label, value) = TEXTS[k];
    let y = top + 24;
    text(fb, 24, y, label, base);
    let w = FONT.text_width(value);
    text(fb, 216 - w, y, value, base);
}

fn text(fb: &mut [u8], x: i32, y: i32, s: &str, base: u8) {
    let mut xx = x;
    for c in s.chars() {
        if let Some(g) = FONT.glyph(c as u32) {
            let (left, top) = (xx + g.x as i32, y - g.y as i32);
            let w = g.w as usize;
            for i in 0..g.h as usize {
                let r = (top as usize + i) * SW + left as usize;
                for j in 0..w {
                    let v = g.level(i * w + j);
                    if v != 0 {
                        fb[r + j] = base + v;
                    }
                }
            }
            xx += g.advance as i32;
        }
    }
}

fn rows() -> Box {
    Box { x0: 0, x1: SW as i32 - 1, y0: ROWS[0], y1: ROWS[1] + RH - 1 }
}

fn clut() -> &'static mut [[u8; 2]; 256] {
    // SAFETY: the bench is single-threaded; the only reference at a time
    unsafe { &mut *(&raw mut CLUT) }
}

/// The two ways timed, n focus moves each, between the two rows; then the
/// clut way left on the screen.
pub fn bench(screen: &mut Screen<'_>, fb: &mut [u8]) {
    fb.fill(0);
    crate::send_with(screen, fb, Box { x0: 0, x1: 239, y0: 0, y1: 239 }, clut());
    screen.bus.flush().unwrap();
    const N: u32 = 20;

    // the redraw: the focus on row f, both rows drawn, then sent
    let (mut draw, mut send) = (0u32, 0u32);
    for n in 0..N {
        let f = (n & 1) as usize;
        let t0 = Instant::now();
        draw_row(fb, 0, if f == 0 { FOCUSED } else { CONTENT });
        draw_row(fb, 1, if f == 1 { FOCUSED } else { CONTENT });
        let t1 = Instant::now();
        crate::send_with(screen, fb, rows(), clut());
        screen.bus.flush().unwrap();
        draw += (t1 - t0).as_micros() as u32;
        send += t1.elapsed().as_micros() as u32;
    }
    println!("menu redraw: draw {} us, send {} us, a focus move {} us", draw / N, send / N, (draw + send) / N);

    // the expansion alone, without the SPI: the two rows through the table
    let t0 = Instant::now();
    let mut sink = [0u8; 2 * SW];
    for y in ROWS[0]..ROWS[1] + RH {
        let o = y as usize * SW;
        primitives::dial::expand(&fb[o..o + SW], &mut sink, clut());
    }
    core::hint::black_box(&sink);
    let expand = t0.elapsed().as_micros() as u32;

    // the clut way: each row once with its own indices
    draw_row(fb, 0, ROW_BASE[0]);
    draw_row(fb, 1, ROW_BASE[1]);
    let (mut write, mut send) = (0u32, 0u32);
    for n in 0..N {
        let f = (n & 1) as usize;
        let t0 = Instant::now();
        let c = clut();
        c[ROW_BASE[f] as usize..ROW_BASE[f] as usize + 8].copy_from_slice(&FOCUS_ROLE);
        c[ROW_BASE[1 - f] as usize..ROW_BASE[1 - f] as usize + 8].copy_from_slice(&REST);
        let t1 = Instant::now();
        crate::send_with(screen, fb, rows(), clut());
        screen.bus.flush().unwrap();
        write += (t1 - t0).as_micros() as u32;
        send += t1.elapsed().as_micros() as u32;
    }
    // the writes alone, 1000 moves: a move is below the timer's microsecond
    let t0 = Instant::now();
    for n in 0..1000usize {
        let f = n & 1;
        let c = core::hint::black_box(clut());
        c[ROW_BASE[f] as usize..ROW_BASE[f] as usize + 8].copy_from_slice(&FOCUS_ROLE);
        c[ROW_BASE[1 - f] as usize..ROW_BASE[1 - f] as usize + 8].copy_from_slice(&REST);
    }
    let thousand = t0.elapsed().as_micros() as u32;
    let _ = write;
    println!("menu clut: write {} ns, send {} us, a focus move {} us", thousand, send / N, send / N);
    println!("menu: the two rows 240 x 64 = 15360 px; their expansion alone {expand} us; SPI {} MHz RGB565", crate::SPI_MHZ);
}
