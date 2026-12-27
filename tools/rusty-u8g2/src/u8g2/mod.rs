// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! u8g2, 1 bit per pixel: a port of the drawing of u8g2 (csrc of
//! https://github.com/olikraus/u8g2, commit d6c8499c). One file per C file,
//! one function per C function, the C name in snake case.
//!
//! The configuration is that of u8g2.h by default: `U8G2_16BIT`
//! (coordinates of 16 bits), `U8G2_WITH_INTERSECTION`,
//! `U8G2_WITH_CLIP_WINDOW_SUPPORT`, `U8G2_WITH_HVLINE_SPEED_OPTIMIZATION`.
//! The rotation is `U8G2_R0`, the buffer layout
//! `u8g2_ll_hvline_vertical_top_lsb`, as u8g2's ST7789 and GC9A01 setups.
//!
//! The C calls through pointers, `u8g2->cb->update_dimension`,
//! `u8g2->cb->update_page_win`, `u8g2->cb->draw_l90` and `u8g2->ll_hvline`.
//! With one rotation and one layout the port calls the functions directly.
//!
//! A static C function whose name differs from a public one only in case
//! (`u8g2_draw_circle` and `u8g2_DrawCircle`) loses the prefix `u8g2_` in
//! Rust: `draw_circle`.

mod arc;
mod r#box;
mod buffer;
mod circle;
mod hvline;
mod intersection;
mod line;
mod ll_hvline;
mod setup;

pub use arc::*;
pub use r#box::*;
pub use buffer::*;
pub use circle::*;
pub use hvline::*;
pub use intersection::*;
pub use line::*;
pub use ll_hvline::*;
pub use setup::*;

/// `u8g2_uint_t` with `U8G2_16BIT`: for pixel position only
pub type U8g2Uint = u16;
/// `u8g2_int_t`: introduced for circle calculation
pub type U8g2Int = i16;
/// `u8g2_long_t`: introduced for ellipse calculation
pub type U8g2Long = i32;

pub const U8G2_DRAW_UPPER_RIGHT: u8 = 0x01;
pub const U8G2_DRAW_UPPER_LEFT: u8 = 0x02;
pub const U8G2_DRAW_LOWER_LEFT: u8 = 0x04;
pub const U8G2_DRAW_LOWER_RIGHT: u8 = 0x08;
pub const U8G2_DRAW_ALL: u8 = U8G2_DRAW_UPPER_RIGHT | U8G2_DRAW_UPPER_LEFT | U8G2_DRAW_LOWER_RIGHT | U8G2_DRAW_LOWER_LEFT;

/// The fields of `u8x8_display_info_t` the drawing reads.
#[derive(Clone, Copy, Debug)]
pub struct DisplayInfo {
    pub tile_width: u8,
    pub tile_height: u8,
    pub pixel_width: u16,
    pub pixel_height: u16,
}

/// The fields of `struct u8g2_struct` the drawing uses; the font fields
/// are left out. `u8x8.display_info` is `display_info`; `tile_buf_ptr` is
/// `tile_buf`. `frame` stands for the display: `u8x8_DrawTile()` copies
/// the tiles there, a frame of the whole screen in the layout of the
/// buffer.
pub struct U8g2<'a> {
    pub display_info: DisplayInfo,
    pub frame: &'a mut [u8],
    /// ptr to memory area with u8x8.display_info->tile_width * 8 * tile_buf_height bytes
    pub tile_buf: &'a mut [u8],
    /// height of the tile memory area in tile rows
    pub tile_buf_height: u8,
    /// current row for picture loop
    pub tile_curr_row: u8,
    /// equal to tile_buf_width*8
    pub pixel_buf_width: U8g2Uint,
    /// tile_buf_height*8
    pub pixel_buf_height: U8g2Uint,
    /// u8g2.tile_curr_row*8
    pub pixel_curr_row: U8g2Uint,
    pub buf_y0: U8g2Uint,
    pub buf_y1: U8g2Uint,
    /// display dimensions in pixel for the user, calculated in u8g2_update_dimension_common()
    pub width: U8g2Uint,
    pub height: U8g2Uint,
    /// the clip box for the user to check if a specific box has an
    /// intersection (u8g2_is_intersection()); actually, this window
    /// describes the position of the current page. x1 and y1 excluded.
    pub user_x0: U8g2Uint,
    pub user_x1: U8g2Uint,
    pub user_y0: U8g2Uint,
    pub user_y1: U8g2Uint,
    /// the clip window, x1 and y1 excluded
    pub clip_x0: U8g2Uint,
    pub clip_x1: U8g2Uint,
    pub clip_y0: U8g2Uint,
    pub clip_y1: U8g2Uint,
    /// 1 if there is an intersection between user_?? and clip_?? box
    pub is_page_clip_window_intersection: u8,
    /// 0: clear pixel, 1: set pixel, 2: XOR
    pub draw_color: u8,
    /// set to 0 to disable automatic clear of the buffer in first_page() and next_page()
    pub is_auto_page_clear: u8,
}
