// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The checks of a user interface: each rule broken once, and its message.
//! At compile time (const _: () = assert!(check(..))) a broken rule stops
//! the build with the same message; here check() runs at run time, so the
//! message can be read.

mod fonts {
    include!("fonts/noto_sc_24.rs");
}

use minimal_ui::screen::Screen;
use minimal_ui::{check, Action, App, Edit, Font, Form, Format, Item, Rows, Ui, Width};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    A,
    B,
    C,
    D,
    E,
    F,
}
#[derive(Clone, Copy)]
enum Num {
    N,
}
#[derive(Clone, Copy)]
enum Sel {
    S,
}
#[derive(Clone, Copy)]
enum Lv {
    A,
    B,
}
#[derive(Clone, Copy, PartialEq)]
enum Never {}
#[derive(Clone, Copy, PartialEq)]
enum Pic {
    P,
}

struct T;
impl App for T {
    type Page = Page;
    type Flag = Never;
    type Num = Num;
    type Sel = Sel;
    type Txt = Never;
    type Level = Lv;
    type List = Never;
    type Exit = ();
    type Picture = Pic;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
static SCREEN: Screen = Screen::MUI_2BPP;
/// an exit: a Back on the only form would have no form to go back to
const BUTTON: Item<T> = Item::Button { x: 8, y: 232, text: "OK", action: Action::Exit(()), width: Width::Full };

/// a user interface of one form
macro_rules! one_form {
    ($($item:expr),* $(,)?) => {{
        static FORMS: &[Form<T>] = &[Form { id: Page::A, items: &[$($item),*] }];
        Ui { forms: FORMS, font: TEXT, icons: TEXT, status: &[], line_tile_rows: 4 }
    }};
}

/// a user interface of one form and a status row; the text font is the
/// icon font here: "a", 13 pixels wide
macro_rules! status_row {
    ($($item:expr),* $(,)?) => {{
        static FORMS: &[Form<T>] = &[Form { id: Page::A, items: &[BUTTON] }];
        Ui { forms: FORMS, font: TEXT, icons: TEXT, status: &[$($item),*], line_tile_rows: 4 }
    }};
}

/// a user interface of forms: (id, [items])
macro_rules! forms {
    ($(($id:expr, [$($item:expr),* $(,)?])),* $(,)?) => {{
        static FORMS: &[Form<T>] = &[$(Form { id: $id, items: &[$($item),*] }),*];
        Ui { forms: FORMS, font: TEXT, icons: TEXT, status: &[], line_tile_rows: 4 }
    }};
}

const fn go(page: Page, y: u16) -> Item<T> {
    Item::Button { x: 8, y, text: "Go", action: Action::Goto(page), width: Width::Full }
}
const PICTURE: Item<T> = Item::Picture { x: 0, y: 24, w: 240, h: 216, id: Pic::P };
const BACK: Item<T> = Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full };
const CHOOSE: Item<T> = Item::Choose { x: 8, y: 136, id: Sel::S, options: &["a", "b"], page: Page::F };
/// options for the index of a byte: 256, all reached; 257, one too many
static OPTIONS_256: [&str; 256] = ["o"; 256];
static OPTIONS_257: [&str; 257] = ["o"; 257];
const CHOICE: Item<T> = Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Choice { id: Sel::S, options: &["a", "b"] } };

fn message(ui: Ui<T>) -> String {
    let r = std::panic::catch_unwind(|| check(&ui, &SCREEN));
    match r {
        Ok(_) => "no message".into(),
        Err(e) => e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap(),
    }
}

#[test]
fn a_good_form() {
    const UI: Ui<T> = one_form![Item::Label { x: 8, y: 40, text: "TITLE" }, BUTTON];
    const _: () = assert!(check(&UI, &SCREEN));
}

