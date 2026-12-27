// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! The comparison of the port with the frames of the C (ref/data): every
//! case of src/case.rs at every page height, byte for byte. A failing case
//! prints its description and both frames, a character per pixel.

use rusty_u8g2::case::{Case, PAGE_ROWS};
use sha2::{Digest, Sha256};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// How a frame is shown: the character of pixel (x, y).
pub type Pixel = fn(&[u8], usize, usize) -> char;

/// The reference of a module: ref/data/NAME.txt and NAME.bin.
pub fn compare(name: &str, cases: &[Case], frame_size: usize, draw: fn(&Case, u8) -> Vec<u8>, pixel: Pixel) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/ref/data");
    let remake = "make -C tools/rusty-u8g2/ref";
    let txt = std::fs::read_to_string(format!("{dir}/{name}.txt")).unwrap_or_else(|e| panic!("{dir}/{name}.txt: {e}; {remake}"));
    let bin = std::fs::read(format!("{dir}/{name}.bin")).unwrap_or_else(|e| panic!("{dir}/{name}.bin: {e}; {remake}"));
    let lines: Vec<&str> = txt.lines().collect();
    assert_eq!(lines.len(), cases.len() * PAGE_ROWS.len(), "{name}: the cases differ from ref/data: {remake}");
    assert_eq!(bin.len(), lines.len() * frame_size, "{name}.bin: the size");

    let mut failed = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let (case, rows) = (&cases[i / PAGE_ROWS.len()], PAGE_ROWS[i % PAGE_ROWS.len()]);
        let mut f = line.splitn(4, ' ');
        let (n, r, hash, desc) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap(), f.next().unwrap_or(""));
        let want = format!("{} {rows} {}", i / PAGE_ROWS.len(), case);
        assert_eq!(format!("{n} {r} {desc}"), want, "{name}.txt line {}: the cases differ from ref/data: {remake}", i + 1);
        let c = &bin[i * frame_size..(i + 1) * frame_size];
        let h: String = Sha256::digest(c).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(h, hash, "{name}.bin frame {i}: not the frame of {name}.txt");

        match catch_unwind(AssertUnwindSafe(|| draw(case, rows))) {
            Ok(rust) if rust == c => {}
            Ok(rust) => failed.push((format!("{case} (page {rows} tile rows)"), Some(rust), c)),
            Err(_) => failed.push((format!("{case} (page {rows} tile rows): Rust panicked"), None, c)),
        }
    }
    for (desc, rust, c) in failed.iter().take(4) {
        eprintln!("\n{name}: {desc}\n{}", show(c, rust.as_deref(), pixel));
    }
    assert!(failed.is_empty(), "{name}: {} of {} frames differ from C: {}", failed.len(), lines.len(), {
        let mut d: Vec<&str> = failed.iter().map(|f| f.0.as_str()).collect();
        d.truncate(20);
        d.join("\n")
    });
}

/// C | Rust | the difference (^), a character per pixel.
fn show(c: &[u8], rust: Option<&[u8]>, pixel: Pixel) -> String {
    use rusty_u8g2::case::{HEIGHT, WIDTH};
    let mut s = format!("{:<w$} | {:<w$} | difference\n", "C", "Rust", w = WIDTH);
    for y in 0..HEIGHT {
        let a: String = (0..WIDTH).map(|x| pixel(c, x, y)).collect();
        let b: String = rust.map(|r| (0..WIDTH).map(|x| pixel(r, x, y)).collect()).unwrap_or_default();
        let d: String =
            rust.map(|r| (0..WIDTH).map(|x| if pixel(r, x, y) != pixel(c, x, y) { '^' } else { '.' }).collect()).unwrap_or_default();
        s += &format!("{a} | {b:<w$} | {d}\n", w = WIDTH);
    }
    s
}
