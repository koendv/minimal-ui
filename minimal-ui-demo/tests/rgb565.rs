// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! RGB565: the expansions, RGB565 and RGB444, against the clut pixel by
//! pixel, on a screen of an odd number of tiles; the demo menu of
//! mui_2bpp in RGB444 and in RGB565, each pixel the same entry and code of
//! the clut; the PNM bitmap in RGB565; clear() of the whole RAM in RGB565,
//! on the ILI9341 and the GC9A01.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_24.rs");
}

use minimal_ui::clut::{color, expand_row_444, expand_row_565, Clut};
use minimal_ui::display::{GC9A01, GC9A01_ESPRESSIF, ILI9341, ILI9341_ADAFRUIT, ST7789_ADAFRUIT};
use minimal_ui::screen::{buffer_len, get_nibble, map_len, tx_len, Screen};
use minimal_ui::sim::{model, model_of, Dc, Model, NoDelay, Spi};
use minimal_ui::default_theme as theme;
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Orientation, Panel, Print, Rgb444, Rgb565, SpiBus, PixelFormat, Ui, Width};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;

/// expand_row_565() against the colours of the clut pixel by pixel, each
/// to_be_bytes(): a screen 248 wide (31 tiles: tile row 1 starts at an odd
/// tile, the high nibble of a byte of the map), every byte value at every
/// place of the row, tile rows 0 and 1, both themes.
#[test]
fn expansion_565() {
    let s = Screen { width_px: 248, height_px: 16, status_tile_rows: 0, title_tile_rows: 0, back_tile_rows: 0 };
    let cols = s.tile_cols() as usize;
    for clut in [&theme::LIGHT_565, &theme::DARK_565] {
        for v in 0..=255usize {
            let row: Vec<u8> = (0..s.stride_bytes()).map(|i| (v + i * 37) as u8).collect();
            let map: Vec<u8> = (0..map_len(s.width_px, 2)).map(|i| (i * 0x35 + v) as u8).collect();
            for tr in [0u16, 1] {
                let mut out = vec![0u8; tx_len::<Rgb565>(s.width_px)];
                let n = expand_row_565(&row, &map, tr as usize * cols, clut, &mut out);
                let mut want = Vec::new();
                for x in 0..s.width_px as usize {
                    let entry = &clut[get_nibble(&map, tr as usize * cols + x / 8) as usize];
                    let code = (row[x / 4] >> (6 - 2 * (x & 3))) & 3;
                    want.extend(color(entry, code).to_be_bytes());
                }
                assert_eq!(n, 2 * s.width_px as usize);
                assert!(out[..n] == want[..], "v {v}, tile row {tr}");
            }
        }
    }
}

/// expand_row_444() as expansion_565(): 2 pixels in 3 bytes, R0G0 B0R1
/// G1B1, from the colours of the clut pixel by pixel.
#[test]
fn expansion_444() {
    let s = Screen { width_px: 248, height_px: 16, status_tile_rows: 0, title_tile_rows: 0, back_tile_rows: 0 };
    let cols = s.tile_cols() as usize;
    for clut in [&theme::LIGHT_444, &theme::DARK_444] {
        for v in 0..=255usize {
            let row: Vec<u8> = (0..s.stride_bytes()).map(|i| (v + i * 37) as u8).collect();
            let map: Vec<u8> = (0..map_len(s.width_px, 2)).map(|i| (i * 0x35 + v) as u8).collect();
            for tr in [0u16, 1] {
                let mut out = vec![0u8; tx_len::<Rgb444>(s.width_px)];
                let n = expand_row_444(&row, &map, tr as usize * cols, clut, &mut out);
                let mut want = Vec::new();
                for x in (0..s.width_px as usize).step_by(2) {
                    let c = |x: usize| {
                        let entry = &clut[get_nibble(&map, tr as usize * cols + x / 8) as usize];
                        color(entry, (row[x / 4] >> (6 - 2 * (x & 3))) & 3) & 0x0FFF
                    };
                    let (c0, c1) = (c(x), c(x + 1));
                    want.extend([(c0 >> 4) as u8, ((c0 & 15) << 4 | c1 >> 8) as u8, c1 as u8]);
                }
                assert_eq!(n, 3 * s.width_px as usize / 2);
                assert!(out[..n] == want[..], "v {v}, tile row {tr}");
            }
        }
    }
}

