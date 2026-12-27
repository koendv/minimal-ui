// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Lists from the state that are empty, shrink, or hold fewer entries than
//! the saved selection: the list line, the list choice and the picker (a
//! scroll group of Rows::List). list_text() indexes its slice directly: a
//! call past the end panics. The calls of changed() are counted.
//!
//! - An empty list draws a blank value; a step keeps the saved selection;
//!   the empty picker keeps a focus stop, select goes back, nothing written.
//! - A stale selection shows the first entry and opens the picker there;
//!   drawing and opening keep the saved selection.
//! - A picker shrunk under its view: Refresh keeps the focused row if still
//!   there, else the last row left, in view; select on a removed row before
//!   the redraw fits the list and chooses nothing; a tap on a removed row
//!   never takes a row nearby.
//! - The selection written, and changed() called, only when the user
//!   chooses, or steps to another entry than the one shown.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Model, NoDelay, RAM_W};
use minimal_ui::{App, Dirty, Display, Edit, Event, Field, Font, Form, Item, Memory, Menu, Panel, Rgb444, Rows, SpiBus, Ui};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Main,
    Pick,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}
#[derive(Clone, Copy)]
enum List {
    L,
}

const NAMES: [&str; 8] = ["alpha", "beta", "gamma", "delta", "omega", "sigma", "kappa", "theta"];

#[derive(Clone)]
struct S {
    entries: Vec<&'static str>,
    sel: u16,
    changed: u32,
}

impl S {
    fn new(n: usize, sel: u16) -> Self {
        S { entries: NAMES[..n].to_vec(), sel, changed: 0 }
    }
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = No;
    type Sel = No;
    type Txt = No;
    type Level = No;
    type List = List;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn list_len(&mut self, _: List) -> u16 {
        self.entries.len() as u16
    }
    fn list_text(&mut self, _: List, i: u16, out: &mut dyn core::fmt::Write) {
        // directly: past the end panics
        let _ = out.write_str(self.entries[i as usize]);
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.sel
    }
    fn changed(&mut self, f: Field<Self>) {
        assert!(matches!(f, Field::List(List::L)));
        self.changed += 1;
    }
}

static SCREEN: Screen = Screen::MUI_2BPP;
const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);
/// the picker's first row; its rows one pitch apart, three shown
const Y: u16 = 72;
const PITCH: u16 = 32;

static UI: Ui<S> = Ui {
    forms: &[
        Form {
            id: Page::Main,
            items: &[
                Item::Label { x: 8, y: 40, text: "MAIN" },
                Item::ListLine { x: 8, y: 72, id: List::L, width: 96 },
                Item::ListChoose { x: 8, y: 104, id: List::L, page: Page::Pick },
            ],
        },
        Form {
            id: Page::Pick,
            items: &[
                Item::Label { x: 8, y: 40, text: "PICK" },
                Item::Scroll { x: 16, y: Y, visible: 3, rows: Rows::List(List::L) },
            ],
        },
    ],
    font: TEXT,
    icons: ICONS,
    status: &[],
    line_tile_rows: 4,
};

struct Sim {
    m: Rc<RefCell<Model>>,
    menu: Menu<'static, S, SpiBus<'static, minimal_ui::sim::Spi, minimal_ui::sim::Dc>>,
    y_off: usize,
}

impl Sim {
    /// The menu on Main, drawn.
    fn new(st: &mut S) -> Self {
        let (m, spi, dc) = model();
        let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)].into_boxed_slice());
        let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
        display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
        display.on(&mut NoDelay).unwrap();
        let y_off = display.panel.y_offset as usize;
        // two tile rows: ping-pong with the feature clut-dma
        let bitmap: &'static mut [u8] = Box::leak(vec![0u8; buffer_len(SCREEN.width_px, 2)].into_boxed_slice());
        let map: &'static mut [u8] = Box::leak(vec![0u8; map_len(SCREEN.width_px, 2)].into_boxed_slice());
        let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, Memory { bitmap, map }, &UI);
        menu.update(Event::Refresh, st).unwrap();
        Sim { m, menu, y_off }
    }

    /// The menu on the picker: Main, next to the list choice, select.
    fn picker(st: &mut S) -> Self {
        let mut sim = Sim::new(st);
        sim.keys(&[Event::Next, Event::Select], st);
        sim
    }

    fn keys(&mut self, evs: &[Event], st: &mut S) {
        for &e in evs {
            self.menu.update(e, st).unwrap();
        }
    }

    /// The 240 x 240 of the screen in the panel RAM.
    fn screen(&self) -> Vec<u16> {
        self.m.borrow().ram[self.y_off * RAM_W..(self.y_off + 240) * RAM_W].to_vec()
    }
}

