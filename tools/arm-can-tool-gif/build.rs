// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of arm_can_tool's forms, as boards/arm-can-tool makes them.
use minimal_ui_fonts::step::{fonts, Step, UiFont};

fn main() {
    fonts(&Step {
        uis: &[UiFont { name: "TEXT", forms: &["../../minimal-ui-demo/demo/arm_can_tool.rs".as_ref()], font: None }],
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