type M<F> = Menu<'static, Demo, SpiBus<'static, Spi, Dc>, F>;

/// The demo menu in format F on the model of the ST7789, a bitmap of one
/// tile row; nothing drawn yet.
fn demo<F: PixelFormat>(format: F) -> (Rc<RefCell<Model>>, M<F>) {
    let (m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<F>(SCREEN.width_px)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, format);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(SCREEN.width_px, 1)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(SCREEN.width_px, 1)].into_boxed_slice()),
    };
    (m, Menu::new(&SCREEN, display, mem, &UI_EN))
}

fn state() -> Demo {
    Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM }
}

enum Key {
    Ev(Event),
    Status([u8; 5]),
}

/// the keys of tests/demo.rs, and the themes: dark at the fifth key, light
/// at the 27th, dark at the 37th
fn keys() -> Vec<Key> {
    use Event::*;
    let mut k: Vec<Key> = [Next, Prev, Select, Select, Next, Select, Select, Next, Select, Next, Select, Next, Next, Prev, Select].into_iter().map(Key::Ev).collect();
    k.push(Key::Status([1, 2, 0, 1, 1]));
    k.extend([Next, Next, Select, Next, Select, Select, Next, Next, Select, Next, Next, Select, Prev, Select, Next, Next].into_iter().map(Key::Ev));
    k.push(Key::Status([8, 2, 0, 1, 0]));
    k.extend([Select, Next, Select, Next, Select].into_iter().map(Key::Ev));
    k.insert(4, Key::Ev(Dark));
    k.insert(26, Key::Ev(Light));
    k.insert(36, Key::Ev(Dark));
    k
}

/// A key to a menu, as tests/demo.rs: a new language when the option is no
/// longer edited.
fn press<F: PixelFormat>(menu: &mut M<F>, state: &mut Demo, shown: &mut u8, key: &Key) {
    match key {
        Key::Ev(e) => {
            menu.update(*e, state).unwrap();
            if !menu.editing() && state.language != *shown {
                *shown = state.language;
                menu.set_ui(if *shown == 0 { &UI_EN } else { &UI_ZH });
                menu.update(Event::Refresh, state).unwrap();
            }
        }
        Key::Status(s) => {
            state.status = *s;
            menu.update(Event::Status, state).unwrap();
        }
    }
}

/// The pairs of colours of one clut entry and code: RGB444, RGB565, both
/// themes.
fn pairs() -> HashSet<(u16, u16)> {
    let mut p = HashSet::new();
    let themes: [(&Clut, &Clut); 2] = [(&theme::LIGHT_444, &theme::LIGHT_565), (&theme::DARK_444, &theme::DARK_565)];
    for (c444, c565) in themes {
        for e in 0..16 {
            for code in 0..4 {
                p.insert((color(&c444[e], code) & 0x0FFF, color(&c565[e], code)));
            }
        }
    }
    p
}

