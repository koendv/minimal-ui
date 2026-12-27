// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! mui_2bpp, 2 bits per pixel: a port of the anti-aliased line and circle
//! of mui_2bpp (clut-dma, mui_2bpp/src), with the page buffer and the
//! pixel and box functions of u8g2_2bpp.c they call. One file per C file,
//! one function per C function, the C name in snake case.
//!
//! The frame buffer, as read by clut_dma with CTRL DEPTH 1: a pixel row is
//! U8G2_LINE_STRIDE bytes, 4 pixels to a byte, the leftmost in bits 7:6.
//! Pixel codes: 0 background, 1 a third, 2 two thirds, 3 foreground.
//!
//! The screen and the page are macros of mui_2bpp's u8g2.h, set at compile
//! time: U8G2_DISPLAY_WIDTH, U8G2_DISPLAY_HEIGHT, U8G2_PAGE_ROWS. Here
//! they are the const parameters of the struct.

mod circle;
mod line;
mod u8g2_2bpp;

pub use circle::*;
pub use line::*;
pub use u8g2_2bpp::*;

/// u8g2_uint_t (mui_2bpp's u8g2.h, U8G2_16BIT)
pub type U8g2Uint = u16;

pub const U8G2_DRAW_UPPER_RIGHT: u8 = 0x01;
pub const U8G2_DRAW_UPPER_LEFT: u8 = 0x02;
pub const U8G2_DRAW_LOWER_LEFT: u8 = 0x04;
pub const U8G2_DRAW_LOWER_RIGHT: u8 = 0x08;
pub const U8G2_DRAW_ALL: u8 = U8G2_DRAW_UPPER_RIGHT | U8G2_DRAW_UPPER_LEFT | U8G2_DRAW_LOWER_RIGHT | U8G2_DRAW_LOWER_LEFT;

/// The fields of mui_2bpp's `struct u8g2_struct` the drawing uses; the
/// fonts, the tile map and the clut are left out (map NULL). `frame`
/// stands for the display: u8x8_DrawTile() copies a tile row there, a
/// frame of the whole screen in the layout of the buffer.
///
/// W, H, PAGE_ROWS: the macros U8G2_DISPLAY_WIDTH, U8G2_DISPLAY_HEIGHT
/// (pixels, a multiple of 8) and U8G2_PAGE_ROWS (tile rows in the buffer:
/// 1 .. U8G2_TILE_ROWS).
pub struct U8g2<'a, const W: usize, const H: usize, const PAGE_ROWS: usize> {
    pub frame: &'a mut [u8],
    /// U8G2_BUF_SIZE bytes
    pub buf: &'a mut [u8],
    /// the first tile row of the pass
    pub page_row: u8,
    /// the last tile row of the update
    pub last_row: u8,
    /// the tile row at the start of the buffer
    pub buf_row: u8,
}

impl<const W: usize, const H: usize, const PAGE_ROWS: usize> U8g2<'_, W, H, PAGE_ROWS> {
    /// the screen, in pixels: a multiple of 8
    pub const U8G2_DISPLAY_WIDTH: usize = W;
    pub const U8G2_DISPLAY_HEIGHT: usize = H;
    pub const U8G2_TILE_COLS: usize = W / 8;
    pub const U8G2_TILE_ROWS: usize = H / 8;
    /// bytes per pixel row
    pub const U8G2_LINE_STRIDE: usize = 2 * Self::U8G2_TILE_COLS;
    /// tile rows in the buffer: 1 .. U8G2_TILE_ROWS
    pub const U8G2_PAGE_ROWS: usize = PAGE_ROWS;
    /// bytes of the buffer
    pub const U8G2_BUF_SIZE: usize = PAGE_ROWS * 8 * Self::U8G2_LINE_STRIDE;
    /// bytes of the frame: the whole screen
    pub const FRAME_SIZE: usize = H * Self::U8G2_LINE_STRIDE;
}
