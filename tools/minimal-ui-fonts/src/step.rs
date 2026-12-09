// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The build step of an application: in its build.rs, the fonts of its
//! user interfaces, slimmed to their characters, written to
//! OUT_DIR/fonts.rs.
//!
//! One user interface per language, each with its forms and its text font:
//! a text font per user interface, with the characters of the string
//! literals of its forms files, those the application draws only at run
//! time (values, texts and lists from its state), and ASCII 32..126, for
//! values. Characters of the private use area (U+E000..F8FF) are icons:
//! one icon font for all user interfaces. A character a font lacks is an
//! error: the build stops.
//!
//! ```ignore
//! // build.rs of the application
//! use minimal_ui_fonts::step::{fonts, Step, UiFont};
//! fn main() {
//!     fonts(&Step {
//!         uis: &[
//!             UiFont { name: "TEXT_EN", forms: &["src/forms_en.rs".as_ref()], font: None },
//!             UiFont { name: "TEXT_ZH", forms: &["src/forms_zh.rs".as_ref()], font: None },
//!         ],
//!         ..Default::default()
//!     })
//!     .unwrap_or_else(|e| panic!("{e}"));
//! }
//! // the application: TEXT_EN, TEXT_ZH, ICON_FONT
//! include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
//! ```

use crate::chars;
use crate::fetch;
use crate::{Spec, make, to_rust};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The text font and its size: Noto Sans CJK SC at 24 pixels, ascent 24,
/// descent 6, as the demo of mui_2bpp.
pub const TEXT_SIZE: (u8, u8, u8) = (24, 24, 6);
/// The icon font, as high as the status row: its size and the optical size
/// of Material Symbols together, the two sizes drawn on the pixel grid.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Icons {
    /// 20 pixels, optical size 20, ascent 18, descent 0: a status row of 16
    /// pixels (2 tile rows), baseline 18: mui_2bpp's, for its demo menu, the
    /// reference of the tests
    Px20,
    /// the default: 24 pixels, optical size 24, ascent 22, descent 0: a
    /// status row of 24
    /// pixels (3 tile rows); baseline 24, the ink in pixel rows 2 to 21,
    /// centred
    #[default]
    Px24,
}

impl Icons {
    /// size, ascent, descent
    pub const fn size(self) -> (u8, u8, u8) {
        match self {
            Icons::Px20 => (20, 18, 0),
            Icons::Px24 => (24, 22, 0),
        }
    }
}

/// The text font of a user interface: its name in fonts.rs, the files with
/// its forms, its source font.
pub struct UiFont<'a> {
    /// the name of the static in fonts.rs, e.g. "TEXT_EN"
    pub name: &'a str,
    /// the files with the forms; their string literals are the texts
    pub forms: &'a [&'a Path],
    /// the source font; None: the pinned Noto Sans CJK SC
    pub font: Option<&'a Path>,
}

#[derive(Default)]
pub struct Step<'a> {
    /// the user interfaces
    pub uis: &'a [UiFont<'a>],
    /// characters drawn only at run time, in every text font
    pub runtime_chars: &'a str,
    /// the icon font; None: the pinned Material Symbols, its instance
    pub icon_font: Option<&'a Path>,
    /// the size of the icons, as the status row is high
    pub icons: Icons,
    /// where fonts.rs goes; None: OUT_DIR
    pub out_dir: Option<&'a Path>,
}

fn is_icon(c: u32) -> bool {
    (0xE000..=0xF8FF).contains(&c)
}

/// The characters of the forms of a user interface, split: (text, icons).
pub fn characters(ui: &UiFont, runtime_chars: &str) -> Result<(BTreeSet<u32>, BTreeSet<u32>), String> {
    let mut all = chars::of_text(runtime_chars);
    all.extend(32..=126);
    for f in ui.forms {
        let src = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let lit = chars::string_literals(&src).map_err(|e| format!("{}: {e}", f.display()))?;
        all.extend(chars::of_text(&lit));
    }
    let icons: BTreeSet<u32> = all.iter().copied().filter(|&c| is_icon(c)).collect();
    let text = all.difference(&icons).copied().collect();
    Ok((text, icons))
}

/// The fonts of the user interfaces, to OUT_DIR/fonts.rs: a text font per
/// user interface, by its name, and ICON_FONT.
pub fn fonts(step: &Step) -> Result<PathBuf, String> {
    println!("cargo::rerun-if-env-changed=MINIMAL_UI_FONT_NOTO");
    println!("cargo::rerun-if-env-changed=MINIMAL_UI_FONT_ICONS");
    let mut out = String::new();
    let mut icons = BTreeSet::new();
    for ui in step.uis {
        for f in ui.forms {
            println!("cargo::rerun-if-changed={}", f.display());
        }
        let (text, ic) = characters(ui, step.runtime_chars)?;
        icons.extend(ic);
        let path = match ui.font {
            Some(p) => p.to_path_buf(),
            None => fetch::path(&fetch::NOTO_SANS_CJK_SC)?,
        };
        let (s, a, d) = TEXT_SIZE;
        let made = make(&path, &Spec { size: s, ascent: Some(a), descent: Some(d), axes: &[] }, &text)?;
        missing(ui.name, &made.not_in_font, &made.left_out)?;
        out += &to_rust(ui.name, &made, &[format!("{}: {}, {s} pixels, the characters of its forms", ui.name, made.names)]);
        out += "\n";
    }
    let (s, a, d) = step.icons.size();
    if icons.is_empty() {
        out += &format!("/// no icons in the forms\npub static ICON_FONT: [u8; 8] = [1, {s}, {a}, {d}, 0, 0, 0, 0];\n");
    } else {
        let p = match step.icon_font {
            Some(p) => p.to_path_buf(),
            None => fetch::path(&fetch::MATERIAL_SYMBOLS)?,
        };
        let axes = fetch::material_axes(s as f64);
        let made = make(&p, &Spec { size: s, ascent: Some(a), descent: Some(d), axes: &axes }, &icons)?;
        missing("ICON_FONT", &made.not_in_font, &made.left_out)?;
        out += &to_rust("ICON_FONT", &made, &[format!("ICON_FONT: {}, {s} pixels, the icons of the forms", made.names)]);
    }
    let dir = match step.out_dir {
        Some(d) => d.to_path_buf(),
        None => PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "OUT_DIR: not in a build script")?),
    };
    let path = dir.join("fonts.rs");
    std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// A character the font lacks stops the build.
fn missing(font: &str, not_in_font: &[u32], left_out: &[u32]) -> Result<(), String> {
    let list = |v: &[u32]| v.iter().map(|&c| format!("U+{c:04X} {}", char::from_u32(c).unwrap_or(' '))).collect::<Vec<_>>().join(", ");
    if !not_in_font.is_empty() {
        return Err(format!("{font}: not in the font: {}", list(not_in_font)));
    }
    if !left_out.is_empty() {
        return Err(format!("{font}: beyond 16 bits: {}", list(left_out)));
    }
    Ok(())
}
