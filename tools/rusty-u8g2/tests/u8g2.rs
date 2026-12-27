// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! The port of u8g2 against the frames of plain u8g2 (ref/data/u8g2.*).

mod common;

use rusty_u8g2::case::{U8G2_FRAME, WIDTH, draw_u8g2, u8g2_cases};

/// a pixel of the layout vertical_top_lsb: a byte is 8 pixels of a column
fn pixel(f: &[u8], x: usize, y: usize) -> char {
    if f[(y / 8) * WIDTH + x] >> (y % 8) & 1 != 0 { '#' } else { '.' }
}

#[test]
fn u8g2_frames() {
    common::compare("u8g2", &u8g2_cases(), U8G2_FRAME, draw_u8g2, pixel);
}
