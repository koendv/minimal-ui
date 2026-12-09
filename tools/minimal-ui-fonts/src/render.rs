// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Glyphs rendered with FreeType, as `fontconv.py` of mui_2bpp renders them
//! through Pillow: hinted (FT_LOAD_DEFAULT), anti-aliased, the coverage
//! rounded to 4 levels, (g * 3 + 127) / 255; the bitmap cropped to its
//! pixels that are not 0; the advance the rounded advance of the glyph.

use crate::format::Glyph;
use freetype::face::LoadFlag;
use freetype::{Face, Library, RenderMode};
use std::path::Path;

/// A face at a pixel size, with the axes of a variable font set.
pub struct Font {
    _lib: Library,
    face: Face,
    pub size: u8,
}

/// Python's round(): half to even.
pub fn round_half_even(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 && (r as i64) % 2 != 0 { (r - x.signum()) as i64 } else { r as i64 }
}

impl Font {
    /// The face of path at size pixels; axes: (tag, value) of a variable
    /// font, e.g. ("FILL", 0.0), ("opsz", 20.0).
    pub fn open(path: &Path, size: u8, axes: &[(&str, f64)]) -> Result<Font, String> {
        let lib = Library::init().map_err(|e| format!("FreeType: {e}"))?;
        let mut face = lib.new_face(path, 0).map_err(|e| format!("{}: {e}", path.display()))?;
        // the axes of a variable font; a static font has none to set
        if !axes.is_empty() && face.raw().face_flags & freetype::ffi::FT_FACE_FLAG_MULTIPLE_MASTERS != 0 {
            set_axes(&lib, &mut face, axes)?;
        }
        face.set_pixel_sizes(0, size as u32).map_err(|e| format!("size {size}: {e}"))?;
        Ok(Font { _lib: lib, face, size })
    }

    pub fn has(&self, cp: u32) -> bool {
        self.face.get_char_index(cp as usize).is_some()
    }

    /// The ascent and descent of the OS/2 table (typo), in pixels, rounded
    /// as fontconv.py rounds them.
    pub fn typo_metrics(&mut self) -> (i64, i64) {
        let upem = self.face.em_size() as f64;
        let os2 = freetype::tt_os2::TrueTypeOS2Table::from_face(&mut self.face);
        let (a, d) = os2.map(|t| (t.s_typo_ascender() as f64, t.s_typo_descender() as f64)).unwrap_or((0.0, 0.0));
        let s = self.size as f64;
        (round_half_even(a * s / upem), round_half_even(-d * s / upem))
    }

    pub fn names(&self) -> String {
        format!("{} {}", self.face.family_name().unwrap_or_default(), self.face.style_name().unwrap_or_default())
    }

    /// The glyph of cp, or an error if it does not fit the format.
    pub fn render(&self, cp: u32) -> Result<Glyph, String> {
        let idx = self.face.get_char_index(cp as usize).ok_or(format!("U+{cp:04X}: not in the font"))?;
        // the advance as Pillow's getlength(): hinted, without bitmaps
        self.face.load_glyph(idx, LoadFlag::DEFAULT | LoadFlag::NO_BITMAP).map_err(|e| format!("U+{cp:04X}: {e}"))?;
        let adv = round_half_even(self.face.glyph().metrics().horiAdvance as f64 / 64.0);
        // the bitmap as Pillow's text(): hinted, anti-aliased
        self.face.load_glyph(idx, LoadFlag::DEFAULT).map_err(|e| format!("U+{cp:04X}: {e}"))?;
        let slot = self.face.glyph();
        slot.render_glyph(RenderMode::Normal).map_err(|e| format!("U+{cp:04X}: {e}"))?;
        let bm = slot.bitmap();
        let (bw, bh, pitch) = (bm.width() as usize, bm.rows() as usize, bm.pitch());
        let buf = bm.buffer();
        let at = |i: usize, j: usize| -> u8 {
            let row = if pitch >= 0 { i } else { bh - 1 - i };
            buf[row * pitch.unsigned_abs() as usize + j]
        };
        // the box of the pixels that are not 0
        let (mut i0, mut i1, mut j0, mut j1) = (usize::MAX, 0, usize::MAX, 0);
        for i in 0..bh {
            for j in 0..bw {
                if at(i, j) != 0 {
                    i0 = i0.min(i);
                    i1 = i1.max(i + 1);
                    j0 = j0.min(j);
                    j1 = j1.max(j + 1);
                }
            }
        }
        let fits = |v: i64, lo: i64, hi: i64| v >= lo && v < hi;
        if !fits(adv, 0, 256) {
            return Err(format!("U+{cp:04X} too large for the format"));
        }
        let empty = Glyph { w: 0, h: 0, x: 0, y: 0, advance: adv as u8, levels: vec![] };
        if i0 == usize::MAX {
            return Ok(empty);
        }
        let mut levels = Vec::with_capacity((i1 - i0) * (j1 - j0));
        for i in i0..i1 {
            for j in j0..j1 {
                levels.push(((at(i, j) as u32 * 3 + 127) / 255) as u8);
            }
        }
        if levels.iter().all(|&v| v == 0) {
            return Ok(empty);
        }
        let (w, h) = ((j1 - j0) as i64, (i1 - i0) as i64);
        let x = slot.bitmap_left() as i64 + j0 as i64;
        let y = slot.bitmap_top() as i64 - i0 as i64;
        if !(fits(w, 0, 256) && fits(h, 0, 256) && fits(x, -128, 128) && fits(y, -128, 128)) {
            return Err(format!("U+{cp:04X} too large for the format"));
        }
        Ok(Glyph { w: w as u8, h: h as u8, x: x as i8, y: y as i8, advance: adv as u8, levels })
    }
}

/// The design coordinates of the axes of a variable font; the other axes
/// keep their default.
fn set_axes(lib: &Library, face: &mut Face, axes: &[(&str, f64)]) -> Result<(), String> {
    use freetype::ffi;
    unsafe {
        let raw = face.raw_mut() as *mut ffi::FT_FaceRec;
        let mut mm: *mut ffi::FT_MM_Var = std::ptr::null_mut();
        if ffi::FT_Get_MM_Var(raw, &mut mm) != 0 || mm.is_null() {
            return Err("not a variable font".into());
        }
        let n = (*mm).num_axis as usize;
        let list = std::slice::from_raw_parts((*mm).axis, n);
        let mut coords: Vec<ffi::FT_Fixed> = list.iter().map(|a| a.def).collect();
        for (tag, value) in axes {
            let t = tag.bytes().fold(0u64, |acc, b| (acc << 8) | b as u64);
            let k = list.iter().position(|a| a.tag == t as ffi::FT_ULong).ok_or(format!("no axis {tag}"))?;
            coords[k] = (value * 65536.0).round() as ffi::FT_Fixed;
        }
        let err = ffi::FT_Set_Var_Design_Coordinates(raw, n as ffi::FT_UInt, coords.as_mut_ptr());
        ffi::FT_Done_MM_Var(lib.raw(), mm);
        if err != 0 {
            return Err(format!("axes: FreeType error {err}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_like_python() {
        assert_eq!(round_half_even(2.5), 2);
        assert_eq!(round_half_even(3.5), 4);
        assert_eq!(round_half_even(-2.5), -2);
        assert_eq!(round_half_even(2.6), 3);
        assert_eq!(round_half_even(7.0), 7);
    }
}
