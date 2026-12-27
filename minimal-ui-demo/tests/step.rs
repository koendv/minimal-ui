// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A step of a number or an option, by the keys or a drag, from the value
//! shown: a number out of its range shown at the nearer end, an option
//! past the options the first; a choice opens its screen at the option
//! shown. A number in range at the end of its byte wraps to min, never
//! through the byte. 256 options, all of them.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{App, Display, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, Rgb444, Rows, SpiBus, Ui};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Pick,
}
#[derive(Clone, Copy)]
enum Num {
    Low,
    Byte,
    Signed,
}
#[derive(Clone, Copy)]
enum Sel {
    Two,
    Many,
    Chosen,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

#[derive(Clone, Copy, PartialEq, Debug)]
struct S {
    low: i16,
    byte: i16,
    signed: i16,
    two: u8,
    many: u8,
    chosen: u8,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = Num;
    type Sel = Sel;
    type Txt = No;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn num(&mut self, id: Num) -> &mut i16 {
        match id {
            Num::Low => &mut self.low,
            Num::Byte => &mut self.byte,
            Num::Signed => &mut self.signed,
        }
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::Two => &mut self.two,
            Sel::Many => &mut self.many,
            Sel::Chosen => &mut self.chosen,
        }
    }
}

static MANY: [&str; 256] = ["o"; 256];

/// the fields in order, the focus on the first when entered: n times Next
/// to the field n
static UI: Ui<S> = Ui {
    forms: &[
        Form {
            id: Page::Main,
            items: &[
                Item::Number { x: 8, y: 72, id: Num::Low, min: 10, max: 30, step: 1, wrap: true, format: Format::Decimal },
                Item::Number { x: 8, y: 104, id: Num::Byte, min: 10, max: 255, step: 1, wrap: true, format: Format::Decimal },
                Item::Number { x: 8, y: 136, id: Num::Signed, min: -10, max: 127, step: 1, wrap: true, format: Format::Decimal },
                Item::Option { x: 8, y: 168, id: Sel::Two, width: 96, options: &["a", "b"] },
                Item::Option { x: 8, y: 200, id: Sel::Many, width: 96, options: &MANY },
                Item::Choose { x: 8, y: 232, id: Sel::Chosen, options: &["x", "y"], page: Page::Pick },
            ],
        },
        Form { id: Page::Pick, items: &[Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Choice { id: Sel::Chosen, options: &["x", "y"] } }] },
    ],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

const START: S = S { low: 20, byte: 20, signed: 0, two: 0, many: 0, chosen: 0 };

/// The state after the keys: n Next, u Up, d Down, s Select; + and - a
/// drag of one step up or down (Event::Step).
fn after(mut st: S, keys: &str) -> S {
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
    for c in keys.chars() {
        let ev = match c {
            'n' => Event::Next,
            'u' => Event::Up,
            'd' => Event::Down,
            's' => Event::Select,
            '+' => Event::Step { up: true, size: 1 },
            '-' => Event::Step { up: false, size: 1 },
            _ => panic!("unknown key {c}"),
        };
        m.update(ev, &mut st).unwrap();
    }
    st
}

#[test]
fn the_form_passes_check() {
    assert!(minimal_ui::check(&UI, &SCREEN));
}

#[test]
fn a_number_out_of_range_steps_from_the_end_shown() {
    // 10 ..= 30 at 255, shown 30: up wraps to 10, down 29; a drag up held
    // at 30, down 29
    let st = S { low: 255, ..START };
    assert_eq!(after(st, "u").low, 10);
    assert_eq!(after(st, "d").low, 29);
    assert_eq!(after(st, "+").low, 30);
    assert_eq!(after(st, "-").low, 29);
    // at 0, shown 10: down wraps to 30, up 11
    let st = S { low: 0, ..START };
    assert_eq!(after(st, "d").low, 30);
    assert_eq!(after(st, "u").low, 11);
}

#[test]
fn a_number_at_the_end_of_its_byte_wraps_to_min() {
    let st = S { byte: 255, ..START };
    assert_eq!(after(st, "nu").byte, 10);
    assert_eq!(after(S { byte: 10, ..START }, "nd").byte, 255);
    let st = S { signed: 127, ..START };
    assert_eq!(after(st, "nnu").signed, -10);
    assert_eq!(after(S { signed: -10, ..START }, "nnd").signed, 127);
}

#[test]
fn an_option_past_the_options_steps_from_the_first() {
    // two options at 5, shown "a": up "b", down wraps to "b"; a drag down
    // held at "a", up "b"
    let st = S { two: 5, ..START };
    assert_eq!(after(st, "nnnu").two, 1);
    assert_eq!(after(st, "nnnd").two, 1);
    assert_eq!(after(st, "nnn-").two, 0);
    assert_eq!(after(st, "nnn+").two, 1);
}

#[test]
fn an_option_of_256_steps_through_all() {
    assert_eq!(after(S { many: 10, ..START }, "nnnnu").many, 11);
    assert_eq!(after(S { many: 0, ..START }, "nnnnd").many, 255);
    assert_eq!(after(S { many: 255, ..START }, "nnnnu").many, 0);
    assert_eq!(after(S { many: 254, ..START }, "nnnn+").many, 255);
}

#[test]
fn a_choice_opens_at_the_option_shown() {
    // chosen 1: the screen at "y", chosen at once
    assert_eq!(after(S { chosen: 1, ..START }, "nnnnnss").chosen, 1);
    // chosen 3, shown "x": the screen at "x"
    assert_eq!(after(S { chosen: 3, ..START }, "nnnnnss").chosen, 0);
}
