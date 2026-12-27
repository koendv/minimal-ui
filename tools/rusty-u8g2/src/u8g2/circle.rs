// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_circle.c of u8g2, d6c8499c: circle, disc, ellipse, filled
//! ellipse, with the quadrant masks U8G2_DRAW_*.
//!
//! The coordinates of the pixels and lines, such as x0 + x and y0 - y, are
//! computed in int and passed as u8g2_uint_t: cut to 16 bits, wrapping.

use super::{
    U8G2_DRAW_LOWER_LEFT, U8G2_DRAW_LOWER_RIGHT, U8G2_DRAW_UPPER_LEFT, U8G2_DRAW_UPPER_RIGHT, U8g2, U8g2Int, U8g2Long, U8g2Uint,
    u8g2_draw_pixel, u8g2_draw_v_line, u8g2_is_intersection,
};

/*==============================================*/
/* Circle */

/// u8g2_circle.c, u8g2_draw_circle_section()
fn u8g2_draw_circle_section(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, x0: U8g2Uint, y0: U8g2Uint, option: u8) {
    // upper right
    if option & U8G2_DRAW_UPPER_RIGHT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_add(x), y0.wrapping_sub(y));
        u8g2_draw_pixel(u8g2, x0.wrapping_add(y), y0.wrapping_sub(x));
    }

    // upper left
    if option & U8G2_DRAW_UPPER_LEFT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(x), y0.wrapping_sub(y));
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(y), y0.wrapping_sub(x));
    }

    // lower right
    if option & U8G2_DRAW_LOWER_RIGHT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_add(x), y0.wrapping_add(y));
        u8g2_draw_pixel(u8g2, x0.wrapping_add(y), y0.wrapping_add(x));
    }

    // lower left
    if option & U8G2_DRAW_LOWER_LEFT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(x), y0.wrapping_add(y));
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(y), y0.wrapping_add(x));
    }
}

/// u8g2_circle.c, static u8g2_draw_circle(). f, ddF_x and ddF_y are
/// u8g2_int_t (int16_t), the arithmetic in int: the same for the radii
/// that fit.
fn draw_circle(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, option: u8) {
    let mut f: U8g2Int;
    let mut ddf_x: U8g2Int;
    let mut ddf_y: U8g2Int;
    let mut x: U8g2Uint;
    let mut y: U8g2Uint;

    f = 1;
    // C: f -= rad, in int, cut to int16_t
    f = (f as i32 - rad as i32) as U8g2Int;
    ddf_x = 1;
    ddf_y = 0;
    ddf_y = (ddf_y as i32 - rad as i32) as U8g2Int;
    ddf_y *= 2;
    x = 0;
    y = rad;

    u8g2_draw_circle_section(u8g2, x, y, x0, y0, option);

    while x < y {
        if f >= 0 {
            y -= 1;
            ddf_y += 2;
            f += ddf_y;
        }
        x += 1;
        ddf_x += 2;
        f += ddf_x;

        u8g2_draw_circle_section(u8g2, x, y, x0, y0, option);
    }
}

/// u8g2_circle.c, u8g2_DrawCircle()
pub fn u8g2_draw_circle(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, option: u8) {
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

    // draw circle
    draw_circle(u8g2, x0, y0, rad, option);
}

/*==============================================*/
/* Disk */

/// u8g2_circle.c, u8g2_draw_disc_section(): the sections overlap, on the
/// axes and on the diagonal; with draw colour 2 (XOR) those pixels are
/// drawn twice.
fn u8g2_draw_disc_section(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, x0: U8g2Uint, y0: U8g2Uint, option: u8) {
    // upper right
    if option & U8G2_DRAW_UPPER_RIGHT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_add(x), y0.wrapping_sub(y), y + 1);
        u8g2_draw_v_line(u8g2, x0.wrapping_add(y), y0.wrapping_sub(x), x + 1);
    }

    // upper left
    if option & U8G2_DRAW_UPPER_LEFT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(x), y0.wrapping_sub(y), y + 1);
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(y), y0.wrapping_sub(x), x + 1);
    }

    // lower right
    if option & U8G2_DRAW_LOWER_RIGHT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_add(x), y0, y + 1);
        u8g2_draw_v_line(u8g2, x0.wrapping_add(y), y0, x + 1);
    }

    // lower left
    if option & U8G2_DRAW_LOWER_LEFT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(x), y0, y + 1);
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(y), y0, x + 1);
    }
}

