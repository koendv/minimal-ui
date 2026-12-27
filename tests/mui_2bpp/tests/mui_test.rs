// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Phase 2 against mui_2bpp: the forms of mui_test.c of mui_2bpp that map
//! one for one (numbers, bars, options, the field that changes another),
//! with the keys of mui_test, each field from fresh variables, against
//! tests/ref/data/mui_test_sel.txt (tests/ref/mui_test_sel.c). mui_test
//! mixes the edit modes; minimal-ui has one per application: two builds,
//! each compared on the fields of its mode, and on the fields without one.
//! A frame that differs is written as PNM to target/mui_test-MODE-NNN.pnm.
//! The colours mui_2bpp's, not the crate's: the theme themes/mui_2bpp.rs,
//! as an application gives its own: a module, its type named in App.

mod fonts {
    include!("../../../minimal-ui-demo/tests/fonts/noto_sc_24.rs");
    include!("../../../minimal-ui-demo/tests/fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::{Action, App, Display, Rgb444, Edit, Event, Font, Form, Format, Item, Memory, Menu, Panel, SpiBus, Ui, Width};
use minimal_ui::sim::{model, NoDelay};

/// mui_2bpp's colours (minimal-ui/themes/mui_2bpp.rs)
mod theme {
    include!("../../../minimal-ui/themes/mui_2bpp.rs");
}
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Numbers = 10,
    Bars = 11,
    Options = 12,
    Other = 17,
}
#[derive(Clone, Copy)]
enum Flag {
    Chk,
    Other,
}
#[derive(Clone, Copy)]
enum Num {
    U8(usize),
    S8(usize),
    X8(usize),
    Bar(usize),
    Chr,
}
#[derive(Clone, Copy)]
enum Sel {
    Opt(usize),
    Radio,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {
    Shown,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}
#[derive(Clone, Copy)]
enum Level {}

/// the variables of mui_test.c, fresh
struct State<const UPDOWN: bool> {
    n_u8: [i16; 4],
    n_s8: [i16; 4],
    n_x8: [i16; 4],
    bar: [i16; 8],
    opt: [u8; 4],
    chr: i16,
    chk: bool,
    radio: u8,
    other: bool,
}

impl<const U: bool> State<U> {
    fn fresh() -> Self {
        State { n_u8: [7; 4], n_s8: [-1; 4], n_x8: [0x2A; 4], bar: [30; 8], opt: [0; 4], chr: b'A' as i16, chk: false, radio: 0, other: false }
    }
}

impl<const U: bool> App for State<U> {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = Level;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = theme::Theme;
    const EDIT: Edit = if U { Edit::UpDown } else { Edit::Select };

