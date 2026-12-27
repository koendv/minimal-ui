// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A form gone back to (Back, the next key after an exit) at the place it
//! was left: the item with the focus, the row and the top row of its
//! scroll group, kept as they are, not as a count of the fields before; a
//! list that shrank fitted. A goto at the place kept for its form on the
//! Back stack, else at its first field.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, NoDelay, Spi};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, Print, Rgb444, Rows, SpiBus, Ui, Width};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Pick,
    Choice,
    Other,
}
#[derive(Clone, Copy)]
enum Num {
    N,
}
#[derive(Clone, Copy)]
enum Sel {
    C,
}
#[derive(Clone, Copy)]
enum List {
    L,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

struct S {
    n: i16,
    c: u8,
    len: u16,
    l: u16,
    /// the calls of list_len()
    calls: u32,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = Num;
    type Sel = Sel;
    type Txt = No;
    type Level = No;
    type List = List;
    type Exit = u8;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn num(&mut self, _: Num) -> &mut i16 {
        &mut self.n
    }
    fn sel(&mut self, _: Sel) -> &mut u8 {
        &mut self.c
    }
    fn list_len(&mut self, _: List) -> u16 {
        self.calls += 1;
        self.len
    }
    fn list_text(&mut self, _: List, i: u16, out: &mut dyn core::fmt::Write) {
        let _ = write!(out, "entry {i}");
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.l
    }
}

/// Main: a list chosen on Pick, a choice on Choice, a goto to Other. Pick:
/// a number, the list (rows at 104, 136, 168), an exit. Choice: its rows,
/// a goto back to Main. Other: an OK, a goto back to Main.
static UI: Ui<S> = Ui {
    forms: &[
        Form {
            id: Page::Main,
            items: &[
                Item::ListChoose { x: 8, y: 72, id: List::L, page: Page::Pick },
                Item::Choose { x: 8, y: 104, id: Sel::C, options: &["a", "b"], page: Page::Choice },
                Item::Button { x: 8, y: 136, text: "Other", action: Action::Goto(Page::Other), width: Width::Full },
            ],
        },
        Form {
            id: Page::Pick,
            items: &[
                Item::Number { x: 8, y: 72, id: Num::N, min: 0, max: 9, step: 1, wrap: true, format: Format::Decimal },
                Item::Scroll { x: 8, y: 104, visible: 3, rows: Rows::List(List::L) },
                Item::Button { x: 8, y: 232, text: "Exit", action: Action::Exit(1), width: Width::Full },
            ],
        },
        Form {
            id: Page::Choice,
            items: &[
                Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Choice { id: Sel::C, options: &["a", "b"] } },
                Item::Button { x: 8, y: 232, text: "Main", action: Action::Goto(Page::Main), width: Width::Full },
            ],
        },
        Form { id: Page::Other, items: &[Item::Button { x: 8, y: 232, text: "OK", action: Action::Goto(Page::Main), width: Width::Full }] },
    ],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

/// a tap on the first slot of the list's view: chooses its row, top + 0
const FIRST_SLOT: Event = Event::Tap { x: 60, y: 96 };

fn state(len: u16, l: u16) -> S {
    S { n: 0, c: 0, len, l, calls: 0 }
}

fn menu(st: &mut S) -> Menu<'static, S, SpiBus<'static, Spi, Dc>> {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 2)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 2)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI);
    m.update(Event::Refresh, st).unwrap();
    m
}

/// The keys n p s, one an event; the exit code of the last.
fn keys(m: &mut Menu<'static, S, SpiBus<'static, Spi, Dc>>, st: &mut S, keys: &str) -> Option<u8> {
    let mut code = None;
    for c in keys.chars() {
        let ev = match c {
            'n' => Event::Next,
            'p' => Event::Prev,
            's' => Event::Select,
            _ => panic!("unknown key {c}"),
        };
        code = m.update(ev, st).unwrap();
    }
    code
}

