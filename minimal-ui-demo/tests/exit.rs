// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! After an exit the display is the application's: no event draws until a
//! key (or Home) brings the form back, whole, in the colours chosen in the
//! meantime. And an event that marks nothing sends nothing: the status on a
//! screen without a status row. On the PC model of the ST7789.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, Model, NoDelay, Spi};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Main,
}
#[derive(Clone, Copy)]
enum Level {
    Battery,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

struct State;

impl App for State {
    type Page = Page;
    type Flag = No;
    type Num = No;
    type Sel = No;
    type Txt = No;
    type Level = Level;
    type List = No;
    type Exit = ();
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn level(&mut self, _id: Level) -> u8 {
        0
    }
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);

const FORMS: &[Form<State>] = &[Form {
    id: Page::Main,
    items: &[Item::Label { x: 8, y: 40, text: "MAIN" }, Item::Button { x: 8, y: 232, text: "Exit", action: Action::Exit(()), width: Width::Full }],
}];

static UI: Ui<State> = Ui {
    forms: FORMS,
    font: TEXT,
    icons: ICONS,
    // battery_0_bar
    status: &[Item::Icon { x: 192, y: 18, id: Level::Battery, icons: "\u{ebdc}" }],
    line_tile_rows: 4,
};
static SCREEN: Screen = Screen::MUI_2BPP;
const _: () = assert!(minimal_ui::check_layout(&UI, &SCREEN));

/// the same form on a screen without a status row
static UI_BARE: Ui<State> = Ui { forms: FORMS, font: TEXT, icons: ICONS, status: &[], line_tile_rows: 4 };
static BARE: Screen = Screen { width_px: 240, height_px: 240, status_tile_rows: 0, title_tile_rows: 6, back_tile_rows: 4 };

type M = Menu<'static, State, SpiBus<'static, Spi, Dc>>;

fn start(screen: &'static Screen, ui: &'static Ui<State>) -> (M, Rc<RefCell<Model>>, usize) {
    let (m, spi, dc) = model();
    let tx = Box::leak(vec![0u8; tx_len::<Rgb444>(screen.width_px)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let bitmap = Box::leak(vec![0u8; buffer_len(screen.width_px, 1)].into_boxed_slice());
    let map = Box::leak(vec![0u8; map_len(screen.width_px, 1)].into_boxed_slice());
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(screen, display, Memory { bitmap, map }, ui);
    menu.update(Event::Refresh, &mut State).unwrap();
    m.borrow_mut().take_rows();
    (menu, m, y_off)
}

/// The tile rows sent since the last call, of the screen.
fn sent(m: &Rc<RefCell<Model>>, y_off: usize) -> Option<(usize, usize)> {
    m.borrow_mut().take_rows().map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8))
}

/// The menu after its exit button.
fn exited() -> (M, Rc<RefCell<Model>>, usize) {
    let (mut menu, m, y_off) = start(&SCREEN, &UI);
    assert_eq!(menu.update(Event::Select, &mut State).unwrap(), Some(()));
    assert_eq!(sent(&m, y_off), None, "the exit draws nothing");
    (menu, m, y_off)
}

#[test]
fn after_an_exit_no_event_draws() {
    let (mut menu, m, y_off) = exited();
    for ev in [Event::Status, Event::Refresh, Event::Dark, Event::Light, Event::Dark] {
        menu.update(ev, &mut State).unwrap();
        assert_eq!(sent(&m, y_off), None, "{ev:?} after an exit");
    }
    // a key: the form back, whole, dark
    menu.update(Event::Next, &mut State).unwrap();
    assert_eq!(sent(&m, y_off), Some((0, 29)));
    let back = m.borrow().screen(0, y_off, 240, 240);
    // the same as the form drawn dark from the start
    let (mut fresh, f, f_off) = start(&SCREEN, &UI);
    fresh.update(Event::Dark, &mut State).unwrap();
    assert!(f.borrow().screen(0, f_off, 240, 240) == back, "the form back, in the dark colours");
}

#[test]
fn after_an_exit_home_draws() {
    let (mut menu, m, y_off) = exited();
    menu.update(Event::Home, &mut State).unwrap();
    assert_eq!(sent(&m, y_off), Some((0, 29)));
}

#[test]
fn no_status_row_nothing_sent() {
    let (mut menu, m, y_off) = start(&BARE, &UI_BARE);
    menu.update(Event::Status, &mut State).unwrap();
    assert_eq!(sent(&m, y_off), None);
}
