// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The menu at 2 bpp: the screen drawn a pass of tile rows at a time into
//! the bitmap and the tile map, each pass to the display as a request, or
//! to a printer; the items painted by the canvas and the tile map (Tiles).

#[cfg(any(feature = "view", feature = "image"))]
use super::Print;
use super::items::{Ctx, Paint, draw_item};
use super::{Menu, in_pass};
use crate::Frame;
use crate::canvas::Canvas;
use crate::clut::{PixelFormat, clut_2bpp};
use crate::display::{Bus, Request};
use crate::font::{Font, Glyph};
#[cfg(any(feature = "view", feature = "image"))]
use crate::print;
use crate::roles::{self, mark_bar, mark_tiles, reset_map};
use crate::ui::{App, Item};
#[cfg(any(feature = "view", feature = "image"))]
use core::fmt::Write;

/// What takes a pass that was drawn: the display, or a printer; with the
/// tile row at the start of the bitmap and the rows of the pass.
type Sink<'s, M, E> = dyn FnMut(&mut M, u16, u16, u16) -> Result<(), E> + 's;

impl<'a, A: App, B: Bus, F: PixelFormat, const BPP: u32, const W: usize, const H: usize> Menu<'a, A, B, F, BPP, W, H> {
    pub(super) fn draw(&mut self, state: &mut A) -> Result<(), B::Error> {
        let (first, last) = (self.lo_dirty_row, self.hi_dirty_row);
        if first > last {
            return Ok(());
        }
        self.clean();
        // the strips at the menu's own depth, BPP, not 4 and 8 by name: a
        // build compiles the application's draw at its depth alone, so an
        // ink of 8 bpp only stays allowed there
        let r = match BPP {
            4 | 8 => self.send_strips::<BPP>(state, first, last),
            // 2 bpp: the block rounded out to tile rows
            _ => self.passes(state, first / 8, last / 8, &mut |m, buf_tile_row, page_tile_row, end_tile_row| {
                m.send_rows(buf_tile_row, page_tile_row, end_tile_row)
            }),
        }
        .and_then(|()| self.display.bus.flush());
        if r.is_err() {
            // the display unknown after an error, a window command lost
            // perhaps: the next update sends the whole screen
            self.dirty_all();
        }
        r
    }

    /// The screen printed: as braille, or as a PNM bitmap; drawn again a
    /// pass at a time, with any buffer, into the printer in place of the
    /// display. The display is not touched. With the feature view or image.
    #[cfg(any(feature = "view", feature = "image"))]
    pub fn print(&mut self, how: Print, state: &mut A, out: &mut dyn Write) -> core::fmt::Result {
        self.enter_pending(state);
        if BPP != 2 {
            self.print_strips::<BPP>(how, state, out)?;
            self.report(state, out)?;
            self.dirty_all();
            return Ok(());
        }
        let s = self.screen;
        #[cfg(feature = "image")]
        if how == Print::Pnm {
            print::pnm_header(s, F::MAXVAL, out)?;
        }
        #[cfg(feature = "view")]
        let stride = s.stride_bytes();
        self.passes(state, 0, s.tile_rows() - 1, &mut |m, buf_tile_row, page_tile_row, end_tile_row| match how {
            #[cfg(feature = "view")]
            Print::Braille => {
                let at = (page_tile_row - buf_tile_row) as usize * 8 * stride;
                print::braille(
                    &m.mem.bitmap[at..],
                    m.mem.map,
                    s,
                    page_tile_row - buf_tile_row,
                    (end_tile_row - page_tile_row) as usize * 8,
                    out,
                )
            }
            #[cfg(feature = "image")]
            Print::Pnm => print::pnm_rows::<F>(
                m.mem.bitmap,
                m.mem.map,
                clut_2bpp::<A::Theme, F>(m.dark),
                s,
                buf_tile_row,
                page_tile_row,
                end_tile_row,
                out,
            ),
        })?;
        #[cfg(feature = "image")]
        if how == Print::Pnm {
            out.write_str(print::PNM_END)?;
            out.write_char('\n')?;
        }
        self.report(state, out)?;
        // the tile map and the buffer now hold the printed screen: the
        // next update draws the whole screen
        self.dirty_all();
        Ok(())
    }

