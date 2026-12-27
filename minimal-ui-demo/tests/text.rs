// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The texts of the state, drawn by a pen as they are written: no buffer,
//! no limit on the length. A text of 22 Chinese characters (66 bytes) runs
//! past the right edge: drawn as its first 21, the same pixels.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Print, Rgb444, SpiBus, Ui, Width};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {
    T,
}
#[derive(Clone, Copy)]
enum List {
    L,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

/// the text of the state: n characters
struct S {
    n: usize,
    sel: u16,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = No;
    type Sel = No;
    type Txt = Txt;
    type Level = No;
    type List = List;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn text(&mut self, _: Txt, out: &mut dyn core::fmt::Write) {
        for _ in 0..self.n {
            let _ = out.write_str("中");
        }
    }
    fn list_len(&mut self, _: List) -> u16 {
        1
    }
    fn list_text(&mut self, _: List, _: u16, out: &mut dyn core::fmt::Write) {
        self.text(Txt::T, out)
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.sel
    }
}

static UI: Ui<S> = Ui {
    forms: &[Form {
        id: Page::Main,
        items: &[
            Item::Text { x: 8, y: 72, label: "", id: Txt::T },
            Item::ListChoose { x: 8, y: 104, id: List::L, page: Page::Main },
            Item::ListLine { x: 8, y: 136, id: List::L, width: 96 },
            Item::Button { x: 8, y: 200, text: "OK", action: Action::Goto(Page::Main), width: Width::Full },
        ],
    }],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

/// The screen as braille, the text of n characters.
fn screen(n: usize) -> String {
    let mut st = S { n, sel: 0 };
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 30)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 30)].into_boxed_slice()),
    };
    let mut m: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI);
    m.update(Event::Refresh, &mut st).unwrap();
    let mut out = String::new();
    m.print(Print::Braille, &mut st, &mut out).unwrap();
    out
}

#[test]
fn a_long_text_of_the_state_is_drawn_to_the_edge() {
    assert!(minimal_ui::check(&UI, &SCREEN));
    let (none, long) = (screen(0), screen(22));
    assert_ne!(long, none, "the text of 22 characters drawn");
    assert_eq!(long, screen(21), "past the edge: the same pixels as 21 characters");
}
