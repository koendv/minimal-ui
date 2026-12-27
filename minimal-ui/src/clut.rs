// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The colours of a theme (Theme), a type of the application: its cluts
//! in each pixel format and at each depth, placed where an engine reads
//! them (place!). The clut, the pixel formats and the expansions are
//! minimal-display's (`minimal_display::clut`), re-exported here.

use crate::roles;
pub use minimal_display::clut::{Clut, PixelFormat, Rgb444, Rgb565, color, expand_row_444, expand_row_565};

/// The colours of a theme, light and dark, in RGB444 and RGB565, at 2, 4
/// and 8 bpp: a type of the application, named in `App` (`type Theme`),
/// made by tools/minimal-ui-theme from a TOML file into a Rust file the
/// application includes. minimal-ui's own: `DefaultTheme`. Only the cluts
/// used are in the firmware.
pub trait Theme {
    /// The cluts of 2 bpp, placed (place!).
    const LIGHT_444: &'static Clut;
    const DARK_444: &'static Clut;
    const LIGHT_565: &'static Clut;
    const DARK_565: &'static Clut;
    /// The CLUTs of 4 bpp (clut_4()), placed (place!).
    const LIGHT_4BPP_444: &'static [u16; 16];
    const DARK_4BPP_444: &'static [u16; 16];
    const LIGHT_4BPP_565: &'static [u16; 16];
    const DARK_4BPP_565: &'static [u16; 16];
    /// The CLUTs of 8 bpp (clut_8_with()): the theme's 64 entries, its inks
    /// after them; placed (place!).
    const LIGHT_8BPP_444: &'static [u16];
    const DARK_8BPP_444: &'static [u16];
    const LIGHT_8BPP_565: &'static [u16];
    const DARK_8BPP_565: &'static [u16];
}

/// The clut of 2 bpp of theme T in pixel format F, light or dark.
pub(crate) const fn clut_2bpp<T: Theme, F: PixelFormat>(dark: bool) -> &'static Clut {
    match (F::PAIR_BYTES == 4, dark) {
        (false, false) => T::LIGHT_444,
        (false, true) => T::DARK_444,
        (true, false) => T::LIGHT_565,
        (true, true) => T::DARK_565,
    }
}

/// The CLUT of 4 or 8 bpp of theme T in pixel format F, light or dark.
pub(crate) const fn clut_index<T: Theme, F: PixelFormat>(bpp: u32, dark: bool) -> &'static [u16] {
    match (bpp, F::PAIR_BYTES == 4, dark) {
        (8, false, false) => T::LIGHT_8BPP_444,
        (8, false, true) => T::DARK_8BPP_444,
        (8, true, false) => T::LIGHT_8BPP_565,
        (8, true, true) => T::DARK_8BPP_565,
        (_, false, false) => T::LIGHT_4BPP_444,
        (_, false, true) => T::DARK_4BPP_444,
        (_, true, false) => T::LIGHT_4BPP_565,
        (_, true, true) => T::DARK_4BPP_565,
    }
}

/// A clut or CLUT where an engine reads it in place, the same data as
/// the software engine: with the feature clut-dma aligned to its size
/// rounded up, 64, 128, 256 or 512 bytes (clut_dma ORs the index into the
/// address), and in the section .clut (place!), which the board places in
/// memory its engine reads; without the feature no padding.
#[cfg_attr(feature = "clut-dma", repr(C, align(64)))]
#[cfg_attr(not(feature = "clut-dma"), repr(transparent))]
pub struct Placed64<T>(pub T);
#[cfg_attr(feature = "clut-dma", repr(C, align(128)))]
#[cfg_attr(not(feature = "clut-dma"), repr(transparent))]
pub struct Placed128<T>(pub T);
#[cfg_attr(feature = "clut-dma", repr(C, align(256)))]
#[cfg_attr(not(feature = "clut-dma"), repr(transparent))]
pub struct Placed256<T>(pub T);
#[cfg_attr(feature = "clut-dma", repr(C, align(512)))]
#[cfg_attr(not(feature = "clut-dma"), repr(transparent))]
pub struct Placed512<T>(pub T);

/// A clut of 2 bpp placed: 128 bytes.
pub type Placed = Placed128<Clut>;

