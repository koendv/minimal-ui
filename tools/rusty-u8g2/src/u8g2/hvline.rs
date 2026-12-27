// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_hvline.c of u8g2, d6c8499c: the clipping, the horizontal and
//! vertical lines, the pixel, the draw colour.

use super::{U8g2, U8g2Uint, u8g2_draw_l90_r0, u8g2_ll_hvline_vertical_top_lsb};

/// u8g2_hvline.c, u8g2_clip_intersection2(): clip range from pos a
/// (included) with line len (a+len excluded) against c (included) to d
/// (excluded).
///
/// Assumptions: len > 0; c <= d (this is not checked). Will return 0 if
/// there is no intersection and if a > b.
fn u8g2_clip_intersection2(ap: &mut U8g2Uint, len: &mut U8g2Uint, c: U8g2Uint, d: U8g2Uint) -> u8 {
    let mut a = *ap;
    let mut b: U8g2Uint;
    b = a;
    // C relies on the wrap: a line that ends past 0xffff, or starts below 0
    b = b.wrapping_add(*len);

    // Clip range from a (included) to b (excluded) against c (included) to
    // d (excluded). a <= b: a violation is checked and handled. c <= d:
    // not checked. Optimized clipping, c set to 0: removed again 27 Oct
    // 2018, replaced by u8g2_clip_intersection2.

    // Handle the a>b case correctly. If code and time is critical, this
    // could be removed completely (be aware about memory corruption for
    // wrong arguments) or return 0 for a>b (will lead to skipped lines for
    // wrong arguments). Removing the following if clause completely may
    // lead to memory corruption of a>b.
    if a > b {
        // replacing this if with a simple "return 0;" will not handle the case with negative a
        if a < d {
            b = d;
            b -= 1;
        } else {
            a = c;
        }
    }

    // from now on, the assumption a <= b is ok

    if a >= d {
        return 0;
    }
    if b <= c {
        return 0;
    }
    if a < c {
        a = c;
    }
    if b > d {
        b = d;
    }

    *ap = a;
    b -= a;
    *len = b;
    1
}

/// u8g2_hvline.c, u8g2_draw_hv_line_2dir(): x, y the upper left position
/// of the line within the pixel buffer; len the length of the line in
/// pixel, len must not be 0; dir 0: horizontal line (left to right), 1:
/// vertical line (top to bottom). Adjusts the y position to the local
/// buffer, then calls the low-level procedure. Clipping happens before the
/// display rotation.
pub fn u8g2_draw_hv_line_2dir(u8g2: &mut U8g2, x: U8g2Uint, mut y: U8g2Uint, len: U8g2Uint, dir: u8) {
    // transform to pixel buffer coordinates
    y -= u8g2.pixel_curr_row;

    // C: u8g2->ll_hvline(u8g2, x, y, len, dir)
    u8g2_ll_hvline_vertical_top_lsb(u8g2, x, y, len, dir);
}

/// u8g2_hvline.c, u8g2_DrawHVLine(): the toplevel function for the hv line
/// draw procedures. dir may have 4 directions: 0 (left to right), 1, 2, 3
/// (down up).
pub fn u8g2_draw_hv_line(u8g2: &mut U8g2, mut x: U8g2Uint, mut y: U8g2Uint, mut len: U8g2Uint, mut dir: u8) {
    // Make a call to the callback function (e.g. u8g2_draw_l90_r0). The
    // callback may rotate the hv line; after rotation this will call
    // u8g2_draw_hv_line_2dir().

    // U8G2_WITH_CLIP_WINDOW_SUPPORT
    if u8g2.is_page_clip_window_intersection != 0 && len != 0 {
        // convert to two directions
        if len > 1 {
            if dir == 2 {
                x = x.wrapping_sub(len);
                x = x.wrapping_add(1);
            } else if dir == 3 {
                y = y.wrapping_sub(len);
                y = y.wrapping_add(1);
            }
        }
        dir &= 1;

        // clip against the user window
        if dir == 0 {
            if y < u8g2.user_y0 {
                return;
            }
            if y >= u8g2.user_y1 {
                return;
            }
            if u8g2_clip_intersection2(&mut x, &mut len, u8g2.user_x0, u8g2.user_x1) == 0 {
                return;
            }
        } else {
            if x < u8g2.user_x0 {
                return;
            }
            if x >= u8g2.user_x1 {
                return;
            }
            if u8g2_clip_intersection2(&mut y, &mut len, u8g2.user_y0, u8g2.user_y1) == 0 {
                return;
            }
        }

        // C: u8g2->cb->draw_l90(u8g2, x, y, len, dir)
        u8g2_draw_l90_r0(u8g2, x, y, len, dir);
    }
}

/// u8g2_hvline.c, u8g2_DrawHLine(). The intersection test of the C is
/// commented out there.
pub fn u8g2_draw_h_line(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, len: U8g2Uint) {
    u8g2_draw_hv_line(u8g2, x, y, len, 0);
}

/// u8g2_hvline.c, u8g2_DrawVLine(). The intersection test of the C is
/// commented out there.
pub fn u8g2_draw_v_line(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, len: U8g2Uint) {
    u8g2_draw_hv_line(u8g2, x, y, len, 1);
}

/// u8g2_hvline.c, u8g2_DrawPixel()
pub fn u8g2_draw_pixel(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint) {
    // U8G2_WITH_INTERSECTION
    if y < u8g2.user_y0 {
        return;
    }
    if y >= u8g2.user_y1 {
        return;
    }
    if x < u8g2.user_x0 {
        return;
    }
    if x >= u8g2.user_x1 {
        return;
    }
    u8g2_draw_hv_line(u8g2, x, y, 1, 0);
}

/// u8g2_hvline.c, u8g2_SetDrawColor(): the draw color for all drawing
/// functions, 0 or 1; with 1 the drawing functions set the display memory
/// to 1. 7 Jan 2017: allow color value 2 for XOR operation.
pub fn u8g2_set_draw_color(u8g2: &mut U8g2, color: u8) {
    u8g2.draw_color = color; // just assign the argument
    if color >= 3 {
        u8g2.draw_color = 1; // make color as one if arg is invalid
    }
}
