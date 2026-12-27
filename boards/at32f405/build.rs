// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of the demo menu, slimmed to the characters of its forms, by
// minimal-ui-fonts's build step: OUT_DIR/fonts.rs with NOTO_SC_24 (both user
// interfaces, English and Chinese, are in one forms file) and ICON_FONT,
// 24 pixels. With the feature picture: the oscilloscope's forms
// (tests/oscilloscope/scope.rs), NOTO_SC_24 and ICON_FONT, no icons. With
// the feature template: the template's forms, TEXT and ICON_FONT.
// The fonts are downloaded once, pinned, into ~/.cache/minimal-ui.
use minimal_ui_fonts::step::{fonts, Icons, Step, UiFont};

fn main() {
    let step = if std::env::var_os("CARGO_FEATURE_TEMPLATE").is_some() {
        Step {
            uis: &[UiFont { name: "TEXT", forms: &["../../template/src/forms.rs".as_ref()], font: None }],
            ..Default::default()
        }
    } else if std::env::var_os("CARGO_FEATURE_PICTURE").is_some() {
        Step { uis: &[UiFont { name: "NOTO_SC_24", forms: &["../../tests/oscilloscope/scope.rs".as_ref()], font: None }], icons: Icons::Px24, ..Default::default() }
    } else {
        Step { uis: &[UiFont { name: "NOTO_SC_24", forms: &["../../minimal-ui-demo/demo/forms.rs".as_ref()], font: None }], icons: Icons::Px24, ..Default::default() }
    };
    fonts(&step).unwrap_or_else(|e| panic!("{e}"));
}
