// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A bar on its grid min, min + step, ..= max (here 10, 20, ..= 250): a
//! byte off the grid or out of range drawn at the nearest grid value,
//! ties down, the state left and named by print(); keys and taps a grid
//! step from the value shown, wrapping only with wrap; drags held at the
//! ends. No wrap at the byte: 250 + 10 is not 4.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, Model, NoDelay, Spi};
use minimal_ui::{App, Display, Edit, Event, Field, Font, Form, Item, Memory, Menu, Panel, Print, Rgb444, SpiBus, Ui};
use std::cell::RefCell;
use std::rc::Rc;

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

/// U: the up/down edit mode, else select. changes: the calls of changed().
struct S<const U: bool> {
    n: i16,
    changes: u8,
}

impl<const U: bool> App for S<U> {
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
    const EDIT: Edit = if U { Edit::UpDown } else { Edit::Select };

    fn num(&mut self, _id: Num) -> &mut i16 {
        &mut self.n
    }
    fn changed(&mut self, field: Field<Self>) {
        if matches!(field, Field::Num(Num::N)) {
            // the menu writes grid values only
            assert!((10..=250).contains(&self.n) && self.n % 10 == 0, "written {}", self.n);
            self.changes += 1;
        }
    }
}

/// min 10, max 250, step 10: the grid 10, 20, ..= 250
const fn ui<const U: bool, const WRAP: bool>() -> Ui<S<U>> {
    Ui {
        forms: &[Form {
            id: Page::Main,
            items: &[Item::Bar { x: 8, y: 104, id: Num::N, min: 10, max: 250, step: 10, width: 120, scale: 1, wrap: WRAP, value: true }],
        }],
        font: Font(&fonts::NOTO_SC_24),
        icons: Font(&fonts::ICONS_20),
        status: &[],
        line_tile_rows: 4,
    }
}

static HELD: Ui<S<false>> = ui::<false, false>();
static WRAPS: Ui<S<false>> = ui::<false, true>();
static HELD_UD: Ui<S<true>> = ui::<true, false>();
static WRAPS_UD: Ui<S<true>> = ui::<true, true>();

/// A tap on the right half of the bar's line: a step up; the left half,
/// down. The bar the only field: the focus on it from the start.
const TAP_UP: Event = Event::Tap { x: 200, y: 96 };
const TAP_DOWN: Event = Event::Tap { x: 20, y: 96 };

type SimMenu<const U: bool> = Menu<'static, S<U>, SpiBus<'static, Spi, Dc>>;

fn menu<const U: bool>(ui: &'static Ui<S<U>>, st: &mut S<U>) -> (Rc<RefCell<Model>>, SimMenu<U>) {
    assert!(minimal_ui::check(ui, &SCREEN));
    let (model, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, ui);
    m.update(Event::Refresh, st).unwrap();
    (model, m)
}

/// The byte after each event, from n; and the calls of changed().
fn run<const U: bool>(ui: &'static Ui<S<U>>, n: i16, events: &[Event]) -> (Vec<i16>, u8) {
    let mut st = S::<U> { n, changes: 0 };
    let (_, mut m) = menu(ui, &mut st);
    let v = events
        .iter()
        .map(|&e| {
            m.update(e, &mut st).unwrap();
            st.n
        })
        .collect();
    (v, st.changes)
}

#[test]
fn keys_step_down_to_min_and_hold() {
    assert_eq!(run(&HELD, 40, &[Event::Down; 4]), (vec![30, 20, 10, 10], 3));
    // up/down: select enters the edit mode, prev steps
    let keys = [Event::Select, Event::Prev, Event::Prev, Event::Prev, Event::Prev];
    assert_eq!(run(&HELD_UD, 40, &keys), (vec![40, 30, 20, 10, 10], 3));
}

