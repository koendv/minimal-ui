// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_line.c of u8g2, d6c8499c: the line, Bresenham.

use super::{U8g2, U8g2Int, U8g2Uint, u8g2_draw_pixel};

/// u8g2_line.c, u8g2_DrawLine(). The coordinates are unsigned: a point
/// below 0 is a large number, and the line runs the long way round.
pub fn u8g2_draw_line(u8g2: &mut U8g2, mut x1: U8g2Uint, mut y1: U8g2Uint, mut x2: U8g2Uint, mut y2: U8g2Uint) {
    let mut tmp: U8g2Uint;
    let mut x: U8g2Uint;
    let mut y: U8g2Uint;
    let mut dx: U8g2Uint;
    let mut dy: U8g2Uint;
    let mut err: U8g2Int;
    let ystep: U8g2Int;

    let mut swapxy: u8 = 0;

    // no intersection check at the moment, should be added...

    if x1 > x2 {
        dx = x1 - x2;
    } else {
        dx = x2 - x1;
    }
    if y1 > y2 {
        dy = y1 - y2;
    } else {
        dy = y2 - y1;
    }

    if dy > dx {
        swapxy = 1;
        tmp = dx;
        dx = dy;
        dy = tmp;
        tmp = x1;
        x1 = y1;
        y1 = tmp;
        tmp = x2;
        x2 = y2;
        y2 = tmp;
    }
    if x1 > x2 {
        tmp = x1;
        x1 = x2;
        x2 = tmp;
        tmp = y1;
        y1 = y2;
        y2 = tmp;
    }
    // C: dx >> 1 in int, at most 32767: fits u8g2_int_t
    err = (dx >> 1) as U8g2Int;
    if y2 > y1 {
        ystep = 1;
    } else {
        ystep = -1;
    }
    y = y1;

    // U8G2_16BIT
    if x2 == 0xffff {
        x2 -= 1;
    }

    x = x1;
    while x <= x2 {
        if swapxy == 0 {
            u8g2_draw_pixel(u8g2, x, y);
        } else {
            u8g2_draw_pixel(u8g2, y, x);
        }
        // C: err -= (u8g2_uint_t)dy, in int, cut to u8g2_int_t (int16_t):
        // with dx above 32767 the value wraps, as gcc converts
        err = (err as i32 - dy as i32) as U8g2Int;
        if err < 0 {
            // C: y += (u8g2_uint_t)ystep, (u8g2_uint_t)-1 is 0xffff: the sum
            // in int, cut to 16 bits, is y - 1
            y = (y as i32 + (ystep as U8g2Uint) as i32) as U8g2Uint;
            err = (err as i32 + dx as i32) as U8g2Int;
        }
        x += 1;
    }
}
