// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The cluts of the themes: the file themes/default.rs, or the file that
//! the variable MINIMAL_UI_THEME names, an application's theme. Both made
//! by tools/minimal-ui-theme from a TOML file, by hand: here the file is
//! only included, nothing computed. An application sets the variable in
//! its .cargo/config.toml (`[env]`, `relative = true`); a path not absolute
//! is from this crate's directory.

use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-env-changed=MINIMAL_UI_THEME");
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let path = match std::env::var_os("MINIMAL_UI_THEME") {
        Some(p) => dir.join(p),
        None => dir.join("themes/default.rs"),
    };
    if !path.is_file() {
        panic!("MINIMAL_UI_THEME: {}: no such file; tools/minimal-ui-theme makes it from a TOML file", path.display());
    }
    println!("cargo::rerun-if-changed={}", path.display());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("themes.rs");
    std::fs::write(out, format!("include!({:?});\n", path.display().to_string())).unwrap();
}
