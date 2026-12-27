// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The menu at 4 and 8 bpp: the rows to send drawn a strip of H pixel rows at a
//! time into minimal-draw's frame, each strip to the display as a request
//! of CLUT indices, or to the braille printer; the items painted in the
//! inks of the theme's CLUT (Strip). A role r of the 2 bpp clut, code c, is
//! entry 4r + 3 - c at 8 bpp (clut_8()); at 4 bpp the rows of ROWS_4
//! (clut_4()), every zone in the content row.

#[cfg(any(feature = "view", feature = "image"))]
use super::Print;
use super::items::{Ctx, Paint, draw_item};
use super::{Menu, in_pass};
use crate::clut::{PixelFormat, clut_index};
use crate::display::{Bus, IndexRequest};
use crate::font::{Font, Glyph};
#[cfg(any(feature = "view", feature = "image"))]
use crate::print;
use crate::roles::{self, tile_span};
use crate::screen::Screen;
use crate::ui::{App, Item};
#[cfg(any(feature = "view", feature = "image"))]
use core::fmt::Write;
use minimal_draw::ink::{Frame, Ink};
use minimal_draw::rbox::{Corner, RoundBox};
use minimal_draw::text;

/// The corners of a bar, radius 8; of a button's frame, 2 pixels thick,
/// inside it, radius 6.
static CORNER_8: Corner<8> = Corner::new(8, 16, 16);
static CORNER_6: Corner<6> = Corner::new(6, 12, 12);

/// What takes a strip that was drawn: the display, or a printer; with the
/// strip's first byte in the bitmap, its first row on the screen and its
/// rows.
type Sink<'s, M, E> = dyn FnMut(&mut M, usize, u16, u16) -> Result<(), E> + 's;

impl<'a, A: App, B: Bus, F: PixelFormat, const BPP: u32, const W: usize, const H: usize> Menu<'a, A, B, F, BPP, W, H> {
    /// Pixel rows first ..= last to the display, a strip at a time: a
    /// request of the strip's rows and the CLUT of the theme.
    pub(super) fn send_strips<const D: u32>(&mut self, state: &mut A, first: u16, last: u16) -> Result<(), B::Error> {
        let ping_pong = self.ping_pong();
        self.strips::<D, _>(state, first, last, &mut |m, at, y0, rows| {
            let stride = Frame::<D, W, H>::STRIDE;
            let clut = m.clut::<D>();
            let r = IndexRequest::<D> {
                bitmap: &m.mem.bitmap[at..at + rows as usize * stride],
                clut,
                stride: stride as u16,
                width: W as u16,
                height: rows,
            };
            m.display.send_strip(&r, y0, ping_pong)
        })
    }

