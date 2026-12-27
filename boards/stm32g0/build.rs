// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of the demo menu, slimmed to the characters of its forms, by
// minimal-ui-fonts's build step: OUT_DIR/fonts.rs with NOTO_SC_24 (both user
// interfaces, English and Chinese, are in one forms file) and ICON_FONT.
// With the feature picture: the oscilloscope's forms
// (tests/oscilloscope/scope.rs), NOTO_SC_24 and ICON_FONT, no icons.
// The fonts are downloaded once, pinned, into ~/.cache/minimal-ui.
use minimal_ui_fonts::step::{fonts, Icons, Step, UiFont};

fn main() {
    let forms = if std::env::var_os("CARGO_FEATURE_PICTURE").is_some() { "../../tests/oscilloscope/scope.rs" } else { "../../minimal-ui-demo/demo/forms.rs" };
    fonts(&Step {
        uis: &[UiFont { name: "NOTO_SC_24", forms: &[forms.as_ref()], font: None }],
        icons: Icons::Px24,
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
