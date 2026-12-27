// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Phase 1 against mui_2bpp: the scene of tests/ref/ref.c, drawn by the
//! crate, the same bytes as mui_2bpp draws: the cluts of the themes, the
//! bitmap, the tile map, the stream to the ST7789, the text widths. And the
//! scene in passes of one and two tile rows, the same as the full buffer.
//! The colours mui_2bpp's, not the crate's: the theme themes/mui_2bpp.rs,
//! as an application gives its own: a module, its type named in App.

mod fonts {
    include!("../../../minimal-ui-demo/tests/fonts/noto_sc_24.rs");
    include!("../../../minimal-ui-demo/tests/fonts/icons_20.rs");
}

use minimal_ui::canvas::Canvas;
use minimal_ui::clut::{expand_row_444, Clut, Rgb444};
use minimal_ui::font::Font;
use minimal_ui::roles::{self, mark_bar, reset_map};
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
/// mui_2bpp's colours (minimal-ui/themes/mui_2bpp.rs); the cluts' values
/// alone, not its type
#[allow(dead_code)]
mod theme {
    include!("../../../minimal-ui/themes/mui_2bpp.rs");
}

const S: Screen = Screen::MUI_2BPP;
const TEXT: Font = Font(&fonts::NOTO_SC_24);
const CONTROLS: Font = minimal_ui::fonts::CONTROLS;
const ICONS: Font = Font(&fonts::ICONS_20);
const TEXTS: [&str; 4] = ["Settings 设置", "Hello, World! 0123", "clip right", "left"];

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../ref/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The clut as clut_dma and mui_2bpp keep it in memory: the colours of
/// an entry in code order, each little endian.
fn clut_bytes(c: &Clut) -> Vec<u8> {
    c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

/// the scene of ref.c
fn scene(c: &mut Canvas, map: &mut [u8]) {
    c.draw_text(TEXT, 8, 40, TEXTS[0]);
    c.draw_text(TEXT, 8, 72, TEXTS[1]);
    c.draw_text(TEXT, 200, 104, TEXTS[2]);
    c.draw_text(TEXT, -6, 136, TEXTS[3]);
    c.draw_control(CONTROLS, 8, 232, 28, 0xE835);
    c.draw_control(CONTROLS, 44, 232, 28, 0xE9DE);
    c.draw_control(CONTROLS, 80, 232, 28, 0xE836);
    c.draw_control(CONTROLS, 116, 232, 28, 0xE837);
    c.draw_text(ICONS, 28, 18, "\u{ebdf}\u{ebe3}");
    c.draw_text(ICONS, 192, 18, "\u{e1a5}");
    c.draw_box(150, 200, 40, 10);
    c.draw_frame(150, 214, 40, 12);
    mark_bar(map, c, 16, 144, 104, 32, roles::INVERTED);
    mark_bar(map, c, 144, 144, 80, 32, roles::BUTTON);
}

fn full() -> (Vec<u8>, Vec<u8>) {
    let mut buf = vec![0u8; buffer_len(S.width_px, S.tile_rows())];
    let mut map = vec![0u8; map_len(S.width_px, S.tile_rows())];
    let mut c = Canvas::new(&mut buf, &S, 0, 0, S.tile_rows());
    c.clear_pass();
    reset_map(&mut map, &c);
    scene(&mut c, &mut map);
    (buf, map)
}

#[test]
fn cluts() {
    assert_eq!(clut_bytes(&theme::LIGHT_444), data("clut_light.bin"), "light");
    assert_eq!(clut_bytes(&theme::DARK_444), data("clut_dark.bin"), "dark");
}

#[test]
fn bitmap_and_map() {
    let (buf, map) = full();
    let want = data("buffer.bin");
    let differ = buf.iter().zip(&want).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes of the bitmap differ");
    assert_eq!(map, data("map.bin"), "tile map");
}

#[test]
fn stream() {
    let (buf, map) = full();
    let mut out = Vec::new();
    let mut tx = vec![0u8; tx_len::<Rgb444>(S.width_px)];
    for tr in 0..S.tile_rows() {
        for r in 0..8 {
            let start = (tr as usize * 8 + r) * S.stride_bytes();
            let n = expand_row_444(&buf[start..start + S.stride_bytes()], &map, tr as usize * S.tile_cols() as usize, &theme::LIGHT_444, &mut tx);
            out.extend_from_slice(&tx[..n]);
        }
    }
    assert_eq!(out.len(), 86400);
    assert!(out == data("stream.bin"), "stream");
}

#[test]
fn widths() {
    let text = String::from_utf8(data("widths.txt")).unwrap();
    for (line, t) in text.lines().zip(TEXTS) {
        let w: i32 = line.split_once(' ').unwrap().0.parse().unwrap();
        assert_eq!(TEXT.text_width(t), w, "{t}");
    }
}

/// the scene in passes of n tile rows, the bitmap and the tile map of n
/// tile rows: each pass the same as those rows of the full bitmap and map
fn passes(n: u16) {
    use minimal_ui::screen::get_nibble;
    let (want, want_map) = full();
    let mut buf = vec![0u8; buffer_len(S.width_px, n)];
    let mut map = vec![0u8; map_len(S.width_px, n)];
    let cols = S.tile_cols() as usize;
    let mut row = 0;
    while row < S.tile_rows() {
        let end = (row + n).min(S.tile_rows());
        let mut c = Canvas::new(&mut buf, &S, row, row, end);
        c.clear_pass();
        reset_map(&mut map, &c);
        scene(&mut c, &mut map);
        let len = (end - row) as usize * 8 * S.stride_bytes();
        let at = row as usize * 8 * S.stride_bytes();
        assert!(buf[..len] == want[at..at + len], "pass of {n}: tile row {row}");
        for tr in row..end {
            for tx in 0..cols {
                let (got, want) = (get_nibble(&map, (tr - row) as usize * cols + tx), get_nibble(&want_map, tr as usize * cols + tx));
                assert_eq!(got, want, "pass of {n}: the role of tile ({tx}, {tr})");
            }
        }
        row = end;
    }
}

#[test]
fn passes_of_one_and_two_tile_rows() {
    passes(1);
    passes(2);
    passes(7);
}

/// The expansion by the table of a palette: the same bytes as the colours
/// of the clut pixel by pixel (clut_dma's formula), every palette, every
/// byte value, both themes.
#[test]
fn expansion_by_palette() {
    use minimal_ui::clut::color;
    use minimal_ui::screen::get_nibble;
    for clut in [&theme::LIGHT_444, &theme::DARK_444] {
        let mut map = vec![0u8; map_len(S.width_px, S.tile_rows())];
        for (i, m) in map.iter_mut().enumerate() {
            *m = (i * 0x31) as u8;
        }
        for start in [0usize, 60, 120, 180, 196] {
            let row: Vec<u8> = (0..S.stride_bytes()).map(|i| (start + i) as u8).collect();
            for tr in [0u16, 7, 29] {
                let mut a = vec![0u8; tx_len::<Rgb444>(S.width_px)];
                let n = expand_row_444(&row, &map, tr as usize * S.tile_cols() as usize, clut, &mut a);
                // pixel by pixel, as clut_dma
                let mut want = Vec::new();
                for x in (0..S.width_px as usize).step_by(2) {
                    let entry = &clut[get_nibble(&map, tr as usize * S.tile_cols() as usize + x / 8) as usize];
                    let code = |x: usize| (row[x / 4] >> (6 - 2 * (x & 3))) & 3;
                    let (c0, c1) = (color(entry, code(x)) & 0x0FFF, color(entry, code(x + 1)) & 0x0FFF);
                    want.extend([(c0 >> 4) as u8, ((c0 & 15) << 4 | c1 >> 8) as u8, c1 as u8]);
                }
                assert_eq!(&a[..n], &want[..]);
            }
        }
    }
}
