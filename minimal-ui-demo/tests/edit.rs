// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! One step of a value by the keys, in both edit modes: up and down, at
//! the ends (wrapping) and between. Select: up and down (and select) step
//! the value. UpDown: select enters the edit mode, next and prev step it;
//! up and down enter and leave the edit mode too. The same steps in both.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{App, Display, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
}
#[derive(Clone, Copy)]
enum Num {
    N,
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

/// U: the up/down edit mode, else select. n: the value of a number,
/// a character or a bar; o: of an option; l: of a list line, len the
/// length of its list.
#[derive(Clone, Copy)]
struct S<const U: bool> {
    n: i16,
    o: u8,
    l: u16,
    len: u16,
}

impl<const U: bool> App for S<U> {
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
    const EDIT: Edit = if U { Edit::UpDown } else { Edit::Select };

    fn num(&mut self, _: Num) -> &mut i16 {
        &mut self.n
    }
    fn sel(&mut self, _: Sel) -> &mut u8 {
        &mut self.o
    }
    fn list_len(&mut self, _: List) -> u16 {
        self.len
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.l
    }
}

/// The value after the events, the field alone on its form.
fn after<const U: bool>(item: Item<S<U>>, v: u16, len: u16, events: &[Event]) -> u16 {
    let forms = Box::leak(vec![Form { id: Page::Main, items: Box::leak(vec![item].into_boxed_slice()) }].into_boxed_slice());
    let ui: &'static Ui<S<U>> =
        Box::leak(Box::new(Ui { forms, font: Font(&fonts::NOTO_SC_24), icons: Font(&fonts::ICONS_20), status: &[], line_tile_rows: 4 }));
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    let list = matches!(item, Item::ListLine { .. });
    let mut st = if list { S::<U> { n: 0, o: 0, l: v, len } } else { S::<U> { n: v as i16, o: v as u8, l: 0, len } };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, ui);
    for &e in events {
        m.update(e, &mut st).unwrap();
    }
    match item {
        Item::ListLine { .. } => st.l,
        Item::Option { .. } => st.o as u16,
        _ => st.n as u16,
    }
}

/// One step up or down by the keys of the mode.
fn step<const U: bool>(item: Item<S<U>>, v: u16, len: u16, up: bool) -> u16 {
    let keys: &[Event] = match (U, up) {
        (true, true) => &[Event::Select, Event::Next],
        (true, false) => &[Event::Select, Event::Prev],
        (false, true) => &[Event::Up],
        (false, false) => &[Event::Down],
    };
    after(item, v, len, keys)
}

const fn number<const U: bool>(min: i16, max: i16, format: Format) -> Item<S<U>> {
    Item::Number { x: 8, y: 104, id: Num::N, min, max, step: 1, wrap: true, format }
}
const fn bar<const U: bool>(wrap: bool) -> Item<S<U>> {
    Item::Bar { x: 8, y: 104, id: Num::N, min: 2, max: 12, step: 5, width: 0, scale: 4, wrap, value: true }
}

