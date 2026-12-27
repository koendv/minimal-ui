// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! cases u8g2|mui_2bpp: the list of cases, a line per case, for the C
//! programs of ref/ (ref/Makefile).

use rusty_u8g2::case;

fn main() {
    let cases = match std::env::args().nth(1).as_deref() {
        Some("u8g2") => case::u8g2_cases(),
        Some("mui_2bpp") => case::mui_2bpp_cases(),
        _ => {
            eprintln!("usage: cases u8g2|mui_2bpp");
            std::process::exit(2);
        }
    };
    for c in cases {
        println!("{c}");
    }
}
