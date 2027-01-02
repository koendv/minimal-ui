// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The hooks of App: enter() each time a form is entered, before it is
//! drawn; changed() for each value the menu changes, and only then.

#![allow(dead_code)]

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, NoDelay, Spi};
use minimal_ui::{Action, App, Display, Edit, Event, Field, Font, Form, Item, Memory, Menu, Panel, Rgb444, Rows, SpiBus, Ui, Width};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Main,
    Second,
    Third,
    Pick,
}
#[derive(Clone, Copy, Debug)]
enum Flag {
    On,
}
#[derive(Clone, Copy, Debug)]
enum Num {
    N,
}
#[derive(Clone, Copy, Debug)]
enum Sel {
    O,
    C,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {
    T,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

#[derive(Default)]
struct State {
    on: bool,
    n: i16,
    o: u8,
    c: u8,
    log: Vec<String>,
}

impl App for State {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = No;
    type List = No;
    type Exit = u8;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::UpDown;

    fn flag(&mut self, _id: Flag) -> &mut bool {
        &mut self.on
    }
    fn num(&mut self, _id: Num) -> &mut i16 {
        &mut self.n
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::O => &mut self.o,
            Sel::C => &mut self.c,
        }
    }
    fn text(&mut self, _id: Txt, out: &mut dyn core::fmt::Write) {
        if self.log.last().map(String::as_str) != Some("draw") {
            self.log.push("draw".into());
        }
        let _ = out.write_str("t");
    }
    fn enter(&mut self, page: Page) {
        self.log.push(format!("enter {page:?}"));
    }
    fn changed(&mut self, field: Field<Self>) {
        self.log.push(match field {
            Field::Flag(id) => format!("changed {id:?}"),
            Field::Num(id) => format!("changed {id:?}"),
            Field::Sel(id) => format!("changed {id:?}"),
            Field::List(id) => match id {},
        });
    }
}

static UI: Ui<State> = Ui {
    forms: &[
        Form {
            id: Page::Main,
            items: &[
                Item::Text { x: 8, y: 40, label: "", id: Txt::T },
                Item::Button { x: 8, y: 72, text: "Go", action: Action::Goto(Page::Second), width: Width::Full },
                Item::Check { x: 8, y: 104, id: Flag::On, text: "On" },
                Item::Number { x: 8, y: 136, id: Num::N, min: 0, max: 2, step: 1, wrap: true, format: minimal_ui::Format::Decimal },
                Item::Option { x: 8, y: 168, id: Sel::O, width: 96, options: &["a", "b"] },
                Item::Choose { x: 8, y: 200, id: Sel::C, options: &["x", "y", "z"], page: Page::Pick },
            ],
        },
        Form {
            id: Page::Second,
            items: &[
                Item::Text { x: 8, y: 40, label: "", id: Txt::T },
                Item::Button { x: 8, y: 72, text: "Back", action: Action::Back, width: Width::Full },
                Item::Button { x: 8, y: 104, text: "Exit", action: Action::Exit(7), width: Width::Full },
                Item::Button { x: 8, y: 136, text: "Go", action: Action::Goto(Page::Third), width: Width::Full },
            ],
        },
        Form {
            id: Page::Third,
            items: &[
                Item::Text { x: 8, y: 40, label: "", id: Txt::T },
                Item::Button { x: 8, y: 72, text: "Back", action: Action::Back, width: Width::Full },
                Item::Button { x: 8, y: 104, text: "OK", action: Action::Goto(Page::Main), width: Width::Full },
            ],
        },
        Form {
            id: Page::Pick,
            items: &[
                Item::Text { x: 8, y: 40, label: "", id: Txt::T },
                Item::Scroll { x: 8, y: 72, visible: 3, rows: Rows::Choice { id: Sel::C, options: &["x", "y", "z"] } },
            ],
        },
    ],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

/// The menu as Menu::new() leaves it: nothing entered, nothing drawn.
fn fresh() -> Menu<'static, State, SpiBus<'static, Spi, Dc>> {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    Menu::new(&SCREEN, display, mem, &UI)
}

fn menu(state: &mut State) -> Menu<'static, State, SpiBus<'static, Spi, Dc>> {
    let mut m = fresh();
    m.update(Event::Refresh, state).unwrap();
    m
}

/// the calls of the hooks for events after the start, the draws left out
fn calls(events: &[Event]) -> (Vec<String>, State) {
    let mut state = State::default();
    let mut m = menu(&mut state);
    state.log.clear();
    for &e in events {
        m.update(e, &mut state).unwrap();
    }
    state.log.retain(|l| l != "draw");
    let log = std::mem::take(&mut state.log);
    (log, state)
}

use Event::{Back, Down, Home, Next, Prev, Select, Up};
const UP1: Event = Event::Step { up: true, size: 1 };
const UP5: Event = Event::Step { up: true, size: 5 };

#[test]
fn the_first_form_is_entered_at_the_start_before_it_is_drawn() {
    let mut state = State::default();
    let _m = menu(&mut state);
    assert_eq!(state.log, ["enter Main", "draw"]);
}

#[test]
fn a_goto_before_the_first_update_enters_its_form_alone() {
    let mut state = State::default();
    let mut m = fresh();
    m.goto(Page::Third, 0, &mut state);
    m.update(Event::Refresh, &mut state).unwrap();
    assert_eq!(state.log, ["enter Third", "draw"]);
}

#[test]
fn a_form_is_entered_by_goto_back_and_home() {
    assert_eq!(calls(&[Select]).0, ["enter Second"]);
    assert_eq!(calls(&[Select, Select]).0, ["enter Second", "enter Main"]); // its Back button
    assert_eq!(calls(&[Select, Back]).0, ["enter Second", "enter Main"]);
    assert_eq!(calls(&[Select, Home]).0, ["enter Second", "enter Main"]);
    // a refresh enters nothing
    assert!(calls(&[Event::Refresh]).0.is_empty());
}

#[test]
fn back_goes_back_through_the_levels() {
    // Main, Second, Third; Back, Back: Second, Main (one form kept for Back
    // left Second with nowhere to go)
    assert_eq!(calls(&[Select, Prev, Select, Back, Back]).0, ["enter Second", "enter Third", "enter Second", "enter Main"]);
    // and the Back buttons: Third's, then Second's (the cursor came back
    // on Go, as it was left: next wraps to Back)
    assert_eq!(calls(&[Select, Prev, Select, Select, Next, Select]).0, ["enter Second", "enter Third", "enter Second", "enter Main"]);
}

/// Back with nothing to go back to enters the first form again
#[test]
fn back_on_the_first_form_enters_it_again() {
    assert_eq!(calls(&[Back]).0, ["enter Main"]);
}

/// Home empties the stack: Main, Second, Third, Home; Back enters Main
/// again, not Second
#[test]
fn home_forgets_the_forms_gone_from() {
    assert_eq!(calls(&[Select, Prev, Select, Home, Back]).0, ["enter Second", "enter Third", "enter Main", "enter Main"]);
}

/// A goto to the first form empties the stack: Main, Second, Third, its OK;
/// Back enters Main again, not Third, whose action in enter() would be done
/// twice (arm_can_tool's settings reset again)
#[test]
fn a_goto_to_the_first_form_forgets_the_forms_gone_from() {
    assert_eq!(calls(&[Select, Prev, Select, Next, Select, Back]).0, ["enter Second", "enter Third", "enter Main", "enter Main"]);
}

#[test]
fn after_an_exit_the_next_key_enters_the_form_left() {
    let (log, _) = calls(&[Select, Next, Select, Next]);
    assert_eq!(log, ["enter Second", "enter Second"]);
}

#[test]
fn another_user_interface_enters_its_first_form_at_the_next_update() {
    let mut state = State::default();
    let mut m = menu(&mut state);
    m.update(Select, &mut state).unwrap();
    state.log.clear();
    m.set_ui(&UI);
    assert!(state.log.is_empty());
    m.update(Event::Refresh, &mut state).unwrap();
    assert_eq!(state.log.first().map(String::as_str), Some("enter Main"));
}

#[test]
fn a_checkbox_toggled_is_changed() {
    let (log, state) = calls(&[Next, Select, Select]);
    assert_eq!(log, ["changed On", "changed On"]);
    assert!(!state.on);
}

#[test]
fn each_step_of_an_edited_value_is_changed() {
    // the number: select edits, next and prev step, select ends; 0, 1, 2, 0
    let (log, state) = calls(&[Next, Next, Select, Next, Next, Next, Select]);
    assert_eq!(log, ["changed N", "changed N", "changed N"]);
    assert_eq!(state.n, 0);
    // up and down without the edit mode change nothing (Edit::UpDown)
    assert!(calls(&[Next, Next, Up, Down]).0.is_empty());
    // the option line
    assert_eq!(calls(&[Next, Next, Next, Select, Next]).0, ["changed O"]);
}

#[test]
fn a_step_held_at_its_end_is_not_a_change() {
    let (log, state) = calls(&[Next, Next, UP5, UP1]);
    assert_eq!(log, ["changed N"]);
    assert_eq!(state.n, 2);
}

#[test]
fn a_choice_is_changed_before_the_form_gone_back_to_is_entered() {
    // the choice screen: its rows x y z, the cursor on x; next, select y
    let (log, state) = calls(&[Next, Next, Next, Next, Select, Next, Select]);
    assert_eq!(log, ["enter Pick", "changed C", "enter Main"]);
    assert_eq!(state.c, 1);
    // the entry already chosen: no change
    assert_eq!(calls(&[Next, Next, Next, Next, Select, Select]).0, ["enter Pick", "enter Main"]);
}

#[test]
fn a_tap_on_a_checkbox_is_changed() {
    assert_eq!(calls(&[Event::Tap { x: 20, y: 96 }]).0, ["changed On"]);
}