    /// The CLUT of the theme at D bpp.
    fn clut<const D: u32>(&self) -> &'static [u16] {
        clut_index::<A::Theme, F>(D, self.dark)
    }

    /// The screen printed a strip at a time: as braille, a dot where the
    /// level is 2/3 or full, a braille line of 4 pixel rows across strips;
    /// or as a PNM bitmap, the colours from the CLUT.
    #[cfg(any(feature = "view", feature = "image"))]
    pub(super) fn print_strips<const D: u32>(&mut self, how: Print, state: &mut A, out: &mut dyn Write) -> core::fmt::Result {
        let last = self.screen.height_px - 1;
        let stride = Frame::<D, W, H>::STRIDE;
        match how {
            #[cfg(feature = "view")]
            Print::Braille => {
                let n = (W.div_ceil(2)).min(160);
                let mut cells = [0u8; 160];
                let mut dy = 0;
                self.strips::<D, _>(state, 0, last, &mut |m, at, _, rows| {
                    let mut p = at;
                    for _ in 0..rows {
                        print::braille_index_row::<D>(&m.mem.bitmap[p..p + stride], dy, &mut cells[..n]);
                        p += stride;
                        dy += 1;
                        if dy == 4 {
                            print::braille_line(&mut cells[..n], out)?;
                            dy = 0;
                        }
                    }
                    Ok(())
                })?;
                if dy != 0 {
                    print::braille_line(&mut cells[..n], out)?;
                }
                Ok(())
            }
            #[cfg(feature = "image")]
            Print::Pnm => {
                print::pnm_header(self.screen, F::MAXVAL, out)?;
                self.strips::<D, _>(state, 0, last, &mut |m, at, _, rows| {
                    let clut = m.clut::<D>();
                    let mut p = at;
                    for _ in 0..rows {
                        print::pnm_index_row::<F, D>(&m.mem.bitmap[p..p + stride], W, clut, out)?;
                        p += stride;
                    }
                    Ok(())
                })?;
                out.write_str(print::PNM_END)?;
                out.write_char('\n')
            }
        }
    }

    /// Pixel rows first ..= last drawn a strip of H pixel rows at a time,
    /// the first not always on a tile row, the last cut at the end; after
    /// each strip, sink. In ping-pong the strips in the two halves of the
    /// bitmap in turn.
    fn strips<const D: u32, E>(&mut self, state: &mut A, first: u16, last: u16, sink: &mut Sink<'_, Self, E>) -> Result<(), E> {
        let s = self.screen;
        let len = Frame::<D, W, H>::LEN;
        let ping_pong = self.ping_pong();
        let items = self.items();
        let status = self.ui.status;
        let pitch = self.pitch();
        let (a, d) = (self.ui.font.ascent(), self.ui.font.descent());
        let line = self.ui.line_tile_rows;
        let end = (last + 1).min(s.height_px);
        let mut y0 = first;
        let mut at = 0;
        while y0 < end {
            let rows = (end - y0).min(H as u16);
            {
                let mut f = Frame::<D, W, H>::strip(&mut self.mem.bitmap[at..at + len], y0 as i32);
                for y in y0 as i32..(y0 + rows) as i32 {
                    let z = zone(s, y);
                    let bg = if D == 8 { 4 * z + 3 } else { 3 };
                    f.fill(y, 0, W as i32 - 1, &Ink::solid(bg));
                }
                let mut t = Strip { f, s };
                let ctx = Ctx {
                    font: self.ui.font,
                    icons: self.ui.icons,
                    focus: self.focus,
                    is_mud: self.is_mud,
                    row: self.row,
                    top: self.top,
                    pitch,
                };
                // the items whose tile rows meet the strip's: the rows of an
                // item, whole tile rows, meet the strip's pixel rows
                let (page_tile_row, end_tile_row) = (y0 / 8, (y0 + rows).div_ceil(8));
                for item in status {
                    if in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        t.item(&ctx, item, false, state);
                    }
                }
                for (k, item) in items.iter().enumerate() {
                    if in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        t.item(&ctx, item, ctx.focus == Some(k), state);
                    }
                }
            }
            sink(self, at, y0, rows)?;
            y0 += rows;
            if ping_pong {
                at = len - at;
            }
        }
        Ok(())
    }
}

/// The zone of pixel row y, by its tile row: status, title, content, back.
fn zone(s: &Screen, y: i32) -> u8 {
    let t = y >> 3;
    if t < s.status_tile_rows as i32 {
        roles::STATUS
    } else if t < (s.status_tile_rows + s.title_tile_rows) as i32 {
        roles::TITLE
    } else if t >= (s.tile_rows() - s.back_tile_rows as u16) as i32 {
        roles::BACK
    } else {
        roles::CONTENT
    }
}

/// The painter of a strip at 4 or 8 bpp: the frame and the screen.
struct Strip<'f, const D: u32, const W: usize, const H: usize> {
    f: Frame<'f, D, W, H>,
    s: &'static Screen,
}