/// A tap at the top edge of the picker's slot k: inside its bar, a few
/// pixels below the bar of slot k - 1.
fn tap_slot(k: u16) -> Event {
    let top = (Y + k * PITCH) as i32 - TEXT.ascent() - 1;
    Event::Tap { x: 60, y: (top + 1) as u16 }
}

/// The screens of Main and of the picker differ by their title: on which.
fn on_picker(sim: &Sim, st: &S) -> bool {
    let main = Sim::new(&mut st.clone()).screen();
    let s = sim.screen();
    // the titles' rows only: y 16 .. 47
    s[16 * 240..48 * 240] != main[16 * 240..48 * 240]
}

#[test]
fn the_forms_check() {
    assert!(minimal_ui::check(&UI, &SCREEN));
}

/// An empty list: a blank value, no list_text(); the steps keep the saved
/// selection; the empty picker opens, keeps its focus stop, and goes back
/// without writing.
#[test]
fn an_empty_list() {
    let mut st = S::new(0, 5);
    let mut sim = Sim::new(&mut st);
    // the focus on the list line: up, down, a step each way, select
    sim.keys(&[Event::Up, Event::Down, Event::Step { up: true, size: 2 }, Event::Step { up: false, size: 2 }, Event::Select], &mut st);
    for x in [60, 200] {
        sim.keys(&[Event::Tap { x, y: 64 }], &mut st);
    }
    assert_eq!((st.sel, st.changed), (5, 0), "steps on an empty list line");
    // the list choice: the picker
    sim.keys(&[Event::Next, Event::Select], &mut st);
    assert!(on_picker(&sim, &st), "select opens the empty picker");
    sim.keys(&[Event::Next, Event::Prev, Event::Move { down: true, n: 2 }, Event::Refresh, tap_slot(0), tap_slot(2)], &mut st);
    assert!(on_picker(&sim, &st), "the focus rests on the empty picker; a tap chooses nothing");
    assert_eq!((st.sel, st.changed), (5, 0));
    sim.keys(&[Event::Select], &mut st);
    assert!(!on_picker(&sim, &st), "select goes back");
    assert_eq!((st.sel, st.changed), (5, 0), "nothing written");
}

/// A stale selection: Main shows the first entry, as a selection of 0
/// does, and the state is left; the picker opens on the first entry.
#[test]
fn a_stale_selection_shows_the_first_entry() {
    let mut st = S::new(3, 9);
    let sim = Sim::new(&mut st);
    let first = Sim::new(&mut S::new(3, 0)).screen();
    assert_eq!(sim.screen(), first, "the list line and the list choice show entry 0");
    assert_eq!((st.sel, st.changed), (9, 0), "drawing keeps the saved selection");

    let mut sim = Sim::picker(&mut st);
    assert!(on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (9, 0), "opening keeps the saved selection");
    sim.keys(&[Event::Select], &mut st);
    assert!(!on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (0, 1), "the picker opened on entry 0");
}

/// A step on a stale list line: from the entry shown, entry 0; written
/// only when the entry shown changes.
#[test]
fn a_step_from_a_stale_selection() {
    let cases: [(usize, Event, u16, u32); 6] = [
        (3, Event::Up, 1, 1),
        (3, Event::Down, 2, 1),
        (3, Event::Step { up: true, size: 1 }, 1, 1),
        // held at entry 0: the entry shown stays, nothing written
        (3, Event::Step { up: false, size: 1 }, 9, 0),
        // one entry: round to itself
        (1, Event::Up, 9, 0),
        (1, Event::Down, 9, 0),
    ];
    for (n, e, sel, changed) in cases {
        let mut st = S::new(n, 9);
        let mut sim = Sim::new(&mut st);
        sim.keys(&[e], &mut st);
        assert_eq!((st.sel, st.changed), (sel, changed), "{n} entries, {e:?}");
    }
}

/// The picker opens on the entry chosen at once, scrolled to it: 8
/// entries, 7 chosen: rows 5, 6, 7 shown, the focus on 7.
#[test]
fn the_picker_opens_on_the_entry() {
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    // the top: a tap on the first slot chooses row 5
    sim.keys(&[tap_slot(0)], &mut st);
    assert_eq!((st.sel, st.changed), (5, 1));
    // the focus: prev, select chooses row 6
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    sim.keys(&[Event::Prev, Event::Select], &mut st);
    assert_eq!((st.sel, st.changed), (6, 1));
}

/// The reference: a picker of 2 entries, the focus on row 1, none chosen.
fn two_at_row_1() -> Vec<u16> {
    let mut st = S::new(2, 9);
    let mut sim = Sim::picker(&mut st);
    sim.keys(&[Event::Next], &mut st);
    sim.screen()
}