/// u8g2_circle.c, static u8g2_draw_disc(): as draw_circle()
fn draw_disc(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, option: u8) {
    let mut f: U8g2Int;
    let mut ddf_x: U8g2Int;
    let mut ddf_y: U8g2Int;
    let mut x: U8g2Uint;
    let mut y: U8g2Uint;

    f = 1;
    f = (f as i32 - rad as i32) as U8g2Int;
    ddf_x = 1;
    ddf_y = 0;
    ddf_y = (ddf_y as i32 - rad as i32) as U8g2Int;
    ddf_y *= 2;
    x = 0;
    y = rad;

    u8g2_draw_disc_section(u8g2, x, y, x0, y0, option);

    while x < y {
        if f >= 0 {
            y -= 1;
            ddf_y += 2;
            f += ddf_y;
        }
        x += 1;
        ddf_x += 2;
        f += ddf_x;

        u8g2_draw_disc_section(u8g2, x, y, x0, y0, option);
    }
}

/// u8g2_circle.c, u8g2_DrawDisc()
pub fn u8g2_draw_disc(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rad: U8g2Uint, option: u8) {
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

    // draw disc
    draw_disc(u8g2, x0, y0, rad, option);
}

/*==============================================*/
/* Ellipse */

// Source: Foley, Computer Graphics, p 90

/// u8g2_circle.c, u8g2_draw_ellipse_section()
fn u8g2_draw_ellipse_section(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, x0: U8g2Uint, y0: U8g2Uint, option: u8) {
    // upper right
    if option & U8G2_DRAW_UPPER_RIGHT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_add(x), y0.wrapping_sub(y));
    }

    // upper left
    if option & U8G2_DRAW_UPPER_LEFT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(x), y0.wrapping_sub(y));
    }

    // lower right
    if option & U8G2_DRAW_LOWER_RIGHT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_add(x), y0.wrapping_add(y));
    }

    // lower left
    if option & U8G2_DRAW_LOWER_LEFT != 0 {
        u8g2_draw_pixel(u8g2, x0.wrapping_sub(x), y0.wrapping_add(y));
    }
}

/// u8g2_circle.c, static u8g2_draw_ellipse(). The terms are u8g2_long_t
/// (int32_t). With rx 0 or ry 0, x or y goes below 0 on the last step of
/// a loop and wraps, as u8g2_uint_t in C; with rx = ry = 0 the first loop
/// never ends.
fn draw_ellipse(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rx: U8g2Uint, ry: U8g2Uint, option: u8) {
    let mut x: U8g2Uint;
    let mut y: U8g2Uint;
    let mut xchg: U8g2Long;
    let mut ychg: U8g2Long;
    let mut err: U8g2Long;
    let mut rxrx2: U8g2Long;
    let mut ryry2: U8g2Long;
    let mut stopx: U8g2Long;
    let mut stopy: U8g2Long;

    rxrx2 = rx as U8g2Long;
    rxrx2 *= rx as U8g2Long;
    rxrx2 *= 2;

    ryry2 = ry as U8g2Long;
    ryry2 *= ry as U8g2Long;
    ryry2 *= 2;

    x = rx;
    y = 0;

    xchg = 1;
    xchg -= rx as U8g2Long;
    xchg -= rx as U8g2Long;
    xchg *= ry as U8g2Long;
    xchg *= ry as U8g2Long;

    ychg = rx as U8g2Long;
    ychg *= rx as U8g2Long;

    err = 0;

    stopx = ryry2;
    stopx *= rx as U8g2Long;
    stopy = 0;

    while stopx >= stopy {
        u8g2_draw_ellipse_section(u8g2, x, y, x0, y0, option);
        y += 1;
        stopy += rxrx2;
        err += ychg;
        ychg += rxrx2;
        if 2 * err + xchg > 0 {
            x = x.wrapping_sub(1);
            stopx -= ryry2;
            err += xchg;
            xchg += ryry2;
        }
    }

    x = 0;
    y = ry;

    xchg = ry as U8g2Long;
    xchg *= ry as U8g2Long;

    ychg = 1;
    ychg -= ry as U8g2Long;
    ychg -= ry as U8g2Long;
    ychg *= rx as U8g2Long;
    ychg *= rx as U8g2Long;

    err = 0;

    stopx = 0;

    stopy = rxrx2;
    stopy *= ry as U8g2Long;

    while stopx <= stopy {
        u8g2_draw_ellipse_section(u8g2, x, y, x0, y0, option);
        x += 1;
        stopx += ryry2;
        err += xchg;
        xchg += ryry2;
        if 2 * err + ychg > 0 {
            y = y.wrapping_sub(1);
            stopy -= rxrx2;
            err += ychg;
            ychg += rxrx2;
        }
    }
}