impl<const D: u32, const W: usize, const H: usize> Strip<'_, D, W, H> {
    /// An item into the strip: a picture by the application, into the
    /// frame; the others by the painter.
    fn item<A: App>(&mut self, ctx: &Ctx, item: &Item<A>, focus: bool, state: &mut A) {
        if let Item::Picture { id, .. } = *item {
            state.draw(id, &mut self.f);
        } else {
            draw_item(self, ctx, item, focus, state);
        }
    }

    /// The ink of a text on bar, or on the zone of the row above the
    /// baseline y.
    fn ink(&self, bar: Option<u8>, y: i32) -> Ink {
        let role = match bar {
            Some(r) => r,
            None => zone(self.s, y - 1),
        };
        if D == 8 {
            Ink::aa(4 * role)
        } else if role == roles::INVERTED {
            Ink::aa(4)
        } else if role == roles::EDIT {
            Ink::aa(12)
        } else {
            Ink::aa(0)
        }
    }
}

impl<const D: u32, const W: usize, const H: usize> Paint for Strip<'_, D, W, H> {
    fn width(&self) -> i32 {
        W as i32
    }

    fn glyph(&mut self, x: i32, y: i32, g: &Glyph, bar: Option<u8>) {
        let ink = self.ink(bar, y);
        text::glyph(&mut self.f, x, y, g, &ink);
    }

    fn text(&mut self, font: Font, x: i32, y: i32, s: &str, bar: Option<u8>) {
        let ink = self.ink(bar, y);
        text::text(&mut self.f, font, x, y, s, &ink);
    }

    /// As Canvas::draw_control().
    fn control(&mut self, font: Font, x: i32, y: i32, w: i32, cp: u32, bar: Option<u8>) {
        if let Some(g) = font.glyph(cp) {
            let left = x + (w - g.w as i32) / 2;
            let top = y - w + (w - g.h as i32) / 2;
            let ink = self.ink(bar, y);
            text::glyph(&mut self.f, left - g.x as i32, top + g.y as i32, &g, &ink);
        }
    }

    /// The tiles of the bar at 2 bpp (roles::mark_bar(): a tile more at
    /// each end), a rounded box of radius 8: the focus in the ink of its
    /// corner role, the edit too (at 4 bpp solid, its edge hard); a button
    /// a frame 2 pixels thick in the ink of the zone's text. A bar under 2
    /// tile rows, of a font too small for the menu: not drawn.
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, role: u8) {
        let (mut tx0, mut tx1) = tile_span(x, w, W as i32);
        let (ty0, ty1) = tile_span(y, h, self.s.height_px as i32);
        if tx1 <= tx0 || ty1 - ty0 < 2 {
            return;
        }
        if tx0 > 0 {
            tx0 -= 1;
        }
        if tx1 < self.s.tile_cols() as i32 {
            tx1 += 1;
        }
        let b = RoundBox::new(tx0 * 8, ty0 * 8, (tx1 - tx0) * 8, (ty1 - ty0) * 8, CORNER_8.table());
        if role == roles::BUTTON {
            let ink = self.ink(None, (ty0 + ty1) * 4);
            b.frame(2, CORNER_6.table()).rows(&mut self.f, &ink);
            return;
        }
        let ink = match (D, role) {
            (8, roles::INVERTED) => Ink::aa(4 * roles::INVERTED_CORNER),
            (8, _) => Ink::aa(4 * roles::EDIT_CORNER),
            (_, roles::INVERTED) => Ink::aa(8),
            _ => Ink::solid(15),
        };
        b.rows(&mut self.f, &ink);
    }

    /// A slider as at 2 bpp: the track at the ink's third, the indicator
    /// full; in the slider role, or on a bar in the ink of its text.
    fn slider(&mut self, x: i32, y: i32, w: i32, h: i32, fill: i32, bar: Option<u8>) {
        let base = match bar {
            Some(_) => self.ink(bar, y).base(),
            None if D == 8 => 4 * roles::SLIDER,
            None => 0,
        };
        let (track, marker) = (Ink::solid(base + 2), Ink::solid(base));
        for yy in y..y + h {
            self.f.fill(yy, x, x + w - 1, &track);
            self.f.fill(yy, x, x + fill - 1, &marker);
        }
    }
}
