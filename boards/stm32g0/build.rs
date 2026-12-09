// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of the demo menu, slimmed to the characters of its forms, by
// minimal-ui-fonts's build step: OUT_DIR/fonts.rs with NOTO_SC_24 (both user
// interfaces, English and Chinese, are in one forms file) and ICON_FONT.
// The fonts are downloaded once, pinned, into ~/.cache/minimal-ui.
use minimal_ui_fonts::step::{fonts, Icons, Step, UiFont};

fn main() {
    fonts(&Step {
        uis: &[UiFont { name: "NOTO_SC_24", forms: &["../../minimal-ui-demo/demo/forms.rs".as_ref()], font: None }],
        icons: Icons::Px24,
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
