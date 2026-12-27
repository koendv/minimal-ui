// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_ll_hvline.c of u8g2, d6c8499c: u8g2_ll_hvline_vertical_top_lsb,
//! the version of U8G2_WITH_HVLINE_SPEED_OPTIMIZATION.

use super::{U8g2, U8g2Uint};

/// u8g2_ll_hvline.c, u8g2_ll_hvline_vertical_top_lsb() (SSD13xx, UC1701):
/// x, y the upper left position of the line within the local buffer (not
/// the display!); len the length of the line in pixel, len must not be 0;
/// dir 0: horizontal line (left to right), 1: vertical line (top to
/// bottom). All clipping done.
///
/// Bytes are vertical, lsb on top (y=0), msb at bottom (y=7).
pub fn u8g2_ll_hvline_vertical_top_lsb(u8g2: &mut U8g2, x: U8g2Uint, y: U8g2Uint, mut len: U8g2Uint, dir: u8) {
    let mut offset: u16;
    let mut ptr: usize;
    let mut bit_pos: u8;
    let mut mask: u8;
    let mut or_mask: u8;
    let mut xor_mask: u8;
    // C: under __unix, the end of the buffer for an assert()
    let max_ptr = u8g2.display_info.tile_width as usize * u8g2.tile_buf_height as usize * 8;

    bit_pos = y as u8; // overflow truncate is ok here...
    bit_pos &= 7; // ... because only the lowest 3 bits are needed
    mask = 1;
    mask <<= bit_pos;

    or_mask = 0;
    xor_mask = 0;
    if u8g2.draw_color <= 1 {
        or_mask = mask;
    }
    if u8g2.draw_color != 1 {
        xor_mask = mask;
    }

    offset = y; // y might be 8 or 16 bit, but we need 16 bit, so use a 16 bit variable
    offset &= !7;
    offset *= u8g2.display_info.tile_width as u16;
    ptr = 0;
    ptr += offset as usize;
    ptr += x as usize;

    if dir == 0 {
        loop {
            assert!(ptr < max_ptr);
            u8g2.tile_buf[ptr] |= or_mask;
            u8g2.tile_buf[ptr] ^= xor_mask;
            ptr += 1;
            len -= 1;
            if len == 0 {
                break;
            }
        }
    } else {
        loop {
            assert!(ptr < max_ptr);
            u8g2.tile_buf[ptr] |= or_mask;
            u8g2.tile_buf[ptr] ^= xor_mask;
            bit_pos += 1;
            bit_pos &= 7;
            len -= 1;

            if bit_pos == 0 {
                // 6 Jan 17: Changed u8g2->width to u8g2->pixel_buf_width, issue #148
                ptr += u8g2.pixel_buf_width as usize;

                if u8g2.draw_color <= 1 {
                    or_mask = 1;
                }
                if u8g2.draw_color != 1 {
                    xor_mask = 1;
                }
            } else {
                or_mask <<= 1;
                xor_mask <<= 1;
            }
            if len == 0 {
                break;
            }
        }
    }
}
