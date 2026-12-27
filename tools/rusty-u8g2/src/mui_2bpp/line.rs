// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! mui_2bpp/src/u8g2_line.c: as u8g2_DrawLine() of u8g2, anti-aliased
//! (Xiaolin Wu). The coordinates are taken as int16_t: a point below 0 is
//! below 0, not a large number as in u8g2.

use super::{U8g2, U8g2Uint, u8g2_draw_pixel_level};

/// u8g2_line.c, u8g2_DrawLine()
pub fn u8g2_draw_line<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x1: U8g2Uint,
    y1: U8g2Uint,
    x2: U8g2Uint,
    y2: U8g2Uint,
) {
    let mut x0 = x1 as i16;
    let mut y0 = y1 as i16;
    let mut xe = x2 as i16;
    let mut ye = y2 as i16;
    let mut dx: i16;
    let mut dy: i16;
    let mut xdir: i16;
    let mut t: i16;
    let mut acc: u16;
    let adj: u16;
    let mut prev: u16;
    let mut w: u8;

    if y0 > ye {
        // top to bottom
        t = y0;
        y0 = ye;
        ye = t;
        t = x0;
        x0 = xe;
        xe = t;
    }
    // C: (int16_t)(xe - x0), the difference in int, cut to int16_t
    dx = (xe as i32 - x0 as i32) as i16;
    dy = (ye as i32 - y0 as i32) as i16;
    xdir = 1;
    if dx < 0 {
        xdir = -1;
        dx = (-(dx as i32)) as i16;
    }

    u8g2_draw_pixel_level(u8g2, x0 as U8g2Uint, y0 as U8g2Uint, 3);

    // horizontal, vertical, diagonal: no anti-aliasing needed
    if dy == 0 || dx == 0 || dx == dy {
        while dx > 0 || dy > 0 {
            if dx > 0 {
                x0 = (x0 as i32 + xdir as i32) as i16;
                dx -= 1;
            }
            if dy > 0 {
                y0 += 1;
                dy -= 1;
            }
            u8g2_draw_pixel_level(u8g2, x0 as U8g2Uint, y0 as U8g2Uint, 3);
        }
        return;
    }

    acc = 0;
    if dy > dx {
        // y major: a step down each pixel row, x moves when acc rolls over
        adj = (((dx as u32) << 16) / dy as u32) as u16;
        loop {
            dy -= 1;
            if dy == 0 {
                break;
            }
            prev = acc;
            acc = acc.wrapping_add(adj);
            if acc <= prev {
                x0 = (x0 as i32 + xdir as i32) as i16;
            }
            y0 += 1;
            w = (acc >> 14) as u8;
            u8g2_draw_pixel_level(u8g2, x0 as U8g2Uint, y0 as U8g2Uint, 3 - w);
            u8g2_draw_pixel_level(u8g2, (x0 as i32 + xdir as i32) as U8g2Uint, y0 as U8g2Uint, w);
        }
    } else {
        // x major: a step along x each pixel, y moves when acc rolls over
        adj = (((dy as u32) << 16) / dx as u32) as u16;
        loop {
            dx -= 1;
            if dx == 0 {
                break;
            }
            prev = acc;
            acc = acc.wrapping_add(adj);
            if acc <= prev {
                y0 += 1;
            }
            x0 = (x0 as i32 + xdir as i32) as i16;
            w = (acc >> 14) as u8;
            u8g2_draw_pixel_level(u8g2, x0 as U8g2Uint, y0 as U8g2Uint, 3 - w);
            u8g2_draw_pixel_level(u8g2, x0 as U8g2Uint, (y0 as i32 + 1) as U8g2Uint, w);
        }
    }

    u8g2_draw_pixel_level(u8g2, xe as U8g2Uint, ye as U8g2Uint, 3);
}