    fn flag(&mut self, id: Flag) -> &mut bool {
        match id {
            Flag::Chk => &mut self.chk,
            Flag::Other => &mut self.other,
        }
    }
    fn num(&mut self, id: Num) -> &mut i16 {
        match id {
            Num::U8(i) => &mut self.n_u8[i],
            Num::S8(i) => &mut self.n_s8[i],
            Num::X8(i) => &mut self.n_x8[i],
            Num::Bar(i) => &mut self.bar[i],
            Num::Chr => &mut self.chr,
        }
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::Opt(i) => &mut self.opt[i],
            Sel::Radio => &mut self.radio,
        }
    }
    fn text(&mut self, id: Txt, out: &mut dyn core::fmt::Write) {
        let Txt::Shown = id;
        let _ = out.write_str(if self.other { "on" } else { "off" });
    }
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);
const OPTIONS: &[&str] = &["one", "two", "three", "four", "five"];

/// the forms of mui_test.c, in pixels: a grid of 8
macro_rules! test_ui {
    ($name:ident, $t:ty) => {
        const $name: Ui<$t> = Ui {
            forms: &[
                Form {
                    id: Page::Numbers,
                    items: &[
                        Item::Label { x: 8, y: 40, text: "NUMBERS" },
                        Item::Number { x: 16, y: 72, id: Num::U8(0), min: 0, max: 200, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 96, y: 72, id: Num::U8(1), min: 0, max: 200, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 176, y: 72, id: Num::U8(2), min: 0, max: 200, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 16, y: 104, id: Num::U8(3), min: 0, max: 200, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 96, y: 104, id: Num::S8(0), min: -9, max: 9, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 176, y: 104, id: Num::S8(1), min: -9, max: 9, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 16, y: 136, id: Num::S8(2), min: -9, max: 9, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 96, y: 136, id: Num::S8(3), min: -9, max: 9, step: 1, wrap: true, format: Format::Padded },
                        Item::Number { x: 176, y: 136, id: Num::X8(0), min: 0, max: 255, step: 1, wrap: true, format: Format::Hex },
                        Item::Number { x: 16, y: 168, id: Num::X8(1), min: 0, max: 255, step: 1, wrap: true, format: Format::Hex },
                        Item::Number { x: 96, y: 168, id: Num::X8(2), min: 0, max: 255, step: 1, wrap: true, format: Format::Hex },
                        Item::Number { x: 176, y: 168, id: Num::X8(3), min: 0, max: 255, step: 1, wrap: true, format: Format::Hex },
                        Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Bars,
                    items: &[
                        Item::Label { x: 8, y: 40, text: "BARS" },
                        Item::Bar { x: 8, y: 72, id: Num::Bar(0), min: 0, max: 60, step: 10, width: 0, scale: 1, wrap: true, value: false },
                        Item::Bar { x: 112, y: 72, id: Num::Bar(1), min: 0, max: 60, step: 10, width: 0, scale: 1, wrap: true, value: true },
                        Item::Bar { x: 8, y: 104, id: Num::Bar(2), min: 0, max: 60, step: 10, width: 0, scale: 1, wrap: false, value: false },
                        Item::Bar { x: 112, y: 104, id: Num::Bar(3), min: 0, max: 60, step: 10, width: 0, scale: 1, wrap: true, value: false },
                        Item::Bar { x: 8, y: 136, id: Num::Bar(4), min: 0, max: 40, step: 10, width: 60, scale: 1, wrap: true, value: false },
                        Item::Bar { x: 112, y: 136, id: Num::Bar(5), min: 0, max: 40, step: 10, width: 60, scale: 1, wrap: false, value: false },
                        Item::Bar { x: 8, y: 168, id: Num::Bar(6), min: 0, max: 40, step: 10, width: 60, scale: 1, wrap: true, value: false },
                        Item::Bar { x: 112, y: 168, id: Num::Bar(7), min: 0, max: 40, step: 10, width: 60, scale: 1, wrap: true, value: false },
                        Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Options,
                    items: &[
                        Item::Label { x: 8, y: 40, text: "OPTIONS" },
                        Item::Option { x: 16, y: 72, id: Sel::Opt(0), width: 96, options: OPTIONS },
                        Item::Option { x: 128, y: 72, id: Sel::Opt(1), width: 96, options: OPTIONS },
                        Item::Option { x: 16, y: 104, id: Sel::Opt(2), width: 96, options: OPTIONS },
                        Item::Option { x: 128, y: 104, id: Sel::Opt(3), width: 96, options: OPTIONS },
                        Item::Char { x: 16, y: 136, id: Num::Chr },
                        Item::Check { x: 64, y: 136, id: Flag::Chk, text: "" },
                        Item::Radio { x: 128, y: 136, id: Sel::Radio, value: 0, text: "A" },
                        Item::Radio { x: 128, y: 168, id: Sel::Radio, value: 1, text: "B" },
                        Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Other,
                    items: &[
                        Item::Label { x: 8, y: 40, text: "OTHER FIELD" },
                        Item::Label { x: 8, y: 72, text: "Value" },
                        Item::Check { x: 200, y: 72, id: Flag::Other, text: "" },
                        Item::Label { x: 8, y: 104, text: "Shown" },
                        Item::Text { x: 136, y: 104, label: "", id: Txt::Shown },
                        Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full },
                    ],
                },
            ],
            font: TEXT,
            icons: ICONS,
            status: &[],
            line_tile_rows: 4,
        };
    };
}

test_ui!(UI_SELECT, State<false>);
test_ui!(UI_UPDOWN, State<true>);

static SCREEN: Screen = Screen::MUI_2BPP;
// the layout only: the test enters each form itself (Menu::goto), as
// mui_test.c's own menu does; its first form has a Back
const _: () = assert!(minimal_ui::check_layout(&UI_SELECT, &SCREEN));
const _: () = assert!(minimal_ui::check_layout(&UI_UPDOWN, &SCREEN));

/// the edit mode of each field of a form, as mui_test.c: Some(true) mud,
/// Some(false) mse, None neither
fn modes(form: u32) -> Vec<Option<bool>> {
    let (s, u) = (Some(false), Some(true));
    match form {
        10 => vec![s, u, s, u, s, u, s, u, s, u, s, u, None],
        11 => vec![s, u, s, u, s, u, s, u, None],
        12 => vec![s, s, u, u, u, None, None, None, None],
        17 => vec![None, None],
        _ => unreachable!(),
    }
}

fn page(form: u32) -> Page {
    match form {
        10 => Page::Numbers,
        11 => Page::Bars,
        12 => Page::Options,
        _ => Page::Other,
    }
}

const FORM_KEYS: &str = "NNNNNNNNNNNNNPPPPPPPPPPPPP";
const FIELD_KEYS: &str = "SNNNNPPPPSNPS+-";

fn event(k: char) -> Event {
    match k {
        'N' => Event::Next,
        'P' => Event::Prev,
        'S' => Event::Select,
        '+' => Event::Up,
        _ => Event::Down,
    }
}

fn run<const U: bool>(ui: &'static Ui<State<U>>) -> (usize, Vec<String>) {
    let mode = if U { "updown" } else { "select" };
    let text = std::fs::read_to_string(format!("{}/../ref/data/mui_test_sel.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let want: Vec<Vec<&str>> = text.lines().map(|l| l.splitn(5, ' ').collect()).collect();

    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    // mui_2bpp's colours: its frames
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let mut bitmap = vec![0u8; buffer_len(SCREEN.width_px, SCREEN.tile_rows())];
    let mut map = vec![0u8; map_len(SCREEN.width_px, SCREEN.tile_rows())];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, ui);
    let mut st;

    let mut n = 0;
    let mut compared = 0;
    let mut failed = Vec::new();
    let mut check = |n: usize, compare: bool, m: &std::rc::Rc<std::cell::RefCell<minimal_ui::sim::Model>>| {
        let rows = m.borrow_mut().take_rows();
        if !compare {
            return;
        }
        compared += 1;
        let screen = m.borrow().screen(0, y_off, 240, 240);
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        let (lo, hi) = rows.map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)).unwrap_or((0, 0));
        let w = &want[n];
        // the rows of the reference; a radio button (form 12, fields 6 and
        // 7), fewer within them for the same screen: minimal-ui sends the
        // rows of the fields of its choice, mui_2bpp the whole screen
        let (w1, w2): (usize, usize) = (w[1].parse().unwrap(), w[2].parse().unwrap());
        let radio = w[4].starts_with("form 12 field 6:") || w[4].starts_with("form 12 field 7:");
        let rows_ok = (w1, w2) == (lo, hi) || (radio && hash == w[3] && w1 <= lo && hi <= w2);
        if hash != w[3] || !rows_ok {
            let path = format!("{}/target/mui_test-{mode}-{n:03}.pnm", env!("CARGO_MANIFEST_DIR"));
            std::fs::write(&path, minimal_ui::sim::pnm(&screen, 240, 240)).unwrap();
            failed.push(format!(
                "{mode} frame {n} ({}): rows {lo}-{hi}, want {}-{}{}",
                w[4],
                w[1],
                w[2],
                if hash != w[3] { ", the screen differs" } else { "" }
            ));
        }
    };
    // a key; the field that changes another: the application asks for the
    // whole screen
    let press = |menu: &mut Menu<State<U>, _, Rgb444>, st: &mut State<U>, k: char| {
        let other = st.other;
        menu.update(event(k), st).unwrap();
        if st.other != other {
            menu.update(Event::Refresh, st).unwrap();
        }
    };

    for form in [10u32, 11, 12, 17] {
        let modes = modes(form);
        st = State::fresh();
        menu.goto(page(form), 0, &mut st);
        menu.update(Event::Refresh, &mut st).unwrap();
        check(n, true, &m);
        n += 1;
        for k in FORM_KEYS.chars() {
            press(&mut menu, &mut st, k);
            check(n, true, &m);
            n += 1;
        }
        for (field, mode) in modes.iter().enumerate() {
            let compare = mode.is_none() || *mode == Some(U);
            st = State::fresh();
            menu.goto(page(form), field as u8, &mut st);
            menu.update(Event::Refresh, &mut st).unwrap();
            check(n, compare, &m);
            n += 1;
            // the last field of each form is its Back button; the form
            // entered by goto(), Back has no form to go back to: mui stays
            // on the form, minimal-ui goes to the first form (DESIGN.md,
            // More on forms and fields). The frames compared up to that
            // select; there the first form as at the start (frame 0), the
            // rest not compared
            let back = field == modes.len() - 1;
            let mut home = false;
            for k in FIELD_KEYS.chars() {
                press(&mut menu, &mut st, k);
                if back && !home && k == 'S' {
                    home = true;
                    let screen = m.borrow().screen(0, y_off, 240, 240);
                    let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
                    assert_eq!(hash, want[0][3], "Back on form {form} goes to the first form (updown {U})");
                }
                check(n, compare && !home, &m);
                n += 1;
            }
        }
    }
    assert_eq!(n, want.len(), "frames");
    (compared, failed)
}

#[test]
fn mui_test_select() {
    let (compared, failed) = run(&UI_SELECT);
    assert!(failed.is_empty(), "{} of {compared} frames differ:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn mui_test_updown() {
    let (compared, failed) = run(&UI_UPDOWN);
    assert!(failed.is_empty(), "{} of {compared} frames differ:\n{}", failed.len(), failed.join("\n"));
}