    /// Tile rows first_tile_row ..= last_tile_row drawn a pass at a time; after each pass, sink
    /// with the tile row at the start of the bitmap and the rows of the
    /// pass.
    fn passes<E>(&mut self, state: &mut A, first_tile_row: u16, last_tile_row: u16, sink: &mut Sink<'_, Self, E>) -> Result<(), E> {
        let s = self.screen;
        let bitmap_tile_rows = (self.mem.bitmap.len() / (8 * s.stride_bytes())) as u16;
        let full = bitmap_tile_rows >= s.tile_rows();
        // ping-pong: each tile row of the bitmap a half, passes of one tile
        // row in turn in half 0 and half 1
        let ping_pong = self.ping_pong();
        let mut half = 0;
        let items = self.items();
        let status = self.ui.status;
        let pitch = self.pitch();
        let (a, d) = (self.ui.font.ascent(), self.ui.font.descent());
        let line = self.ui.line_tile_rows;
        let mut page_tile_row = first_tile_row;
        while page_tile_row <= last_tile_row {
            let buf_tile_row = if full {
                0
            } else if ping_pong {
                page_tile_row - half
            } else {
                page_tile_row
            };
            let end_tile_row = if ping_pong { page_tile_row + 1 } else { (buf_tile_row + bitmap_tile_rows).min(last_tile_row + 1) };
            {
                let mut c = Canvas::new(self.mem.bitmap, s, buf_tile_row, page_tile_row, end_tile_row);
                c.clear_pass();
                reset_map(self.mem.map, &c);
                let mut t = Tiles { c, map: self.mem.map };
                let ctx = Ctx {
                    font: self.ui.font,
                    icons: self.ui.icons,
                    focus: self.focus,
                    is_mud: self.is_mud,
                    row: self.row,
                    top: self.top,
                    pitch,
                };
                for item in status {
                    if in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        draw_item(&mut t, &ctx, item, false, state);
                    }
                }
                for (k, item) in items.iter().enumerate() {
                    if !in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        continue;
                    }
                    if let Item::Picture { x, y, w, h, id } = *item {
                        // the picture in the text colour: its tiles in the
                        // content role, drawn into a frame of each tile row
                        // of the pass it meets; the frame at the menu's
                        // depth, BPP, as the strips
                        assert!(W == s.width_px as usize, "a 2 bpp menu with a picture names the screen's width: Menu<'_, _, _, _, 2, W>");
                        mark_tiles(t.map, &t.c, x as i32, y as i32, w as i32, h as i32, roles::CONTENT);
                        let (first, last) = (y / 8, (y + h - 1) / 8);
                        for tile_row in page_tile_row.max(first)..end_tile_row.min(last + 1) {
                            let mut f = Frame::<BPP, W, 8>::strip(t.c.tile_row(tile_row), tile_row as i32 * 8);
                            state.draw(id, &mut f);
                        }
                    } else {
                        draw_item(&mut t, &ctx, item, ctx.focus == Some(k), state);
                    }
                }
            }
            sink(self, buf_tile_row, page_tile_row, end_tile_row)?;
            page_tile_row = end_tile_row;
            half ^= 1;
        }
        Ok(())
    }

    /// Tile rows page_tile_row .. end_tile_row - 1 of the bitmap, which
    /// starts at tile row buf_tile_row, to the display: a request of their
    /// rows of the bitmap, the tile map from the entry of their first tile,
    /// the clut (Request).
    fn send_rows(&mut self, buf_tile_row: u16, page_tile_row: u16, end_tile_row: u16) -> Result<(), B::Error> {
        let s = self.screen;
        let stride = s.stride_bytes();
        let start = (page_tile_row - buf_tile_row) as usize * 8 * stride;
        let height = (end_tile_row - page_tile_row) * 8;
        let first_tile = (page_tile_row - buf_tile_row) as usize * s.tile_cols() as usize;
        let r = Request {
            bitmap: &self.mem.bitmap[start..start + height as usize * stride],
            map: &self.mem.map[first_tile / 2..],
            nibble: (first_tile & 1) as u8,
            clut: clut_2bpp::<A::Theme, F>(self.dark),
            stride: stride as u16,
            width: s.width_px,
            height,
        };
        let ping_pong = self.ping_pong();
        self.display.send_pass(&r, page_tile_row * 8, ping_pong)
    }
}

/// The painter of a pass at 2 bpp: the canvas of the bitmap and the tile
/// map of its roles.
struct Tiles<'c, 'm> {
    c: Canvas<'c>,
    map: &'m mut [u8],
}

impl Paint for Tiles<'_, '_> {
    fn width(&self) -> i32 {
        self.c.screen().width_px as i32
    }

    // the bar ignored: the tile map gives the colours
    fn glyph(&mut self, x: i32, y: i32, g: &Glyph, _bar: Option<u8>) {
        self.c.draw_glyph(x, y, g);
    }

    fn text(&mut self, font: Font, x: i32, y: i32, s: &str, _bar: Option<u8>) {
        self.c.draw_text(font, x, y, s);
    }

    fn control(&mut self, font: Font, x: i32, y: i32, w: i32, cp: u32, _bar: Option<u8>) {
        self.c.draw_control(font, x, y, w, cp);
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, role: u8) {
        mark_bar(self.map, &mut self.c, x, y, w, h, role);
    }

    /// A slider as in LVGL: the track at code 1, the indicator at 3, in
    /// tiles of the slider role; on a bar, in the bar's tiles.
    fn slider(&mut self, x: i32, y: i32, w: i32, h: i32, fill: i32, bar: Option<u8>) {
        if bar.is_none() {
            mark_tiles(self.map, &self.c, x, y, w, h, roles::SLIDER);
        }
        self.c.box_level(x, y, w, h, 1);
        self.c.draw_box(x, y, fill, h);
    }
}
