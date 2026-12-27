// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The inks of a theme (theme/oscilloscope.toml: trace, marker) in a
//! picture: six bands, each ink full, 2/3 and 1/3 (ink::<D>()). At 8 bpp
//! the theme's colours, at 4 bpp the text and the focus ink. The frames,
//! light and dark, against ref/inks8.txt and ref/inks4.txt, written as PNM
//! to target/inks8/ and target/inks4/ to look at, MINIMAL_UI_BLESS=1 the
//! references anew; strips of 1, 5 and 16 rows the same screens as one
//! strip of the screen.

mod fonts {
    include!("../../../minimal-ui-demo/tests/fonts/noto_sc_24.rs");
    include!("../../../minimal-ui-demo/tests/fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{tx_len, Screen};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Frame, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width, ink};

/// the theme with the inks trace and marker
mod theme {
    include!("../theme/oscilloscope.rs");
}
use theme::inks;
use sha2::{Digest, Sha256};

static SCREEN: Screen = Screen::MUI_2BPP;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}
#[derive(Clone, Copy, PartialEq)]
enum Pic {
    Box,
}

struct S;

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
    type Theme = theme::Theme;
    const EDIT: Edit = Edit::Select;

    fn draw<const D: u32, const W: usize, const H: usize>(&mut self, _id: Pic, frame: &mut Frame<'_, D, W, H>) {
        let trace = const { ink::<D>(inks::TRACE) };
        let marker = const { ink::<D>(inks::MARKER) };
        // each ink at level 3, 2, 1: bands of 16 rows
        for (k, ink) in [trace, marker].iter().enumerate() {
            for l in 0..3 {
                let y0 = 64 + 48 * k as i32 + 16 * l;
                for y in y0..y0 + 16 {
                    frame.raise(y, 8, 151, 3 - l as u8, ink);
                }
            }
        }
    }
}

const PICTURE: Item<S> = Item::Picture { x: 8, y: 64, w: 144, h: 96, id: Pic::Box };
const ONE: Item<S> = Item::Button { x: 200, y: 112, text: "One", action: Action::Goto(Page::Main), width: Width::Min };

static UI: Ui<S> = Ui { forms: &[Form { id: Page::Main, items: &[PICTURE, ONE] }], font: Font(&fonts::NOTO_SC_24), icons: Font(&fonts::ICONS_20), status: &[], line_tile_rows: 4 };
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// the events after the start, each with the name of its frame
const EVENTS: [(Event, &str); 1] = [(Event::Dark, "dark: the dark theme")];

type Lines = (Vec<String>, Vec<Vec<u8>>);

/// The form at BPP bits a pixel, in strips of H pixel rows: the lines (the frame, the tile rows sent,
/// the hash of the screen, the name) and the screens.
fn walk<const BPP: u32, const H: usize>() -> Lines {
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    m.borrow_mut().take_rows();
    type M<'a, 'b, const BPP: u32, const H: usize> = Menu<'a, S, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 240, H>;
    let (mut bitmap, mut map) = (vec![0u8; M::<BPP, H>::STRIP], Vec::new());
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = S;
    let mut menu = M::<BPP, H>::new(&SCREEN, display, mem, &UI);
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

/// The inks at 8 or 4 bpp: strips of 1, 5 and 16 rows against one
/// strip of the whole screen; the frames against the reference, written
/// as PNM.
fn depth<const BPP: u32>(whole: Lines, strips: [(usize, Lines); 3]) {
    let root = env!("CARGO_MANIFEST_DIR");
    let (lines, screens) = whole;
    let dir = format!("{root}/target/inks{BPP}");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, screen) in screens.iter().enumerate() {
        std::fs::write(format!("{dir}/{n:02}.pnm"), minimal_ui::sim::pnm(screen, 240, 240)).unwrap();
    }
    for (h, (l, s)) in &strips {
        assert!(*l == lines, "{BPP} bpp, strips of {h} rows: the frames differ from one strip of the screen");
        assert!(*s == screens);
    }
    let refpath = format!("{root}/ref/inks{BPP}.txt");
    let text: String = lines.iter().map(|l| l.clone() + "\n").collect();
    if std::env::var("MINIMAL_UI_BLESS").is_ok() {
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).unwrap_or_else(|_| panic!("ref/inks{BPP}.txt: MINIMAL_UI_BLESS=1 makes it, after looking at target/inks{BPP}/"));
    assert!(want == text, "{BPP} bpp: the frames differ from ref/inks{BPP}.txt; the PNM in target/inks{BPP}/");
}

#[test]
fn the_inks_at_8bpp() {
    depth::<8>(walk::<8, 240>(), [(1, walk::<8, 1>()), (5, walk::<8, 5>()), (16, walk::<8, 16>())]);
}

#[test]
fn the_inks_at_4bpp() {
    depth::<4>(walk::<4, 240>(), [(1, walk::<4, 1>()), (5, walk::<4, 5>()), (16, walk::<4, 16>())]);
}
