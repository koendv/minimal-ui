// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Values of the state out of range: the drawing shows them clamped and
//! leaves the state; the printed screen names each field after the
//! picture, "out of range at y Y". An empty list: nothing to name.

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
    C,
    B,
}
#[derive(Clone, Copy)]
enum Sel {
    O,
}
#[derive(Clone, Copy)]
enum List {
    L,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

#[derive(Clone, Copy, PartialEq, Debug)]
struct S {
    n: i16,
    c: i16,
    b: i16,
    o: u8,
    len: u16,
    l: u16,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = Num;
    type Sel = Sel;
    type Txt = No;
    type Level = No;
    type List = List;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn num(&mut self, id: Num) -> &mut i16 {
        match id {
            Num::N => &mut self.n,
            Num::C => &mut self.c,
            Num::B => &mut self.b,
        }
    }
    fn sel(&mut self, _: Sel) -> &mut u8 {
        &mut self.o
    }
    fn list_len(&mut self, _: List) -> u16 {
        self.len
    }
    fn list_text(&mut self, _: List, i: u16, out: &mut dyn core::fmt::Write) {
        let _ = write!(out, "entry {i}");
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.l
    }
}

static UI: Ui<S> = Ui {
    forms: &[Form {
        id: Page::Main,
        items: &[
            Item::Number { x: 8, y: 72, id: Num::N, min: 1, max: 9, step: 1, wrap: true, format: Format::Decimal },
            Item::Char { x: 8, y: 104, id: Num::C },
            Item::Bar { x: 8, y: 136, id: Num::B, min: 0, max: 50, step: 1, width: 0, scale: 1, wrap: false, value: false },
            Item::Option { x: 8, y: 168, id: Sel::O, width: 96, options: &["a", "b"] },
            Item::ListLine { x: 8, y: 200, id: List::L, width: 96 },
        ],
    }],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

/// The state after the screen is drawn and printed; what the print wrote
/// after the picture.
fn print(mut st: S) -> (S, Vec<String>) {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 2)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 2)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI);
    m.update(Event::Refresh, &mut st).unwrap();
    let mut out = String::new();
    m.print(Print::Braille, &mut st, &mut out).unwrap();
    m.print(Print::Pnm, &mut st, &mut out).unwrap();
    let after = out.lines().filter(|l| l.starts_with("out of range")).map(String::from).collect();
    (st, after)
}

const IN_RANGE: S = S { n: 5, c: b'A' as i16, b: 20, o: 1, len: 3, l: 2 };

#[test]
fn values_in_range_name_nothing() {
    assert!(minimal_ui::check(&UI, &SCREEN));
    assert_eq!(print(IN_RANGE), (IN_RANGE, vec![]));
}

#[test]
fn values_out_of_range_are_left_and_named() {
    let st = S { n: 0, c: 0, b: 200, o: 7, len: 3, l: 9 };
    let (after, lines) = print(st);
    assert_eq!(after, st, "the drawing leaves the state");
    let want: Vec<String> = [72, 104, 136, 168, 200].iter().map(|y| format!("out of range at y {y}")).collect();
    // braille, then PNM: each field named after each picture
    assert_eq!(lines, [want.clone(), want].concat());
}

#[test]
fn an_empty_list_names_nothing() {
    let st = S { len: 0, l: 0, ..IN_RANGE };
    assert_eq!(print(st), (st, vec![]));
}