/// A case: (name, item, start, the length of a list, up, want)
type Case<const U: bool> = (&'static str, Item<S<U>>, u16, u16, bool, u16);

/// The cases, each in both modes
fn cases<const U: bool>() -> Vec<Case<U>> {
    let s = |x: i16| x as u16;
    let option: Item<S<U>> = Item::Option { x: 8, y: 104, id: Sel::O, width: 96, options: &["a", "b", "c"] };
    let list: Item<S<U>> = Item::ListLine { x: 8, y: 104, id: List::L, width: 96 };
    let ch: Item<S<U>> = Item::Char { x: 8, y: 104, id: Num::N };
    vec![
        ("unsigned up", number(1, 9, Format::Decimal), 5, 0, true, 6),
        ("unsigned down", number(1, 9, Format::Decimal), 5, 0, false, 4),
        ("unsigned up past max", number(1, 9, Format::Decimal), 9, 0, true, 1),
        ("unsigned down past min", number(1, 9, Format::Decimal), 1, 0, false, 9),
        ("signed up across 0", number(-3, 3, Format::Decimal), s(-1), 0, true, 0),
        ("signed down across 0", number(-3, 3, Format::Decimal), 0, 0, false, s(-1)),
        ("signed up past max", number(-3, 3, Format::Decimal), 3, 0, true, s(-3)),
        ("signed down past min", number(-3, 3, Format::Decimal), s(-3), 0, false, 3),
        ("hex up past max", number(0, 15, Format::Hex), 15, 0, true, 0),
        ("hex down past min", number(0, 15, Format::Hex), 0, 0, false, 15),
        ("char up, 9 to A", ch, b'9' as u16, 0, true, b'A' as u16),
        ("char down, A to 9", ch, b'A' as u16, 0, false, b'9' as u16),
        ("char up, Z to a", ch, b'Z' as u16, 0, true, b'a' as u16),
        ("char down, 0 to space", ch, b'0' as u16, 0, false, b' ' as u16),
        ("char up past z", ch, b'z' as u16, 0, true, b' ' as u16),
        ("char down past space", ch, b' ' as u16, 0, false, b'z' as u16),
        ("bar up", bar(false), 2, 0, true, 7),
        ("bar down", bar(false), 7, 0, false, 2),
        ("bar up past max, held", bar(false), 12, 0, true, 12),
        ("bar down past min, held", bar(false), 2, 0, false, 2),
        ("bar up past max, wrapping", bar(true), 12, 0, true, 2),
        ("bar down past min, wrapping", bar(true), 2, 0, false, 12),
        ("bar up off the grid, from the 7 shown", bar(false), 9, 0, true, 12),
        ("bar down off the grid, from the 12 shown", bar(false), 10, 0, false, 7),
        ("bar up off the grid, from the 2 shown, the nearer", bar(false), 4, 0, true, 7),
        ("bar down below min, from the 2 shown, held", bar(false), 0, 0, false, 2),
        ("bar down below min, from the 2 shown, wrapping", bar(true), 0, 0, false, 12),
        ("bar past a byte, up", Item::Bar { x: 8, y: 104, id: Num::N, min: 0, max: 30000, step: 10000, width: 96, scale: 1, wrap: false, value: true }, 10000, 0, true, 20000),
        ("bar past a byte, up past max, held", Item::Bar { x: 8, y: 104, id: Num::N, min: 0, max: 30000, step: 10000, width: 96, scale: 1, wrap: false, value: true }, 30000, 0, true, 30000),
        ("bar past a byte, up past max, wrapping", Item::Bar { x: 8, y: 104, id: Num::N, min: 0, max: 30000, step: 10000, width: 96, scale: 1, wrap: true, value: true }, 30000, 0, true, 0),
        ("option up", option, 0, 0, true, 1),
        ("option up past the last", option, 2, 0, true, 0),
        ("option down past the first", option, 0, 0, false, 2),
        ("list up", list, 1, 4, true, 2),
        ("list up past the last", list, 3, 4, true, 0),
        ("list down past the first", list, 0, 4, false, 3),
        ("empty list up", list, 0, 0, true, 0),
        ("empty list down", list, 0, 0, false, 0),
    ]
}

fn all<const U: bool>() {
    let mut bad = vec![];
    for (name, item, v, len, up, want) in cases::<U>() {
        let got = step(item, v, len, up);
        if got != want {
            bad.push(format!("{name}: {v} -> {got}, want {want}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_step_in_the_select_mode() {
    all::<false>();
}

#[test]
fn a_step_in_the_up_down_mode() {
    all::<true>();
}

#[test]
fn select_steps_up_in_the_select_mode() {
    assert_eq!(after::<false>(number(1, 9, Format::Decimal), 5, 0, &[Event::Select]), 6);
}

#[test]
fn up_and_down_enter_the_edit_mode_in_the_up_down_mode() {
    // up enters the edit mode, next steps, down leaves it, next moves on
    let item = number::<true>(1, 9, Format::Decimal);
    assert_eq!(after(item, 5, 0, &[Event::Up, Event::Next, Event::Down, Event::Next]), 6);
}

/// A bar above its max, the state out of range: shown at max, down steps
/// from there, in both modes, wrapping or not.
#[test]
fn a_bar_above_max_steps_down_into_range() {
    for (wrap, want) in [(false, 7), (true, 7)] {
        assert_eq!(step::<true>(bar(wrap), 200, 0, false), want, "up/down, wrap {wrap}");
        assert_eq!(step::<false>(bar(wrap), 200, 0, false), want, "select, wrap {wrap}");
    }
}
