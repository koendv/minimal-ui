// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The demo menu (demo/forms.rs, after mui_2bpp's), on the ST7789 model,
//! with a key sequence through all its forms and fields. After each key the
//! screen the model shows and the tile rows sent, against
//! tests/ref/data/demo.txt: the crate's own frames, approved by eye.
//! MINIMAL_UI_BLESS=1 writes it anew, from the full buffer, and the frames
//! as PNM to target/demo/. With the full buffer and with buffers of one,
//! two and seven tile rows. A frame that differs is written as PNM to
//! target/demo-ROWS-NN.pnm.
//!
//! At 8 and 4 bpp the same keys, then the dark theme: the frames against
//! tests/ref/data/demo8.txt and demo4.txt, written as PNM to
//! target/demo8/ and target/demo4/ to look at, MINIMAL_UI_BLESS=1 the
//! references anew; the tile rows sent those of demo.txt; strips of 1, 5
//! and 16 rows the same screens and braille as one strip of the screen.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_24.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};
use minimal_ui::sim::{model, NoDelay};
use sha2::{Digest, Sha256};

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

enum Key {
    Ev(Event),
    Status([u8; 5]),
}

/// the keys, each with the name of its frame: through every form and
/// field of the demo, the language switched by select, a check toggled, the
/// bar and the option stepped by up and down (Edit::Select), the radio
/// buttons, the status changed twice; as tools/board_check.py (n p s u d:
/// next, prev, select, up, down; 1, 2: the status)
fn keys() -> Vec<(Key, &'static str)> {
    use Event::*;
    use Key::Ev;
    vec![
        (Ev(Next), "next: Serial"),
        (Ev(Prev), "prev: Settings"),
        (Ev(Select), "select: the settings form"),
        (Ev(Select), "select: Chinese, the menu restarts"),
        (Ev(Select), "select: the settings form"),
        (Ev(Next), "next: backlight"),
        (Ev(Select), "select: backlight off"),
        (Ev(Next), "next: brightness"),
        (Ev(Up), "up: brightness 9"),
        (Ev(Up), "up: brightness 10"),
        (Ev(Down), "down: brightness 9"),
        (Key::Status([1, 2, 0, 1, 1]), "status: battery low, no wifi, a warning"),
        (Ev(Next), "next: sleep"),
        (Ev(Next), "next: back"),
        (Ev(Select), "select: main menu"),
        (Ev(Next), "next: serial"),
        (Ev(Select), "select: the serial form"),
        (Ev(Up), "up: 38400"),
        (Ev(Up), "up: 57600"),
        (Ev(Next), "next: 1 stop bit"),
        (Ev(Next), "next: 2 stop bits"),
        (Ev(Select), "select: 2 stop bits"),
        (Ev(Prev), "prev: 1 stop bit"),
        (Ev(Select), "select: 1 stop bit"),
        (Ev(Next), "next: 2 stop bits"),
        (Ev(Next), "next: back"),
        (Key::Status([8, 2, 0, 1, 0]), "status: charging"),
        (Ev(Select), "select: main menu, the cursor on serial"),
        (Ev(Next), "next: about"),
        (Ev(Select), "select: the about form, the focus on back"),
        (Ev(Next), "next: back, the only field"),
        (Ev(Select), "select: main menu, by back"),
    ]
}

#[test]
fn demo_menu_full_buffer() {
    run(SCREEN.tile_rows());
}

#[test]
fn demo_menu_one_tile_row() {
    run(1);
}

#[test]
fn demo_menu_two_tile_rows() {
    run(2);
}

/// a number of tile rows that is not a divisor of the screen's 30
#[test]
fn demo_menu_seven_tile_rows() {
    run(7);
}

