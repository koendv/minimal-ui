// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Phase 2, the screens that differ from mui_2bpp: the forms of mui_test.c
//! with a scroll group (the goto lines of forms 1 and 2, the choice screens
//! of form 13) and the buttons whose look follows their width (forms 14,
//! 15, 16), with the keys of mui_test, each field from fresh variables, in
//! the up/down edit mode. Their reference is the crate's own, approved by
//! eye: tests/ref/data/own.txt. MINIMAL_UI_BLESS=1 writes it anew, and the
//! frames as PNM to target/own/.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Rows, Ui, Width};
use minimal_ui::sim::{model, NoDelay};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Menu,
    MenuPf,
    Numbers,
    Bars,
    Options,
    Lists,
    Gotos,
    Backs,
    Exits,
    Other,
    ChildRadioWm,
    ChildRadioW1,
    ChildWm,
    ListChild,
}
#[derive(Clone, Copy)]
enum Flag {}
#[derive(Clone, Copy)]
enum Num {}
#[derive(Clone, Copy)]
enum Sel {
    Parent(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {}
#[derive(Clone, Copy)]
enum Level {}
#[derive(Clone, Copy)]
enum List {
    Line(usize),
    Sel,
}

struct State {
    parent: [u8; 3],
    line: [u16; 2],
    sel: u16,
}

const NAMES: [&str; 5] = ["alpha", "beta", "gamma", "delta", "omega"];

/// No picture: an empty enum, no picture path kept.
#[derive(Clone, Copy, PartialEq)]
enum No {}

impl App for State {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = Level;
    type List = List;
    type Exit = u8;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::UpDown;

    fn sel(&mut self, id: Sel) -> &mut u8 {
        let Sel::Parent(i) = id;
        &mut self.parent[i]
    }
    fn list_len(&mut self, _id: List) -> u16 {
        5
    }
    fn list_text(&mut self, _id: List, i: u16, out: &mut dyn core::fmt::Write) {
        let _ = out.write_str(NAMES.get(i as usize).unwrap_or(&""));
    }
    fn list_sel(&mut self, id: List) -> &mut u16 {
        match id {
            List::Line(i) => &mut self.line[i],
            List::Sel => &mut self.sel,
        }
    }
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);
const OPTIONS: &[&str] = &["one", "two", "three", "four", "five"];

const fn goto(text: &'static str, page: Page) -> Item<State> {
    Item::Button { x: 8, y: 0, text, action: Action::Goto(page), width: Width::Full }
}
const BACK: Item<State> = Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full };
const fn label(text: &'static str) -> Item<State> {
    Item::Label { x: 8, y: 40, text }
}
const fn button(x: u16, y: u16, text: &'static str, action: Action<State>, width: Width) -> Item<State> {
    Item::Button { x, y, text, action, width }
}

/// the forms of mui_test.c with a scroll group or with buttons; positions in
/// pixels, a grid of 8; mui's goto list from the state (form 24) is not kept
static UI: Ui<State> = Ui {
    forms: &[
        Form {
            id: Page::Menu,
            items: &[
                label("MUI TEST"),
                Item::Scroll {
                    x: 8,
                    y: 72,
                    visible: 5,
                    rows: Rows::Items(&[
                        goto("Numbers", Page::Numbers),
                        goto("Bars", Page::Bars),
                        goto("Options", Page::Options),
                        goto("Lists", Page::Lists),
                        goto("Goto buttons", Page::Gotos),
                        goto("Back buttons", Page::Backs),
                        goto("Exit buttons", Page::Exits),
                        goto("Other field", Page::Other),
                        goto("Menu pf", Page::MenuPf),
                        goto("This form", Page::Menu),
                    ]),
                },
            ],
        },
        Form {
            id: Page::MenuPf,
            items: &[
                label("MENU PF"),
                Item::Scroll {
                    x: 8,
                    y: 72,
                    visible: 2,
                    rows: Rows::Items(&[goto("Numbers", Page::Numbers), goto("Bars", Page::Bars), goto("Test menu", Page::Menu)]),
                },
                BACK,
            ],
        },
        Form { id: Page::Numbers, items: &[label("NUMBERS"), BACK] },
        Form { id: Page::Bars, items: &[label("BARS"), BACK] },
        Form { id: Page::Options, items: &[label("OPTIONS"), BACK] },
        Form { id: Page::Other, items: &[label("OTHER FIELD"), BACK] },
        Form {
            id: Page::Lists,
            items: &[
                label("LISTS"),
                Item::ListLine { x: 16, y: 72, id: List::Line(0), width: 96 },
                Item::ListLine { x: 128, y: 72, id: List::Line(1), width: 96 },
                Item::Choose { x: 16, y: 104, id: Sel::Parent(0), options: OPTIONS, page: Page::ChildRadioWm },
                Item::Choose { x: 128, y: 104, id: Sel::Parent(1), options: OPTIONS, page: Page::ChildRadioW1 },
                Item::Choose { x: 16, y: 136, id: Sel::Parent(2), options: OPTIONS, page: Page::ChildWm },
                Item::ListChoose { x: 128, y: 136, id: List::Sel, page: Page::ListChild },
                BACK,
            ],
        },
        Form {
            id: Page::ChildRadioWm,
            items: &[label("RADIO CHILD WM"), Item::Scroll { x: 16, y: 72, visible: 3, rows: Rows::Choice { id: Sel::Parent(0), options: OPTIONS } }],
        },
        Form {
            id: Page::ChildRadioW1,
            items: &[label("RADIO CHILD W1"), Item::Scroll { x: 16, y: 72, visible: 3, rows: Rows::Choice { id: Sel::Parent(1), options: OPTIONS } }],
        },
        Form {
            id: Page::ChildWm,
            items: &[label("CHILD WM"), Item::Scroll { x: 16, y: 72, visible: 3, rows: Rows::Choice { id: Sel::Parent(2), options: OPTIONS } }],
        },
        Form { id: Page::ListChild, items: &[label("LIST CHILD"), Item::Scroll { x: 16, y: 72, visible: 3, rows: Rows::List(List::Sel) }] },
        Form {
            id: Page::Gotos,
            items: &[
                label("GOTO BUTTONS"),
                button(64, 72, "wm fi", Action::Goto(Page::Backs), Width::Min),
                button(176, 72, "wm if", Action::Goto(Page::Exits), Width::Min),
                button(8, 136, "w1 pi", Action::Goto(Page::Options), Width::Full),
                button(8, 168, "w1 fi, this form", Action::Goto(Page::Gotos), Width::Full),
                BACK,
            ],
        },
        Form {
            id: Page::Backs,
            items: &[
                label("BACK BUTTONS"),
                button(64, 72, "wm fi", Action::Back, Width::Min),
                button(176, 72, "wm if", Action::Back, Width::Min),
                button(8, 136, "w1 pi", Action::Back, Width::Full),
                button(8, 168, "w1 fi", Action::Back, Width::Full),
            ],
        },
        Form {
            id: Page::Exits,
            items: &[
                label("EXIT BUTTONS"),
                button(64, 72, "wm fi", Action::Exit(0), Width::Min),
                button(176, 72, "wm if", Action::Exit(1), Width::Min),
                button(8, 136, "w1 pi", Action::Exit(4), Width::Full),
                button(8, 168, "w1 fi", Action::Exit(5), Width::Full),
            ],
        },
    ],
    font: TEXT,
    icons: ICONS,
    status: &[],
    line_tile_rows: 4,
};

static SCREEN: Screen = Screen::MUI_2BPP;
// the layout only: the goto buttons form goes to itself and has a Back,
// so Back runs out after four rounds (as in mui); the test forms are for
// the fields, not for a menu to walk
const _: () = assert!(minimal_ui::check_layout(&UI, &SCREEN));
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

fn fresh() -> State {
    State { parent: [0; 3], line: [0; 2], sel: 0 }
}

#[test]
fn own_screens() {
    let bless = std::env::var("MINIMAL_UI_BLESS").is_ok();
    let root = env!("CARGO_MANIFEST_DIR");
    let refpath = format!("{root}/../tests/ref/data/own.txt");
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let mut bitmap = vec![0u8; buffer_len(SCREEN.width_px, SCREEN.tile_rows())];
    let mut map = vec![0u8; map_len(SCREEN.width_px, SCREEN.tile_rows())];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI);
    let mut st = fresh();

