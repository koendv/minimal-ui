// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Event::Back and Event::Step, the events of a touch panel's navigation
//! (touch-nav): Back as a Back button; Step by size, held at the ends,
//! never wrapping, the same in either edit mode, never entering an edit
//! mode.

#![allow(dead_code)]

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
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

fn menu<A: App>(ui: &'static Ui<A>, state: &mut A) -> Menu<'static, A, SpiBus<'static, Spi, Dc>> {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, ui);
    m.update(Event::Refresh, state).unwrap();
    m
}

/// The keys of a board's console, a character a key (n p s u d h r),
/// spaces ignored.
fn keys<B: minimal_ui::Bus>(m: &mut Menu<'_, Demo, B>, keys: &str, state: &mut Demo) {
    for c in keys.chars() {
        let ev = match c {
            'n' => Event::Next,
            'p' => Event::Prev,
            's' => Event::Select,
            'u' => Event::Up,
            'd' => Event::Down,
            'h' => Event::Home,
            'r' => Event::Refresh,
            _ => continue,
        };
        m.update(ev, state).unwrap();
    }
}

/// keys on the console, then events; the screen as braille and the state
fn after(k: &str, events: &[Event]) -> (String, Demo) {
    let mut state = demo();
    let mut m = menu(&UI_EN, &mut state);
    keys(&mut m, k, &mut state);
    for &e in events {
        m.update(e, &mut state).unwrap();
    }
    let mut screen = String::new();
    m.print(Print::Braille, &mut state, &mut screen).unwrap();
    (screen, state)
}

const UP1: Event = Event::Step { up: true, size: 1 };
const DOWN1: Event = Event::Step { up: false, size: 1 };
const UP10: Event = Event::Step { up: true, size: 10 };
const DOWN10: Event = Event::Step { up: false, size: 10 };

#[test]
fn back_is_the_back_button() {
    // Settings, then Back: as its Back button (four fields down, select)
    assert!(after("s", &[Event::Back]).0 == after("s n n n n s", &[]).0);
    // Serial, then Back
    assert!(after("n s", &[Event::Back]).0 == after("n s n n n s", &[]).0);
}

/// Back with no form to go back to goes Home: the first form, the cursor
/// on its first field (mui does nothing)
#[test]
fn back_on_the_first_form_stays() {
    assert!(after("", &[Event::Back]).0 == after("", &[]).0);
    assert!(after("n", &[Event::Back]).0 == after("", &[]).0);
}

/// arm_can_tool's case, with the demo's forms: another user interface,
/// then a form by goto(); nothing to go back to, Back goes to the first form
#[test]
fn back_after_set_ui_and_goto_goes_to_the_first_form() {
    let mut state = demo();
    let mut m = menu(&UI_EN, &mut state);
    m.set_ui(&UI_EN);
    m.goto(Page::Settings, 0, &mut state);
    m.update(Event::Refresh, &mut state).unwrap();
    let mut settings = String::new();
    m.print(Print::Braille, &mut state, &mut settings).unwrap();
    assert!(settings != after("", &[]).0, "on Settings");
    m.update(Event::Back, &mut state).unwrap();
    let mut screen = String::new();
    m.print(Print::Braille, &mut state, &mut screen).unwrap();
    assert!(screen == after("", &[]).0, "Back: the first form");
}

#[test]
fn step_moves_a_bar_by_size_held_between_min_and_max() {
    // Settings: Brightness 0..16, now 8, the third field
    assert_eq!(after("s n n", &[UP1]).1.brightness, 9);
    assert_eq!(after("s n n", &[DOWN1]).1.brightness, 7);
    assert_eq!(after("s n n", &[UP10]).1.brightness, 16); // 18 held at 16
    assert_eq!(after("s n n", &[DOWN10]).1.brightness, 0); // -2 held at 0
    // at the top a step of one stops (the bar does not wrap)
    assert_eq!(after("s n n", &[UP10, UP1]).1.brightness, 16);
}

#[test]
fn step_moves_an_option_by_size_and_stops_at_its_ends() {
    // Serial: Baud rate, with the focus on entering, 19200 (1 of 0..7) now
    assert_eq!(after("n s", &[UP1]).1.speed, 2);
    assert_eq!(after("n s", &[UP10]).1.speed, 7); // held at the last
    assert_eq!(after("n s", &[DOWN1]).1.speed, 0);
    assert_eq!(after("n s", &[DOWN1, DOWN1]).1.speed, 0); // no wrap
}

#[test]
fn the_language_stays_chinese_however_far_to_the_right() {
    // Settings: Language, English or 中文, with the focus on entering
    assert_eq!(after("s", &[UP1]).1.language, 1);
    assert_eq!(after("s", &[UP1, UP1, UP1]).1.language, 1);
    assert_eq!(after("s", &[UP1, DOWN1, DOWN1]).1.language, 0);
}

fn mv(down: bool, n: u8) -> Event {
    Event::Move { down, n }
}

#[test]
fn move_goes_n_fields_and_stops_at_the_ends() {
    // the main menu: Settings, Serial, About
    assert!(after("", &[mv(true, 1)]).0 == after("n", &[]).0);
    assert!(after("", &[mv(true, 2)]).0 == after("n n", &[]).0);
    // past the last: held there, no wrap to the first
    assert!(after("", &[mv(true, 5)]).0 == after("n n", &[]).0);
    assert!(after("", &[mv(true, 2), mv(true, 1)]).0 == after("n n", &[]).0);
    // up from the first: held
    assert!(after("", &[mv(false, 1)]).0 == after("", &[]).0);
    // Settings: Language, Backlight, Brightness, Sleep, Back
    assert!(after("s", &[mv(true, 10)]).0 == after("s n n n n", &[]).0);
    assert!(after("s", &[mv(true, 10), mv(false, 2)]).0 == after("s n n", &[]).0);
}

