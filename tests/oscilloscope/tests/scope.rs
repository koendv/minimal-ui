// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The oscilloscope example (scope.rs) on the model of the ST7789, the
//! 240 x 280 panel in landscape (280 x 240, turned by MV): stopped, V/div
//! to 5V, running a few frames, stopped again, dark; the picture sent by
//! the rows of the trace, the same screens as by its whole region. At 8, 4 and 2 bpp the frames against ref/scope8.txt,
//! ref/scope4.txt and ref/scope2.txt, written as PNM to target/scope8/,
//! scope4/ and scope2/ to look at, MINIMAL_UI_BLESS=1 the references anew;
//! strips of 1, 5 and 16 rows the same screens as one strip of the screen,
//! at 2 bpp passes of 1, 3 and 7 tile rows as a bitmap of the screen. Under MV the model
//! keeps the RAM in portrait: the screen read back transposed; the rows it
//! notes are the screen's columns, not kept.

mod fonts {
    include!("../../../minimal-ui-demo/tests/fonts/noto_sc_24.rs");
    include!("../../../minimal-ui-demo/tests/fonts/icons_20.rs");
}

use minimal_draw::line::Line;
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::sim::{NoDelay, model};
use minimal_ui::display::ST7789;
use minimal_ui::{App, Dirty, Display, Edit, Event, Field, Font, Form, Frame, Item, Memory, Menu, Orientation, Panel, Rgb444, Screen, SpiBus, Ui, ink};
use sha2::{Digest, Sha256};

include!("../scope.rs");

const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// A step of the session: an event, or a frame while running.
#[derive(Clone, Copy)]
enum Step {
    Ev(Event),
    Frame,
}

/// the session, each step with the name of its frame: the focus starts on
/// T/div
const STEPS: [(Step, &str); 10] = [
    (Step::Ev(Event::Next), "next: the focus to V/div"),
    (Step::Ev(Event::Up), "up: V/div 2V"),
    (Step::Ev(Event::Up), "up: V/div 5V"),
    (Step::Ev(Event::Next), "next: the focus to Run"),
    (Step::Ev(Event::Select), "select: running"),
    (Step::Frame, "a frame"),
    (Step::Frame, "a frame"),
    (Step::Frame, "a frame"),
    (Step::Ev(Event::Select), "select: stopped"),
    (Step::Ev(Event::Dark), "dark: the dark theme"),
];

type Lines = (Vec<String>, Vec<Vec<u8>>);

/// the panel: 240 x 280 at row 20 of the RAM, in landscape
const PANEL: Panel = Panel::new(&ST7789, 240, 280, 0, 20, Orientation::Rot90);

/// The screen, 280 x 240, from the RAM in portrait (MV: a column of the
/// screen a row of the RAM, from row 20): transposed, packed as
/// Model::screen() packs, two pixels in three bytes.
fn landscape(m: &minimal_ui::sim::Model) -> Vec<u8> {
    let p = m.pixels(0, 20, 240, 280);
    let mut out = Vec::with_capacity(280 * 240 * 3 / 2);
    for y in 0..240 {
        for x in (0..280).step_by(2) {
            let (c0, c1) = (p[x * 240 + y], p[(x + 1) * 240 + y]);
            out.push((c0 >> 4) as u8);
            out.push(((c0 & 0x0F) << 4 | c1 >> 8) as u8);
            out.push(c1 as u8);
        }
    }
    out
}

/// The session at BPP bits a pixel, in strips of H pixel rows (2 bpp: a
/// bitmap of H tile rows and its tile map), the picture sent by the rows
/// of the trace, or with whole by its whole region: the lines (the frame,
/// the hash of the screen, the name) and the screens.
fn walk<const BPP: u32, const H: usize>(whole: bool) -> Lines {
    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), PANEL, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    type M<'a, 'b, const BPP: u32, const H: usize> = Menu<'a, Scope, SpiBus<'b, minimal_ui::sim::Spi, minimal_ui::sim::Dc>, Rgb444, BPP, 280, H>;
    let (mut bitmap, mut map) = if BPP == 2 {
        (vec![0u8; buffer_len(280, H as u16)], vec![0u8; map_len(280, H as u16)])
    } else {
        (vec![0u8; M::<BPP, H>::STRIP], Vec::new())
    };
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Scope::new();
    state.fps = 25;
    let mut menu = M::<BPP, H>::new(&SCREEN, display, mem, &UI);
    let (mut lines, mut screens) = (Vec::new(), Vec::new());
    let mut frame = |n: usize, name: &str| {
        let screen = landscape(&m.borrow());
        let hash: String = Sha256::digest(&screen).iter().map(|b| format!("{b:02x}")).collect();
        lines.push(format!("{n} {hash} {name}"));
        screens.push(screen);
    };
    menu.update(Event::Refresh, &mut state).unwrap();
    frame(0, "start: stopped");
    for (i, (step, name)) in STEPS.into_iter().enumerate() {
        match step {
            Step::Ev(e) => {
                menu.update(e, &mut state).unwrap();
            }
            Step::Frame => {
                state.stale |= state.frame();
            }
        }
        // the main loop: the picture sent again after a change
        if state.stale {
            state.stale = false;
            let (lo, hi) = state.rows();
            let (lo, hi) = if whole { (0, GRAPH_H as u16 - 1) } else { (lo, hi) };
            menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
            menu.send(&mut state).unwrap();
        }
        frame(i + 1, name);
    }
    (lines, screens)
}