/// u8g2_circle.c, u8g2_DrawEllipse()
pub fn u8g2_draw_ellipse(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rx: U8g2Uint, ry: U8g2Uint, option: u8) {
    // check for bounding box (U8G2_WITH_INTERSECTION)
    if u8g2_is_intersection(
        u8g2,
        x0.wrapping_sub(rx),
        y0.wrapping_sub(ry),
        x0.wrapping_add(rx).wrapping_add(1),
        y0.wrapping_add(ry).wrapping_add(1),
    ) == 0
    {
        return;
    }

    draw_ellipse(u8g2, x0, y0, rx, ry, option);
}

/*==============================================*/
/* Filled Ellipse */

/// u8g2_circle.c, u8g2_draw_filled_ellipse_section()
fn u8g2_draw_filled_ellipse_section(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, x0: U8g2Uint, y0: U8g2Uint, option: u8) {
    // upper right
    if option & U8G2_DRAW_UPPER_RIGHT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_add(x), y0.wrapping_sub(y), y.wrapping_add(1));
    }

    // upper left
    if option & U8G2_DRAW_UPPER_LEFT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(x), y0.wrapping_sub(y), y.wrapping_add(1));
    }

    // lower right
    if option & U8G2_DRAW_LOWER_RIGHT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_add(x), y0, y.wrapping_add(1));
    }

    // lower left
    if option & U8G2_DRAW_LOWER_LEFT != 0 {
        u8g2_draw_v_line(u8g2, x0.wrapping_sub(x), y0, y.wrapping_add(1));
    }
}

/// u8g2_circle.c, static u8g2_draw_filled_ellipse(): as draw_ellipse()
fn draw_filled_ellipse(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rx: U8g2Uint, ry: U8g2Uint, option: u8) {
    let mut x: U8g2Uint;
    let mut y: U8g2Uint;
    let mut xchg: U8g2Long;
    let mut ychg: U8g2Long;
    let mut err: U8g2Long;
    let mut rxrx2: U8g2Long;
    let mut ryry2: U8g2Long;
    let mut stopx: U8g2Long;
    let mut stopy: U8g2Long;

    rxrx2 = rx as U8g2Long;
    rxrx2 *= rx as U8g2Long;
    rxrx2 *= 2;

    ryry2 = ry as U8g2Long;
    ryry2 *= ry as U8g2Long;
    ryry2 *= 2;

    x = rx;
    y = 0;

    xchg = 1;
    xchg -= rx as U8g2Long;
    xchg -= rx as U8g2Long;
    xchg *= ry as U8g2Long;
    xchg *= ry as U8g2Long;

    ychg = rx as U8g2Long;
    ychg *= rx as U8g2Long;

    err = 0;

    stopx = ryry2;
    stopx *= rx as U8g2Long;
    stopy = 0;

    while stopx >= stopy {
        u8g2_draw_filled_ellipse_section(u8g2, x, y, x0, y0, option);
        y += 1;
        stopy += rxrx2;
        err += ychg;
        ychg += rxrx2;
        if 2 * err + xchg > 0 {
            x = x.wrapping_sub(1);
            stopx -= ryry2;
            err += xchg;
            xchg += ryry2;
        }
    }

    x = 0;
    y = ry;

    xchg = ry as U8g2Long;
    xchg *= ry as U8g2Long;

    ychg = 1;
    ychg -= ry as U8g2Long;
    ychg -= ry as U8g2Long;
    ychg *= rx as U8g2Long;
    ychg *= rx as U8g2Long;

    err = 0;

    stopx = 0;

    stopy = rxrx2;
    stopy *= ry as U8g2Long;

    while stopx <= stopy {
        u8g2_draw_filled_ellipse_section(u8g2, x, y, x0, y0, option);
        x += 1;
        stopx += ryry2;
        err += xchg;
        xchg += ryry2;
        if 2 * err + ychg > 0 {
            y = y.wrapping_sub(1);
            stopy -= rxrx2;
            err += ychg;
            ychg += rxrx2;
        }
    }
}

/// u8g2_circle.c, u8g2_DrawFilledEllipse()
pub fn u8g2_draw_filled_ellipse(u8g2: &mut U8g2, x0: U8g2Uint, y0: U8g2Uint, rx: U8g2Uint, ry: U8g2Uint, option: u8) {
    // check for bounding box (U8G2_WITH_INTERSECTION)
    if u8g2_is_intersection(
        u8g2,
        x0.wrapping_sub(rx),
        y0.wrapping_sub(ry),
        x0.wrapping_add(rx).wrapping_add(1),
        y0.wrapping_add(ry).wrapping_add(1),
    ) == 0
    {
        return;
    }

    draw_filled_ellipse(u8g2, x0, y0, rx, ry, option);
}
