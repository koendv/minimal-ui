// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The clut and the colour expansion, as clut_dma computes it:
//!   idx  = the nibble of the tile in the tile map
//!   pix  = clut\[idx\]\[code\]
//! sent to the display in its pixel format (PixelFormat): RGB444, 2 pixels
//! in 3 bytes: R0G0 B0R1 G1B1, by the 24 bytes of the palette of the tile
//! (expand_row_444()); RGB565, a pixel in 2 bytes, big endian, by the 64
//! bytes of the palette of the tile (expand_row_565()). The two expansions
//! are not generic: compiled in this crate, at its opt-level; a firmware
//! links the one of its format alone.

mod sealed {
    pub trait Sealed {}
}

/// The pixel format to the display, a type: the code of one format alone
/// in the firmware. Sealed: the formats are those of the crate.
pub trait PixelFormat: sealed::Sealed {
    /// COLMOD, the pixel format of the controller
    const COLMOD: u8;
    /// bytes of two pixels
    const PAIR_BYTES: usize;
    /// the largest value of a colour component, the maxval of the PNM
    const MAXVAL: u16;
    /// One pixel row of the bitmap to this format in out, the map entry of
    /// its first tile at nibble first_tile of map; the bytes written.
    fn expand_row(row: &[u8], map: &[u8], first_tile: usize, clut: &Clut, out: &mut [u8]) -> usize;
    /// The red, green, blue of a colour of the clut.
    fn rgb(c: u16) -> [u16; 3];
    /// One pixel row of CLUT indices, BPP bits a pixel (4 or 8; at 4 the
    /// left pixel in the high nibble), width pixels (even), to this format
    /// in out, each index's colour from clut; the bytes written.
    fn expand_index_row<const BPP: u32>(row: &[u8], width: usize, clut: &[u16], out: &mut [u8]) -> usize;
}

/// RGB444: 12 bits a pixel, 2 pixels in 3 bytes; COLMOD 0x03.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rgb444;

impl sealed::Sealed for Rgb444 {}

impl PixelFormat for Rgb444 {
    const COLMOD: u8 = 0x03;
    const PAIR_BYTES: usize = 3;
    const MAXVAL: u16 = 15;
    #[inline]
    fn expand_row(row: &[u8], map: &[u8], first_tile: usize, clut: &Clut, out: &mut [u8]) -> usize {
        expand_row_444(row, map, first_tile, clut, out)
    }
    fn rgb(c: u16) -> [u16; 3] {
        [(c >> 8) & 15, (c >> 4) & 15, c & 15]
    }
    /// Two pixels in 3 bytes, R0G0 B0R1 G1B1, as expand_row_444().
    // not inlined: in the menu's update() the speed of the loop would depend
    // on the code around it (8 bpp on the Cortex-M1: 72 to 77 ms a screen)
    #[inline(never)]
    fn expand_index_row<const BPP: u32>(row: &[u8], width: usize, clut: &[u16], out: &mut [u8]) -> usize {
        // a pixel pair a step: its byte (4 bpp) or its two bytes (8 bpp);
        // the row and the output cut to their lengths once, so the indices
        // in the loop need no check
        let n = width / 2;
        let row = &row[..if BPP == 8 { 2 * n } else { n }];
        let out = &mut out[..3 * n];
        let mut j = 0;
        while j < n {
            let (i0, i1) = if BPP == 8 { (row[2 * j], row[2 * j + 1]) } else { (row[j] >> 4, row[j] & 15) };
            let (c0, c1) = (clut[i0 as usize] & 0x0FFF, clut[i1 as usize] & 0x0FFF);
            out[3 * j] = (c0 >> 4) as u8;
            out[3 * j + 1] = ((c0 & 0x0F) << 4 | c1 >> 8) as u8;
            out[3 * j + 2] = c1 as u8;
            j += 1;
        }
        3 * n
    }
}

/// RGB565: 16 bits a pixel, big endian; COLMOD 0x55. All three
/// controllers; the only format of the ILI9341 on SPI.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rgb565;

impl sealed::Sealed for Rgb565 {}

