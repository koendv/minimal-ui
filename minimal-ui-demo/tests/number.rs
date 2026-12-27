// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A number on its grid min, min + step, ..= max: keys a step, held at the
//! ends or wrapping; drags held there. A value off the grid is drawn as it is and
//! goes to the next grid value. The whole range of i16, no wrap within it.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{App, Display, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, Print, Rgb444, SpiBus, Ui};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
}
#[derive(Clone, Copy)]
enum Num {
    N,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

struct S {
    n: i16,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = Num;
    type Sel = No;
    type Txt = No;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn num(&mut self, _: Num) -> &mut i16 {
        &mut self.n
    }
}

const fn number(min: i16, max: i16, step: u16, format: Format) -> Item<S> {
    number_wrap(min, max, step, true, format)
}

const fn number_wrap(min: i16, max: i16, step: u16, wrap: bool, format: Format) -> Item<S> {
    Item::Number { x: 80, y: 72, id: Num::N, min, max, step, wrap, format }
}

/// The state after the events and the screen in braille, the item alone.
fn run(item: Item<S>, mut st: S, events: &[Event]) -> (i16, String) {
    let items: &'static [Item<S>] = Box::leak(Box::new([item]));
    let ui: &'static Ui<S> = Box::leak(Box::new(Ui {
        forms: Box::leak(Box::new([Form { id: Page::Main, items }])),
        font: Font(&fonts::NOTO_SC_24),
        icons: Font(&fonts::ICONS_20),
        status: &[],
        line_tile_rows: 4,
    }));
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 2)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 2)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, ui);
    m.update(Event::Refresh, &mut st).unwrap();
    for &e in events {
        m.update(e, &mut st).unwrap();
    }
    let mut out = String::new();
    m.print(Print::Braille, &mut st, &mut out).unwrap();
    (st.n, out)
}

const UP: Event = Event::Up;
const DOWN: Event = Event::Down;
const fn drag(up: bool, size: u8) -> Event {
    Event::Step { up, size }
}

#[test]
fn steps_on_the_grid_and_off_it() {
    let cases = [
        ("up", 300, UP, 305),
        ("down", 300, DOWN, 295),
        ("off the grid, up", 352, UP, 355),
        ("off the grid, down", 352, DOWN, 350),
        ("up past max", 450, UP, 100),
        ("down past min", 100, DOWN, 450),
        ("off the grid, up to max", 448, UP, 450),
        ("off the grid, down to min", 102, DOWN, 100),
        ("above max, up", 500, UP, 100),
        ("above max, down", 500, DOWN, 445),
        ("below min, up", -1, UP, 105),
        ("below min, down", -1, DOWN, 450),
        ("a drag of 3 up", 300, drag(true, 3), 315),
        ("a drag of 3 up, off the grid", 352, drag(true, 3), 365),
        ("a drag of 3 down, off the grid", 352, drag(false, 3), 340),
        ("a drag held at max", 445, drag(true, 10), 450),
        ("a drag held at min", 110, drag(false, 10), 100),
        ("a drag of 0", 352, drag(true, 0), 352),
    ];
    for (name, n, event, want) in cases {
        let got = run(number(100, 450, 5, Format::Decimal), S { n }, &[event]).0;
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn the_ends_of_i16() {
    let all = || number(i16::MIN, i16::MAX, 1, Format::Decimal);
    let cases = [
        (all(), i16::MAX, UP, i16::MIN),
        (all(), i16::MIN, DOWN, i16::MAX),
        (all(), i16::MAX, drag(true, 255), i16::MAX),
        (all(), i16::MIN, drag(false, 255), i16::MIN),
        (number(i16::MIN, i16::MAX, 65535, Format::Decimal), i16::MIN, UP, i16::MAX),
        (number(0, 30000, 10000, Format::Decimal), 30000, UP, 0),
        (number(0, 30000, 10000, Format::Decimal), 20000, drag(true, 255), 30000),
    ];
    for (k, (item, n, event, want)) in cases.into_iter().enumerate() {
        assert_eq!(run(item, S { n }, &[event]).0, want, "case {k}");
    }
}

/// The screen of a number, without the lines that name it out of range.
fn screen(item: Item<S>, n: i16) -> String {
    let (after, s) = run(item, S { n }, &[]);
    assert_eq!(after, n, "the drawing leaves the state");
    s.lines().filter(|l| !l.starts_with("out of range")).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_value_off_the_grid_is_drawn_as_it_is() {
    let at = |step, n| screen(number(100, 450, step, Format::Decimal), n);
    // by step 1 every value is on the grid
    assert_eq!(at(5, 352), at(1, 352));
    assert_ne!(at(5, 352), at(5, 350));
    // out of range: the nearer end
    assert_eq!(at(5, 500), at(1, 450));
    assert_eq!(at(5, -7), at(1, 100));
}

#[test]
fn without_wrap_the_ends_hold() {
    let cases = [(450, UP, 450), (100, DOWN, 100), (448, UP, 450), (102, DOWN, 100), (500, UP, 450), (-1, DOWN, 100), (300, UP, 305)];
    for (n, event, want) in cases {
        let got = run(number_wrap(100, 450, 5, false, Format::Decimal), S { n }, &[event]).0;
        assert_eq!(got, want, "{n}");
    }
}

#[test]
fn a_plain_decimal_has_no_zeros_and_no_plus() {
    let at = |min, max, format, n| screen(number_wrap(min, max, 1, false, format), n);
    // as many digits as max has: the two formats draw the same
    assert_eq!(at(0, 100, Format::Decimal, 100), at(0, 100, Format::Padded, 100));
    // fewer: no zeros
    assert_ne!(at(0, 100, Format::Decimal, 5), at(0, 100, Format::Padded, 5));
    // above 0 no +
    assert_ne!(at(-9, 9, Format::Decimal, 5), at(-9, 9, Format::Padded, 5));
}
