// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A picture (Item::Picture, App::draw()): a rectangle in the colour of
//! the focus bar, the menu's index (19 at 8 bpp, 7 at 4 bpp), at 2 bpp in
//! two thirds of the text colour (index 1), over the label before it and
//! under the label after it; two buttons beside it. The frames against
//! tests/ref/data/picture8.txt, picture4.txt and picture2.txt, written as
//! PNM to target/picture8/, picture4/ and picture2/ to look at,
//! MINIMAL_UI_BLESS=1 the references anew; strips of 1, 5 and 16 rows the
//! same screens as one strip of the screen, at 2 bpp passes of 1, 3 and 7
//! tile rows as a bitmap of the whole screen.
//! menu.dirty() and send(): the picture's rows alone sent, the screen that of a
//! whole redraw; a few rows of it, those alone, clipped to its region, at
//! 2 bpp whole tile rows; a form without the picture, nothing sent.
//! A form of a picture alone, without a field: every event leaves it as it
//! is; goto() to the menu, and Back.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Action, App, Dirty, Display, Edit, Event, Font, Form, Frame, Ink, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};
use sha2::{Digest, Sha256};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Menu,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}
#[derive(Clone, Copy, PartialEq)]
enum Pic {
    Box,
}

/// shade: the picture in the text colour, else in the focus bar's
struct S {
    shade: bool,
}

impl App for S {
    type Page = Page;
    type Flag = No;
    type Num = No;
    type Sel = No;
    type Txt = No;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = Pic;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::Select;

    fn draw<const D: u32, const W: usize, const H: usize>(&mut self, _id: Pic, frame: &mut Frame<'_, D, W, H>) {
        let ink = Ink::solid(if self.shade {
            0
        } else if D == 8 {
            19
        } else if D == 4 {
            7
        } else {
            1
        });
        for y in 64..160 {
            frame.fill(y, 8, 151, &ink);
        }
    }
}

const UNDER: Item<S> = Item::Label { x: 8, y: 72, text: "Under" };
const PICTURE: Item<S> = Item::Picture { x: 8, y: 64, w: 144, h: 96, id: Pic::Box };
const OVER: Item<S> = Item::Label { x: 16, y: 120, text: "Over" };
const ONE: Item<S> = Item::Button { x: 200, y: 88, text: "One", action: Action::Goto(Page::Main), width: Width::Min };
const TWO: Item<S> = Item::Button { x: 200, y: 136, text: "Two", action: Action::Goto(Page::Main), width: Width::Min };

static WITH: Ui<S> = Ui { forms: &[Form { id: Page::Main, items: &[UNDER, PICTURE, OVER, ONE, TWO] }], font: Font(&fonts::NOTO_SC_24), icons: Font(&fonts::ICONS_20), status: &[], line_tile_rows: 4 };
static WITHOUT: Ui<S> = Ui { forms: &[Form { id: Page::Main, items: &[UNDER, OVER, ONE, TWO] }], font: Font(&fonts::NOTO_SC_24), icons: Font(&fonts::ICONS_20), status: &[], line_tile_rows: 4 };
const _: () = assert!(minimal_ui::check(&WITH, &SCREEN));
const _: () = assert!(minimal_ui::check(&WITHOUT, &SCREEN));

/// the events after the start, each with the name of its frame
const EVENTS: [(Event, &str); 2] = [(Event::Next, "next: the focus to Two"), (Event::Dark, "dark: the dark theme")];

type Lines = (Vec<String>, Vec<Vec<u8>>);

/// The form at BPP bits a pixel, in strips of H pixel rows (2 bpp: a
/// bitmap of H tile rows, 0 the whole screen): the lines (the frame, the
/// tile rows sent, the hash of the screen, the name) and the screens.
fn walk<const BPP: u32, const H: usize>(ui: &'static Ui<S>) -> Lines {
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    m.borrow_mut().take_rows();
    type M<'a, 'b, const BPP: u32, const H: usize> = Menu<'a, S, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 240, H>;
    let tile_rows = if H == 0 { 30 } else { H as u16 };
    let (mut bitmap, mut map) = if BPP == 2 {
        (vec![0u8; buffer_len(240, tile_rows)], vec![0u8; map_len(240, tile_rows)])
    } else {
        (vec![0u8; M::<BPP, H>::STRIP], Vec::new())
    };
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = S { shade: false };
    let mut menu = M::<BPP, H>::new(&SCREEN, display, mem, ui);
    let (mut lines, mut screens) = (Vec::new(), Vec::new());
    let mut frame = |n: usize, name: &str, menu_rows: Option<(usize, usize)>| {
        let screen = m.borrow().screen(0, y_off, 240, 240);
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        let (lo, hi) = menu_rows.map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)).unwrap();
        lines.push(format!("{n} {lo} {hi} {hash} {name}"));
        screens.push(screen);
    };
    menu.update(Event::Refresh, &mut state).unwrap();
    let rows = m.borrow_mut().take_rows();
    frame(0, "start", rows);
    for (i, (e, name)) in EVENTS.into_iter().enumerate() {
        menu.update(e, &mut state).unwrap();
        let rows = m.borrow_mut().take_rows();
        frame(i + 1, name, rows);
    }
    (lines, screens)
}

