// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2023, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_arc.c of u8g2, d6c8499c, contributed (u8g2 issue 2243): the
//! arc, start and end in 256 steps of a full turn.

use super::{U8g2, U8g2Int, U8g2Uint, u8g2_draw_pixel, u8g2_is_intersection};

/// A coordinate of the C, an int sum such as x0 + y (u8g2_uint_t +
/// u8g2_int_t), passed as u8g2_uint_t: cut to 16 bits.
fn uint(v: i32) -> U8g2Uint {
    v as U8g2Uint
}

/// u8g2_arc.c, static u8g2_draw_arc(). With rad 0, x * 255 / y divides by
/// 0: SIGFPE in C, a panic here.
fn draw_arc(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, start: u8, end: u8) {
    // Manage angle inputs
    let full: u8 = (start == end) as u8;
    let inverted: u8 = (start > end) as u8;
    let a_start: u8 = if inverted != 0 { end } else { start };
    let a_end: u8 = if inverted != 0 { start } else { end };

    // Initialize variables
    let mut ratio: u32;
    let mut x: U8g2Int = 0;
    let mut y: U8g2Int = rad as U8g2Int;
    // C: rad - 1 in int, cut to int16_t
    let mut d: U8g2Int = (rad as i32 - 1) as U8g2Int;

    let (x0, y0) = (x0 as i32, y0 as i32);
    let (a_start, a_end) = (a_start as u32, a_end as u32);
    // the conditions of the C: (int) ^ inverted, nonzero is true
    let on = |c: bool| full != 0 || (c as u8 ^ inverted) != 0;

    // Trace arc radius with the Andres circle algorithm (process each pixel of a 1/8th circle of radius rad)
    while y >= x {
        // Get the percentage of 1/8th circle drawn with a fast approximation of arctan(x/y)
        // x/y [0..255]: C: in int, converted to uint32_t
        ratio = (x as i32 * 255 / y as i32) as u32;
        // arctan(x/y) [0..32]: C: in uint32_t; ratio - 255 wraps for
        // ratio < 255, the product is right modulo 2^32
        ratio = ratio.wrapping_mul(770195u32.wrapping_sub(ratio.wrapping_sub(255).wrapping_mul(ratio + 941))) / 6137491;

        // Fill the pixels of the 8 sections of the circle, but only on the arc defined by the angles (start and end)
        if on(ratio >= a_start && ratio < a_end) {
            u8g2_draw_pixel(u8g2, uint(x0 + y as i32), uint(y0 - x as i32));
        }
        if on((ratio + a_end) > 63 && (ratio + a_start) <= 63) {
            u8g2_draw_pixel(u8g2, uint(x0 + x as i32), uint(y0 - y as i32));
        }
        if on((ratio + 64) >= a_start && (ratio + 64) < a_end) {
            u8g2_draw_pixel(u8g2, uint(x0 - x as i32), uint(y0 - y as i32));
        }
        if on((ratio + a_end) > 127 && (ratio + a_start) <= 127) {
            u8g2_draw_pixel(u8g2, uint(x0 - y as i32), uint(y0 - x as i32));
        }
        if on((ratio + 128) >= a_start && (ratio + 128) < a_end) {
            u8g2_draw_pixel(u8g2, uint(x0 - y as i32), uint(y0 + x as i32));
        }
        if on((ratio + a_end) > 191 && (ratio + a_start) <= 191) {
            u8g2_draw_pixel(u8g2, uint(x0 - x as i32), uint(y0 + y as i32));
        }
        if on((ratio + 192) >= a_start && (ratio + 192) < a_end) {
            u8g2_draw_pixel(u8g2, uint(x0 + x as i32), uint(y0 + y as i32));
        }
        if on((ratio + a_end) > 255 && (ratio + a_start) <= 255) {
            u8g2_draw_pixel(u8g2, uint(x0 + y as i32), uint(y0 + x as i32));
        }

        // Run Andres circle algorithm to get to the next pixel
        if d >= 2 * x {
            d = d - 2 * x - 1;
            x += 1;
        } else if d < 2 * (rad as U8g2Int - y) {
            d = d + 2 * y - 1;
            y -= 1;
        } else {
            d = d + 2 * (y - x - 1);
            y -= 1;
            x += 1;
        }
    }
}

/// u8g2_arc.c, u8g2_DrawArc(): start and end in 0 .. 255 for a full turn,
/// counterclockwise from the right; start == end draws the full circle;
/// start > end the arc from start over 0 to end.
pub fn u8g2_draw_arc(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, start: u8, end: u8) {
    // check for bounding box (U8G2_WITH_INTERSECTION)
    if u8g2_is_intersection(
        u8g2,
        x0.wrapping_sub(rad),
        y0.wrapping_sub(rad),
        x0.wrapping_add(rad).wrapping_add(1),
        y0.wrapping_add(rad).wrapping_add(1),
    ) == 0
    {
        return;
    }

    // draw arc
    draw_arc(u8g2, x0, y0, rad, start, end);
}