#[test]
fn both_ends_held_without_wrap() {
    // 250 + 10 in a byte: 4; held at 250
    assert_eq!(run(&HELD, 250, &[Event::Up, Event::Select, TAP_UP]), (vec![250; 3], 0));
    assert_eq!(run(&HELD, 10, &[Event::Down, TAP_DOWN]), (vec![10; 2], 0));
    let keys = [Event::Select, Event::Next, Event::Next];
    assert_eq!(run(&HELD_UD, 250, &keys), (vec![250; 3], 0));
}

#[test]
fn both_ends_wrap_by_keys_and_taps() {
    assert_eq!(run(&WRAPS, 250, &[Event::Up, Event::Down, TAP_UP, TAP_DOWN]), (vec![10, 250, 10, 250], 4));
    let keys = [Event::Select, Event::Next, Event::Prev];
    assert_eq!(run(&WRAPS_UD, 250, &keys), (vec![250, 10, 250], 2));
}

#[test]
fn an_edit_starts_from_the_grid_value_shown() {
    // 15 shows 10 (a tie, down), 16 shows 20, 255 shows 250, 0 shows 10
    assert_eq!(run(&HELD, 15, &[Event::Up]), (vec![20], 1));
    assert_eq!(run(&HELD, 16, &[Event::Up]), (vec![30], 1));
    assert_eq!(run(&HELD, 16, &[Event::Down]), (vec![10], 1));
    assert_eq!(run(&HELD, 255, &[Event::Down]), (vec![240], 1));
    assert_eq!(run(&HELD, 0, &[Event::Up]), (vec![20], 1));
    // held at an end: the value shown written, the byte now on the grid
    assert_eq!(run(&HELD, 255, &[Event::Up]), (vec![250], 1));
    assert_eq!(run(&HELD, 15, &[TAP_DOWN]), (vec![10], 1));
    // wrapping from the value shown: 255 shows 250, up to 10
    assert_eq!(run(&WRAPS, 255, &[Event::Up]), (vec![10], 1));
    assert_eq!(run(&WRAPS, 14, &[TAP_DOWN]), (vec![250], 1));
}

#[test]
fn drags_move_whole_steps_and_hold_at_the_ends() {
    let drag = |up, size| Event::Step { up, size };
    for ui in [&HELD, &WRAPS] {
        // size 0: the byte left, off the grid
        assert_eq!(run(ui, 18, &[drag(true, 0), drag(false, 0)]), (vec![18, 18], 0));
        // 18 shows 20: 2 up, 40
        assert_eq!(run(ui, 18, &[drag(true, 2)]), (vec![40], 1));
        // past the ends: held, never wrapping, no wrap at the byte
        let events = [drag(true, 255), drag(true, 1), drag(false, 3), drag(false, 255), drag(false, 1)];
        assert_eq!(run(ui, 18, &events), (vec![250, 250, 220, 10, 10], 3));
    }
}

#[test]
fn off_the_grid_drawn_at_the_nearest_and_named() {
    for (raw, shown) in [(0, 10), (9, 10), (14, 10), (15, 10), (16, 20), (245, 240), (246, 250), (251, 250), (255, 250)] {
        let mut st = S::<false> { n: raw, changes: 0 };
        let (drawn, mut m) = menu(&HELD, &mut st);
        let (want, _) = menu(&HELD, &mut S { n: shown, changes: 0 });
        assert!(drawn.borrow().ram == want.borrow().ram, "{raw} drawn as {shown}");
        let mut out = String::new();
        m.print(Print::Braille, &mut st, &mut out).unwrap();
        assert!(out.contains("out of range at y 104"), "{raw} named");
        assert_eq!((st.n, st.changes), (raw, 0), "{raw} left");
    }
}

#[test]
fn on_the_grid_named_nothing() {
    for n in [10, 20, 130, 250] {
        let mut st = S::<false> { n, changes: 0 };
        let (_, mut m) = menu(&HELD, &mut st);
        let mut out = String::new();
        m.print(Print::Braille, &mut st, &mut out).unwrap();
        assert!(!out.contains("out of range"), "{n} named");
    }
}