fn screen(m: &mut Menu<'static, S, SpiBus<'static, Spi, Dc>>, st: &mut S) -> String {
    let mut out = String::new();
    m.print(Print::Braille, st, &mut out).unwrap();
    out
}

#[test]
fn the_forms_pass_check() {
    assert!(minimal_ui::check(&UI, &SCREEN));
}

#[test]
fn back_after_an_exit_past_65535_fields() {
    // Pick at the list's last entry, then the exit: 65,536 fields before it
    let mut st = state(65535, 65534);
    let mut m = menu(&mut st);
    assert_eq!(keys(&mut m, &mut st, "sn"), None);
    let left = screen(&mut m, &mut st);
    assert_eq!(keys(&mut m, &mut st, "s"), Some(1));
    // the next key: Pick as it was left, the focus on the exit
    keys(&mut m, &mut st, "n");
    assert!(screen(&mut m, &mut st) == left, "Pick not as it was left");
    assert_eq!(keys(&mut m, &mut st, "s"), Some(1));
}

#[test]
fn a_restore_asks_the_list_length_a_few_times() {
    let mut st = state(1000, 999);
    let mut m = menu(&mut st);
    assert_eq!(keys(&mut m, &mut st, "sns"), Some(1));
    st.calls = 0;
    keys(&mut m, &mut st, "n");
    assert!(st.calls < 20, "list_len() {} times", st.calls);
}

#[test]
fn back_shows_the_top_row_left() {
    // the list of 10 scrolled to the end (top 7), then up to row 4 (top 4);
    // a tap on the exit leaves the view there
    let mut st = state(10, 0);
    let mut m = menu(&mut st);
    keys(&mut m, &mut st, "snnnnnnnnnppppp");
    assert_eq!(m.update(Event::Tap { x: 120, y: 224 }, &mut st).unwrap(), Some(1));
    keys(&mut m, &mut st, "n");
    // the view's first slot: row 4
    m.update(FIRST_SLOT, &mut st).unwrap();
    assert_eq!(st.l, 4);
}

#[test]
fn a_list_that_shrank_is_fitted() {
    // left at the exit, the list of 10 scrolled to its end (top 7); 2 left
    let mut st = state(10, 0);
    let mut m = menu(&mut st);
    assert_eq!(keys(&mut m, &mut st, "snnnnnnnnnns"), Some(1));
    st.len = 2;
    keys(&mut m, &mut st, "n");
    // the focus still on the exit, the view from row 0
    let at_exit = screen(&mut m, &mut st);
    m.update(FIRST_SLOT, &mut st).unwrap();
    assert_eq!(st.l, 0);
    let mut fresh = state(2, 0);
    let mut f = menu(&mut fresh);
    keys(&mut f, &mut fresh, "snn");
    assert!(at_exit == screen(&mut f, &mut fresh), "not the screen of the exit on a list of 2");
}

#[test]
fn a_goto_finds_its_form_on_the_back_stack() {
    // Main left by its choice; Choice's goto to Main: back on the choice
    let mut st = state(3, 0);
    let mut m = menu(&mut st);
    keys(&mut m, &mut st, "nsnns");
    let mut fresh = state(3, 0);
    let mut f = menu(&mut fresh);
    keys(&mut f, &mut fresh, "n");
    assert!(screen(&mut m, &mut st) == screen(&mut f, &mut fresh), "Main not at its choice");
}

#[test]
fn ok_goes_back_to_the_row_left() {
    // arm_can_tool's OK: Main left by its goto to Other; OK, a goto to Main
    let mut st = state(3, 0);
    let mut m = menu(&mut st);
    keys(&mut m, &mut st, "nnss");
    let mut fresh = state(3, 0);
    let mut f = menu(&mut fresh);
    keys(&mut f, &mut fresh, "nn");
    assert!(screen(&mut m, &mut st) == screen(&mut f, &mut fresh), "Main not at Other");
}
