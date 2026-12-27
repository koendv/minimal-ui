// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The preview of the demo menu, the board's console on the PC:
//! `cargo run --example preview -- n n s v`: next, next, select, then the
//! screen as braille. A character a key, as the board's console (`--help`:
//! the keys); `i` a PNM picture, to a file in the directory MINIMAL_UI_PNM
//! if set. An application writes the same few lines for its own user
//! interface (minimal_ui::sim::preview).

#![allow(dead_code)] // the demo has two user interfaces; the preview shows one

mod fonts {
    include!("../tests/fonts/noto_sc_24.rs");
    include!("../tests/fonts/icons_24.rs");
}

use minimal_ui::{Action, App, Edit, Font, Form, Item, Ui, Width};

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));

/// the keys, for --help
const HELP: &str = "usage: cargo run --example preview -- KEYS
The keys of the board's console, a character each; spaces and other
characters ignored (`n n s v` is `nnsv`):
  n p   next, prev
  s     select
  u d   up, down
  h     home
  r     refresh
  t     the theme: dark, then light again
  v     the screen as braille
  i     the screen as a PNM picture; with MINIMAL_UI_PNM=DIR a file
        DIR/image-NN.pnm, the directory made if missing
Example: cargo run --example preview -- n n s v
";

fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let line = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let dir = std::env::var("MINIMAL_UI_PNM").ok().map(std::path::PathBuf::from);
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    print!("{}", minimal_ui::sim::preview::<_, 2, 240>(&SCREEN, &UI_EN, &mut state, &line, dir.as_deref()));
}