/// the demo with a bitmap of buf_rows tile rows
fn run(buf_rows: u16) {
    let root = env!("CARGO_MANIFEST_DIR");
    let refpath = format!("{root}/../tests/ref/data/demo.txt");
    // blessed from the full buffer alone, the other runs not compared
    let bless = std::env::var("MINIMAL_UI_BLESS").is_ok();
    if bless && buf_rows != SCREEN.tile_rows() {
        return;
    }
    if bless {
        std::fs::create_dir_all(format!("{root}/../target/demo")).unwrap();
    }
    let keys = keys();

    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    m.borrow_mut().take_rows();

    let mut bitmap = vec![0u8; buffer_len(SCREEN.width_px, buf_rows)];
    let mut map = vec![0u8; map_len(SCREEN.width_px, buf_rows)];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    let mut shown = 0;

    let mut lines = Vec::new();
    let mut frame = |n: usize, name: &str, menu_rows: Option<(usize, usize)>| {
        let screen = m.borrow().screen(0, y_off, 240, 240);
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        let (lo, hi) = menu_rows.map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)).unwrap();
        if bless {
            std::fs::write(format!("{root}/../target/demo/{n:02}.pnm"), minimal_ui::sim::pnm(&screen, 240, 240)).unwrap();
        }
        lines.push((format!("{n} {lo} {hi} {hash} {name}"), screen));
    };

    menu.update(Event::Refresh, &mut state).unwrap();
    let rows = m.borrow_mut().take_rows();
    frame(0, "start: main menu", rows);
    for (i, (key, name)) in keys.into_iter().enumerate() {
        match key {
            Key::Ev(e) => {
                menu.update(e, &mut state).unwrap();
                // a new language, when the option is no longer edited: the
                // menu starts again in the other language, as menu.c
                if !menu.editing() && state.language != shown {
                    shown = state.language;
                    menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                    menu.update(Event::Refresh, &mut state).unwrap();
                }
            }
            Key::Status(s) => {
                state.status = s;
                menu.update(Event::Status, &mut state).unwrap();
            }
        }
        let rows = m.borrow_mut().take_rows();
        frame(i + 1, name, rows);
    }
    if bless {
        let text: String = lines.iter().map(|(l, _)| l.clone() + "\n").collect();
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).expect("tests/ref/data/demo.txt: MINIMAL_UI_BLESS=1 makes it");
    assert_eq!(want.lines().count(), lines.len(), "buffer of {buf_rows} tile rows: frames");
    let mut failed = Vec::new();
    for (n, (w, (l, screen))) in want.lines().zip(&lines).enumerate() {
        if w != l {
            let path = format!("{root}/../target/demo-{buf_rows}-{n:02}.pnm");
            std::fs::write(&path, minimal_ui::sim::pnm(screen, 240, 240)).unwrap();
            failed.push(format!("{l}\n  want {w}"));
        }
    }
    assert!(failed.is_empty(), "buffer of {buf_rows} tile rows: {} of {} frames differ:\n{}", failed.len(), lines.len(), failed.join("\n"));
}

/// The demo at BPP bits a pixel, in strips of H pixel rows: the lines (as
/// demo.txt), the screens, the braille of the last screen; its PNM
/// checked against the screen.
fn walk<const BPP: u32, const H: usize>() -> (Vec<String>, Vec<Vec<u8>>, String) {
    use minimal_ui::Print;
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    m.borrow_mut().take_rows();
    type M<'a, 'b, const BPP: u32, const H: usize> = Menu<'a, Demo, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 240, H>;
    let mut bitmap = vec![0u8; M::<BPP, H>::STRIP];
    let mem = Memory { bitmap: &mut bitmap, map: &mut [] };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu = M::<BPP, H>::new(&SCREEN, display, mem, &UI_EN);
    let mut shown = 0;
    let (mut lines, mut screens) = (Vec::new(), Vec::new());
    let mut frame = |n: usize, name: &str, menu_rows: Option<(usize, usize)>| {
        let screen = m.borrow().screen(0, y_off, 240, 240);
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        let (lo, hi) = menu_rows.map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)).unwrap();
        lines.push(format!("{n} {lo} {hi} {hash} {name}"));
        screens.push(screen);
    };
    menu.update(Event::Refresh, &mut state).unwrap();
    let rows = m.borrow_mut().take_rows();
    frame(0, "start: main menu", rows);
    let mut keys = keys();
    keys.push((Key::Ev(Event::Dark), "dark: the dark theme"));
    for (i, (key, name)) in keys.into_iter().enumerate() {
        match key {
            Key::Ev(e) => {
                menu.update(e, &mut state).unwrap();
                if !menu.editing() && state.language != shown {
                    shown = state.language;
                    menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                    menu.update(Event::Refresh, &mut state).unwrap();
                }
            }
            Key::Status(s) => {
                state.status = s;
                menu.update(Event::Status, &mut state).unwrap();
            }
        }
        let rows = m.borrow_mut().take_rows();
        frame(i + 1, name, rows);
    }
    let mut braille = String::new();
    menu.print(Print::Braille, &mut state, &mut braille).unwrap();
    // the PNM: the colours of the screen shown
    let mut pnm = String::new();
    menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
    let l: Vec<&str> = pnm.lines().collect();
    assert_eq!(&l[..4], &["-- screen pnm --", "P3", "240 240", "15"]);
    assert_eq!(*l.last().unwrap(), "-- end --");
    assert!(l.iter().all(|l| l.len() <= 70), "a line longer than 70 characters");
    let v: Vec<u16> = l[4..l.len() - 1].iter().flat_map(|l| l.split_whitespace()).map(|x| x.parse().unwrap()).collect();
    let mut want = Vec::new();
    for t in screens.last().unwrap().chunks(3) {
        let c0 = (t[0] as u16) << 4 | (t[1] >> 4) as u16;
        let c1 = ((t[1] & 0x0F) as u16) << 8 | t[2] as u16;
        for c in [c0, c1] {
            want.extend([(c >> 8) & 15, (c >> 4) & 15, c & 15]);
        }
    }
    assert!(v == want, "{BPP} bpp, strips of {H} pixel rows: the PNM differs from the screen");
    (lines, screens, braille)
}