/// The demo in RGB444 and in RGB565, key by key: each pixel of the screen
/// the two colours of one clut entry and code. Not a map from one format to
/// the other: two colours may round to one in RGB444, not to the same
/// RGB565. The same rows sent: 4 bytes in RGB565 for 3 in RGB444.
#[test]
fn demo_444_and_565() {
    let pairs = pairs();
    let (m4, mut menu4) = demo(Rgb444);
    let (m5, mut menu5) = demo(Rgb565);
    assert!(!m4.borrow().rgb565 && m5.borrow().rgb565);
    let (mut s4, mut s5) = (state(), state());
    let (mut shown4, mut shown5) = (0, 0);
    let seen = RefCell::new(HashSet::new());
    let check = |n: usize| {
        let (a, b) = (m4.borrow(), m5.borrow());
        let (p4, p5) = (a.pixels(0, 20, 240, 240), b.pixels(0, 20, 240, 240));
        seen.borrow_mut().extend(p4.iter().zip(&p5).map(|(&x, &y)| (x, y)));
        let bad = p4.iter().zip(&p5).filter(|&(&x, &y)| !pairs.contains(&(x, y))).count();
        assert_eq!(bad, 0, "frame {n}: {bad} pixels not of one clut entry and code");
        assert_eq!(a.bytes * 4, b.bytes * 3, "frame {n}: not the same pixels sent");
    };
    menu4.update(Event::Refresh, &mut s4).unwrap();
    menu5.update(Event::Refresh, &mut s5).unwrap();
    check(0);
    for (i, key) in keys().iter().enumerate() {
        press(&mut menu4, &mut s4, &mut shown4, key);
        press(&mut menu5, &mut s5, &mut shown5, key);
        check(i + 1);
    }
    // both themes shown: the background of the content (role 0, code 0)
    for (c444, c565) in [(&theme::LIGHT_444, &theme::LIGHT_565), (&theme::DARK_444, &theme::DARK_565)] {
        assert!(seen.borrow().contains(&(color(&c444[0], 0) & 0x0FFF, color(&c565[0], 0))));
    }
}

/// The PNM bitmap in RGB565: maxval 255, lines of at most 70 characters,
/// the values the pixels of the model, 5 and 6 bits widened to 8.
#[test]
fn pnm_565() {
    let (m, mut menu) = demo(Rgb565);
    let mut state = state();
    menu.update(Event::Refresh, &mut state).unwrap();
    menu.update(Event::Next, &mut state).unwrap();
    let shown = m.borrow().pixels(0, 20, 240, 240);
    let mut pnm = String::new();
    menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
    let lines: Vec<&str> = pnm.lines().collect();
    assert_eq!(&lines[..4], &["-- screen pnm --", "P3", "240 240", "255"]);
    assert_eq!(*lines.last().unwrap(), "-- end --");
    assert!(lines.iter().all(|l| l.len() <= 70), "a line longer than 70 characters");
    let v: Vec<u16> = lines[4..lines.len() - 1].iter().flat_map(|l| l.split_whitespace()).map(|x| x.parse().unwrap()).collect();
    let wide = |x: u16, bits: u32| x << (8 - bits) | x >> (2 * bits - 8);
    let want: Vec<u16> = shown.iter().flat_map(|&c| [wide(c >> 11, 5), wide((c >> 5) & 63, 6), wide(c & 31, 5)]).collect();
    assert_eq!(v.len(), 240 * 240 * 3);
    assert!(v == want, "the PNM bitmap differs from the screen");
}

/// init() sets the model to RGB565; clear() blacks the whole RAM, ram_w x
/// ram_h x 2 bytes: the ILI9341 normal and rotated, the GC9A01 flipped.
#[test]
fn clear_565() {
    use Orientation::{Flip, Normal, Rot90};
    let cases = [
        (240, 320, Panel::new(&ILI9341, 240, 320, 0, 0, Normal), ILI9341_ADAFRUIT),
        (240, 320, Panel::new(&ILI9341, 240, 320, 0, 0, Rot90), ILI9341_ADAFRUIT),
        (240, 240, Panel::new(&GC9A01, 240, 240, 0, 0, Flip), GC9A01_ESPRESSIF),
    ];
    for (w, h, panel, seq) in cases {
        let (m, spi, dc) = model_of(Model::new(w, h));
        m.borrow_mut().ram.fill(0xFFFF);
        let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb565>(240)].into_boxed_slice());
        let mut display = Display::new(SpiBus::new(spi, dc, tx), panel, Rgb565);
        display.init(seq, &mut NoDelay).unwrap();
        display.clear().unwrap();
        let m = m.borrow();
        assert!(m.rgb565, "madctl {:#04x}: COLMOD", panel.madctl);
        assert_eq!(m.bytes, (w * h * 2) as u64, "madctl {:#04x}", panel.madctl);
        assert!(m.ram.iter().all(|&c| c == 0), "madctl {:#04x}: not all black", panel.madctl);
    }
}
