// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! mui_2bpp/src/u8g2_2bpp.c: the setup, the page buffer and its loop, the
//! pixel of a level and the box. Pointers of the C into the buffer are
//! indices into `buf` here.

use super::{U8g2, U8g2Uint};

impl<'a, const W: usize, const H: usize, const PAGE_ROWS: usize> U8g2<'a, W, H, PAGE_ROWS> {
    /// The macros as int, as the C compares them with int16_t.
    const WIDTH: i32 = W as i32;
    const TILE_ROWS: u32 = Self::U8G2_TILE_ROWS as u32;
}

/// u8g2_2bpp.c, u8g2_SetupDisplay2bpp(). The C sets up u8x8 with the
/// callbacks of the display; here the display is `frame`. The fonts, the
/// map and the clut are not ported.
pub fn u8g2_setup_display_2bpp<'a, const W: usize, const H: usize, const PAGE_ROWS: usize>(
    buf: &'a mut [u8],
    frame: &'a mut [u8],
) -> U8g2<'a, W, H, PAGE_ROWS> {
    U8g2 { frame, buf, page_row: 0, last_row: (U8g2::<W, H, PAGE_ROWS>::U8G2_TILE_ROWS - 1) as u8, buf_row: 0 }
}

/*=== page buffer ===*/

/// u8g2_2bpp.c, u8g2_ClearBuffer()
pub fn u8g2_clear_buffer<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>) {
    u8g2.buf[..U8g2::<W, H, P>::U8G2_BUF_SIZE].fill(0);
}

/// u8g2_2bpp.c, u8g2_page_end(): one past the last tile row of the pass:
/// the end of the buffer, at most the last row of the update
fn u8g2_page_end<const W: usize, const H: usize, const P: usize>(u8g2: &U8g2<W, H, P>) -> u8 {
    let mut end: u16 = (u8g2.buf_row as usize + P) as u16;

    if end as u32 > u8g2.last_row as u32 + 1 {
        end = (u8g2.last_row as u32 + 1) as u16;
    }
    end as u8
}

/// u8g2_2bpp.c, u8g2_row_ptr(): the address of tile row r in the buffer
fn u8g2_row_ptr<const W: usize, const H: usize, const P: usize>(u8g2: &U8g2<W, H, P>, r: u8) -> usize {
    // C: (uint16_t)(r - u8g2->buf_row) * 8 * U8G2_LINE_STRIDE
    ((r as i32 - u8g2.buf_row as i32) as u16) as usize * 8 * U8g2::<W, H, P>::U8G2_LINE_STRIDE
}

/// u8g2_2bpp.c, u8g2_clear_pass(): clear the tile rows of the pass; with a
/// full buffer the other rows keep the screen
fn u8g2_clear_pass<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>) {
    let end = u8g2_page_end(u8g2);
    let p = u8g2_row_ptr(u8g2, u8g2.page_row);
    let n = (end - u8g2.page_row) as usize * 8 * U8g2::<W, H, P>::U8G2_LINE_STRIDE;

    u8g2.buf[p..p + n].fill(0);
}

/// u8g2_2bpp.c, u8g2_FirstRows(): only tile rows first .. last are cleared,
/// drawn and sent, a page at a time from row first. The C resets the tile
/// map here when there is one; the map is not ported.
pub fn u8g2_first_rows<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>, first: u8, last: u8) {
    u8g2.page_row = first;
    u8g2.last_row = last;
    // a full buffer is the screen: the rows are drawn in place
    u8g2.buf_row = if P < U8g2::<W, H, P>::U8G2_TILE_ROWS { first } else { 0 };
    u8g2_clear_pass(u8g2);
}

/// u8g2_2bpp.c, u8g2_FirstPage()
pub fn u8g2_first_page<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>) {
    u8g2_first_rows(u8g2, 0, (U8g2::<W, H, P>::TILE_ROWS - 1) as u8);
}

/// u8g2_2bpp.c, u8g2_send_page(): send the tile rows of the pass, one u8x8
/// tile row at a time. C: u8x8_DrawTile(u8x8, 0, r, U8G2_TILE_COLS,
/// u8g2_row_ptr(u8g2, r)); the stream function finds the pixel rows of a
/// tile U8G2_LINE_STRIDE apart. Here the 8 pixel rows are copied into the
/// frame.
fn u8g2_send_page<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>) {
    let end = u8g2_page_end(u8g2);
    let mut r: u8;
    let n = 8 * U8g2::<W, H, P>::U8G2_LINE_STRIDE;

    r = u8g2.page_row;
    while r < end {
        let src = u8g2_row_ptr(u8g2, r);
        let dest = r as usize * n;
        u8g2.frame[dest..dest + n].copy_from_slice(&u8g2.buf[src..src + n]);
        r += 1;
    }
}

