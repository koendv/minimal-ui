// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Drawing into the 2 bpp bitmap, a pass of tile rows at a time, as
//! u8g2_2bpp.c of mui_2bpp draws.
//!
//! The bitmap holds tile rows from `buf_tile_row`; a pass draws tile rows
//! `page_tile_row` .. `end_tile_row` - 1, and everything is clipped to them. Pixel
//! codes: 0 background, 1 a third, 2 two thirds, 3 foreground. A glyph pixel
//! takes the larger of its level and the one below; a box sets 3.

use crate::font::{Font, Glyph};
use crate::screen::Screen;

pub struct Canvas<'a> {
    buf: &'a mut [u8],
    screen: &'a Screen,
    /// the tile row at the start of the bitmap
    pub buf_tile_row: u16,
    /// the tile rows of the pass: page_tile_row .. end_tile_row - 1
    pub page_tile_row: u16,
    pub end_tile_row: u16,
}

impl<'a> Canvas<'a> {
    pub fn new(buf: &'a mut [u8], screen: &'a Screen, buf_tile_row: u16, page_tile_row: u16, end_tile_row: u16) -> Self {
        Canvas { buf, screen, buf_tile_row, page_tile_row, end_tile_row }
    }

    pub fn screen(&self) -> &Screen {
        self.screen
    }

    /// The index in the tile map of tile (tx, ty), if ty is a tile row of
    /// the pass: the map holds the tile rows of the bitmap, from buf_tile_row.
    pub fn map_tile(&self, tx: i32, ty: i32) -> Option<usize> {
        let cols = self.screen.tile_cols() as i32;
        if tx < 0 || tx >= cols || ty < self.page_tile_row as i32 || ty >= self.end_tile_row as i32 {
            return None;
        }
        Some(((ty - self.buf_tile_row as i32) * cols + tx) as usize)
    }

    /// The pixel rows of the pass: [y0, y1).
    fn pass_pixel_rows(&self) -> (i32, i32) {
        (self.page_tile_row as i32 * 8, self.end_tile_row as i32 * 8)
    }

    fn row_start(&self, y: i32) -> usize {
        (y - self.buf_tile_row as i32 * 8) as usize * self.screen.stride_bytes()
    }

    /// The bitmap's bytes of tile row `tile_row`, one of the bitmap's: its 8
    /// pixel rows, the frame of a picture at 2 bpp.
    pub fn tile_row(&mut self, tile_row: u16) -> &mut [u8] {
        let a = self.row_start(tile_row as i32 * 8);
        let n = 8 * self.screen.stride_bytes();
        &mut self.buf[a..a + n]
    }

    /// The tile rows of the pass set to 0.
    pub fn clear_pass(&mut self) {
        let (y0, y1) = self.pass_pixel_rows();
        let (a, b) = (self.row_start(y0), self.row_start(y1));
        self.buf[a..b].fill(0);
    }

    /// Pixel x of the pixel row that starts at byte `row`, at level 0..3; it
    /// keeps the larger level. Not clipped.
    fn raise(&mut self, row: usize, x: i32, level: u8) {
        let p = row + (x >> 2) as usize;
        let sh = 6 - 2 * (x & 3);
        if (self.buf[p] >> sh) & 3 < level {
            self.buf[p] = (self.buf[p] & !(3 << sh)) | level << sh;
        }
    }

    /// The pixels of a box at level 0..3, clipped; each keeps the larger
    /// level.
    pub fn box_level(&mut self, x: i32, y: i32, w: i32, h: i32, level: u8) {
        let (p0, p1) = self.pass_pixel_rows();
        let (x0, x1) = (x.max(0), (x + w).min(self.screen.width_px as i32));
        for yy in y.max(p0)..(y + h).min(p1) {
            let row = self.row_start(yy);
            for xx in x0..x1 {
                self.raise(row, xx, level);
            }
        }
    }

    /// The pixels of a box set to 3, clipped.
    pub fn draw_box(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (p0, p1) = self.pass_pixel_rows();
        let (x0, x1) = (x.max(0), (x + w).min(self.screen.width_px as i32));
        let (y0, y1) = (y.max(p0), (y + h).min(p1));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for yy in y0..y1 {
            let row = self.row_start(yy);
            let (b0, b1) = ((x0 >> 2) as usize, ((x1 - 1) >> 2) as usize);
            let m0 = 0xFFu8 >> (2 * (x0 & 3));
            let m1 = 0xFFu8 << (2 * (3 - ((x1 - 1) & 3)));
            if b0 == b1 {
                self.buf[row + b0] |= m0 & m1;
            } else {
                self.buf[row + b0] |= m0;
                self.buf[row + b0 + 1..row + b1].fill(0xFF);
                self.buf[row + b1] |= m1;
            }
        }
    }

    pub fn draw_frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w == 0 || h == 0 {
            return;
        }
        self.draw_box(x, y, w, 1);
        self.draw_box(x, y + h - 1, w, 1);
        self.draw_box(x, y, 1, h);
        self.draw_box(x + w - 1, y, 1, h);
    }

    /// A glyph with its pen at x on the baseline y.
    pub fn draw_glyph(&mut self, x: i32, y: i32, g: &Glyph) {
        let (left, top) = (x + g.x as i32, y - g.y as i32);
        let (p0, p1) = self.pass_pixel_rows();
        let (i0, i1) = ((p0 - top).max(0), (p1 - top).min(g.h as i32));
        let width = self.screen.width_px as i32;
        for i in i0..i1 {
            let row = self.row_start(top + i);
            for j in 0..g.w as i32 {
                let v = g.level((i * g.w as i32 + j) as usize);
                let col = left + j;
                if v == 0 || col < 0 || col >= width {
                    continue;
                }
                let p = row + (col >> 2) as usize;
                let sh = 6 - 2 * (col & 3);
                if (self.buf[p] >> sh) & 3 < v {
                    self.buf[p] = (self.buf[p] & !(3 << sh)) | v << sh;
                }
            }
        }
    }

    /// A text with its pen at x on the baseline y; the advance. Characters
    /// not in the font are left out.
    pub fn draw_text(&mut self, font: Font, x: i32, y: i32, s: &str) -> i32 {
        let mut xx = x;
        for c in s.chars() {
            if let Some(g) = font.glyph(c as u32) {
                self.draw_glyph(xx, y, &g);
                xx += g.advance as i32;
            }
        }
        xx - x
    }

    /// The ink of glyph cp centred in the box x .. x+w-1, y-w .. y-1 (a
    /// control: checkbox, radio button).
    pub fn draw_control(&mut self, font: Font, x: i32, y: i32, w: i32, cp: u32) {
        if let Some(g) = font.glyph(cp) {
            let left = x + (w - g.w as i32) / 2;
            let top = y - w + (w - g.h as i32) / 2;
            self.draw_glyph(left - g.x as i32, top + g.y as i32, &g);
        }
    }

    /// An 8x8 glyph of 2 bpp levels in tile (tx, ty), 16 bytes, rows of 8
    /// pixels: a corner. Nothing outside the pass.
    pub fn draw_tile_glyph(&mut self, tx: i32, ty: i32, px: &[u8; 16]) {
        if self.map_tile(tx, ty).is_none() {
            return;
        }
        for i in 0..8 {
            let row = self.row_start(ty * 8 + i as i32);
            for j in 0..8 {
                let k = i * 8 + j;
                let v = (px[k >> 2] >> (6 - 2 * (k & 3))) & 3;
                self.raise(row, tx * 8 + j as i32, v);
            }
        }
    }
}