/// The session at 8, 4 or 2 bpp: strips of 1, 5 and 16 rows (2 bpp:
/// passes of 1, 3 and 7 tile rows) against one strip of the whole screen
/// (2 bpp: a bitmap of its 30 tile rows); the frames against the
/// reference, written as PNM.
fn depth<const BPP: u32>() {
    let root = env!("CARGO_MANIFEST_DIR");
    let (lines, screens) = if BPP == 2 { walk::<BPP, 30>(false) } else { walk::<BPP, 240>(false) };
    let dir = format!("{root}/target/scope{BPP}");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, screen) in screens.iter().enumerate() {
        std::fs::write(format!("{dir}/{n:02}.pnm"), minimal_ui::sim::pnm(screen, 280, 240)).unwrap();
    }
    let parts = if BPP == 2 {
        [(1, walk::<BPP, 1>(false)), (3, walk::<BPP, 3>(false)), (7, walk::<BPP, 7>(false))]
    } else {
        [(1, walk::<BPP, 1>(false)), (5, walk::<BPP, 5>(false)), (16, walk::<BPP, 16>(false))]
    };
    for (h, (l, s)) in parts {
        assert!(l == lines, "{BPP} bpp, strips of {h}: the frames differ from one strip of the screen");
        assert!(s == screens);
    }
    let refpath = format!("{root}/ref/scope{BPP}.txt");
    let text: String = lines.iter().map(|l| l.clone() + "\n").collect();
    if std::env::var("MINIMAL_UI_BLESS").is_ok() {
        std::fs::write(&refpath, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&refpath).unwrap_or_else(|_| panic!("ref/scope{BPP}.txt: MINIMAL_UI_BLESS=1 makes it, after looking at target/scope{BPP}/"));
    assert!(want == text, "{BPP} bpp: the frames differ from ref/scope{BPP}.txt; the PNM in target/scope{BPP}/");
}

#[test]
fn the_oscilloscope_at_8bpp() {
    depth::<8>();
}

#[test]
fn the_oscilloscope_at_4bpp() {
    depth::<4>();
}

#[test]
fn the_oscilloscope_at_2bpp() {
    depth::<2>();
}

/// The picture sent by the rows of the trace alone: the same screens as
/// by its whole region, at 8, 4 and 2 bpp.
#[test]
fn the_rows_of_the_trace_as_the_whole_region() {
    assert!(walk::<8, 16>(false).1 == walk::<8, 16>(true).1, "8 bpp");
    assert!(walk::<4, 16>(false).1 == walk::<4, 16>(true).1, "4 bpp");
    assert!(walk::<2, 3>(false).1 == walk::<2, 3>(true).1, "2 bpp");
}

/// The rows of the trace by V/div, at the start: 1V 165 of the 240, 2V 87,
/// 5V 39.
#[test]
fn the_rows_of_the_trace_by_v_div() {
    let mut s = Scope::new();
    let mut spans = [0u16; 3];
    for (v, span) in spans.iter_mut().enumerate() {
        s.vdiv = v as u8;
        s.samples();
        s.rows();
        // the second time the new trace's rows alone
        let (lo, hi) = s.rows();
        *span = hi - lo + 1;
    }
    assert_eq!(spans, [165, 87, 39]);
}

/// The fps shown: the first count as it is; a wobble of a frame or two
/// not shown; after a change of the menu the new rate at once; a slow
/// drift followed, a fps or more at a time, until steady.
#[test]
fn the_fps_shown() {
    let mut s = Scope::new();
    assert!(s.measured(90, 1_000_000));
    assert_eq!(s.fps, 90);
    for f in [91, 88, 90, 91, 89, 88, 91] {
        assert!(!s.measured(f, 1_000_000), "{f}: shown");
    }
    assert_eq!(s.fps, 90);
    // a change of the menu: the next count itself
    s.fresh = true;
    assert!(s.measured(30, 1_000_000));
    assert_eq!(s.fps, 30);
    // a count over more than a second
    assert!(!s.measured(31, 1_020_000));
    // a drift, from 30 to 40: followed, then steady
    let mut sent = 0;
    for _ in 0..12 {
        if s.measured(40, 1_000_000) {
            sent += 1;
        }
    }
    assert!((39..=40).contains(&s.fps) && sent >= 2, "{} {sent}", s.fps);
    assert!(!s.measured(40, 1_000_000));
}
