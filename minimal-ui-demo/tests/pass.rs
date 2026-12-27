// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The feature clut-dma: the requests the display layer hands to the
//! engine (Bus::start()), against the rules of clut_dma and of the hand-off.
//! The demo menu with bitmaps of one, two, seven and all 30 tile rows: a
//! whole screen, focus moves, a form entered, the status row, the dark and
//! the light theme. The bus of the test plays an engine that reads its
//! request until flush(): it keeps a copy of the request's bitmap and of
//! the nibbles of its map, and compares them with the memory at flush().
//!
//! - the half in flight untouched: the bitmap and the map nibbles of a
//!   request the same at its flush as at its start; no command while a
//!   request is in flight;
//! - the requests: one after the other over the tile rows sent, as many
//!   as the memory lent gives (ping-pong one a tile row, the whole screen
//!   one), each from its tile row of the bitmap, the map from the byte and
//!   the nibble of its first tile, the clut of the theme, aligned to 128;
//! - ping-pong: the next half drawn while the request before is in flight
//!   (the memory the same from a flush to the next start, and changed
//!   between a start and its flush);
//! - the screens the same as with a bitmap of one tile row; also on a
//!   screen of 280 x 240, 35 tile columns, where the requests of half 1
//!   begin on a high nibble.
//!
//! cargo test -p minimal-ui-demo --features clut-dma

#![cfg(feature = "clut-dma")]

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_24.rs");
}

/// the default theme, its cluts by the trait Theme
type D = minimal_ui::DefaultTheme;
use minimal_ui::display::{ST7789, ST7789_ADAFRUIT};
use minimal_ui::screen::{buffer_len, get_nibble, map_len, tx_len, Screen};
use minimal_ui::sim::{model, Dc, NoDelay, Spi};
use minimal_ui::{
    Action, App, Bus, Clut, Display, Edit, Event, Font, Form, Item, Memory, Menu, Orientation, Panel, PixelFormat, Request, Rgb444, SpiBus, Theme, Ui, Width,
};
use std::cell::RefCell;
use std::rc::Rc;

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));
/// the panel of 240 x 280 turned by 90 degrees: 35 tile columns
static WIDE: Screen = Screen { width_px: 280, ..Screen::MUI_2BPP };
const WIDE_PANEL: Panel = Panel::new(&ST7789, 240, 280, 0, 20, Orientation::Rot90);

/// What the test saw of a request.
#[derive(Debug, Clone)]
struct Seen {
    /// the tile row of the screen, from the window
    tile_row: u16,
    tile_rows: u16,
    /// the bitmap from the start of the bitmap lent; the map from the
    /// start of the map lent, the nibble
    offset: usize,
    map_offset: usize,
    nibble: u8,
    stride: u16,
    width: u16,
    clut: *const Clut,
    /// ping-pong: the memory lent the same from the flush before to this
    /// start, and changed from this start to its flush
    still: bool,
    drawn: bool,
}

/// A request in flight: what the engine reads.
struct Flight {
    bitmap: Vec<u8>,
    nibbles: Vec<u8>,
    lent: Vec<u8>,
    r: (*const u8, usize, *const u8, usize, u8, usize, usize, usize),
}

/// The lent bitmap and map, read as the engine reads them: from outside
/// the borrow of the menu, by their addresses.
#[derive(Clone, Copy)]
struct Lent {
    bitmap: (*const u8, usize),
    map: (*const u8, usize),
}

impl Lent {
    fn bytes(&self) -> Vec<u8> {
        // SAFETY: the memory lent outlives the menu, and is read while the
        // menu calls the bus, as a DMA engine reads it
        unsafe {
            let mut v = core::slice::from_raw_parts(self.bitmap.0, self.bitmap.1).to_vec();
            v.extend_from_slice(core::slice::from_raw_parts(self.map.0, self.map.1));
            v
        }
    }
}

/// The bitmap rows and the map nibbles a request reads.
fn read(r: (*const u8, usize, *const u8, usize, u8, usize, usize, usize)) -> (Vec<u8>, Vec<u8>) {
    let (bp, bl, mp, ml, nibble, stride, width, height) = r;
    // SAFETY: as Lent::bytes(): the slices of the request, alive in the
    // memory lent
    let (bitmap, map) = unsafe { (core::slice::from_raw_parts(bp, bl), core::slice::from_raw_parts(mp, ml)) };
    let mut b = Vec::new();
    for y in 0..height {
        b.extend_from_slice(&bitmap[y * stride..y * stride + width / 4]);
    }
    let mut n = Vec::new();
    for t in 0..height / 8 {
        for c in 0..width / 8 {
            n.push(get_nibble(map, nibble as usize + t * stride / 2 + c));
        }
    }
    (b, n)
}

