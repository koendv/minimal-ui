// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The text of a list line, written by the state: twice a draw, measured
//! for its bar and its place, then drawn; a draw a pass of tile rows (2
//! bpp) or a strip of pixel rows (4, 8 bpp) the line meets.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, NoDelay, Spi};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
}
#[derive(Clone, Copy)]
enum List {
    L,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}

struct S {
    l: u16,
    /// the calls of list_text()
    calls: u32,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = No;
    type Sel = No;
    type Txt = No;
    type Level = No;
    type List = List;
    type Exit = ();
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn list_len(&mut self, _: List) -> u16 {
        3
    }
    fn list_text(&mut self, _: List, i: u16, out: &mut dyn core::fmt::Write) {
        self.calls += 1;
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
            Item::ListLine { x: 8, y: 72, id: List::L, width: 96 },
            Item::Button { x: 8, y: 232, text: "OK", action: Action::Exit(()), width: Width::Full },
        ],
    }],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

type M<'a, const BPP: u32, const H: usize> = Menu<'a, S, SpiBus<'static, Spi, Dc>, Rgb444, BPP, 240, H>;

/// The calls of list_text() for a whole screen at BPP, a bitmap of 2 tile
/// rows (2 bpp) or strips of H pixel rows (4, 8 bpp).
fn calls<const BPP: u32, const H: usize>() -> u32 {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X320, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    let (mut bitmap, mut map) = if BPP == 2 { (vec![0u8; buffer_len(240, 2)], vec![0u8; map_len(240, 2)]) } else { (vec![0u8; M::<BPP, H>::STRIP], Vec::new()) };
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut st = S { l: 1, calls: 0 };
    let mut m = M::<BPP, H>::new(&SCREEN, display, mem, &UI);
    m.update(Event::Refresh, &mut st).unwrap();
    st.calls = 0;
    m.update(Event::Refresh, &mut st).unwrap();
    st.calls
}

#[test]
fn a_list_line_is_written_twice_a_draw() {
    // the line's tile rows in 2 passes of 2 tile rows; with clut-dma the
    // bitmap ping-pong, 4 passes of one
    let passes = if cfg!(feature = "clut-dma") { 4 } else { 2 };
    assert_eq!(calls::<2, 0>(), 2 * passes);
    // its pixel rows in 4 strips of 8
    assert_eq!(calls::<8, 8>(), 8);
}