/// The demo at 8 or 4 bpp: strips of 1, 5 and 16 rows against one strip
/// of the whole screen; its tile rows sent against demo.txt; its frames
/// against the reference, written as PNM.
fn depth<const BPP: u32>(whole: (Vec<String>, Vec<Vec<u8>>, String), strips: [(usize, (Vec<String>, Vec<Vec<u8>>, String)); 3]) {
    let root = env!("CARGO_MANIFEST_DIR");
    let (lines, screens, braille) = whole;
    let dir = format!("{root}/../target/demo{BPP}");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, screen) in screens.iter().enumerate() {
        std::fs::write(format!("{dir}/{n:02}.pnm"), minimal_ui::sim::pnm(screen, 240, 240)).unwrap();
    }
    assert_eq!(braille.lines().count(), 60);
    for (h, (l, s, b)) in &strips {
        assert!(*l == lines, "{BPP} bpp, strips of {h} rows: the frames differ from one strip of the screen");
        assert!(*s == screens);
        assert!(*b == braille, "{BPP} bpp, strips of {h} rows: the braille differs");
    }
    // the tile rows sent: those of 2 bpp
    let two = std::fs::read_to_string(format!("{root}/../tests/ref/data/demo.txt")).unwrap();
    for (w, l) in two.lines().zip(&lines) {
        let rows = |s: &str| s.split(' ').take(3).collect::<Vec<_>>().join(" ");
        assert_eq!(rows(w), rows(l), "{BPP} bpp: the tile rows sent differ from 2 bpp");
    }
    let refpath = format!("{root}/../tests/ref/data/demo{BPP}.txt");
    let text: String = lines.iter().map(|l| l.clone() + "\n").collect();
    if std::env::var("MINIMAL_UI_BLESS").is_ok() {
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).unwrap_or_else(|_| panic!("tests/ref/data/demo{BPP}.txt: MINIMAL_UI_BLESS=1 makes it, after looking at target/demo{BPP}/"));
    assert!(want == text, "{BPP} bpp: the frames differ from tests/ref/data/demo{BPP}.txt; the PNM in target/demo{BPP}/");
}

#[test]
fn demo_menu_8bpp() {
    depth::<8>(walk::<8, 240>(), [(1, walk::<8, 1>()), (5, walk::<8, 5>()), (16, walk::<8, 16>())]);
}

#[test]
fn demo_menu_4bpp() {
    depth::<4>(walk::<4, 240>(), [(1, walk::<4, 1>()), (5, walk::<4, 5>()), (16, walk::<4, 16>())]);
}

/// The screen printed: the PNM bitmap the same colours as the display
/// shows; braille 60 lines of at most 120 characters. With buffers of 1, 2,
/// 3, 7 (not a divisor of 30) and 30 tile rows, printed pass by pass: the
/// PNM each time the screen, the braille each time the same.
#[test]
fn print_the_screen() {
    let mut brailles = Vec::new();
    for rows in [1u16, 2, 3, 7, 30] {
        brailles.push((rows, print_with(rows)));
    }
    for (rows, b) in &brailles[1..] {
        assert!(*b == brailles[0].1, "{rows} tile rows: the braille differs from that of 1 tile row");
    }
}