/// u8g2_2bpp.c, u8g2_NextPage(): the pass sent; 0 after the last pass. C:
/// u8x8_RefreshDisplay() after the last pass, not ported.
pub fn u8g2_next_page<const W: usize, const H: usize, const P: usize>(u8g2: &mut U8g2<W, H, P>) -> u8 {
    let end = u8g2_page_end(u8g2);

    u8g2_send_page(u8g2);
    if end > u8g2.last_row {
        u8g2.page_row = 0;
        u8g2.last_row = (U8g2::<W, H, P>::TILE_ROWS - 1) as u8;
        u8g2.buf_row = 0;
        return 0;
    }
    u8g2.page_row = end;
    if P < U8g2::<W, H, P>::U8G2_TILE_ROWS {
        u8g2.buf_row = end;
    }
    u8g2_clear_pass(u8g2);
    1
}

/*=== boxes, for the bar fields of mui ===*/

/// u8g2_2bpp.c, u8g2_page_rows(): the pixel rows of the pass: [*y0, *y1)
fn u8g2_page_rows<const W: usize, const H: usize, const P: usize>(u8g2: &U8g2<W, H, P>, y0: &mut i16, y1: &mut i16) {
    *y0 = (u8g2.page_row as i32 * 8) as i16;
    *y1 = (u8g2_page_end(u8g2) as i32 * 8) as i16;
}

/// u8g2_2bpp.c, u8g2_pixel_row(): the address of pixel row y in the buffer
fn u8g2_pixel_row<const W: usize, const H: usize, const P: usize>(u8g2: &U8g2<W, H, P>, y: i16) -> usize {
    // C: (uint16_t)(y - u8g2->buf_row * 8) * U8G2_LINE_STRIDE
    ((y as i32 - u8g2.buf_row as i32 * 8) as u16) as usize * U8g2::<W, H, P>::U8G2_LINE_STRIDE
}

/// u8g2_2bpp.c, u8g2_DrawPixelLevel(): a pixel of level 0 .. 3, clipped to
/// the screen and the page; it takes the larger of its level and the new
/// one, as a glyph pixel
pub fn u8g2_draw_pixel_level<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x: U8g2Uint,
    y: U8g2Uint,
    mut level: u8,
) {
    let xs = x as i16;
    let ys = y as i16;
    let mut p0: i16 = 0;
    let mut p1: i16 = 0;

    if level == 0 || xs < 0 || xs as i32 >= U8g2::<W, H, P>::WIDTH {
        return;
    }
    u8g2_page_rows(u8g2, &mut p0, &mut p1);
    if ys < p0 || ys >= p1 {
        return;
    }
    if level > 3 {
        level = 3;
    }
    let p = u8g2_pixel_row(u8g2, ys) + (xs >> 2) as usize;
    let sh = (6 - 2 * (xs & 3)) as u8;
    if ((u8g2.buf[p] >> sh) & 3) < level {
        u8g2.buf[p] = (u8g2.buf[p] & !(3 << sh)) | (level << sh);
    }
}

/// u8g2_2bpp.c, u8g2_fill_row(): pixels x0 .. x1-1 of a row set to 3,
/// x0 < x1
fn u8g2_fill_row(row: &mut [u8], x0: i16, x1: i16) {
    let b0 = (x0 >> 2) as usize;
    let b1 = ((x1 - 1) >> 2) as usize;
    let m0 = (0xFFu32 >> (2 * (x0 & 3))) as u8;
    // C: 0xFF << ... in int, cut to uint8_t
    let m1 = (0xFFu32 << (2 * (3 - ((x1 - 1) & 3)))) as u8;

    if b0 == b1 {
        row[b0] |= m0 & m1;
        return;
    }
    row[b0] |= m0;
    row[b0 + 1..b1].fill(0xFF);
    row[b1] |= m1;
}

/// u8g2_2bpp.c, u8g2_DrawBox(): clipped to the screen and the page, the
/// coordinates as int16_t
pub fn u8g2_draw_box<const W: usize, const H: usize, const P: usize>(
    u8g2: &mut U8g2<W, H, P>,
    x: U8g2Uint,
    y: U8g2Uint,
    w: U8g2Uint,
    h: U8g2Uint,
) {
    let mut x0 = x as i16;
    // C: (int16_t)(x0 + (int16_t)w), the sum in int, cut to int16_t
    let mut x1 = (x0 as i32 + (w as i16) as i32) as i16;
    let mut y0 = y as i16;
    let mut y1 = (y0 as i32 + (h as i16) as i32) as i16;
    let mut p0: i16 = 0;
    let mut p1: i16 = 0;

    u8g2_page_rows(u8g2, &mut p0, &mut p1);
    if x0 < 0 {
        x0 = 0;
    }
    if x1 as i32 > U8g2::<W, H, P>::WIDTH {
        x1 = W as i16;
    }
    if y0 < p0 {
        y0 = p0;
    }
    if y1 > p1 {
        y1 = p1;
    }
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let mut yy = y0;
    while yy < y1 {
        let r = u8g2_pixel_row(u8g2, yy);
        u8g2_fill_row(&mut u8g2.buf[r..], x0, x1);
        yy += 1;
    }
}
