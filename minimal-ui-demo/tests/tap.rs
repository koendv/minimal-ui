// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Taps (Event::Tap): the nearest field takes the focus and acts. Each tap
//! against the same action by keys, the screens compared; the values in
//! the state.

#![allow(dead_code)]

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_24.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Print, Rgb444, SpiBus, Ui, Width};
use minimal_ui::sim::{model, Dc, NoDelay, Spi};

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;

fn demo() -> Demo {
    Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM }
}

/// A menu of the demo on the model of the ST7789, its memory leaked.
fn menu(state: &mut Demo) -> Menu<'static, Demo, SpiBus<'static, Spi, Dc>> {
    menu_on(&SCREEN, &UI_EN, state)
}

/// A menu of ui on screen, on the model of the ST7789, its memory leaked.
fn menu_on(screen: &'static minimal_ui::Screen, ui: &'static Ui<Demo>, state: &mut Demo) -> Menu<'static, Demo, SpiBus<'static, Spi, Dc>> {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(screen, display, mem, ui);
    m.update(Event::Refresh, state).unwrap();
    m
}

/// The screen after a line of keys and taps, as braille, and the state:
/// n p s u d h one key each, `tap X Y` a tap at x, y (Event::Tap).
fn after(line: &str) -> (String, Demo) {
    let mut state = demo();
    let mut m = menu(&mut state);
    let mut words = line.split_whitespace();
    while let Some(w) = words.next() {
        let ev = match w {
            "tap" => {
                let mut n = || words.next().and_then(|v| v.parse().ok()).expect("tap X Y");
                Event::Tap { x: n(), y: n() }
            }
            "n" => Event::Next,
            "p" => Event::Prev,
            "s" => Event::Select,
            "u" => Event::Up,
            "d" => Event::Down,
            "h" => Event::Home,
            _ => panic!("unknown key {w}"),
        };
        m.update(ev, &mut state).unwrap();
    }
    let mut screen = String::new();
    m.print(Print::Braille, &mut state, &mut screen).unwrap();
    (screen, state)
}

fn same(taps: &str, keys: &str) {
    let (a, _) = after(taps);
    let (b, _) = after(keys);
    assert!(a == b, "`{taps}` is not `{keys}`");
}

#[test]
fn a_tap_on_a_button_acts() {
    // the main menu: Settings, Serial, About at y 72, 104, 136
    same("tap 120 104", "n s");
    same("tap 120 136", "n n s");
    // on the right of the screen, the line still
    same("tap 230 72", "s");
}

#[test]
fn a_tap_on_a_checkbox_or_its_label_toggles() {
    // Settings: Language (option), Backlight (checkbox), Brightness (bar),
    // Sleep (checkbox)
    same("s tap 210 104", "s n s");
    // the label of the line: the checkbox
    same("s tap 30 104", "s n s");
    let (_, st) = after("s tap 210 168");
    assert!(st.sleep);
}

#[test]
fn a_value_field_is_selected_first_then_stepped_by_screen_half() {
    // Settings: Brightness at y 136, 8 now; the first tap selects it
    let (_, st) = after("s tap 200 136");
    assert_eq!(st.brightness, 8);
    same("s tap 200 136", "s n n");
    // then the right half up, the left half down
    let (_, st) = after("s tap 200 136 tap 200 136");
    assert_eq!(st.brightness, 9);
    let (_, st) = after("s tap 200 136 tap 40 136 tap 100 136");
    assert_eq!(st.brightness, 6);
    // the baud rate, selected on entering Serial: steps, wherever on its line
    let (_, st) = after("n s tap 200 72");
    assert_eq!(st.speed, 2);
    let (_, st) = after("n s tap 40 72");
    assert_eq!(st.speed, 0);
    // a tap wraps the option, as the language below
    let (_, st) = after("n s tap 40 72 tap 100 72");
    assert_eq!(st.speed, 7);
    // the language, selected on entering Settings: English, 中文, English
    let (_, st) = after("s tap 180 72 tap 180 72");
    assert_eq!(st.language, 0);
    // another field's line: that field, not a step of this one
    let (_, st) = after("s tap 40 136");
    assert_eq!((st.language, st.brightness), (0, 8));
}

#[test]
fn a_tap_on_a_radio_chooses() {
    // Serial: Stop bits, radio buttons "1" at x 128 and "2" at x 184
    let (_, st) = after("n s tap 190 104");
    assert_eq!(st.stop_bits, 1);
    let (_, st) = after("n s tap 190 104 tap 135 104");
    assert_eq!(st.stop_bits, 0);
}

#[test]
fn a_tap_on_nothing_does_nothing() {
    // the title and the status row take no tap
    same("s tap 120 30", "s");
    same("s tap 120 5", "s");
}

#[test]
fn a_tap_on_the_title_line_steps_no_value() {
    // Settings: the title at baseline 48, the title zone to row 55; the
    // language, the focus on entering, its bar from row 55, within half a
    // row pitch of the title's baseline
    same("s tap 200 48", "s");
    same("s tap 200 40", "s");
    let (_, st) = after("s tap 200 48 tap 200 40");
    assert_eq!(st.language, 0);
}

/// the demo's screen without a title zone: the fields right below the
/// status row
static NO_TITLE: minimal_ui::Screen = minimal_ui::Screen { title_tile_rows: 0, ..SCREEN };

/// a form of the language alone, its bar from row 31, the status row to
/// row 23
static LANGUAGE: Ui<Demo> = Ui {
    forms: &[Form {
        id: Page::Main,
        items: &[
            Item::Label { x: 8, y: 56, text: "Language" },
            Item::Option { x: 128, y: 56, id: Sel::Language, width: 96, options: &["English", "中文"] },
        ],
    }],
    font: TEXT,
    icons: ICONS,
    status: STATUS,
    line_tile_rows: 4,
};

#[test]
fn a_tap_on_the_status_row_steps_no_value() {
    let mut state = demo();
    let mut m = menu_on(&NO_TITLE, &LANGUAGE, &mut state);
    m.update(Event::Tap { x: 200, y: 20 }, &mut state).unwrap();
    assert_eq!(state.language, 0);
    // below the status row, the half pitch kept: the language steps
    m.update(Event::Tap { x: 200, y: 26 }, &mut state).unwrap();
    assert_eq!(state.language, 1);
}

#[test]
fn a_tap_goes_back_from_a_choice_screen() {
    // Back on Settings, its focus box from y 208 to 239 (baseline 232)
    same("s tap 120 232", "s n n n n s");
}
