// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_buffer.c of u8g2, d6c8499c: the page buffer and its loop. The
//! display is the frame: u8x8_DrawTile() copies the tiles of a tile row
//! there.

use super::{U8g2, u8g2_update_dimension_r0, u8g2_update_page_win_r0};

/// u8g2_buffer.c, u8g2_ClearBuffer()
pub fn u8g2_clear_buffer(u8g2: &mut U8g2) {
    let mut cnt: usize;
    cnt = u8g2.display_info.tile_width as usize;
    cnt *= u8g2.tile_buf_height as usize;
    cnt *= 8;
    u8g2.tile_buf[..cnt].fill(0);
}

/// u8g2_buffer.c, u8g2_send_tile_row(). C: u8x8_DrawTile(u8x8, 0,
/// dest_tile_row, w, ptr) sends w tiles to the display; here they are
/// copied into the frame.
fn u8g2_send_tile_row(u8g2: &mut U8g2, src_tile_row: u8, dest_tile_row: u8) {
    let mut offset: u16;
    let w: u8;
    w = u8g2.display_info.tile_width;
    offset = src_tile_row as u16;
    offset *= w as u16;
    offset *= 8;
    // u8x8_DrawTile(): w tiles of 8 bytes at tile position (0, dest_tile_row)
    let n = w as usize * 8;
    let dest = dest_tile_row as usize * n;
    let src = offset as usize;
    u8g2.frame[dest..dest + n].copy_from_slice(&u8g2.tile_buf[src..src + n]);
}

/// u8g2_buffer.c, u8g2_send_buffer(): write the buffer to the display RAM.
fn u8g2_send_buffer(u8g2: &mut U8g2) {
    let mut src_row: u8;
    let src_max: u8;
    let mut dest_row: u8;
    let dest_max: u8;

    src_row = 0;
    src_max = u8g2.tile_buf_height;
    dest_row = u8g2.tile_curr_row;
    dest_max = u8g2.display_info.tile_height;

    loop {
        u8g2_send_tile_row(u8g2, src_row, dest_row);
        src_row += 1;
        dest_row += 1;
        if !(src_row < src_max && dest_row < dest_max) {
            break;
        }
    }
}

/// u8g2_buffer.c, u8g2_SetBufferCurrTileRow()
pub fn u8g2_set_buffer_curr_tile_row(u8g2: &mut U8g2, row: u8) {
    u8g2.tile_curr_row = row;
    // C: u8g2->cb->update_dimension(u8g2)
    u8g2_update_dimension_r0(u8g2);
    // C: u8g2->cb->update_page_win(u8g2)
    u8g2_update_page_win_r0(u8g2);
}

/// u8g2_buffer.c, u8g2_FirstPage()
pub fn u8g2_first_page(u8g2: &mut U8g2) {
    if u8g2.is_auto_page_clear != 0 {
        u8g2_clear_buffer(u8g2);
    }
    u8g2_set_buffer_curr_tile_row(u8g2, 0);
}

/// u8g2_buffer.c, u8g2_NextPage(): the page sent; 0 after the last page.
/// C: u8x8_RefreshDisplay() after the last page, not ported.
pub fn u8g2_next_page(u8g2: &mut U8g2) -> u8 {
    let mut row: u8;
    u8g2_send_buffer(u8g2);
    row = u8g2.tile_curr_row;
    row += u8g2.tile_buf_height;
    if row >= u8g2.display_info.tile_height {
        return 0;
    }
    if u8g2.is_auto_page_clear != 0 {
        u8g2_clear_buffer(u8g2);
    }
    u8g2_set_buffer_curr_tile_row(u8g2, row);
    1
}