#[test]
fn rules() {
    std::panic::set_hook(Box::new(|_| {}));
    // the rule of each case, its message
    let cases: Vec<(Ui<T>, &str)> = vec![
        (one_form![Item::Label { x: 240, y: 72, text: "x" }, BUTTON], "check: an item lies outside the screen"),
        (one_form![Item::Label { x: 8, y: 250, text: "x" }, BUTTON], "check: an item lies outside the screen"),
        (one_form![Item::Label { x: 8, y: 30, text: "x" }, BUTTON], "check: an item reaches into the status row"),
        (one_form![Item::Label { x: 8, y: 20, text: "x" }, BUTTON], "check: an item lies outside the screen"),
        (one_form![Item::Label { x: 8, y: 72, text: "x" }], "check: a form has no field the cursor can take"),
        // a form of a picture alone, the first: in; behind a button, a trap
        (one_form![PICTURE], "no message"),
        (forms![(Page::A, [go(Page::B, 72)]), (Page::B, [PICTURE])], "check: a loop with no way back to the first form"),
        // behind the picture no button leads: the layout is checked, the
        // paths are not
        (forms![(Page::A, [PICTURE]), (Page::B, [Item::Label { x: 8, y: 72, text: "x" }])], "check: a form has no field the cursor can take"),
        (forms![(Page::A, [PICTURE]), (Page::B, [go(Page::B, 72)])], "no message"),
        // a line off the grid of tiles: its bar over 5 tile rows, not 4
        (
            one_form![Item::Label { x: 8, y: 76, text: "x" }, BUTTON],
            "check: an item takes more tile rows than Ui::line_tile_rows: its y off the grid of tiles, or the font too tall",
        ),
        // a font too tall for the declared height
        (
            Ui { line_tile_rows: 3, ..one_form![Item::Label { x: 8, y: 72, text: "x" }, BUTTON] },
            "check: an item takes more tile rows than Ui::line_tile_rows: its y off the grid of tiles, or the font too tall",
        ),
        (Ui { line_tile_rows: 0, ..one_form![Item::Label { x: 8, y: 72, text: "x" }, BUTTON] }, "check: Ui::line_tile_rows is 0"),
        (
            one_form![Item::Number { x: 8, y: 72, id: Num::N, min: 9, max: 1, step: 1, wrap: true, format: Format::Decimal }],
            "check: min greater than max",
        ),
        (
            one_form![Item::Bar { x: 8, y: 72, id: Num::N, min: 0, max: 10, step: 0, width: 0, scale: 1, wrap: false, value: false }],
            "check: a bar needs max and step above 0",
        ),
        (
            one_form![Item::Bar { x: 8, y: 72, id: Num::N, min: -10, max: 10, step: 1, width: 60, scale: 1, wrap: false, value: false }],
            "check: a bar below 0",
        ),
        (
            one_form![Item::Bar { x: 8, y: 72, id: Num::N, min: 0, max: 1000, step: 50, width: 60, scale: 1, wrap: false, value: true }, BUTTON],
            "no message",
        ),
        // max off the grid 3, 8, 13: alone, and as a row of a scroll group
        (
            one_form![Item::Bar { x: 8, y: 72, id: Num::N, min: 3, max: 12, step: 5, width: 0, scale: 1, wrap: false, value: false }],
            "check: a bar's max off its grid: min + a multiple of step",
        ),
        (
            one_form![Item::Scroll {
                x: 8,
                y: 72,
                visible: 2,
                rows: Rows::Items(&[Item::Bar { x: 8, y: 0, id: Num::N, min: 3, max: 12, step: 5, width: 0, scale: 1, wrap: false, value: false }])
            }],
            "check: a bar's max off its grid: min + a multiple of step",
        ),
        // the same rows, max on the grid: in
        (
            one_form![Item::Scroll {
                x: 8,
                y: 72,
                visible: 2,
                rows: Rows::Items(&[Item::Bar { x: 8, y: 0, id: Num::N, min: 3, max: 13, step: 5, width: 0, scale: 1, wrap: false, value: false }])
            }],
            "no message",
        ),
        // the old checks too, in a row
        (
            one_form![Item::Scroll {
                x: 8,
                y: 72,
                visible: 2,
                rows: Rows::Items(&[Item::Bar { x: 8, y: 0, id: Num::N, min: 0, max: 10, step: 0, width: 0, scale: 1, wrap: false, value: false }])
            }],
            "check: a bar needs max and step above 0",
        ),
        (one_form![Item::Option { x: 8, y: 72, id: Sel::S, width: 96, options: &[] }], "check: a choice without options"),
        // a number: hexadecimal from 0; a step, and max on its grid
        (
            one_form![Item::Number { x: 8, y: 72, id: Num::N, min: 300, max: 700, step: 0, wrap: true, format: Format::Decimal }],
            "check: a number needs step above 0",
        ),
        (
            one_form![Item::Number { x: 8, y: 72, id: Num::N, min: -200, max: 1, step: 5, wrap: true, format: Format::Decimal }],
            "check: a number's max off its grid: min + a multiple of step",
        ),
        (
            one_form![Item::Number { x: 8, y: 72, id: Num::N, min: -1, max: 9, step: 1, wrap: true, format: Format::Hex }],
            "check: a hexadecimal number below 0",
        ),
        (one_form![Item::Number { x: 8, y: 72, id: Num::N, min: 0, max: 255, step: 1, wrap: true, format: Format::Decimal }, BUTTON], "no message"),
        (one_form![Item::Number { x: 8, y: 72, id: Num::N, min: -128, max: 127, step: 1, wrap: true, format: Format::Decimal }, BUTTON], "no message"),
        (one_form![Item::Number { x: 8, y: 72, id: Num::N, min: 100, max: 450, step: 5, wrap: true, format: Format::Decimal }, BUTTON], "no message"),
        (one_form![Item::Number { x: 8, y: 72, id: Num::N, min: i16::MIN, max: i16::MAX, step: 1, wrap: true, format: Format::Decimal }, BUTTON], "no message"),
        // the index of a choice a byte: at most 256 options
        (
            one_form![Item::Option { x: 8, y: 72, id: Sel::S, width: 96, options: &OPTIONS_257 }],
            "check: a choice of more than 256 options (its index a byte)",
        ),
        (
            one_form![Item::Choose { x: 8, y: 72, id: Sel::S, options: &OPTIONS_257, page: Page::A }],
            "check: a choice of more than 256 options (its index a byte)",
        ),
        (
            one_form![Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Choice { id: Sel::S, options: &OPTIONS_257 } }],
            "check: a choice of more than 256 options (its index a byte)",
        ),
        (one_form![Item::Option { x: 8, y: 72, id: Sel::S, width: 96, options: &OPTIONS_256 }, BUTTON], "no message"),
        // the rows of a scroll group checked as items at the top
        (
            one_form![Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Items(&[Item::Option { x: 8, y: 0, id: Sel::S, width: 96, options: &[] }]) }],
            "check: a choice without options",
        ),
        (
            one_form![Item::Scroll {
                x: 8,
                y: 72,
                visible: 2,
                rows: Rows::Items(&[Item::Number { x: 8, y: 0, id: Num::N, min: 9, max: 1, step: 1, wrap: true, format: Format::Decimal }])
            }],
            "check: min greater than max",
        ),
        (
            one_form![Item::Scroll {
                x: 8,
                y: 72,
                visible: 2,
                rows: Rows::Items(&[Item::Number { x: 8, y: 0, id: Num::N, min: 300, max: 700, step: 0, wrap: true, format: Format::Decimal }])
            }],
            "check: a number needs step above 0",
        ),
        // a user interface without forms: none to enter
        (forms![], "check: a user interface without forms"),
        (one_form![Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Items(&[]) }, BUTTON], "check: a scroll group without rows"),
        (
            one_form![Item::Scroll { x: 8, y: 72, visible: 7, rows: Rows::Choice { id: Sel::S, options: &["a", "b"] } }],
            "check: the rows of a scroll group do not fit on the screen",
        ),
        (
            one_form![Item::Scroll { x: 8, y: 72, visible: 0, rows: Rows::Choice { id: Sel::S, options: &["a"] } }],
            "check: a scroll group shows no rows",
        ),
        // the bar of the demo with its number: the number past the edge
        (
            one_form![Item::Bar { x: 152, y: 72, id: Num::N, min: 1, max: 30, step: 1, width: 74, scale: 1, wrap: false, value: true }],
            "check: an item runs past the right edge",
        ),
        // the same bar further left: in
        (
            one_form![Item::Bar { x: 112, y: 72, id: Num::N, min: 1, max: 30, step: 1, width: 74, scale: 1, wrap: false, value: true }],
            "no message",
        ),
        (one_form![Item::Choose { x: 160, y: 72, id: Sel::S, options: &["Fine", "Espresso"], page: Page::A }], "check: an item runs past the right edge"),
        (one_form![Item::Choose { x: 136, y: 72, id: Sel::S, options: &["Fine", "Espresso"], page: Page::A }], "no message"),
        (
            one_form![Item::Label { x: 8, y: 40, text: "A TITLE MUCH TOO LONG" }, BUTTON],
            "check: an item runs past the right edge",
        ),
        // the grid of tiles: an option line off it; a number, right-aligned,
        // may be
        (one_form![Item::Option { x: 130, y: 72, id: Sel::S, width: 96, options: &["a"] }], "check: an item off the grid of tiles: x a multiple of 8 (a number, a centred button and an icon excepted)"),
        (one_form![Item::Number { x: 203, y: 72, id: Num::N, min: 0, max: 9, step: 1, wrap: true, format: Format::Decimal }], "no message"),
        // a label into the tiles of the option line of its row: its corner
        // tile from x 120
        (
            one_form![Item::Label { x: 8, y: 72, text: "Brightness level" }, Item::Option { x: 128, y: 72, id: Sel::S, width: 96, options: &["a"] }],
            "check: an item reaches into the tiles of a field (its bar, and a tile at each side for the corners)",
        ),
        (
            one_form![Item::Label { x: 8, y: 72, text: "Colour" }, Item::Option { x: 128, y: 72, id: Sel::S, width: 96, options: &["a"] }],
            "no message",
        ),
        // two radio buttons of the demo: their corner tiles meet, one has the
        // focus at a time
        (
            one_form![
                Item::Radio { x: 128, y: 72, id: Sel::S, value: 0, text: "1" },
                Item::Radio { x: 184, y: 72, id: Sel::S, value: 1, text: "2" },
            ],
            "no message",
        ),
        // two buttons whose bars always show: their corners in one tile (9),
        // and a tile further apart
        (
            one_form![
                Item::Button { x: 60, y: 104, text: "a", action: Action::Exit(()), width: Width::Min },
                Item::Button { x: 92, y: 104, text: "a", action: Action::Exit(()), width: Width::Min },
            ],
            "check: an item reaches into the tiles of a field (its bar, and a tile at each side for the corners)",
        ),
        (
            one_form![
                Item::Button { x: 60, y: 104, text: "a", action: Action::Exit(()), width: Width::Min },
                Item::Button { x: 100, y: 104, text: "a", action: Action::Exit(()), width: Width::Min },
            ],
            "no message",
        ),
        // one scroll group a form: the menu keeps one scroll position
        (
            one_form![
                Item::Scroll { x: 8, y: 72, visible: 2, rows: Rows::Choice { id: Sel::S, options: &["a", "b"] } },
                Item::Scroll { x: 8, y: 168, visible: 1, rows: Rows::Choice { id: Sel::S, options: &["a", "b"] } },
                BUTTON,
            ],
            "check: two scroll groups on a form: one a form",
        ),
        // the status row: each icon in tiles of its own, to colour or flash
        // it alone
        (
            status_row![Item::Icon { x: 8, y: 24, id: Lv::A, icons: "a" }, Item::Icon { x: 16, y: 24, id: Lv::B, icons: "a" }],
            "check: two items of the status row share a tile (icons 24 pixels apart)",
        ),
        (status_row![Item::Icon { x: 8, y: 24, id: Lv::A, icons: "a" }, Item::Icon { x: 32, y: 24, id: Lv::B, icons: "a" }], "no message"),
        // a button centred near the left edge
        (
            one_form![Item::Button { x: 16, y: 232, text: "Main menu", action: Action::Exit(()), width: Width::Min }],
            "check: an item runs past the left edge",
        ),
        // the paths through the forms
        (forms![(Page::A, [BUTTON]), (Page::A, [BUTTON])], "check: a form id used twice"),
        (one_form![go(Page::B, 72)], "check: a button or a choice goes to a form that does not exist"),
        (one_form![BACK], "check: a Back with no form to go back to"),
        (one_form![CHOICE], "check: a Back with no form to go back to"),
        // four forms deep, each with a Back: in
        (
            forms![
                (Page::A, [go(Page::B, 72)]),
                (Page::B, [go(Page::C, 72), BACK]),
                (Page::C, [go(Page::D, 72), BACK]),
                (Page::D, [go(Page::E, 72), BACK]),
                (Page::E, [BACK]),
            ],
            "no message",
        ),
        // five deep: Back keeps four forms, the first is forgotten
        (
            forms![
                (Page::A, [go(Page::B, 72)]),
                (Page::B, [go(Page::C, 72), BACK]),
                (Page::C, [go(Page::D, 72), BACK]),
                (Page::D, [go(Page::E, 72), BACK]),
                (Page::E, [go(Page::F, 72), BACK]),
                (Page::F, [BACK]),
            ],
            "check: Back runs out of the forms it keeps: increase STACK (minimal-ui, src/menu.rs), or break a loop of gotos through forms with a Back",
        ),
        // a form going to itself, with a Back: after four rounds the same
        (
            forms![(Page::A, [go(Page::B, 72)]), (Page::B, [go(Page::B, 72), BACK])],
            "check: Back runs out of the forms it keeps: increase STACK (minimal-ui, src/menu.rs), or break a loop of gotos through forms with a Back",
        ),
        // a loop through the first form: an OK to the main menu, in
        (
            forms![(Page::A, [go(Page::B, 72)]), (Page::B, [go(Page::C, 72), BACK]), (Page::C, [go(Page::A, 232)])],
            "no message",
        ),
        // two forms going to each other, neither back: a trap
        (
            forms![(Page::A, [go(Page::B, 72)]), (Page::B, [go(Page::C, 72)]), (Page::C, [go(Page::B, 72)])],
            "check: a loop with no way back to the first form",
        ),
        // the same, an exit out: in
        (
            forms![(Page::A, [go(Page::B, 72)]), (Page::B, [go(Page::C, 72)]), (Page::C, [go(Page::B, 72), BUTTON])],
            "no message",
        ),
        // a form with no way out
        (forms![(Page::A, [go(Page::B, 72)]), (Page::B, [Item::Number { x: 8, y: 72, id: Num::N, min: 0, max: 9, step: 1, wrap: true, format: Format::Decimal }])], "check: a loop with no way back to the first form"),
        // a choice through its screen: in
        (forms![(Page::A, [CHOOSE, BUTTON]), (Page::F, [CHOICE])], "no message"),
    ];
    let got: Vec<String> = cases.iter().map(|(ui, _)| message(Ui { ..*ui })).collect();
    let _ = std::panic::take_hook();
    for ((_, want), got) in cases.iter().zip(got) {
        assert_eq!(&got, want);
    }
}

/// A form id of more than one byte: check() compares form ids by their
/// bytes, and a byte of padding has no value.
#[test]
fn a_form_id_of_one_byte() {
    #[derive(Clone, Copy, PartialEq)]
    enum Wide {
        A(u16),
    }
    struct W;
    impl App for W {
        type Page = Wide;
        type Flag = Never;
        type Num = Num;
        type Sel = Sel;
        type Txt = Never;
        type Level = Lv;
        type List = Never;
        type Exit = ();
        type Picture = Never;
        type Theme = minimal_ui::DefaultTheme;
        const EDIT: Edit = Edit::Select;
    }
    static FORMS: &[Form<W>] = &[Form {
        id: Wide::A(0),
        items: &[Item::Button { x: 8, y: 232, text: "OK", action: Action::Exit(()), width: Width::Full }],
    }];
    let ui: Ui<W> = Ui { forms: FORMS, font: TEXT, icons: TEXT, status: &[], line_tile_rows: 4 };
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(|| check(&ui, &SCREEN));
    let e = r.expect_err("no message");
    let m = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap();
    assert_eq!(m, "check: a form id is an enum without data, of at most 256 forms");
}