/// The screen printed with a buffer of rows tile rows: the PNM checked
/// against the screen, the braille returned.
fn print_with(rows: u16) -> String {
    use minimal_ui::Print;
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let mut bitmap = vec![0u8; buffer_len(SCREEN.width_px, rows)];
    let mut map = vec![0u8; map_len(SCREEN.width_px, rows)];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    menu.update(Event::Refresh, &mut state).unwrap();
    menu.update(Event::Next, &mut state).unwrap();
    let shown = m.borrow().screen(0, y_off, 240, 240);

    let mut pnm = String::new();
    menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
    let lines: Vec<&str> = pnm.lines().collect();
    assert_eq!(&lines[..4], &["-- screen pnm --", "P3", "240 240", "15"]);
    assert_eq!(*lines.last().unwrap(), "-- end --");
    assert!(lines.iter().all(|l| l.len() <= 70), "a line longer than 70 characters");
    let v: Vec<u16> = lines[4..lines.len() - 1].iter().flat_map(|l| l.split_whitespace()).map(|x| x.parse().unwrap()).collect();
    assert_eq!(v.len(), 240 * 240 * 3);
    let mut want = Vec::new();
    for t in shown.chunks(3) {
        let c0 = (t[0] as u16) << 4 | (t[1] >> 4) as u16;
        let c1 = ((t[1] & 0x0F) as u16) << 8 | t[2] as u16;
        for c in [c0, c1] {
            want.extend([(c >> 8) & 15, (c >> 4) & 15, c & 15]);
        }
    }
    assert!(v == want, "{rows} tile rows: the PNM bitmap differs from the screen");

    let mut braille = String::new();
    menu.print(Print::Braille, &mut state, &mut braille).unwrap();
    assert_eq!(braille.lines().count(), 60);
    assert!(braille.lines().all(|l| l.chars().count() <= 120));
    // the next update after a print: the whole screen, as before it
    m.borrow_mut().take_rows();
    menu.update(Event::Prev, &mut state).unwrap();
    assert_eq!(m.borrow_mut().take_rows().map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)), Some((0, 29)));
    braille
}

/// Remote support: the keys of a board's console, a character a key,
/// through the preview on the PC. `n n s v`: three keys, then the screen as
/// braille; spaces ignored, so the same as `nnsv`; d down, no output; i the
/// screen as a PNM bitmap; an unknown character ignored.
#[test]
fn console_keys() {
    let run = |keys: &str| -> String {
        let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
        minimal_ui::sim::preview::<_, 2, 240>(&SCREEN, &UI_EN, &mut state, keys, None)
    };
    let a = run("n n s v");
    assert_eq!(a.lines().count(), 60);
    assert_eq!(a, run("nnsv"));
    assert_eq!(run("d"), "");
    assert!(run("i").starts_with("-- screen pnm --\nP3\n240 240\n15\n"));
    assert_eq!(run("n x v"), run("nv"));
}

/// the menu with a bitmap of rows tile rows and a tile map of map_rows
fn memory_of(rows: u16, map_rows: u16) {
    let (_m, spi, dc) = model();
    let tx = Box::leak(vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)].into_boxed_slice());
    let display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
    let bitmap = Box::leak(vec![0u8; buffer_len(SCREEN.width_px, rows)].into_boxed_slice());
    let map = Box::leak(vec![0u8; map_len(SCREEN.width_px, map_rows)].into_boxed_slice());
    let _menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, Memory { bitmap, map }, &UI_EN);
}

/// The tile map of the tile rows of the bitmap, not of the screen.
#[test]
#[should_panic(expected = "the tile map is not of the tile rows of the bitmap")]
fn a_tile_map_of_the_whole_screen_with_one_tile_row() {
    memory_of(1, SCREEN.tile_rows());
}

#[test]
#[should_panic(expected = "the tile map is not of the tile rows of the bitmap")]
fn a_tile_map_too_small() {
    memory_of(2, 1);
}

#[test]
#[should_panic(expected = "the bitmap is not 1 to all tile rows")]
fn a_bitmap_larger_than_the_screen() {
    memory_of(SCREEN.tile_rows() + 1, SCREEN.tile_rows() + 1);
}