#[test]
fn a_move_does_not_change_values() {
    // Settings: Brightness, then a move down (the demo has no edit mode:
    // Edit::Select; the edit mode: mod numbers)
    let (_, st) = after("s n n", &[mv(true, 1)]);
    assert_eq!((st.brightness, st.speed), (8, 1));
}

#[test]
fn step_on_a_button_does_nothing() {
    let (a, st) = after("", &[UP1, DOWN10]);
    assert!(a == after("", &[]).0);
    assert_eq!((st.brightness, st.speed), (8, 1));
}

mod numbers {
    //! a signed number, -50..50, held at its limits by big steps
    use super::*;

    #[derive(Clone, Copy, PartialEq)]
    pub enum P {
        A,
    }
    #[derive(Clone, Copy)]
    pub enum N {
        V,
    }
    #[derive(Clone, Copy, PartialEq)]
    pub enum Never {}
    pub struct S {
        pub v: i16,
    }
    impl App for S {
        type Page = P;
        type Flag = Never;
        type Num = N;
        type Sel = Never;
        type Txt = Never;
        type Level = Never;
        type List = Never;
        type Exit = Never;
        type Picture = Never;
        type Theme = minimal_ui::DefaultTheme;
        const EDIT: Edit = Edit::UpDown;
        fn num(&mut self, _: N) -> &mut i16 {
            &mut self.v
        }
    }
    pub static UI: Ui<S> = Ui {
        forms: &[Form {
            id: P::A,
            items: &[
                Item::Label { x: 8, y: 40, text: "NUMBER" },
                Item::Number { x: 150, y: 72, id: N::V, min: -50, max: 50, step: 1, wrap: true, format: minimal_ui::Format::Decimal },
            ],
        }],
        font: Font(&fonts::NOTO_SC_24),
        icons: Font(&fonts::ICONS_20),
        status: &[],
        line_tile_rows: 4,
    };

    fn stepped(start: i16, events: &[Event]) -> i16 {
        let mut s = S { v: start };
        let mut m = menu(&UI, &mut s);
        for &e in events {
            m.update(e, &mut s).unwrap();
        }
        s.v
    }

    pub static CHAR_UI: Ui<S> = Ui {
        forms: &[Form { id: P::A, items: &[Item::Label { x: 8, y: 40, text: "CHAR" }, Item::Char { x: 150, y: 72, id: N::V }] }],
        font: Font(&fonts::NOTO_SC_24),
        icons: Font(&fonts::ICONS_20),
        status: &[],
        line_tile_rows: 4,
    };

    fn chars(start: u8, events: &[Event]) -> u8 {
        let mut s = S { v: start as i16 };
        let mut m = menu(&CHAR_UI, &mut s);
        for &e in events {
            m.update(e, &mut s).unwrap();
        }
        s.v as u8
    }

    // Edit::UpDown: the edit mode
    #[test]
    fn move_leaves_an_edit_mode_and_does_not_change_values() {
        let mut s = S { v: 5 };
        let mut m = menu(&UI, &mut s);
        m.update(Event::Select, &mut s).unwrap();
        assert!(m.editing());
        m.update(mv(true, 1), &mut s).unwrap();
        assert!(!m.editing());
        m.update(Event::Next, &mut s).unwrap();
        assert_eq!(s.v, 5);
    }

    #[test]
    fn step_enters_no_edit_mode() {
        // after a step, next does not step the value: no edit mode
        let mut s = S { v: 5 };
        let mut m = menu(&UI, &mut s);
        m.update(UP1, &mut s).unwrap();
        assert!(!m.editing());
        m.update(Event::Next, &mut s).unwrap();
        assert_eq!(s.v, 6);
    }

    #[test]
    fn step_moves_a_character_through_space_digits_letters_held_at_the_ends() {
        assert_eq!(chars(b' ', &[UP1]), b'0');
        assert_eq!(chars(b'9', &[UP1]), b'A');
        assert_eq!(chars(b'Z', &[UP1]), b'a');
        assert_eq!(chars(b'a', &[DOWN1]), b'Z');
        assert_eq!(chars(b'0', &[DOWN1]), b' ');
        assert_eq!(chars(b' ', &[DOWN1]), b' ');
        assert_eq!(chars(b'z', &[UP1]), b'z');
        assert_eq!(chars(b'x', &[UP10]), b'z');
        assert_eq!(chars(b'A', &[DOWN10]), b'0');
    }

    #[test]
    fn step_moves_a_signed_number_by_size_held_between_min_and_max() {
        assert_eq!(stepped(0, &[UP10]), 10);
        assert_eq!(stepped(0, &[DOWN10, DOWN10]), -20);
        assert_eq!(stepped(45, &[UP10]), 50);
        assert_eq!(stepped(-45, &[DOWN10]), -50);
        assert_eq!(stepped(0, &[Event::Step { up: true, size: 100 }]), 50);
        assert_eq!(stepped(5, &[UP1]), 6);
        // at its ends a step of one stops: no wrap
        assert_eq!(stepped(50, &[UP1]), 50);
        assert_eq!(stepped(-50, &[DOWN1]), -50);
    }
}