/// The form at BPP bits a pixel, in strips of H pixel rows, drawn; the
/// picture shaded, then sent by menu.dirty() and send() of pixel rows first ..=
/// last, or, with None, by a whole redraw: the rows sent, the screen
/// before and after.
fn change<const BPP: u32, const H: usize>(ui: &'static Ui<S>, picture: Option<(u16, u16)>) -> (Option<(usize, usize)>, Vec<u8>, Vec<u8>) {
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    type M<'a, 'b, const BPP: u32, const H: usize> = Menu<'a, S, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 240, H>;
    let (mut bitmap, mut map) = if BPP == 2 {
        (vec![0u8; buffer_len(240, 30)], vec![0u8; map_len(240, 30)])
    } else {
        (vec![0u8; M::<BPP, H>::STRIP], Vec::new())
    };
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = S { shade: false };
    let mut menu = M::<BPP, H>::new(&SCREEN, display, mem, ui);
    menu.update(Event::Refresh, &mut state).unwrap();
    let before = m.borrow().screen(0, y_off, 240, 240);
    m.borrow_mut().take_rows();
    state.shade = true;
    if let Some((first, last)) = picture {
        menu.dirty(Dirty::Picture(Pic::Box, first, last), &mut state);
        menu.send(&mut state).unwrap();
    } else {
        menu.update(Event::Refresh, &mut state).unwrap();
    }
    let rows = m.borrow_mut().take_rows().map(|(a, b)| (a - y_off, b - y_off));
    (rows, before, m.borrow().screen(0, y_off, 240, 240))
}

/// dirty() and send() of the picture at BPP, strips of H rows: the rows of the picture's
/// region alone, tile rows 8 to 19, the screen that of a whole redraw.
fn picture_alone<const BPP: u32, const H: usize>() {
    let (rows, before, after) = change::<BPP, H>(&WITH, Some((0, 239)));
    let (_, _, whole) = change::<BPP, H>(&WITH, None);
    assert_eq!(rows, Some((64, 159)), "{BPP} bpp, strips of {H}: the rows sent");
    assert!(after == whole, "{BPP} bpp, strips of {H}: the screen not that of a whole redraw");
    assert!(after != before, "{BPP} bpp: the picture not changed");
}

#[test]
fn the_picture_alone() {
    picture_alone::<8, 240>();
    picture_alone::<8, 16>();
    picture_alone::<8, 5>();
    picture_alone::<8, 1>();
    picture_alone::<4, 240>();
    picture_alone::<4, 5>();
    picture_alone::<2, 0>();
}

/// dirty() and send() of pixel rows first ..= last at BPP, strips of H rows:
/// the rows sent want (at 2 bpp whole tile rows), clipped to the region;
/// in them the screen of a whole redraw, outside them the screen before.
fn picture_rows<const BPP: u32, const H: usize>(first: u16, last: u16, want: Option<(usize, usize)>) {
    let (rows, before, after) = change::<BPP, H>(&WITH, Some((first, last)));
    let (_, _, whole) = change::<BPP, H>(&WITH, None);
    assert_eq!(rows, want, "{BPP} bpp, strips of {H}, rows {first} to {last}: the rows sent");
    // a pixel row of the screen: 240 pixels in RGB444, 360 bytes
    let row = 360;
    for y in 0..240 {
        let sent = want.is_some_and(|(lo, hi)| y >= lo && y <= hi);
        let expect = if sent { &whole } else { &before };
        assert!(after[y * row..(y + 1) * row] == expect[y * row..(y + 1) * row], "{BPP} bpp, strips of {H}, rows {first} to {last}: pixel row {y}");
    }
}

#[test]
fn a_few_rows_of_the_picture() {
    // ten rows inside the region: those alone, at 2 bpp tile rows 12, 13
    picture_rows::<8, 240>(100, 109, Some((100, 109)));
    picture_rows::<8, 16>(100, 109, Some((100, 109)));
    picture_rows::<8, 5>(100, 109, Some((100, 109)));
    picture_rows::<8, 1>(100, 109, Some((100, 109)));
    picture_rows::<4, 240>(100, 109, Some((100, 109)));
    picture_rows::<4, 5>(100, 109, Some((100, 109)));
    picture_rows::<2, 0>(100, 109, Some((96, 111)));
    // clipped to the region, rows 64 to 159
    picture_rows::<8, 16>(0, 70, Some((64, 70)));
    picture_rows::<8, 16>(150, 300, Some((150, 159)));
    picture_rows::<2, 0>(150, 300, Some((144, 159)));
    // outside the region, or first above last: nothing sent
    picture_rows::<8, 16>(0, 50, None);
    picture_rows::<8, 16>(110, 100, None);
    picture_rows::<2, 0>(200, 239, None);
}

#[test]
fn no_picture_on_the_form_nothing_sent() {
    let (rows, before, after) = change::<8, 16>(&WITHOUT, Some((0, 239)));
    assert_eq!(rows, None);
    assert!(after == before);
}