    let mut lines = Vec::new();
    if bless {
        std::fs::create_dir_all(format!("{root}/../target/own")).unwrap();
    }
    let mut frame = |name: String| {
        let rows = m.borrow_mut().take_rows();
        let screen = m.borrow().screen(0, y_off, 240, 240);
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        let (lo, hi) = rows.map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)).unwrap_or((0, 0));
        let n = lines.len();
        if bless {
            std::fs::write(format!("{root}/../target/own/{n:03}.pnm"), minimal_ui::sim::pnm(&screen, 240, 240)).unwrap();
        }
        lines.push(format!("{n} {lo} {hi} {hash} {name}"));
    };

    // the forms of mui_test, as its main(): around the form, then every
    // field with the same keys
    for (page, form) in [(Page::Menu, 1), (Page::MenuPf, 2), (Page::Lists, 13), (Page::Gotos, 14), (Page::Backs, 15), (Page::Exits, 16)] {
        st = fresh();
        menu.goto(page, 0, &mut st);
        menu.update(Event::Refresh, &mut st).unwrap();
        frame(format!("form {form} field 0: goto"));
        for k in FORM_KEYS.chars() {
            menu.update(event(k), &mut st).unwrap();
            frame(format!("form {form} field 0: {k}"));
        }
        let fields = match form {
            1 => 10,
            2 => 4,
            13 => 7,
            14 => 5,
            _ => 4,
        };
        for field in 0..fields {
            st = fresh();
            menu.goto(page, field, &mut st);
            menu.update(Event::Refresh, &mut st).unwrap();
            frame(format!("form {form} field {field}: goto"));
            for k in FIELD_KEYS.chars() {
                menu.update(event(k), &mut st).unwrap();
                frame(format!("form {form} field {field}: {k}"));
            }
        }
    }
    // an exit button, and the next key: the form that was left
    menu.goto(Page::Exits, 0, &mut st);
    menu.update(Event::Next, &mut st).unwrap();
    menu.update(Event::Prev, &mut st).unwrap();
    m.borrow_mut().take_rows();
    let code = menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(code, Some(0), "the exit code");
    assert!(m.borrow_mut().take_rows().is_none(), "nothing drawn after an exit");
    menu.update(Event::Next, &mut st).unwrap();
    frame("return 16 field 0: back in the menu".into());
    menu.update(Event::Next, &mut st).unwrap();
    frame("form 16 field 0: N".into());

    let text = lines.join("\n") + "\n";
    if bless {
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).expect("tests/ref/data/own.txt: MINIMAL_UI_BLESS=1 makes it");
    let differ: Vec<_> = want.lines().zip(text.lines()).filter(|(a, b)| a != b).map(|(a, _)| a.to_string()).collect();
    assert_eq!(want.lines().count(), text.lines().count(), "frames");
    assert!(differ.is_empty(), "{} frames differ from the reference:\n{}", differ.len(), differ.join("\n"));
}
