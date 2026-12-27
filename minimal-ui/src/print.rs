// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The screen as text: braille, 2 x 4 pixels a character, a dot where the
//! pixel is not the background (code 0), but in the bars of the focus, the
//! edit and the buttons inverted, as u8g2 inverts a bar: the bar a block of
//! dots, its text cut out; or a PNM bitmap, P3, the maxval of the pixel
//! format (RGB444: 15), the values the display gets. For the console: remote support, and
//! the preview on the PC. The bitmap comes a pass of tile rows at a time.

#[cfg(feature = "image")]
use crate::clut::{Clut, PixelFormat, color};
#[cfg(feature = "view")]
use crate::roles;
use crate::screen::{Screen, get_code, get_nibble};
#[cfg(feature = "image")]
use crate::ui::{Base, number};
use core::fmt::{Result, Write};

/// The bit of dot (x, y) of a braille character, U+2800 + the bits: dots
/// 1-3 the left column, bits 0-2; dots 4-6 the right column, bits 3-5; the
/// bottom row dots 7 and 8, bits 6 and 7 (Unicode, Braille Patterns).
#[cfg(feature = "view")]
const fn braille_bit(x: usize, y: usize) -> usize {
    if y < 3 { y + 3 * x } else { 6 + x }
}

/// The pixel_rows pixel rows of a pass (a multiple of 4), from the bitmap,
/// whose first tile row is tile row map_tile_row of the tile map, as braille: a line per 4 pixel rows, blank cells at the end
/// left out.
#[cfg(feature = "view")]
pub fn braille(bitmap: &[u8], map: &[u8], s: &Screen, map_tile_row: u16, pixel_rows: usize, out: &mut dyn Write) -> Result {
    let cols = s.tile_cols() as usize;
    let stride = s.stride_bytes();
    let w = s.width_px as usize;
    for y0 in (0..pixel_rows).step_by(4) {
        let mut cells = [0u8; 160];
        let n = w.div_ceil(2).min(cells.len());
        for (cx, cell) in cells.iter_mut().enumerate().take(n) {
            for dy in 0..4 {
                let y = y0 + dy;
                if y >= pixel_rows {
                    break;
                }
                for dx in 0..2 {
                    let x = cx * 2 + dx;
                    let code = get_code(&bitmap[y * stride..], x);
                    let role = get_nibble(map, (map_tile_row as usize + y / 8) * cols + x / 8);
                    let bar = matches!(role, roles::INVERTED | roles::EDIT | roles::BUTTON);
                    if (!bar && code != 0) || (bar && code < 2) {
                        *cell |= 1 << braille_bit(dx, dy);
                    }
                }
            }
        }
        let end = cells[..n].iter().rposition(|&c| c != 0).map_or(0, |i| i + 1);
        for &c in &cells[..end] {
            out.write_char(char::from_u32(0x2800 + c as u32).unwrap_or(' '))?;
        }
        out.write_char('\n')?;
    }
    Ok(())
}

/// Pixel row dy (0 to 3) of a braille line at 4 or 8 bpp, CLUT indices,
/// into the cells, a cell 2 pixels: a dot where the level is 2/3 or full,
/// none for 0 and 1/3. A role's codes 3 to 0 at its entries 4r to 4r + 3
/// (clut_4(), clut_8()): a dot where the index modulo 4 is below 2.
#[cfg(feature = "view")]
pub fn braille_index_row<const BPP: u32>(row: &[u8], dy: usize, cells: &mut [u8]) {
    let w = minimal_draw::ink::width::<BPP>(row.len());
    for x in 0..w.min(2 * cells.len()) {
        if minimal_draw::ink::get::<BPP>(row, x) & 2 == 0 {
            cells[x >> 1] |= 1 << braille_bit(x & 1, dy);
        }
    }
}

/// The cells as a braille line, blank cells at the end left out; the
/// cells cleared.
#[cfg(feature = "view")]
pub fn braille_line(cells: &mut [u8], out: &mut dyn Write) -> Result {
    let end = cells.iter().rposition(|&c| c != 0).map_or(0, |i| i + 1);
    for &c in &cells[..end] {
        out.write_char(char::from_u32(0x2800 + c as u32).unwrap_or(' '))?;
    }
    cells.fill(0);
    out.write_char('\n')
}