/// The bus of the test: the software bus of the crate, an engine that
/// reads its request until flush().
struct Rec<'a> {
    inner: SpiBus<'a, Spi, Dc>,
    lent: Lent,
    /// the rows of the last RASET, of the screen
    window: (u16, u16),
    y_offset: u16,
    flight: Option<Flight>,
    at_flush: Option<Vec<u8>>,
    seen: Rc<RefCell<Vec<Seen>>>,
}

impl Bus for Rec<'_> {
    type Error = <SpiBus<'static, Spi, Dc> as Bus>::Error;
    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), Self::Error> {
        assert!(self.flight.is_none(), "a command while a request is in flight");
        if cmd == 0x2B {
            let y = |i: usize| (args[i] as u16) << 8 | args[i + 1] as u16;
            self.window = (y(0) - self.y_offset, y(2) - self.y_offset);
        }
        self.inner.command(cmd, args)
    }
    fn buffer(&mut self) -> &mut [u8] {
        self.inner.buffer()
    }
    fn send(&mut self, n: usize) -> Result<(), Self::Error> {
        self.inner.send(n)
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        if let Some(f) = self.flight.take() {
            let (b, n) = read(f.r);
            assert!(b == f.bitmap, "the bitmap of a request written while in flight");
            assert!(n == f.nibbles, "the map of a request written while in flight");
            let now = self.lent.bytes();
            self.seen.borrow_mut().last_mut().unwrap().drawn = now != f.lent;
            self.at_flush = Some(now);
        }
        self.inner.flush()
    }
    fn start<F: PixelFormat>(&mut self, r: &Request) -> Result<(), Self::Error> {
        assert!(self.flight.is_none(), "a start while a request is in flight");
        let (y0, y1) = self.window;
        assert_eq!(y1 + 1 - y0, r.height, "the window and the request");
        let lent = self.lent.bytes();
        let still = self.at_flush.take().is_some_and(|b| b == lent);
        self.seen.borrow_mut().push(Seen {
            tile_row: y0 / 8,
            tile_rows: r.height / 8,
            offset: r.bitmap.as_ptr() as usize - self.lent.bitmap.0 as usize,
            map_offset: r.map.as_ptr() as usize - self.lent.map.0 as usize,
            nibble: r.nibble,
            stride: r.stride,
            width: r.width,
            clut: r.clut,
            still,
            drawn: false,
        });
        let f = (r.bitmap.as_ptr(), r.bitmap.len(), r.map.as_ptr(), r.map.len(), r.nibble, r.stride as usize, r.width as usize, r.height as usize);
        let (bitmap, nibbles) = read(f);
        self.flight = Some(Flight { bitmap, nibbles, lent, r: f });
        minimal_ui::expand::<Self, F>(self, r)
    }
}

#[test]
fn requests_one_tile_row() {
    run(&SCREEN, Panel::P240X280, 1);
}

#[test]
fn requests_seven_tile_rows() {
    run(&SCREEN, Panel::P240X280, 7);
}

#[test]
fn requests_whole_screen() {
    assert!(run(&SCREEN, Panel::P240X280, SCREEN.tile_rows()) == run(&SCREEN, Panel::P240X280, 1), "the whole screen: the screens differ from one tile row");
}

/// Ping-pong: the screens the same as with one tile row.
#[test]
fn ping_pong_two_tile_rows() {
    assert!(run(&SCREEN, Panel::P240X280, 2) == run(&SCREEN, Panel::P240X280, 1), "ping-pong: the screens differ from one tile row");
}

/// Ping-pong on 35 tile columns: the requests of half 1 from a high nibble.
#[test]
fn ping_pong_odd_tile_columns() {
    assert!(minimal_ui::check(&UI_EN, &WIDE));
    assert!(run(&WIDE, WIDE_PANEL, 2) == run(&WIDE, WIDE_PANEL, 1), "ping-pong, 35 tile columns: the screens differ from one tile row");
}

/// The cluts of the themes where the engine reads them: aligned to 128.
#[test]
fn cluts_aligned() {
    for c in [D::LIGHT_444, D::DARK_444, D::LIGHT_565, D::DARK_565] {
        assert_eq!(c as *const Clut as usize % 128, 0, "a clut not aligned to 128 bytes");
    }
    assert!(*D::LIGHT_444 == minimal_ui::default_theme::LIGHT_444 && *D::DARK_444 == minimal_ui::default_theme::DARK_444);
}

