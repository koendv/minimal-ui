// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui: menus with anti-aliasing in a few kilobytes of RAM, on the
//! clut-dma memory design: a 2 bpp bitmap, a tile map, a clut.
//! See INTENT.md and DESIGN.md.

#![no_std]

// the theme files name minimal_ui::, as in an application (default_theme)
extern crate self as minimal_ui;

#[cfg(feature = "sim")]
extern crate std;

pub mod canvas;
pub mod check;
pub mod clut;
pub mod display;
pub mod font;
mod layout;
pub mod menu;
#[cfg(any(feature = "view", feature = "image"))]
pub mod print;
pub mod roles;
pub mod screen;
/// minimal-ui on the PC (feature sim, std): a model of the display
/// controller, the preview
#[cfg(feature = "sim")]
pub mod sim;
pub mod ui;

/// The default theme, its colours and its inks (none): the file
/// themes/default.rs, made by tools/minimal-ui-theme from default.toml.
/// An application names it in `App`, `type Theme = DefaultTheme;`, or a
/// theme of its own, a file of the tool in its sources.
pub mod default_theme {
    include!("../themes/default.rs");
}

/// The fonts of the crate: the controls (checkbox, radio button, the marks
/// of a scroll group), a fixed
/// set, made once by minimal-ui-fonts from Material Symbols (Apache License 2.0).
pub mod fonts {
    include!("fonts/controls_28.rs");
    /// checkbox, radio button: 28 pixels
    pub const CONTROLS: crate::Font = crate::Font(&CONTROLS_28);
    pub const CHECKBOX_OFF: u32 = 0xE835; // check_box_outline_blank
    pub const CHECKBOX_ON: u32 = 0xE9DE; // check_box
    pub const RADIO_OFF: u32 = 0xE836; // radio_button_unchecked
    pub const RADIO_ON: u32 = 0xE837; // radio_button_checked
    pub const MORE_ABOVE: u32 = 0xE5CE; // expand_less
    pub const MORE_BELOW: u32 = 0xE5CF; // expand_more
}

pub use canvas::Canvas;
pub use check::{check, check_layout};
pub use clut::{Clut, PixelFormat, Placed, Rgb444, Rgb565, Theme, ink};
pub use default_theme::Theme as DefaultTheme;
pub use display::{Bus, Cmd, Controller, Display, Orientation, Panel, Request, SpiBus, expand};
pub use font::Font;
#[cfg(any(feature = "view", feature = "image"))]
pub use menu::Print;
pub use menu::{Memory, Menu};
/// a picture's frame and inks (App::draw()): minimal-draw's
pub use minimal_draw::ink::{Frame, Ink};
pub use screen::{Screen, buffer_len, map_len, tx_len};
pub use ui::{Action, App, Base, Dirty, Edit, Event, Field, Form, Format, Item, Rows, Ui, Width, number};
