// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! mui_2bpp/src/u8g2_circle.c: as u8g2_DrawCircle() and u8g2_DrawDisc() of
//! u8g2, anti-aliased by coverage, with the quadrant masks. The centre is
//! taken as int16_t. The terms are int32_t: they overflow, undefined in C,
//! from a radius of about 7700.

use super::{
    U8G2_DRAW_LOWER_LEFT, U8G2_DRAW_LOWER_RIGHT, U8G2_DRAW_UPPER_LEFT, U8G2_DRAW_UPPER_RIGHT, U8g2, U8g2Uint, u8g2_draw_box,
    u8g2_draw_pixel_level,
};

/// u8g2_circle.c, u8g2_circle_level(): the level of a pixel of the circle:
/// s = 36 (dx^2 + dy^2), r6 = 6 rad
fn u8g2_circle_level(s: i32, r6: i32) -> u8 {
    let mut k: i32;
    let mut lo: i32;
    let mut hi: i32;

    k = 1;
    while k <= 5 {
        lo = r6 - k;
        hi = r6 + k;
        if (lo < 0 || lo * lo < s) && s < hi * hi {
            return (3 - k / 2) as u8; // k 1, 3, 5: level 3, 2, 1
        }
        k += 2;
    }
    0
}

/// u8g2_circle.c, u8g2_disc_level(): the level of a pixel of the disc:
/// s = 9 (dx^2 + dy^2), r3 = 3 rad
fn u8g2_disc_level(s: i32, r3: i32) -> u8 {
    if r3 > 1 && s < (r3 - 1) * (r3 - 1) {
        return 3;
    }
    if s < r3 * r3 {
        return 2;
    }
    if s < (r3 + 1) * (r3 + 1) {
        return 1;
    }
    0
}

/// u8g2_circle.c, u8g2_circle_pixel(): a pixel at (dx, dy) from the
/// center, in the quarters of option. C: the sums in int, passed as
/// u8g2_uint_t.
fn u8g2_circle_pixel<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x0: i16,
    y0: i16,
    dx: i16,
    dy: i16,
    level: u8,
    option: u8,
) {
    let (x0, y0, dx, dy) = (x0 as i32, y0 as i32, dx as i32, dy as i32);
    if option & U8G2_DRAW_UPPER_RIGHT != 0 {
        u8g2_draw_pixel_level(u8g2, (x0 + dx) as U8g2Uint, (y0 - dy) as U8g2Uint, level);
    }
    if option & U8G2_DRAW_UPPER_LEFT != 0 {
        u8g2_draw_pixel_level(u8g2, (x0 - dx) as U8g2Uint, (y0 - dy) as U8g2Uint, level);
    }
    if option & U8G2_DRAW_LOWER_RIGHT != 0 {
        u8g2_draw_pixel_level(u8g2, (x0 + dx) as U8g2Uint, (y0 + dy) as U8g2Uint, level);
    }
    if option & U8G2_DRAW_LOWER_LEFT != 0 {
        u8g2_draw_pixel_level(u8g2, (x0 - dx) as U8g2Uint, (y0 + dy) as U8g2Uint, level);
    }
}

/// u8g2_circle.c, u8g2_DrawCircle()
pub fn u8g2_draw_circle<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x0: U8g2Uint,
    y0: U8g2Uint,
    rad: U8g2Uint,
    option: u8,
) {
    let xc = x0 as i16;
    let yc = y0 as i16;
    let r6: i32 = 6 * rad as i32;
    let lo: i32 = r6 - 5;
    let hi: i32 = (r6 + 5) * (r6 + 5);
    let mut a: i32 = rad as i32 + 1;
    let mut b: i32 = rad as i32 + 1;
    let mut dy: i32;
    let mut dx: i32;
    let mut s: i32;
    let mut level: u8;

    dy = 0;
    loop {
        // b: the last dx inside the outer edge, 36 (dx^2 + dy^2) < (6 rad + 5)^2
        while b >= 0 && 36 * (b * b + dy * dy) >= hi {
            b -= 1;
        }
        if b < 0 {
            break;
        }
        // a: the first dx outside the inner edge, 36 (dx^2 + dy^2) > (6 rad - 5)^2
        while a > 0 && (lo < 0 || 36 * ((a - 1) * (a - 1) + dy * dy) > lo * lo) {
            a -= 1;
        }
        dx = a;
        while dx <= b {
            s = 36 * (dx * dx + dy * dy);
            level = u8g2_circle_level(s, r6);
            if level != 0 {
                u8g2_circle_pixel(u8g2, xc, yc, dx as i16, dy as i16, level, option);
            }
            dx += 1;
        }
        dy += 1;
    }
}

/// u8g2_circle.c, u8g2_DrawDisc(): the inside at level 3 in boxes of one
/// row, the edge by coverage
pub fn u8g2_draw_disc<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x0: U8g2Uint,
    y0: U8g2Uint,
    rad: U8g2Uint,
    option: u8,
) {
    let xc = x0 as i16;
    let yc = y0 as i16;
    let r3: i32 = 3 * rad as i32;
    let r#in: i32 = (r3 - 1) * (r3 - 1);
    let out: i32 = (r3 + 1) * (r3 + 1);
    let mut xin: i32 = rad as i32;
    let mut xout: i32 = rad as i32 + 1;
    let mut dy: i32;
    let mut dx: i32;
    let mut level: u8;
    let mut w: U8g2Uint;

    if r3 <= 1 {
        xin = -1;
    }
    let (xc32, yc32) = (xc as i32, yc as i32);
    dy = 0;
    loop {
        // xout: the last dx with some coverage, 9 (dx^2 + dy^2) < (3 rad + 1)^2
        while xout >= 0 && 9 * (xout * xout + dy * dy) >= out {
            xout -= 1;
        }
        if xout < 0 {
            break;
        }
        // xin: the last dx at level 3, 9 (dx^2 + dy^2) < (3 rad - 1)^2
        while xin >= 0 && 9 * (xin * xin + dy * dy) >= r#in {
            xin -= 1;
        }
        if xin >= 0 {
            w = (xin + 1) as U8g2Uint;
            // C: the sums in int, passed as u8g2_uint_t
            if option & U8G2_DRAW_UPPER_RIGHT != 0 {
                u8g2_draw_box(u8g2, xc as U8g2Uint, (yc32 - dy) as U8g2Uint, w, 1);
            }
            if option & U8G2_DRAW_UPPER_LEFT != 0 {
                u8g2_draw_box(u8g2, (xc32 - xin) as U8g2Uint, (yc32 - dy) as U8g2Uint, w, 1);
            }
            if option & U8G2_DRAW_LOWER_RIGHT != 0 {
                u8g2_draw_box(u8g2, xc as U8g2Uint, (yc32 + dy) as U8g2Uint, w, 1);
            }
            if option & U8G2_DRAW_LOWER_LEFT != 0 {
                u8g2_draw_box(u8g2, (xc32 - xin) as U8g2Uint, (yc32 + dy) as U8g2Uint, w, 1);
            }
        }
        dx = xin + 1;
        while dx <= xout {
            level = u8g2_disc_level(9 * (dx * dx + dy * dy), r3);
            if level != 0 {
                u8g2_circle_pixel(u8g2, xc, yc, dx as i16, dy as i16, level, option);
            }
            dx += 1;
        }
        dy += 1;
    }
}
