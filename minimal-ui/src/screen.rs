// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The screen and the sizes of the memory the application lends.
//!
//! The clut-dma memory design: a 2 bpp bitmap in rows, 4 pixels to a byte,
//! the leftmost in bits 7:6; 8x8 tiles; a tile map of a nibble per tile, the
//! even tile in the low nibble; a clut of 16 entries.

use crate::clut::PixelFormat;

/// The screen: its size in pixels, a multiple of 8, and the zones of the
/// roles in tile rows from the top: status, title, content, back. Pixels
/// end in `_px`, tiles say `tile`.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub width_px: u16,
    pub height_px: u16,
    pub status_tile_rows: u8,
    pub title_tile_rows: u8,
    pub back_tile_rows: u8,
}

impl Screen {
    /// The screen of mui_2bpp: 240 x 240; status 2 tile rows, title 4,
    /// back 4.
    pub const MUI_2BPP: Screen = Screen { width_px: 240, height_px: 240, status_tile_rows: 2, title_tile_rows: 4, back_tile_rows: 4 };

    pub const fn tile_cols(&self) -> u16 {
        self.width_px / 8
    }
    pub const fn tile_rows(&self) -> u16 {
        self.height_px / 8
    }
    /// bytes per pixel row of the bitmap
    pub const fn stride_bytes(&self) -> usize {
        self.width_px as usize / 4
    }
}

/// Bytes of a bitmap of `tile_rows` tile rows, `width_px` pixels wide.
pub const fn buffer_len(width_px: u16, tile_rows: u16) -> usize {
    tile_rows as usize * 8 * (width_px as usize / 4)
}

/// Bytes of the tile map of `tile_rows` tile rows, `width_px` pixels wide: a
/// nibble per tile. The map holds the tile rows of the bitmap: the same
/// `tile_rows` as buffer_len().
pub const fn map_len(width_px: u16, tile_rows: u16) -> usize {
    ((width_px as usize / 8) * tile_rows as usize).div_ceil(2)
}

/// Bytes of the transmit buffer: one pixel row in the pixel format F
/// (RGB444: 3 bytes per 2 pixels).
pub const fn tx_len<F: PixelFormat>(width_px: u16) -> usize {
    width_px as usize * F::PAIR_BYTES / 2
}

/// The role of a tile in the tile map.
/// The code of pixel x in a row of the 2 bpp bitmap: 4 pixels a byte,
/// the first in the high bits.
pub fn get_code(row: &[u8], x: usize) -> u8 {
    (row[x >> 2] >> (6 - 2 * (x & 3))) & 3
}

pub fn get_nibble(map: &[u8], tile: usize) -> u8 {
    let b = map[tile >> 1];
    if tile & 1 != 0 { b >> 4 } else { b & 0x0F }
}

pub fn set_nibble(map: &mut [u8], tile: usize, v: u8) {
    let b = &mut map[tile >> 1];
    *b = if tile & 1 != 0 { (*b & 0x0F) | v << 4 } else { (*b & 0xF0) | (v & 0x0F) };
}
