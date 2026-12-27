// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! The port of mui_2bpp against the frames of mui_2bpp
//! (ref/data/mui_2bpp.*).

mod common;

use rusty_u8g2::case::{MUI_2BPP_FRAME, WIDTH, draw_mui_2bpp, mui_2bpp_cases};

/// a pixel of 2 bits, 4 to a byte, the leftmost in bits 7:6: the levels
/// 0 to 3 as . - + #
fn pixel(f: &[u8], x: usize, y: usize) -> char {
    let level = f[y * WIDTH / 4 + x / 4] >> (6 - 2 * (x % 4)) & 3;
    ['.', '-', '+', '#'][level as usize]
}

#[test]
fn mui_2bpp_frames() {
    common::compare("mui_2bpp", &mui_2bpp_cases(), MUI_2BPP_FRAME, draw_mui_2bpp, pixel);
}