/// 8 entries at row 7 (rows 5 to 7 shown), shrunk to 2: Refresh moves the
/// focus to row 1, the view to the top; select chooses row 1.
#[test]
fn a_picker_shrunk_to_two_then_refresh() {
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(2);
    sim.keys(&[Event::Refresh], &mut st);
    assert_eq!(sim.screen(), two_at_row_1(), "the last row left, in view");
    assert_eq!((st.sel, st.changed), (7, 0));
    // a tap on the empty slot below row 1 chooses nothing
    sim.keys(&[tap_slot(2)], &mut st);
    assert!(on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (7, 0), "the slot below the list");
    sim.keys(&[Event::Select], &mut st);
    assert!(!on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (1, 1));
}

/// Shrunk to 2, select before the redraw: the focus on a removed row; the
/// list fitted, nothing chosen; the next select chooses row 1.
#[test]
fn a_picker_shrunk_to_two_then_select() {
    for key in [Event::Select, Event::Up, Event::Down] {
        let mut st = S::new(8, 7);
        let mut sim = Sim::picker(&mut st);
        st.entries.truncate(2);
        sim.keys(&[key], &mut st);
        assert!(on_picker(&sim, &st), "{key:?}");
        assert_eq!((st.sel, st.changed), (7, 0), "{key:?}: nothing chosen");
        assert_eq!(sim.screen(), two_at_row_1(), "{key:?}: the list fitted");
        sim.keys(&[key], &mut st);
        assert!(!on_picker(&sim, &st));
        assert_eq!((st.sel, st.changed), (1, 1), "{key:?}");
    }
    // the focus on row 6, another than the saved 7: a write of the removed
    // row would show
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    sim.keys(&[Event::Prev], &mut st);
    st.entries.truncate(2);
    sim.keys(&[Event::Select], &mut st);
    assert!(on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (7, 0), "row 6 removed: not written");
}

/// Shrunk to 2, taps before the redraw on each slot of rows 5 to 7, all
/// removed: nothing chosen, the list fitted.
#[test]
fn a_picker_shrunk_to_two_then_tap() {
    for k in 0..3 {
        let mut st = S::new(8, 7);
        let mut sim = Sim::picker(&mut st);
        st.entries.truncate(2);
        sim.keys(&[tap_slot(k)], &mut st);
        assert!(on_picker(&sim, &st), "slot {k}");
        assert_eq!((st.sel, st.changed), (7, 0), "slot {k}: nothing chosen");
        assert_eq!(sim.screen(), two_at_row_1(), "slot {k}: the list fitted");
    }
}

/// 8 entries at row 7, shrunk to 6: row 5 left in view, rows 6 and 7
/// removed. A tap on the slot of row 6, next to row 5, chooses nothing; a
/// tap on row 5 chooses it.
#[test]
fn a_picker_shrunk_to_six() {
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(6);
    sim.keys(&[tap_slot(1)], &mut st);
    assert!(on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (7, 0), "the slot of row 6 takes not row 5");

    // after the fit: rows 3 to 5 shown, the focus on row 5
    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(6);
    sim.keys(&[Event::Refresh, Event::Select], &mut st);
    assert_eq!((st.sel, st.changed), (5, 1), "the focused row 5 left");

    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(6);
    sim.keys(&[Event::Refresh, tap_slot(0)], &mut st);
    assert_eq!((st.sel, st.changed), (3, 1), "the view fitted: row 3 first");

    let mut st = S::new(8, 7);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(6);
    sim.keys(&[tap_slot(0)], &mut st);
    assert!(!on_picker(&sim, &st));
    assert_eq!((st.sel, st.changed), (5, 1), "a tap on row 5, before the redraw");
}

/// Focus on row 6 of 8 (still there after the shrink to 7), Refresh: the
/// focus stays on row 6.
#[test]
fn the_focused_row_stays() {
    let mut st = S::new(8, 6);
    let mut sim = Sim::picker(&mut st);
    st.entries.truncate(7);
    sim.keys(&[Event::Refresh, Event::Select], &mut st);
    assert_eq!((st.sel, st.changed), (6, 0), "row 6 chosen again, the same");
}

/// A selection set by the application, marked by menu.dirty(): the rows of
/// the list line and the list choice alone, the title not; the screen that
/// of a whole redraw; changed() not called.
#[test]
fn a_selection_set_by_the_application() {
    let mut st = S::new(3, 0);
    let mut sim = Sim::new(&mut st);
    sim.m.borrow_mut().take_rows();
    st.sel = 2;
    sim.menu.dirty(Dirty::List(List::L), &mut st);
    sim.menu.send(&mut st).unwrap();
    let (lo, hi) = sim.m.borrow_mut().take_rows().map(|(a, b)| (a - sim.y_off, b - sim.y_off)).unwrap();
    // the bars of the fields at 72 and 104: below the title, above 128
    assert!(lo >= 48 && hi < 128, "{lo} {hi}");
    assert_eq!(sim.screen(), Sim::new(&mut S::new(3, 2)).screen());
    assert_eq!(st.changed, 0);
}
