// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bytes to the ST7789 on the console, for tools/board_check.py (the
//! feature stream). The print! and println! of the binary that includes it
//! write to its crate::Console.

use core::fmt::Write as _;

/// Bytes to the ST7789 on the console, for the board check: a command, its
/// arguments, the pixels as runs of 3-byte units.
pub fn show(dc_high: bool, pixels: bool, b: &[u8]) {
    if !dc_high {
        print!("c ");
        for x in b {
            print!("{x:02x}");
        }
        println!();
    } else if pixels && b.len().is_multiple_of(3) {
        print!("r ");
        let mut i = 0;
        while i < b.len() {
            let mut n = 1;
            while n < 255 && i + 3 * n < b.len() && b[i + 3 * n..i + 3 * n + 3] == b[i..i + 3] {
                n += 1;
            }
            print!("{n:02x}{:02x}{:02x}{:02x}", b[i], b[i + 1], b[i + 2]);
            i += 3 * n;
        }
        println!();
    } else {
        print!("d ");
        for x in b {
            print!("{x:02x}");
        }
        println!();
    }
}