impl PixelFormat for Rgb565 {
    const COLMOD: u8 = 0x55;
    const PAIR_BYTES: usize = 4;
    const MAXVAL: u16 = 255;
    #[inline]
    fn expand_row(row: &[u8], map: &[u8], first_tile: usize, clut: &Clut, out: &mut [u8]) -> usize {
        expand_row_565(row, map, first_tile, clut, out)
    }
    /// 5 and 6 bits widened to 8: the high bits repeated below.
    fn rgb(c: u16) -> [u16; 3] {
        let (r, g, b) = (c >> 11, (c >> 5) & 63, c & 31);
        [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
    }
    /// A pixel in 2 bytes, big endian, as expand_row_565().
    #[inline(never)]
    fn expand_index_row<const BPP: u32>(row: &[u8], width: usize, clut: &[u16], out: &mut [u8]) -> usize {
        // the row and the output cut to their lengths once, as RGB444's
        let row = &row[..if BPP == 8 { width } else { width.div_ceil(2) }];
        let out = &mut out[..2 * width];
        let mut x = 0;
        while x < width {
            let i = if BPP == 8 {
                row[x]
            } else if x & 1 == 0 {
                row[x >> 1] >> 4
            } else {
                row[x >> 1] & 15
            };
            let [a, b] = clut[i as usize].to_be_bytes();
            out[2 * x] = a;
            out[2 * x + 1] = b;
            x += 1;
        }
        2 * width
    }
}

/// 16 entries of 4 colours, one per code: the background, the blends at
/// a third and two thirds, the foreground. In memory, little endian, the
/// clut of clut_dma: the colour of code c is halfword c of the entry.
pub type Clut = [[u16; 4]; 16];

/// The nibble of a tile in the tile map: an even tile in the low bits.
pub fn get_nibble(map: &[u8], tile: usize) -> u8 {
    let b = map[tile >> 1];
    if tile & 1 != 0 { b >> 4 } else { b & 0x0F }
}

/// The colour of code 0..3 in a clut entry.
pub const fn color(entry: &[u16; 4], code: u8) -> u16 {
    entry[(code & 3) as usize]
}

/// The bytes to the ST7789 for two pixels of a palette: a pair of codes c0,
/// c1 is a nibble n = c0 << 2 | c1; byte 0 (R0 G0) depends on c0 alone,
/// byte 1 (B0 R1) on both, byte 2 (G1 B1) on c1 alone: [0..4] byte 0 by
/// c0, [4..20] byte 1 by n, [20..24] byte 2 by c1. Computed from the clut
/// entry of the palette.
fn palette(entry: &[u16; 4], p: &mut [u8; 24]) {
    let mut v = [0u16; 4];
    for (c, x) in v.iter_mut().enumerate() {
        *x = color(entry, c as u8) & 0x0FFF;
    }
    for c in 0..4 {
        p[c] = (v[c] >> 4) as u8;
        p[20 + c] = v[c] as u8;
        for d in 0..4 {
            p[4 + (c << 2 | d)] = ((v[c] & 0x0F) << 4 | v[d] >> 8) as u8;
        }
    }
}

/// One pixel row of the bitmap, 2 bytes a tile, to RGB444 in out, the map
/// entry of its first tile at nibble first_tile of map, as clut_dma reads
/// the map; the bytes written. By the 24 bytes of a palette, computed
/// when the palette of a tile is not that of the tile before: a few times a
/// row. Measured on the ESP32 at 160 MHz, opt-level 3, the colours of a
/// whole screen: 5.2 ms (8.0 before the loop by tile); by a table of all
/// palettes in flash 13.3 ms (its reads through the flash cache).
pub fn expand_row_444(row: &[u8], map: &[u8], first_tile: usize, clut: &Clut, out: &mut [u8]) -> usize {
    let cols = row.len() / 2;
    // the lengths taken once, so the loop below has no bounds checks
    // (measured on the STM32G0: a whole screen 49.2 to 46 ms)
    let out = &mut out[..12 * cols];
    let map = &map[first_tile / 2..(first_tile + cols).div_ceil(2)];
    let first_tile = first_tile & 1;
    let mut p = [0u8; 24];
    let mut last = 16; // no palette yet
    // by tile: 12 bytes of out and 2 of row, each index inside its chunk,
    // so the compiler checks no bounds in the loop. A tile, its palette
    // unchanged, on the STM32G0 (thumbv6m): 136 instructions with 11 bounds
    // checks by an index pos into out, 90 with 1 (the map) by tile
    for (t, (o, r)) in out.chunks_exact_mut(12).zip(row.chunks_exact(2)).enumerate() {
        let idx = get_nibble(map, first_tile + t) as usize;
        if idx != last {
            palette(&clut[idx], &mut p);
            last = idx;
        }
        for (k, n) in [r[0] >> 4, r[0] & 15, r[1] >> 4, r[1] & 15].into_iter().enumerate() {
            let n = n as usize;
            o[3 * k] = p[n >> 2];
            o[3 * k + 1] = p[4 + n];
            o[3 * k + 2] = p[20 + (n & 3)];
        }
    }
    12 * cols
}

/// The bytes to the display in RGB565 for two pixels of a palette: entry n
/// = c0 << 2 | c1 of the pair of codes, 4 bytes, the colour of c0 then of
/// c1, each big endian. Computed from the clut entry of the palette.
fn palette_565(entry: &[u16; 4], p: &mut [[u8; 4]; 16]) {
    for (n, e) in p.iter_mut().enumerate() {
        let [a, b] = color(entry, (n >> 2) as u8).to_be_bytes();
        let [c, d] = color(entry, (n & 3) as u8).to_be_bytes();
        *e = [a, b, c, d];
    }
}

/// One pixel row of the bitmap, 2 bytes a tile, to RGB565 in out, the map
/// entry of its first tile at nibble first_tile of map; the bytes written. As expand_row_444(): a palette computed when the
/// palette of a tile is not that of the tile before; per nibble the 4 bytes
/// of its entry.
pub fn expand_row_565(row: &[u8], map: &[u8], first_tile: usize, clut: &Clut, out: &mut [u8]) -> usize {
    let cols = row.len() / 2;
    // the lengths taken once, so the loop below has no bounds checks
    let out = &mut out[..16 * cols];
    let map = &map[first_tile / 2..(first_tile + cols).div_ceil(2)];
    let first_tile = first_tile & 1;
    let mut pos = 0;
    let mut p = [[0u8; 4]; 16];
    let mut last = 16; // no palette yet
    for t in 0..cols {
        let idx = get_nibble(map, first_tile + t) as usize;
        if idx != last {
            palette_565(&clut[idx], &mut p);
            last = idx;
        }
        for &b in &row[2 * t..2 * t + 2] {
            for n in [b >> 4, b & 0x0F] {
                let e = &p[n as usize];
                out[pos] = e[0];
                out[pos + 1] = e[1];
                out[pos + 2] = e[2];
                out[pos + 3] = e[3];
                pos += 4;
            }
        }
    }
    pos
}
