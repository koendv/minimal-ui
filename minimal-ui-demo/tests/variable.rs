// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A value changed: the rows of every field that shows its variable, not
//! the whole screen: the other radio buttons of a choice, an option line of
//! the same choice, a bar and a number of one variable; a row of a scroll
//! group, its row only. The screen then the same as after a whole refresh.
//! The same for a value or a text the application changed itself, marked
//! by menu.dirty() and sent by menu.send(). On the PC model of the ST7789,
//! with a bitmap of one tile row.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, Model, NoDelay, Spi};
use minimal_ui::{Action, App, Dirty, Display, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, Rgb444, Rows, SpiBus, Ui, Width};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Row,
    Group,
    Level,
    Checks,
    Texts,
}
#[derive(Clone, Copy)]
enum Flag {
    A,
    B,
    C,
}
#[derive(Clone, Copy)]
enum Num {
    Level,
}
#[derive(Clone, Copy)]
enum Sel {
    Stop,
    Mode,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {
    Name,
    Other,
    Row,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

struct State {
    stop: u8,
    mode: u8,
    level: i16,
    flags: [bool; 3],
    /// the texts of Txt::Name and of the others
    name: &'static str,
    other: &'static str,
}

impl App for State {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn flag(&mut self, id: Flag) -> &mut bool {
        &mut self.flags[id as usize]
    }
    fn num(&mut self, _id: Num) -> &mut i16 {
        &mut self.level
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::Stop => &mut self.stop,
            Sel::Mode => &mut self.mode,
        }
    }
    fn text(&mut self, id: Txt, out: &mut dyn core::fmt::Write) {
        let _ = out.write_str(if matches!(id, Txt::Name) { self.name } else { self.other });
    }
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);

static UI: Ui<State> = Ui {
    forms: &[
        // two radio buttons on a row, and the same choice as an option line
        Form {
            id: Page::Row,
            items: &[
                Item::Label { x: 8, y: 40, text: "ROW" },
                Item::Radio { x: 128, y: 104, id: Sel::Stop, value: 0, text: "1" },
                Item::Radio { x: 184, y: 104, id: Sel::Stop, value: 1, text: "2" },
                Item::Option { x: 128, y: 168, id: Sel::Stop, width: 96, options: &["one", "two"] },
                Item::Option { x: 128, y: 200, id: Sel::Mode, width: 96, options: &["a", "b"] },
                Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
        // radio buttons as the rows of a scroll group
        Form {
            id: Page::Group,
            items: &[
                Item::Label { x: 8, y: 40, text: "GROUP" },
                Item::Scroll {
                    x: 8,
                    y: 104,
                    visible: 2,
                    rows: Rows::Items(&[
                        Item::Radio { x: 8, y: 0, id: Sel::Stop, value: 0, text: "one" },
                        Item::Radio { x: 8, y: 0, id: Sel::Stop, value: 1, text: "two" },
                        Item::Radio { x: 8, y: 0, id: Sel::Stop, value: 2, text: "three" },
                    ]),
                },
                Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
        // one variable, a number and a bar
        Form {
            id: Page::Level,
            items: &[
                Item::Label { x: 8, y: 40, text: "LEVEL" },
                Item::Number { x: 200, y: 72, id: Num::Level, min: 0, max: 9, step: 1, wrap: true, format: Format::Decimal },
                Item::Bar { x: 112, y: 168, id: Num::Level, min: 0, max: 9, step: 1, width: 72, scale: 1, wrap: false, value: false },
                Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
        // checkboxes as the rows of a scroll group: a toggle, its row only
        Form {
            id: Page::Checks,
            items: &[
                Item::Label { x: 8, y: 40, text: "CHECKS" },
                Item::Scroll {
                    x: 8,
                    y: 72,
                    visible: 2,
                    rows: Rows::Items(&[
                        Item::Check { x: 8, y: 0, id: Flag::A, text: "A" },
                        Item::Check { x: 8, y: 0, id: Flag::B, text: "B" },
                        Item::Check { x: 8, y: 0, id: Flag::C, text: "C" },
                    ]),
                },
                Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
        // two texts of one id, one of another; a scroll group of texts
        Form {
            id: Page::Texts,
            items: &[
                Item::Label { x: 8, y: 40, text: "TEXTS" },
                Item::Text { x: 8, y: 72, label: "", id: Txt::Name },
                Item::Text { x: 128, y: 104, label: "", id: Txt::Name },
                Item::Text { x: 8, y: 136, label: "", id: Txt::Other },
                Item::Scroll {
                    x: 8,
                    y: 168,
                    visible: 1,
                    rows: Rows::Items(&[
                        Item::Text { x: 8, y: 0, label: "", id: Txt::Other },
                        Item::Text { x: 8, y: 0, label: "", id: Txt::Row },
                    ]),
                },
                Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
    ],
    font: TEXT,
    icons: ICONS,
    status: &[],
    line_tile_rows: 4,
};

static SCREEN: Screen = Screen::MUI_2BPP;
const _: () = assert!(minimal_ui::check_layout(&UI, &SCREEN));

fn fresh() -> State {
    State { stop: 0, mode: 0, level: 3, flags: [false; 3], name: "one", other: "two" }
}

type M = Menu<'static, State, SpiBus<'static, Spi, Dc>>;

fn start(page: Page, st: &mut State) -> (M, Rc<RefCell<Model>>, usize) {
    let (m, spi, dc) = model();
    let tx = Box::leak(vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let bitmap = Box::leak(vec![0u8; buffer_len(SCREEN.width_px, 1)].into_boxed_slice());
    let map = Box::leak(vec![0u8; map_len(SCREEN.width_px, 1)].into_boxed_slice());
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, Memory { bitmap, map }, &UI);
    menu.goto(page, 0, st);
    menu.update(Event::Refresh, st).unwrap();
    m.borrow_mut().take_rows();
    (menu, m, y_off)
}

/// The tile rows sent since the last call, of the screen.
fn sent(m: &Rc<RefCell<Model>>, y_off: usize) -> Option<(usize, usize)> {
    m.borrow_mut().take_rows().map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8))
}

/// The tile rows of the bar of a field with baseline y.
fn bar_rows(y: i32) -> (usize, usize) {
    let (a, d) = (TEXT.ascent(), TEXT.descent());
    let (y0, y1) = (y - a - 1, y + d + 1);
    (((y0 + 1) / 8) as usize, ((y1 + 6) / 8 - 1) as usize)
}

/// The screen now: changed, and the same as after a whole refresh.
fn same_as_whole(menu: &mut M, m: &Rc<RefCell<Model>>, y_off: usize, st: &mut State, before: &[u8]) {
    let now = m.borrow().screen(0, y_off, 240, 240);
    assert!(now != before, "the screen did not change");
    menu.update(Event::Refresh, st).unwrap();
    assert!(m.borrow().screen(0, y_off, 240, 240) == now, "the screen differs from a whole refresh");
}

#[test]
fn the_fields_of_the_choice() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Row, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // the focus to the second radio button, chosen
    menu.update(Event::Next, &mut st).unwrap();
    m.borrow_mut().take_rows();
    menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(st.stop, 1);
    // the row of the radio buttons to the option line of the same choice;
    // not the option line of another
    assert_eq!(sent(&m, y_off), Some((bar_rows(104).0, bar_rows(168).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_scroll_group_its_rows_shown() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Group, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // the second row, chosen
    menu.update(Event::Next, &mut st).unwrap();
    m.borrow_mut().take_rows();
    menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(st.stop, 1);
    // the two rows shown, at 104 and 136
    assert_eq!(sent(&m, y_off), Some((bar_rows(104).0, bar_rows(136).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_number_and_a_bar_of_one_variable() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Level, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // the number has the focus: up, in Edit::Select
    menu.update(Event::Up, &mut st).unwrap();
    assert_eq!(st.level, 4);
    // the number at 72 to the bar at 168
    assert_eq!(sent(&m, y_off), Some((bar_rows(72).0, bar_rows(168).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_row_of_a_scroll_group_its_row_only() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Checks, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // B, the second row shown, at 104: toggled
    menu.update(Event::Next, &mut st).unwrap();
    m.borrow_mut().take_rows();
    menu.update(Event::Select, &mut st).unwrap();
    assert!(st.flags[Flag::B as usize]);
    assert_eq!(sent(&m, y_off), Some(bar_rows(104)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

/*=== changed by the application: menu.dirty(), menu.send() ===*/

#[test]
fn a_choice_set_by_the_application() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Row, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    st.stop = 1;
    menu.dirty(Dirty::Sel(Sel::Stop), &mut st);
    // marked, not sent
    assert_eq!(sent(&m, y_off), None);
    menu.send(&mut st).unwrap();
    // as a key's change: the radio buttons to the option line of the choice
    assert_eq!(sent(&m, y_off), Some((bar_rows(104).0, bar_rows(168).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_number_set_by_the_application() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Level, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    st.level = 7;
    menu.dirty(Dirty::Num(Num::Level), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), Some((bar_rows(72).0, bar_rows(168).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_flag_set_by_the_application_its_row_if_shown() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Checks, &mut st);
    // C, the third row, not shown: nothing sent
    st.flags[Flag::C as usize] = true;
    menu.dirty(Dirty::Flag(Flag::C), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), None);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // B, the second row shown, at 104: its row only
    st.flags[Flag::B as usize] = true;
    menu.dirty(Dirty::Flag(Flag::B), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), Some(bar_rows(104)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
}

#[test]
fn a_text_changed_by_the_application() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Texts, &mut st);
    let before = m.borrow().screen(0, y_off, 240, 240);
    // the two texts of Name, at 72 and 104; not Other at 136
    st.name = "three";
    menu.dirty(Dirty::Txt(Txt::Name), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), Some((bar_rows(72).0, bar_rows(104).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
    // Other: the text at 136 and the row shown of the group, at 168
    let before = m.borrow().screen(0, y_off, 240, 240);
    m.borrow_mut().take_rows();
    st.other = "four";
    menu.dirty(Dirty::Txt(Txt::Other), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), Some((bar_rows(136).0, bar_rows(168).1)));
    same_as_whole(&mut menu, &m, y_off, &mut st, &before);
    // Row, the group's second row, not shown: nothing sent
    m.borrow_mut().take_rows();
    menu.dirty(Dirty::Txt(Txt::Row), &mut st);
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), None);
}

#[test]
fn marks_sent_by_the_next_update_or_none() {
    let mut st = fresh();
    let (mut menu, m, y_off) = start(Page::Level, &mut st);
    // nothing marked: nothing sent
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), None);
    // marked, then a key: one block, the key's rows and the marked ones
    st.level = 5;
    menu.dirty(Dirty::Num(Num::Level), &mut st);
    menu.update(Event::Next, &mut st).unwrap();
    let (lo, hi) = sent(&m, y_off).unwrap();
    assert!(lo <= bar_rows(72).0 && hi >= bar_rows(168).1, "{lo} {hi}");
    // all sent: send() has nothing left
    menu.send(&mut st).unwrap();
    assert_eq!(sent(&m, y_off), None);
}