/// a picture alone, no field, and the menu behind it
static ALONE: Ui<S> = Ui {
    forms: &[
        Form { id: Page::Main, items: &[PICTURE] },
        Form { id: Page::Menu, items: &[UNDER, Item::Button { x: 8, y: 232, text: "Back", action: Action::Back, width: Width::Full }] },
    ],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};
const _: () = assert!(minimal_ui::check(&ALONE, &SCREEN));

/// A form without a field: every event of the keys and the touch leaves the
/// panel as it is; goto() and send() put the whole menu on it; Back, the
/// picture again.
fn alone<const BPP: u32>() {
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let screen = || m.borrow().screen(0, y_off, 240, 240);
    type M<'a, 'b, const BPP: u32> = Menu<'a, S, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 240, 16>;
    let (mut bitmap, mut map) = if BPP == 2 { (vec![0u8; buffer_len(240, 30)], vec![0u8; map_len(240, 30)]) } else { (vec![0u8; M::<BPP>::STRIP], Vec::new()) };
    let mut state = S { shade: false };
    let mut menu = M::<BPP>::new(&SCREEN, display, Memory { bitmap: &mut bitmap, map: &mut map }, &ALONE);
    menu.update(Event::Refresh, &mut state).unwrap();
    let picture = screen();
    let events = [
        Event::Next,
        Event::Prev,
        Event::Select,
        Event::Up,
        Event::Down,
        Event::Move { down: true, n: 3 },
        Event::Move { down: false, n: 3 },
        Event::Step { up: true, size: 5 },
        Event::Step { up: false, size: 5 },
        Event::Tap { x: 120, y: 120 },
        Event::Back,
        Event::Home,
        Event::Status,
    ];
    for (i, ev) in events.into_iter().enumerate() {
        assert!(menu.update(ev, &mut state).unwrap().is_none());
        assert!(screen() == picture, "{BPP} bpp: event {i} changed the screen");
    }
    menu.goto(Page::Menu, 0, &mut state);
    menu.send(&mut state).unwrap();
    let shown = screen();
    assert!(shown != picture);
    menu.update(Event::Refresh, &mut state).unwrap();
    assert!(screen() == shown, "{BPP} bpp: goto() and send() not the whole screen");
    menu.update(Event::Select, &mut state).unwrap();
    assert!(screen() == picture, "{BPP} bpp: Back not to the picture");
}

#[test]
fn a_form_of_a_picture_alone() {
    alone::<8>();
    alone::<4>();
    alone::<2>();
}

/// The picture at 8, 4 or 2 bpp: strips (at 2 bpp passes of tile rows)
/// against one strip of the whole screen; the frames against the
/// reference, written as PNM.
fn depth<const BPP: u32>(whole: Lines, strips: [(usize, Lines); 3]) {
    let root = env!("CARGO_MANIFEST_DIR");
    let (lines, screens) = whole;
    let dir = format!("{root}/../target/picture{BPP}");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, screen) in screens.iter().enumerate() {
        std::fs::write(format!("{dir}/{n:02}.pnm"), minimal_ui::sim::pnm(screen, 240, 240)).unwrap();
    }
    for (h, (l, s)) in &strips {
        assert!(*l == lines, "{BPP} bpp, strips of {h}: the frames differ from one strip of the screen");
        assert!(*s == screens);
    }
    let refpath = format!("{root}/../tests/ref/data/picture{BPP}.txt");
    let text: String = lines.iter().map(|l| l.clone() + "\n").collect();
    if std::env::var("MINIMAL_UI_BLESS").is_ok() {
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).unwrap_or_else(|_| panic!("tests/ref/data/picture{BPP}.txt: MINIMAL_UI_BLESS=1 makes it, after looking at target/picture{BPP}/"));
    assert!(want == text, "{BPP} bpp: the frames differ from tests/ref/data/picture{BPP}.txt; the PNM in target/picture{BPP}/");
}

#[test]
fn a_picture_at_8bpp() {
    depth::<8>(walk::<8, 240>(&WITH), [(1, walk::<8, 1>(&WITH)), (5, walk::<8, 5>(&WITH)), (16, walk::<8, 16>(&WITH))]);
}

#[test]
fn a_picture_at_4bpp() {
    depth::<4>(walk::<4, 240>(&WITH), [(1, walk::<4, 1>(&WITH)), (5, walk::<4, 5>(&WITH)), (16, walk::<4, 16>(&WITH))]);
}

#[test]
fn a_picture_at_2bpp() {
    depth::<2>(walk::<2, 0>(&WITH), [(1, walk::<2, 1>(&WITH)), (3, walk::<2, 3>(&WITH)), (7, walk::<2, 7>(&WITH))]);
}

#[test]
fn at_2bpp_the_picture_is_drawn() {
    let (_, with) = walk::<2, 0>(&WITH);
    let (_, without) = walk::<2, 0>(&WITHOUT);
    assert!(with[0] != without[0]);
}

#[test]
fn the_picture_is_drawn() {
    let (_, with) = walk::<8, 240>(&WITH);
    let (_, without) = walk::<8, 240>(&WITHOUT);
    assert!(with[0] != without[0]);
}