/// The demo with a bitmap of buf_rows tile rows: each update's requests
/// against the rules; the screen (the RAM of the model) after each update.
fn run(s: &'static Screen, panel: Panel, buf_rows: u16) -> Vec<Vec<u8>> {
    let stride = s.stride_bytes();
    let cols = s.tile_cols() as usize;
    let full = buf_rows >= s.tile_rows();
    let ping_pong = buf_rows == 2;

    let (m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(s.width_px)];
    let mut bitmap = vec![0u8; buffer_len(s.width_px, buf_rows)];
    let mut map = vec![0u8; map_len(s.width_px, buf_rows)];
    let seen = Rc::new(RefCell::new(Vec::new()));
    let lent = Lent { bitmap: (bitmap.as_ptr(), bitmap.len()), map: (map.as_ptr(), map.len()) };
    let bus = Rec { inner: SpiBus::new(spi, dc, &mut tx), lent, window: (0, 0), y_offset: 0, flight: None, at_flush: None, seen: seen.clone() };
    let mut display = Display::new(bus, panel, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    display.bus.y_offset = display.panel.y_offset;

    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(s, display, mem, &UI_EN);

    use Event::*;
    let events = [Refresh, Next, Next, Prev, Dark, Next, Select, Status, Light, Home, Next, Next, Next];
    let mut screens = Vec::new();
    let mut clut = D::LIGHT_444;
    for (n, ev) in events.into_iter().enumerate() {
        match ev {
            Dark => clut = D::DARK_444,
            Light => clut = D::LIGHT_444,
            Status => state.status = [1, 2, 0, 1, 1],
            _ => {}
        }
        menu.update(ev, &mut state).unwrap();
        assert!(menu.display().bus.flight.is_none(), "an update returned with a request in flight");
        let what = format!("{} wide, a bitmap of {buf_rows} tile rows, update {n} ({ev:?})", s.width_px);
        let seen = std::mem::take(&mut *seen.borrow_mut());
        assert!(!seen.is_empty(), "{what}: no request");

        // the requests one after the other, as many as the memory gives
        for w in seen.windows(2) {
            assert_eq!(w[1].tile_row, w[0].tile_row + w[0].tile_rows, "{what}: requests not one after the other");
        }
        let (lo, hi) = (seen[0].tile_row, seen.last().map(|l| l.tile_row + l.tile_rows - 1).unwrap());
        let span = hi + 1 - lo;
        let count = if full { 1 } else if ping_pong { span } else { span.div_ceil(buf_rows) };
        assert_eq!(seen.len(), count as usize, "{what}: requests");
        if matches!(ev, Refresh | Dark | Light) {
            assert_eq!((lo, hi), (0, s.tile_rows() - 1), "{what}: not the whole screen");
        }

        for (k, r) in seen.iter().enumerate() {
            assert!(r.tile_rows >= 1 && r.tile_rows <= buf_rows, "{what}: {} tile rows in a request", r.tile_rows);
            // the tile row of the bitmap where the request starts: with
            // ping-pong the halves in turn
            let in_buf = if full {
                r.tile_row as usize
            } else if ping_pong {
                assert_eq!(r.tile_rows, 1, "{what}: ping-pong, a request of more than one tile row");
                k % 2
            } else {
                0
            };
            let first_tile = in_buf * cols;
            assert_eq!(r.offset, in_buf * 8 * stride, "{what}: FB_START");
            assert_eq!((r.map_offset, r.nibble), (first_tile / 2, (first_tile & 1) as u8), "{what}: MAP_START, MAP_NIBBLE");
            assert_eq!((r.stride as usize, r.width), (stride, s.width_px), "{what}: LINE_STRIDE, W");
            assert!(r.clut == clut as *const Clut, "{what}: the clut");
            if ping_pong && k > 0 {
                assert!(r.still, "{what}: request {k}: the memory written between the flush before and the start");
            }
        }
        if ping_pong && span > 2 {
            assert!(seen.iter().any(|r| r.drawn), "{what}: no half drawn while a request was in flight");
        }
        if s.width_px == 280 && ping_pong && span > 1 {
            assert!(seen.iter().any(|r| r.nibble == 1), "{what}: no request from a high nibble");
        }
        screens.push(m.borrow().screen(0, 0, 240, 320));
    }
    screens
}
