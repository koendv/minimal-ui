// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui-fonts: the fonts of minimal-ui, a port of `fontconv.py` of mui_2bpp.
//!
//! A 2 bpp anti-aliased bitmap font with only the characters that are
//! needed, in the format the crate reads (format.rs). The glyphs are
//! rendered by FreeType as fontconv.py renders them through Pillow, so the
//! bytes are the same.

pub mod chars;
pub mod fetch;
pub mod format;
pub mod render;
pub mod step;

use format::Glyph;
use render::Font;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a font is made of, as the options of fontconv.py.
pub struct Spec<'a> {
    pub size: u8,
    /// -a, -d: the ascent and descent of the header; None: from the font
    pub ascent: Option<u8>,
    pub descent: Option<u8>,
    /// the axes of a variable font, e.g. [("FILL", 0.0), ("opsz", 20.0)]
    pub axes: &'a [(&'a str, f64)],
}

/// A font made: its bytes, and what was left out.
pub struct Made {
    pub bytes: Vec<u8>,
    pub glyphs: BTreeMap<u16, Glyph>,
    pub ascent: u8,
    pub descent: u8,
    /// beyond 16 bits, or not in the font: left out
    pub left_out: Vec<u32>,
    pub not_in_font: Vec<u32>,
    /// glyphs beyond the ascent or descent of the header
    pub over: Vec<u16>,
    pub names: String,
}

/// The font of path with the characters want, as fontconv.py makes it.
pub fn make(path: &Path, spec: &Spec, want: &BTreeSet<u32>) -> Result<Made, String> {
    let mut font = Font::open(path, spec.size, spec.axes)?;
    let left_out: Vec<u32> = want.iter().copied().filter(|&cp| cp > 0xFFFF).collect();
    let not_in_font: Vec<u32> = want.iter().copied().filter(|&cp| cp <= 0xFFFF && !font.has(cp)).collect();
    let (asc, desc) = font.typo_metrics();
    let mut glyphs = BTreeMap::new();
    for &cp in want.iter().filter(|&&cp| cp <= 0xFFFF && font.has(cp)) {
        glyphs.insert(cp as u16, font.render(cp)?);
    }
    let inked = || glyphs.values().filter(|g: &&Glyph| g.w != 0);
    let ascent = match spec.ascent {
        Some(a) => a as i64,
        None => inked().map(|g| g.y as i64).fold(asc, i64::max),
    };
    let descent = match spec.descent {
        Some(d) => d as i64,
        None => inked().map(|g| g.h as i64 - g.y as i64).fold(desc, i64::max),
    };
    if !(0..128).contains(&ascent) || !(0..128).contains(&descent) {
        return Err("ascent and descent 0..127".into());
    }
    let over =
        glyphs.iter().filter(|(_, g)| g.w != 0 && (g.y as i64 > ascent || g.h as i64 - g.y as i64 > descent)).map(|(&cp, _)| cp).collect();
    let bytes = format::build(&glyphs, spec.size, ascent as u8, descent as u8)?;
    assert_eq!(format::decode(&bytes), glyphs);
    Ok(Made { bytes, glyphs, ascent: ascent as u8, descent: descent as u8, left_out, not_in_font, over, names: font.names() })
}

/// The font as Rust source: `pub static NAME: [u8; N]`, with a comment of
/// lines (the font, its license, the command) and a line per glyph.
pub fn to_rust(name: &str, made: &Made, info: &[String]) -> String {
    let mut s = String::new();
    for line in info {
        s += &format!("// {line}\n");
    }
    s += &format!("\npub static {name}: [u8; {}] = [\n", made.bytes.len());
    s += "    // format, size, ascent, descent, max advance, 0, glyph count\n    ";
    s += &hex(&made.bytes[..format::HEADER]);
    s += "\n    // index: code point, offset\n";
    let cps: Vec<u16> = made.glyphs.keys().copied().collect();
    for (k, cp) in cps.iter().enumerate() {
        let e = format::HEADER + format::ENTRY * k;
        s += &format!("    {} // U+{cp:04X} {}\n", hex(&made.bytes[e..e + format::ENTRY]), show(*cp));
    }
    for (k, cp) in cps.iter().enumerate() {
        let e = format::HEADER + format::ENTRY * k;
        let off = |e: usize| made.bytes[e + 2] as usize | (made.bytes[e + 3] as usize) << 8 | (made.bytes[e + 4] as usize) << 16;
        let end = if k + 1 == cps.len() { made.bytes.len() } else { off(e + format::ENTRY) };
        let g = &made.glyphs[cp];
        s += &format!("    // U+{cp:04X} {}  {}x{} x {} y {} advance {}\n", show(*cp), g.w, g.h, g.x, g.y, g.advance);
        for chunk in made.bytes[off(e)..end].chunks(16) {
            s += &format!("    {}\n", hex(chunk));
        }
    }
    s += "];\n";
    s
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("0x{v:02x},")).collect::<Vec<_>>().join(" ")
}

/// The character in a comment; not the private use area or controls.
fn show(cp: u16) -> String {
    match char::from_u32(cp as u32) {
        Some(c) if !c.is_control() && !(0xE000..0xF900).contains(&cp) => c.to_string(),
        _ => String::new(),
    }
}
