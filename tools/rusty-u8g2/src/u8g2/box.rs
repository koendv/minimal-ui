// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_box.c of u8g2, d6c8499c: box, frame, rounded box, rounded
//! frame. The sums are u8g2_uint_t, wrapping as in C: a box partly below
//! 0, and a radius larger than half of w or h, depend on the wrap.

use super::{
    U8G2_DRAW_LOWER_LEFT, U8G2_DRAW_LOWER_RIGHT, U8G2_DRAW_UPPER_LEFT, U8G2_DRAW_UPPER_RIGHT, U8g2, U8g2Uint, u8g2_draw_circle,
    u8g2_draw_disc, u8g2_draw_h_line, u8g2_draw_hv_line, u8g2_draw_v_line, u8g2_is_intersection,
};

/// u8g2_box.c, u8g2_DrawBox(): a filled box. Restriction: does not work
/// for w = 0 or h = 0.
pub fn u8g2_draw_box(u8g2: &mut U8g2, x: U8g2Uint, mut y: U8g2Uint, w: U8g2Uint, mut h: U8g2Uint) {
    // U8G2_WITH_INTERSECTION
    if u8g2_is_intersection(u8g2, x, y, x.wrapping_add(w), y.wrapping_add(h)) == 0 {
        return;
    }
    while h != 0 {
        u8g2_draw_hv_line(u8g2, x, y, w, 0);
        y = y.wrapping_add(1);
        h -= 1;
    }
}

/// u8g2_box.c, u8g2_DrawFrame(): a frame (empty box). Restriction: does
/// not work for w = 0 or h = 0.
pub fn u8g2_draw_frame(u8g2: &mut U8g2, mut x: U8g2Uint, mut y: U8g2Uint, w: U8g2Uint, mut h: U8g2Uint) {
    let xtmp = x;

    // U8G2_WITH_INTERSECTION
    if u8g2_is_intersection(u8g2, x, y, x.wrapping_add(w), y.wrapping_add(h)) == 0 {
        return;
    }

    u8g2_draw_hv_line(u8g2, x, y, w, 0);
    if h >= 2 {
        h -= 2;
        y = y.wrapping_add(1);
        if h > 0 {
            u8g2_draw_hv_line(u8g2, x, y, h, 1);
            x = x.wrapping_add(w);
            x = x.wrapping_sub(1);
            u8g2_draw_hv_line(u8g2, x, y, h, 1);
            y = y.wrapping_add(h);
        }
        u8g2_draw_hv_line(u8g2, xtmp, y, w, 0);
    }
}

/// u8g2_box.c, u8g2_DrawRBox(): a box with rounded corners of radius r.
/// With r larger than half of w or h, ww and hh wrap and pass the tests
/// `>= 3`: the boxes reach far outside the box.
pub fn u8g2_draw_rbox(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, w: U8g2Uint, h: U8g2Uint, r: U8g2Uint) {
    let mut xl: U8g2Uint;
    let mut yu: U8g2Uint;
    let mut yl: U8g2Uint;
    let mut xr: U8g2Uint;

    // U8G2_WITH_INTERSECTION
    if u8g2_is_intersection(u8g2, x, y, x.wrapping_add(w), y.wrapping_add(h)) == 0 {
        return;
    }

    xl = x;
    xl = xl.wrapping_add(r);
    yu = y;
    yu = yu.wrapping_add(r);

    xr = x;
    xr = xr.wrapping_add(w);
    xr = xr.wrapping_sub(r);
    xr = xr.wrapping_sub(1);

    yl = y;
    yl = yl.wrapping_add(h);
    yl = yl.wrapping_sub(r);
    yl = yl.wrapping_sub(1);

    u8g2_draw_disc(u8g2, xl, yu, r, U8G2_DRAW_UPPER_LEFT);
    u8g2_draw_disc(u8g2, xr, yu, r, U8G2_DRAW_UPPER_RIGHT);
    u8g2_draw_disc(u8g2, xl, yl, r, U8G2_DRAW_LOWER_LEFT);
    u8g2_draw_disc(u8g2, xr, yl, r, U8G2_DRAW_LOWER_RIGHT);

    {
        let mut ww: U8g2Uint;
        let mut hh: U8g2Uint;

        ww = w;
        ww = ww.wrapping_sub(r);
        ww = ww.wrapping_sub(r);
        xl = xl.wrapping_add(1);
        yu = yu.wrapping_add(1);

        if ww >= 3 {
            ww -= 2;
            // C: r+1 in int, passed as u8g2_uint_t
            u8g2_draw_box(u8g2, xl, y, ww, r.wrapping_add(1));
            u8g2_draw_box(u8g2, xl, yl, ww, r.wrapping_add(1));
        }

        hh = h;
        hh = hh.wrapping_sub(r);
        hh = hh.wrapping_sub(r);
        //h--;
        if hh >= 3 {
            hh -= 2;
            u8g2_draw_box(u8g2, x, yu, w, hh);
        }
    }
}

/// u8g2_box.c, u8g2_DrawRFrame(): a frame with rounded corners of radius
/// r. With r larger than half of w or h, as u8g2_draw_rbox().
pub fn u8g2_draw_rframe(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, mut w: U8g2Uint, mut h: U8g2Uint, r: U8g2Uint) {
    let mut xl: U8g2Uint;
    let mut yu: U8g2Uint;

    // U8G2_WITH_INTERSECTION
    if u8g2_is_intersection(u8g2, x, y, x.wrapping_add(w), y.wrapping_add(h)) == 0 {
        return;
    }

    xl = x;
    xl = xl.wrapping_add(r);
    yu = y;
    yu = yu.wrapping_add(r);

    {
        let mut yl: U8g2Uint;
        let mut xr: U8g2Uint;

        xr = x;
        xr = xr.wrapping_add(w);
        xr = xr.wrapping_sub(r);
        xr = xr.wrapping_sub(1);

        yl = y;
        yl = yl.wrapping_add(h);
        yl = yl.wrapping_sub(r);
        yl = yl.wrapping_sub(1);

        u8g2_draw_circle(u8g2, xl, yu, r, U8G2_DRAW_UPPER_LEFT);
        u8g2_draw_circle(u8g2, xr, yu, r, U8G2_DRAW_UPPER_RIGHT);
        u8g2_draw_circle(u8g2, xl, yl, r, U8G2_DRAW_LOWER_LEFT);
        u8g2_draw_circle(u8g2, xr, yl, r, U8G2_DRAW_LOWER_RIGHT);
    }

    {
        let mut ww: U8g2Uint;
        let mut hh: U8g2Uint;

        ww = w;
        ww = ww.wrapping_sub(r);
        ww = ww.wrapping_sub(r);
        hh = h;
        hh = hh.wrapping_sub(r);
        hh = hh.wrapping_sub(r);

        xl = xl.wrapping_add(1);
        yu = yu.wrapping_add(1);

        if ww >= 3 {
            ww -= 2;
            h = h.wrapping_sub(1);
            u8g2_draw_h_line(u8g2, xl, y, ww);
            u8g2_draw_h_line(u8g2, xl, y.wrapping_add(h), ww);
        }

        if hh >= 3 {
            hh -= 2;
            w = w.wrapping_sub(1);
            u8g2_draw_v_line(u8g2, x, yu, hh);
            u8g2_draw_v_line(u8g2, x.wrapping_add(w), yu, hh);
        }
    }
}
