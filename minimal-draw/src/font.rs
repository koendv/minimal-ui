// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A 2 bpp anti-aliased font, made by minimal-ui-fonts (the format of mui_2bpp).
//! The one font type of minimal-draw and minimal-ui, which re-exports it;
//! `decode` open to the crate, for [`crate::text`].
//!
//! header, 8 bytes: format 1, pixel size, ascent, descent, the largest
//! advance, 0, glyph count (16 bits, little-endian).
//! index, 5 bytes per glyph, in code point order: code point (16 bits),
//! offset (24 bits).
//! glyph: w, h, x (signed), y (signed, rows above the baseline), advance,
//! then w * h pixels of 2 bits, 4 to a byte, the first in bits 7:6.

const HEADER: usize = 8;
const ENTRY: usize = 5;

#[derive(Clone, Copy)]
pub struct Font(pub &'static [u8]);

/// A glyph: its bitmap and its place from the pen.
#[derive(Clone, Copy)]
pub struct Glyph {
    pub w: u8,
    pub h: u8,
    pub x: i8,
    pub y: i8,
    pub advance: u8,
    px: &'static [u8],
}

impl Glyph {
    /// The level 0..3 of pixel k, row by row.
    pub fn level(&self, k: usize) -> u8 {
        (self.px[k >> 2] >> (6 - 2 * (k & 3))) & 3
    }
}

impl Font {
    pub const fn size(&self) -> u8 {
        self.0[1]
    }
    /// pixels above the baseline
    pub const fn ascent(&self) -> i32 {
        self.0[2] as i32
    }
    /// pixels below the baseline, positive
    pub const fn descent(&self) -> i32 {
        self.0[3] as i32
    }
    pub const fn max_advance(&self) -> u8 {
        self.0[4]
    }
    const fn count(&self) -> usize {
        self.0[6] as usize | (self.0[7] as usize) << 8
    }

    /// The offset of the glyph of code point cp, by a binary search of the
    /// index.
    const fn find(&self, cp: u32) -> Option<usize> {
        let f = self.0;
        let (mut lo, mut hi) = (0, self.count());
        while lo < hi {
            let mid = (lo + hi) / 2;
            let e = HEADER + mid * ENTRY;
            let c = f[e] as u32 | (f[e + 1] as u32) << 8;
            if c == cp {
                return Some(f[e + 2] as usize | (f[e + 3] as usize) << 8 | (f[e + 4] as usize) << 16);
            }
            if c < cp {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        None
    }

    /// The glyph of code point cp.
    pub fn glyph(&self, cp: u32) -> Option<Glyph> {
        let f = self.0;
        let off = self.find(cp)?;
        let (w, h) = (f[off], f[off + 1]);
        let n = (w as usize * h as usize).div_ceil(4);
        Some(Glyph { w, h, x: f[off + 2] as i8, y: f[off + 3] as i8, advance: f[off + 4], px: &f[off + 5..off + 5 + n] })
    }

    /// The width, x offset and advance of the glyph of cp.
    const fn metrics(&self, cp: u32) -> Option<(u8, i8, u8)> {
        match self.find(cp) {
            Some(off) => Some((self.0[off], self.0[off + 2] as i8, self.0[off + 4])),
            None => None,
        }
    }

    /// The width of a text, as u8g2: the advances, but of the last glyph
    /// its x offset and width. Characters not in the font count nothing.
    /// A const fn: check() measures the texts of the forms with it.
    pub const fn text_width(&self, s: &str) -> i32 {
        let b = s.as_bytes();
        let (mut i, mut w) = (0, 0);
        let mut last = None;
        while i < b.len() {
            let (cp, n) = decode(b, i);
            i += n;
            if let Some(m) = self.metrics(cp) {
                w += m.2 as i32;
                last = Some(m);
            }
        }
        match last {
            Some((gw, gx, adv)) if gw != 0 => w - adv as i32 + gx as i32 + gw as i32,
            _ => w,
        }
    }

    /// The widest of the glyphs of s, each as a text of its own: an icon.
    pub const fn widest_glyph(&self, s: &str) -> i32 {
        let b = s.as_bytes();
        let (mut i, mut w) = (0, 0);
        while i < b.len() {
            let (cp, n) = decode(b, i);
            i += n;
            if let Some((gw, gx, adv)) = self.metrics(cp) {
                let g = if gw != 0 { gx as i32 + gw as i32 } else { adv as i32 };
                if g > w {
                    w = g;
                }
            }
        }
        w
    }
}

/// The code point at byte i of UTF-8 text, and its length in bytes.
pub(crate) const fn decode(b: &[u8], i: usize) -> (u32, usize) {
    let c = b[i] as u32;
    if c < 0x80 {
        (c, 1)
    } else if c < 0xE0 {
        ((c & 0x1F) << 6 | (b[i + 1] as u32 & 0x3F), 2)
    } else if c < 0xF0 {
        ((c & 0x0F) << 12 | (b[i + 1] as u32 & 0x3F) << 6 | (b[i + 2] as u32 & 0x3F), 3)
    } else {
        ((c & 0x07) << 18 | (b[i + 1] as u32 & 0x3F) << 12 | (b[i + 2] as u32 & 0x3F) << 6 | (b[i + 3] as u32 & 0x3F), 4)
    }
}
