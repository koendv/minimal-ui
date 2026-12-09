// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// memory.x by the target: memory-m1.x for the Cortex-M1, memory-rv.x for
// the GoRV32. The fonts of the
// demo menu by minimal-ui-fonts's build step: OUT_DIR/fonts.rs with
// NOTO_SC_24 and ICON_FONT, 24 pixels. One translation a build, English or
// with the feature zh Chinese: the text font slimmed to the characters of
// its forms, a copy of minimal-ui-demo/demo/forms.rs without the call
// demo_ui!() of the other translation. The texts both share stay, as the
// options of Language, "English" and "中文". The fonts in the section
// .font, which memory-m1.x places in DTCM: code and fonts together do not
// fit in the 32 KiB of ITCM.
use minimal_ui_fonts::step::{fonts, Icons, Step, UiFont};

/// forms.rs without the call demo_ui!(other, ...); of the other translation
fn one_translation(src: &str, other: &str) -> String {
    let start = src.find(&format!("demo_ui!({other},")).unwrap_or_else(|| panic!("forms.rs: no demo_ui!({other}"));
    let end = start + src[start..].find(");").expect("forms.rs: demo_ui!( without );") + 2;
    format!("{}{}", &src[..start], &src[end..])
}

fn main() {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let memory = match arch.as_str() {
        "arm" => "memory-m1.x",
        "riscv32" => "memory-rv.x",
        a => panic!("tang_nano_20k: no memory.x for {a}"),
    };
    std::fs::copy(memory, out.join("memory.x")).unwrap();
    println!("cargo::rustc-link-search={}", out.display());
    println!("cargo::rerun-if-changed={memory}");
    let forms = "../../minimal-ui-demo/demo/forms.rs";
    println!("cargo::rerun-if-changed={forms}");
    let other = if std::env::var_os("CARGO_FEATURE_ZH").is_some() { "UI_EN" } else { "UI_ZH" };
    let one = out.join("forms_one.rs");
    std::fs::write(&one, one_translation(&std::fs::read_to_string(forms).unwrap(), other)).unwrap();
    let rs = fonts(&Step { uis: &[UiFont { name: "NOTO_SC_24", forms: &[one.as_ref()], font: None }], icons: Icons::Px24, ..Default::default() })
        .unwrap_or_else(|e| panic!("{e}"));
    let src = std::fs::read_to_string(&rs).unwrap();
    std::fs::write(&rs, src.replace("pub static ", "#[unsafe(link_section = \".font\")]\npub static ")).unwrap();
}
