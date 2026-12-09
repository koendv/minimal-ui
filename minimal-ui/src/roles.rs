// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The roles: each tile takes the colours of its role, a clut entry, from
//! the tile map. The screen is in zones of roles by tile rows (status,
//! title, content, back); a bar of a field takes the role of the focus, the
//! edit or a button, with rounded corners in a corner role of its own. As
//! mui_2bpp (u8g2.h, u8g2_2bpp.c).

use crate::canvas::Canvas;
use crate::screen::{Screen, set_nibble};

pub const CONTENT: u8 = 0;
pub const TITLE: u8 = 1;
pub const BACK: u8 = 2;
pub const STATUS: u8 = 3;
/// the field with the focus
pub const INVERTED: u8 = 4;
/// a value being edited
pub const EDIT: u8 = 5;
pub const BUTTON: u8 = 6;
/// the bar of a bar field: 4 colours of its own
pub const SLIDER: u8 = 7;
/// the rounded corners of the bars: the bar colour on the screen colour
pub const INVERTED_CORNER: u8 = 8;
pub const EDIT_CORNER: u8 = 9;
pub const BUTTON_CORNER: u8 = 10;
pub const COUNT: u8 = 11;

/// The tile map of the zones, for the tile rows of the pass: each tile row
/// the role of its zone. The map holds the tile rows of the bitmap, from
/// `c.buf_tile_row`, as the bitmap.
pub fn reset_map(map: &mut [u8], c: &Canvas) {
    let s = c.screen();
    for tile_row in c.page_tile_row..c.end_tile_row {
        let role = if tile_row < s.status_tile_rows as u16 {
            STATUS
        } else if tile_row < (s.status_tile_rows + s.title_tile_rows) as u16 {
            TITLE
        } else if tile_row >= s.tile_rows() - s.back_tile_rows as u16 {
            BACK
        } else {
            CONTENT
        };
        for tx in 0..s.tile_cols() as i32 {
            if let Some(t) = c.map_tile(tx, tile_row as i32) {
                set_nibble(map, t, role);
            }
        }
    }
}

/// The tiles of a span; the edges round outward to tile edges, but a pixel
/// of overhang is ignored (the padding of a bar of mui). Also for check().
pub(crate) const fn tile_span(a: i32, len: i32, lim: i32) -> (i32, i32) {
    let a0 = if a > 0 { a } else { 0 };
    let a1 = if a + len < lim { a + len } else { lim };
    ((a0 + 1) / 8, (a1 + 6) / 8)
}

/// The tile rows the tiles of pixel rows y .. y+h-1 take; None if none.
pub fn tile_rows(s: &Screen, y: i32, h: i32) -> Option<(u16, u16)> {
    let (t0, t1) = tile_span(y, h, s.height_px as i32);
    if t1 <= t0 { None } else { Some((t0 as u16, (t1 - 1) as u16)) }
}

/// The tiles of a rectangle take role; in the tile rows of the pass.
pub fn mark_tiles(map: &mut [u8], c: &Canvas, x: i32, y: i32, w: i32, h: i32, role: u8) {
    let s = c.screen();
    let (tx0, tx1) = tile_span(x, w, s.width_px as i32);
    let (ty0, ty1) = tile_span(y, h, s.height_px as i32);
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if let Some(t) = c.map_tile(tx, ty) {
                set_nibble(map, t, role);
            }
        }
    }
}

/// The bar of a field: as mark_tiles(), with rounded corners for the
/// focus, edit and button roles: the bar a tile wider at each end, its
/// four corner tiles in the corner role (role + 4), a corner glyph in each.
pub fn mark_bar(map: &mut [u8], c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, role: u8) {
    let s = *c.screen();
    let (mut tx0, mut tx1) = tile_span(x, w, s.width_px as i32);
    let (ty0, ty1) = tile_span(y, h, s.height_px as i32);
    if tx1 <= tx0 || ty1 - ty0 < 2 || !(role == INVERTED || role == EDIT || role == BUTTON) {
        mark_tiles(map, c, x, y, w, h, role);
        return;
    }
    let corner = role + 4;
    let cols = s.tile_cols() as i32;
    if tx0 > 0 {
        tx0 -= 1;
    }
    if tx1 < cols {
        tx1 += 1;
    }
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            // the corners by the whole bar, the tiles of the pass written
            let edge = (ty == ty0 || ty == ty1 - 1) && (tx == tx0 || tx == tx1 - 1);
            if let Some(t) = c.map_tile(tx, ty) {
                set_nibble(map, t, if edge { corner } else { role });
            }
        }
    }
    c.draw_tile_glyph(tx0, ty0, &CORNERS[UPPER_LEFT]);
    c.draw_tile_glyph(tx1 - 1, ty0, &CORNERS[UPPER_RIGHT]);
    c.draw_tile_glyph(tx0, ty1 - 1, &CORNERS[LOWER_LEFT]);
    c.draw_tile_glyph(tx1 - 1, ty1 - 1, &CORNERS[LOWER_RIGHT]);
}

pub const UPPER_LEFT: usize = 0;
pub const UPPER_RIGHT: usize = 1;
pub const LOWER_LEFT: usize = 2;
pub const LOWER_RIGHT: usize = 3;

/// The four corner glyphs, 8x8 at 2 bpp: the quarter discs of radius 7
/// that u8g2_DrawDisc() of mui_2bpp draws in the corner tiles, its centre
/// on the inner corner pixel of the tile, anti-aliased by coverage:
/// level 3, 2, 1 where 9 (dx^2 + dy^2) < (3r - 1)^2, (3r)^2, (3r + 1)^2.
/// Computed by the compiler; 64 bytes in flash.
pub const CORNERS: [[u8; 16]; 4] = corners();

const fn disc_level(dx: i32, dy: i32) -> u8 {
    let s = 9 * (dx * dx + dy * dy);
    let r3 = 3 * 7;
    if s < (r3 - 1) * (r3 - 1) {
        3
    } else if s < r3 * r3 {
        2
    } else if s < (r3 + 1) * (r3 + 1) {
        1
    } else {
        0
    }
}

const fn corners() -> [[u8; 16]; 4] {
    let mut out = [[0u8; 16]; 4];
    let mut c = 0;
    while c < 4 {
        let mut i = 0;
        while i < 8 {
            let mut j = 0;
            while j < 8 {
                // the distance from the centre: the inner corner pixel
                let dx = if c == UPPER_LEFT || c == LOWER_LEFT { 7 - j } else { j };
                let dy = if c == UPPER_LEFT || c == UPPER_RIGHT { 7 - i } else { i };
                let k = (i * 8 + j) as usize;
                out[c][k >> 2] |= disc_level(dx, dy) << (6 - 2 * (k & 3));
                j += 1;
            }
            i += 1;
        }
        c += 1;
    }
    out
}
