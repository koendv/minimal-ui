// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The font format of mui_2bpp (`tools/fontconv.py`), which the crate reads.
//!
//! Multi-byte fields little-endian.
//!
//! header, 8 bytes: format 1, pixel size, ascent, descent, the largest
//! advance, 0, glyph count (16 bits).
//! index, 5 bytes per glyph, in code point order: code point (16 bits),
//! offset of the glyph from the start of the font (24 bits).
//! glyph: w, h, x (signed), y (signed, rows above the baseline), advance,
//! then w * h pixels of 2 bits, 4 to a byte, the first in bits 7:6, rows not
//! padded.

use std::collections::BTreeMap;

pub const FORMAT_RAW2: u8 = 1;
pub const HEADER: usize = 8;
pub const ENTRY: usize = 5;

/// A glyph: the bitmap and its place from the pen; levels 0..3, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub w: u8,
    pub h: u8,
    pub x: i8,
    pub y: i8,
    pub advance: u8,
    pub levels: Vec<u8>,
}

/// 4 pixels to a byte, the first in bits 7:6.
pub fn pack(levels: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; levels.len().div_ceil(4)];
    for (i, &v) in levels.iter().enumerate() {
        out[i / 4] |= v << (6 - 2 * (i % 4));
    }
    out
}

/// The font as bytes.
pub fn build(glyphs: &BTreeMap<u16, Glyph>, size: u8, ascent: u8, descent: u8) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    let mut offsets = Vec::new();
    let start = HEADER + ENTRY * glyphs.len();
    for g in glyphs.values() {
        offsets.push(start + body.len());
        body.extend_from_slice(&[g.w, g.h, g.x as u8, g.y as u8, g.advance]);
        body.extend_from_slice(&pack(&g.levels));
    }
    let maxadv = glyphs.values().map(|g| g.advance).max().unwrap_or(0);
    let n = glyphs.len();
    if n > 0xFFFF {
        return Err("more than 65535 glyphs".into());
    }
    let mut out = vec![FORMAT_RAW2, size, ascent, descent, maxadv, 0, n as u8, (n >> 8) as u8];
    for (&cp, &off) in glyphs.keys().zip(&offsets) {
        if off >= 1 << 24 {
            return Err("font larger than 16 MB".into());
        }
        out.extend_from_slice(&[cp as u8, (cp >> 8) as u8, off as u8, (off >> 8) as u8, (off >> 16) as u8]);
    }
    out.extend_from_slice(&body);
    Ok(out)
}

/// The glyphs of a font in this format, read back: the check of build().
pub fn decode(font: &[u8]) -> BTreeMap<u16, Glyph> {
    assert_eq!(font[0], FORMAT_RAW2);
    let count = font[6] as usize | (font[7] as usize) << 8;
    let mut out = BTreeMap::new();
    for k in 0..count {
        let e = HEADER + ENTRY * k;
        let cp = font[e] as u16 | (font[e + 1] as u16) << 8;
        let off = font[e + 2] as usize | (font[e + 3] as usize) << 8 | (font[e + 4] as usize) << 16;
        let (w, h) = (font[off], font[off + 1]);
        let n = w as usize * h as usize;
        let px = &font[off + 5..off + 5 + n.div_ceil(4)];
        let levels = (0..n).map(|i| (px[i / 4] >> (6 - 2 * (i % 4))) & 3).collect();
        out.insert(cp, Glyph { w, h, x: font[off + 2] as i8, y: font[off + 3] as i8, advance: font[off + 4], levels });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut g = BTreeMap::new();
        g.insert(0x41, Glyph { w: 3, h: 2, x: -1, y: 5, advance: 7, levels: vec![0, 1, 2, 3, 2, 1] });
        g.insert(0x20, Glyph { w: 0, h: 0, x: 0, y: 0, advance: 4, levels: vec![] });
        let f = build(&g, 24, 24, 6).unwrap();
        assert_eq!(decode(&f), g);
        assert_eq!(&f[..8], &[1, 24, 24, 6, 7, 0, 2, 0]);
    }
}
