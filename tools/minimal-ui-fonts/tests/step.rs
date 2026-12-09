// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The build step: the characters of a forms file, split into text and
//! icons; the fonts, a text font per user interface and one icon font, with
//! a missing character an error. The fonts are downloaded once (or
//! MINIMAL_UI_FONT_NOTO, MINIMAL_UI_FONT_ICONS):
//! `cargo test -p minimal-ui-fonts -- --ignored`.

use minimal_ui_fonts::step::{Step, UiFont, characters, fonts};
use std::path::PathBuf;

fn forms(dir: &std::path::Path, name: &str, src: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, src).unwrap();
    p
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("minimal-ui-fonts-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn split() {
    let d = tmp("split");
    let f = forms(&d, "forms.rs", r#"const A: &str = "设置 OK"; const B: &str = " \u{ebdf}\u{e1a5}";"#);
    let ui = UiFont { name: "TEXT", forms: &[&f], font: None };
    let (text, icons) = characters(&ui, "温").unwrap();
    assert!(text.contains(&('设' as u32)) && text.contains(&('温' as u32)) && text.contains(&('~' as u32)));
    assert_eq!(icons.into_iter().collect::<Vec<_>>(), vec![0xE1A5, 0xEBDF]);
}

#[test]
#[ignore]
fn a_font_per_user_interface_and_a_missing_character() {
    let d = tmp("fonts");
    let en = forms(&d, "forms_en.rs", r#"const A: &str = "Settings"; const B: &str = "\u{ebdf}";"#);
    let zh = forms(&d, "forms_zh.rs", r#"const A: &str = "设置"; const B: &str = "\u{e1a5}";"#);
    let step = Step {
        uis: &[UiFont { name: "TEXT_EN", forms: &[&en], font: None }, UiFont { name: "TEXT_ZH", forms: &[&zh], font: None }],
        out_dir: Some(&d),
        ..Default::default()
    };
    let out = std::fs::read_to_string(fonts(&step).unwrap()).unwrap();
    assert!(out.contains("pub static TEXT_EN") && out.contains("pub static TEXT_ZH") && out.contains("pub static ICON_FONT"));
    // each text font its own characters, the icons of both in one font
    let en_part = &out[out.find("pub static TEXT_EN").unwrap()..out.find("pub static TEXT_ZH").unwrap()];
    assert!(!en_part.contains("U+8BBE 设"));
    assert!(out.contains("U+8BBE 设") && out.contains("U+EBDF") && out.contains("U+E1A5"));
    // a character the format cannot hold, beyond 16 bits: the build stops
    let bad = forms(&d, "forms_bad.rs", "const A: &str = \"\u{1F600}\";");
    let step = Step { uis: &[UiFont { name: "TEXT_EN", forms: &[&bad], font: None }], out_dir: Some(&d), ..Default::default() };
    let e = fonts(&step).unwrap_err();
    assert!(e.contains("beyond 16 bits") || e.contains("not in the font"), "{e}");
}
