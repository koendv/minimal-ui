// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of the demo's forms, as boards/py32f030 makes them.
use minimal_ui_fonts::step::{fonts, Icons, Step, UiFont};

fn main() {
    fonts(&Step {
        uis: &[UiFont { name: "NOTO_SC_24", forms: &["../../minimal-ui-demo/demo/forms.rs".as_ref()], font: None }],
        icons: Icons::Px24,
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