/// A clut placed: `place!(NAME, CLUT)` a static NAME of `Placed`, a clut
/// of 2 bpp; `place!(NAME, ALIGN, TYPE, VALUE)` a CLUT of 4 or 8 bpp,
/// ALIGN its size in bytes rounded up: over 256 512, over 128 256, over 64
/// 128, else 64 (checked). With the feature clut-dma in the section .clut;
/// the theme's file calls it for its twelve cluts. Chosen by minimal-ui's
/// feature, not the application's.
#[cfg(feature = "clut-dma")]
#[macro_export]
macro_rules! place {
    (@ $name:ident, $p:ident, $a:literal, $t:ty, $v:expr) => {
        const _: () = $crate::clut::check_align(core::mem::size_of::<$t>(), $a);
        #[unsafe(link_section = ".clut")]
        static $name: $crate::clut::$p<$t> = $crate::clut::$p($v);
    };
    ($name:ident, 64, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed64, 64, $t, $v); };
    ($name:ident, 128, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed128, 128, $t, $v); };
    ($name:ident, 256, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed256, 256, $t, $v); };
    ($name:ident, 512, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed512, 512, $t, $v); };
    ($name:ident, $clut:expr) => { $crate::place!(@ $name, Placed128, 128, $crate::Clut, $clut); };
}

/// A clut placed: as with the feature clut-dma, without the section of its
/// own and without padding.
#[cfg(not(feature = "clut-dma"))]
#[macro_export]
macro_rules! place {
    (@ $name:ident, $p:ident, $a:literal, $t:ty, $v:expr) => {
        const _: () = $crate::clut::check_align(core::mem::size_of::<$t>(), $a);
        static $name: $crate::clut::$p<$t> = $crate::clut::$p($v);
    };
    ($name:ident, 64, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed64, 64, $t, $v); };
    ($name:ident, 128, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed128, 128, $t, $v); };
    ($name:ident, 256, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed256, 256, $t, $v); };
    ($name:ident, 512, $t:ty, $v:expr) => { $crate::place!(@ $name, Placed512, 512, $t, $v); };
    ($name:ident, $clut:expr) => { $crate::place!(@ $name, Placed128, 128, $crate::Clut, $clut); };
}

/// place!'s check: the alignment a of a CLUT of n bytes its size rounded
/// up, at least 64.
#[doc(hidden)]
pub const fn check_align(n: usize, a: usize) {
    assert!(n <= a && (a == 64 || 2 * n > a), "place!: the alignment not the size of the CLUT rounded up");
}

/// The CLUT of 8 bpp from a clut: its 16 rows, each reversed, as an ink
/// runs full, 2/3, 1/3 upwards: role r, code c at index 4r + 3 - c. The
/// text of role r the anti-aliased ink at 4r, its background at 4r + 3; a
/// bar's edge the ink of its corner role.
pub const fn clut_8(c: &Clut) -> [u16; 64] {
    let mut out = [0u16; 64];
    let mut i = 0;
    while i < 64 {
        out[i] = c[i / 4][3 - i % 4];
        i += 1;
    }
    out
}

/// The CLUT of 8 bpp of a theme with its inks: clut_8(), then the inks'
/// entries; N 64 and the inks' entries.
pub const fn clut_8_with<const N: usize>(c: &Clut, inks: &[u16]) -> [u16; N] {
    assert!(N == 64 + inks.len(), "clut_8_with: N not 64 and the inks' entries");
    let mut out = [0u16; N];
    let head = clut_8(c);
    let mut i = 0;
    while i < N {
        out[i] = if i < 64 { head[i] } else { inks[i - 64] };
        i += 1;
    }
    out
}

/// The ink n of the theme at D bpp, for a picture (App::draw()), in an
/// inline const block: `const { ink::<D>(inks::TRACE) }`. 8 bpp: the
/// theme's ink n, anti-aliased, after the menu's 64 entries; n one of the
/// theme's (its module `inks`), not checked. 4 bpp: n 0 the text ink, n 1
/// the focus ink (the focus colour over the content background). 2 bpp: n
/// 0 the text ink. Any other n at 2 and 4 bpp stops the build.
pub const fn ink<const D: u32>(n: u8) -> minimal_draw::ink::Ink {
    use minimal_draw::ink::Ink;
    match D {
        8 => Ink::aa(64 + 3 * n),
        4 => {
            assert!(n < 2, "ink: at 4 bpp the text ink (0) and the focus ink (1) only");
            // the rows of ROWS_4: content at 0, the focus bar's edge at 8
            if n == 0 { Ink::aa(0) } else { Ink::aa(8) }
        }
        _ => {
            assert!(n == 0, "ink: at 2 bpp the text ink (0) only");
            Ink::aa(0)
        }
    }
}

/// The rows of the CLUT of 4 bpp, in order: content (the zones, the button
/// frame, the slider), focus, the focus bar's edge, edit.
pub const ROWS_4: [u8; 4] = [roles::CONTENT, roles::INVERTED, roles::INVERTED_CORNER, roles::EDIT];

/// The CLUT of 4 bpp from a clut: the rows of ROWS_4, each reversed, as
/// clut_8(): row k of ROWS_4, code c at index 4k + 3 - c.
pub const fn clut_4(c: &Clut) -> [u16; 16] {
    let mut out = [0u16; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = c[ROWS_4[i / 4] as usize][3 - i % 4];
        i += 1;
    }
    out
}
