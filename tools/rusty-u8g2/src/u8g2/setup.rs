// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_setup.c of u8g2, d6c8499c: the setup of the buffer, the clip
//! window, the dimensions and the page window of U8G2_R0.

use super::{DisplayInfo, U8g2, U8g2Uint, u8g2_draw_hv_line_2dir, u8g2_is_intersection};

/// u8g2_setup.c, u8g2_SetMaxClipWindow()
pub fn u8g2_set_max_clip_window(u8g2: &mut U8g2) {
    u8g2.clip_x0 = 0;
    u8g2.clip_y0 = 0;
    u8g2.clip_x1 = !0;
    u8g2.clip_y1 = !0;
    // C: u8g2->cb->update_page_win(u8g2)
    u8g2_update_page_win_r0(u8g2);
}

/// u8g2_setup.c, u8g2_SetClipWindow(): the window replaces the one before,
/// it is not intersected with it.
pub fn u8g2_set_clip_window(u8g2: &mut U8g2, clip_x0: U8g2Uint, clip_y0: U8g2Uint, clip_x1: U8g2Uint, clip_y1: U8g2Uint) {
    u8g2.clip_x0 = clip_x0;
    u8g2.clip_y0 = clip_y0;
    u8g2.clip_x1 = clip_x1;
    u8g2.clip_y1 = clip_y1;
    // C: u8g2->cb->update_page_win(u8g2)
    u8g2_update_page_win_r0(u8g2);
}

/// u8g2_setup.c, u8g2_SetupBuffer(): the central init procedure for the u8g2
/// object, called after setting up the display (the u8x8 structure).
///
/// The C takes the u8g2 structure with its u8x8 already set up, the
/// low-level hvline procedure and the rotation; here the display is
/// `display_info` and `frame`, the procedures are fixed:
/// u8g2_ll_hvline_vertical_top_lsb() and U8G2_R0. The font fields are not
/// ported.
pub fn u8g2_setup_buffer<'a>(display_info: DisplayInfo, frame: &'a mut [u8], buf: &'a mut [u8], tile_buf_height: u8) -> U8g2<'a> {
    let mut u8g2 = U8g2 {
        display_info,
        frame,
        tile_buf: buf,
        tile_buf_height,
        tile_curr_row: 0,
        pixel_buf_width: 0,
        pixel_buf_height: 0,
        pixel_curr_row: 0,
        buf_y0: 0,
        buf_y1: 0,
        width: 0,
        height: 0,
        user_x0: 0,
        user_x1: 0,
        user_y0: 0,
        user_y1: 0,
        clip_x0: 0,
        clip_x1: 0,
        clip_y0: 0,
        clip_y1: 0,
        is_page_clip_window_intersection: 0,
        draw_color: 1,
        is_auto_page_clear: 1,
    };
    // C: u8g2->cb->update_dimension(u8g2)
    u8g2_update_dimension_r0(&mut u8g2);
    // assign a clip window and call the update() procedure
    u8g2_set_max_clip_window(&mut u8g2);
    u8g2
}

/// u8g2_setup.c, u8g2_update_dimension_common(): calculates pixel_buf_height,
/// pixel_buf_width, pixel_curr_row, buf_y0, buf_y1, width and height.
fn u8g2_update_dimension_common(u8g2: &mut U8g2) {
    let display_info = u8g2.display_info;
    let mut t: U8g2Uint;

    t = u8g2.tile_buf_height as U8g2Uint;
    t *= 8;
    u8g2.pixel_buf_height = t;

    t = display_info.tile_width as U8g2Uint;
    t *= 8;
    u8g2.pixel_buf_width = t;

    t = u8g2.tile_curr_row as U8g2Uint;
    t *= 8;
    u8g2.pixel_curr_row = t;

    t = u8g2.tile_buf_height as U8g2Uint;
    // handle the case, where the buffer is larger than the (remaining) part of the display
    // C: the sum and the difference in int, the difference cut to u8g2_uint_t
    if t as i32 + u8g2.tile_curr_row as i32 > display_info.tile_height as i32 {
        t = (display_info.tile_height as i32 - u8g2.tile_curr_row as i32) as U8g2Uint;
    }
    t *= 8;

    u8g2.buf_y0 = u8g2.pixel_curr_row;
    u8g2.buf_y1 = u8g2.buf_y0;
    u8g2.buf_y1 += t;

    // U8G2_16BIT
    u8g2.width = display_info.pixel_width;
    u8g2.height = display_info.pixel_height;
}

/// u8g2_setup.c, u8g2_apply_clip_window(): the clip window intersected with
/// the page window (user_??).
fn u8g2_apply_clip_window(u8g2: &mut U8g2) {
    // check against the current user_??? window
    if u8g2_is_intersection(u8g2, u8g2.clip_x0, u8g2.clip_y0, u8g2.clip_x1, u8g2.clip_y1) == 0 {
        u8g2.is_page_clip_window_intersection = 0;
    } else {
        u8g2.is_page_clip_window_intersection = 1;

        if u8g2.user_x0 < u8g2.clip_x0 {
            u8g2.user_x0 = u8g2.clip_x0;
        }
        if u8g2.user_x1 > u8g2.clip_x1 {
            u8g2.user_x1 = u8g2.clip_x1;
        }
        if u8g2.user_y0 < u8g2.clip_y0 {
            u8g2.user_y0 = u8g2.clip_y0;
        }
        if u8g2.user_y1 > u8g2.clip_y1 {
            u8g2.user_y1 = u8g2.clip_y1;
        }
    }
}

/// u8g2_setup.c, u8g2_update_dimension_r0()
pub fn u8g2_update_dimension_r0(u8g2: &mut U8g2) {
    u8g2_update_dimension_common(u8g2);
}

/// u8g2_setup.c, u8g2_update_page_win_r0()
pub fn u8g2_update_page_win_r0(u8g2: &mut U8g2) {
    u8g2.user_x0 = 0;
    u8g2.user_x1 = u8g2.width; // pixel_buf_width replaced with width

    u8g2.user_y0 = u8g2.buf_y0;
    u8g2.user_y1 = u8g2.buf_y1;

    u8g2_apply_clip_window(u8g2);
}

/// u8g2_setup.c, u8g2_draw_l90_r0()
pub fn u8g2_draw_l90_r0(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, len: U8g2Uint, dir: u8) {
    // C: assert() under __unix
    assert!(dir <= 1);
    u8g2_draw_hv_line_2dir(u8g2, x, y, len, dir);
}
