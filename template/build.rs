// The fonts of the user interface, slimmed to the characters of its forms:
// OUT_DIR/fonts.rs with TEXT (Noto Sans CJK SC, 24 pixels) and ICON_FONT
// (Material Symbols, 24 pixels, the default: for the status row of 24). The fonts are downloaded once, pinned,
// into ~/.cache/minimal-ui. A character the font lacks stops the build.
use minimal_ui_fonts::step::{fonts, Step, UiFont};

fn main() {
    fonts(&Step {
        uis: &[UiFont { name: "TEXT", forms: &["src/forms.rs".as_ref()], font: None }],
        // characters the state writes at run time (text(), list_text()),
        // beyond ASCII, which is always in
        runtime_chars: "",
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