/// The frame before and after a PNM bitmap, to cut it from a console log.
#[cfg(feature = "image")]
pub const PNM_BEGIN: &str = "-- screen pnm --";
#[cfg(feature = "image")]
pub const PNM_END: &str = "-- end --";

/// The header of the PNM bitmap of the screen: P3, maxval that of the
/// pixel format (PixelFormat::MAXVAL).
#[cfg(feature = "image")]
pub fn pnm_header(s: &Screen, maxval: u16, out: &mut dyn Write) -> Result {
    let mut buf = [0; 10];
    out.write_str(PNM_BEGIN)?;
    out.write_str("\nP3\n")?;
    out.write_str(number(s.width_px as u32, Base::Dec, 1, &mut buf))?;
    out.write_char(' ')?;
    out.write_str(number(s.height_px as u32, Base::Dec, 1, &mut buf))?;
    out.write_char('\n')?;
    out.write_str(number(maxval as u32, Base::Dec, 1, &mut buf))?;
    out.write_char('\n')
}

/// The characters of v and its space.
#[cfg(feature = "image")]
fn width(v: u16) -> usize {
    match v {
        0..=9 => 2,
        10..=99 => 3,
        100..=999 => 4,
        _ => 6,
    }
}

/// Tile rows page_tile_row .. end_tile_row of a pass, from the bitmap and the
/// tile map that start at tile row buf_tile_row, as PNM values, lines of at
/// most 70 characters: each pixel's colour from the clut, by its code and
/// the palette of its tile, not by the expansion; the values by the pixel
/// format F, as the display gets them.
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "image")]
pub fn pnm_rows<F: PixelFormat>(
    bitmap: &[u8],
    map: &[u8],
    clut: &Clut,
    s: &Screen,
    buf_tile_row: u16,
    page_tile_row: u16,
    end_tile_row: u16,
    out: &mut dyn Write,
) -> Result {
    let cols = s.tile_cols() as usize;
    let stride = s.stride_bytes();
    // the widest value: "15 " is 3 characters, "255 " 4
    let widest = width(F::MAXVAL);
    for tile_row in (page_tile_row - buf_tile_row) as usize..(end_tile_row - buf_tile_row) as usize {
        for pixel_row in 0..8 {
            let start = (tile_row * 8 + pixel_row) * stride;
            let row = &bitmap[start..start + stride];
            let mut col = 0;
            for x in 0..s.width_px as usize {
                let palette = &clut[get_nibble(map, tile_row * cols + x / 8) as usize];
                for v in F::rgb(color(palette, get_code(row, x))) {
                    // a new line before 70 characters, counted as the widest value
                    if col + widest > 70 {
                        out.write_char('\n')?;
                        col = 0;
                    }
                    out.write_str(number(v as u32, Base::Dec, 1, &mut [0; 10]))?;
                    out.write_char(' ')?;
                    col += width(v);
                }
            }
            out.write_char('\n')?;
        }
    }
    Ok(())
}

/// A pixel row at 4 or 8 bpp, CLUT indices, as PNM values, as pnm_rows():
/// each pixel's colour from the CLUT, the values by the pixel format F.
#[cfg(feature = "image")]
pub fn pnm_index_row<F: PixelFormat, const BPP: u32>(row: &[u8], width_px: usize, clut: &[u16], out: &mut dyn Write) -> Result {
    let widest = width(F::MAXVAL);
    let mut col = 0;
    for x in 0..width_px {
        for v in F::rgb(clut[minimal_draw::ink::get::<BPP>(row, x) as usize]) {
            // a new line before 70 characters, counted as the widest value
            if col + widest > 70 {
                out.write_char('\n')?;
                col = 0;
            }
            out.write_str(number(v as u32, Base::Dec, 1, &mut [0; 10]))?;
            out.write_char(' ')?;
            col += width(v);
        }
    }
    out.write_char('\n')
}
