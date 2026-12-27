// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The requests of the demo menu with the feature clut-dma, for the RTL
//! testbench of clut-dma (tb/tb_clut_dma.v): the bytes of clut_dma against
//! those of the software engine (expand()). A bus whose start() copies the
//! bitmap and the map lent and the clut of each request, and keeps the bytes
//! of expand() for it. The demo menu, keys refresh, n, n, p, s, n, s, u, d,
//! status, dark, n, p, light, home, n, n, n, s: 240 x 240 in RGB444 with
//! bitmaps of 2 (ping-pong), 30, 1 and 7 tile rows, in RGB565 with 2 and
//! 30; 280 x 240 (35 tile columns: requests from a high nibble) in RGB444
//! with 2 and 30.
//!
//! At 4 and 8 bpp, for clut_dma's 4 and 8 bpp modes: the requests of
//! IndexRequest, the bytes of expand_index(), the same keys. 240 x 240 in
//! RGB444 with strips of 8 pixel rows (two, ping-pong) and of 16 (one), in
//! RGB565 with 8; 280 x 240 in RGB444 with 8. The format: FORMAT (1:0),
//! NO_MAP (3), the depth in 5:4 (1 2 bpp, 2 4 bpp, 3 8 bpp), as clut-dma's
//! testbench; the column tile_cols the width in tiles, the stride
//! tile_cols x BPP bytes (the whole width, the rows packed); the map not
//! used, its address 0.
//!
//! Per batch, a directory DIR/batchNN: mem.hex, a memory image of 64 KiB
//! (the cluts at multiples of 128 from 0, then per request a copy of the
//! bitmap and the map lent at its start); tests.txt, the requests in the
//! format of the testbench; expected.txt, the bytes of expand() in the
//! format of tb/ref.c. DIR/requests.txt names each request.
//!
//! cargo run -p minimal-ui-demo --features clut-dma --example rtl_requests -- DIR
//! then in each batch directory the testbench of clut-dma
//! (docs/measuring.md, clut_dma's RTL): out.txt the same as expected.txt.
//! The 4 and 8 bpp requests in batches of their own, DIR/bpp4/batchNN and
//! DIR/bpp8/batchNN, the 2 bpp ones in DIR/batchNN as before.

#![allow(dead_code)] // the demo has two user interfaces; the requests of one

mod fonts {
    include!("../tests/fonts/noto_sc_24.rs");
    include!("../tests/fonts/icons_24.rs");
}

use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::display::{IndexRequest, expand_index};
use minimal_ui::{Action, App, Bus, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, PixelFormat, Request, Rgb444, Rgb565, Ui, Width};
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
static WIDE: Screen = Screen { width_px: 280, ..Screen::MUI_2BPP };

struct Req {
    fmt: u32,
    what: String,
    bitmap: Vec<u8>,
    map: Vec<u8>,
    fb_off: usize,
    map_off: usize,
    nibble: u8,
    w: u16,
    h: u16,
    clut: Vec<u8>,
    soft: Vec<u8>,
    cols: usize,
}

struct Rec {
    tx: Vec<u8>,
    cols: usize,
    sent: Vec<u8>,
    lent: ((*const u8, usize), (*const u8, usize)),
    fmt: u32,
    what: Rc<RefCell<String>>,
    reqs: Rc<RefCell<Vec<Req>>>,
}

impl Bus for Rec {
    type Error = core::convert::Infallible;
    fn command(&mut self, _cmd: u8, _args: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn buffer(&mut self) -> &mut [u8] {
        &mut self.tx
    }
    fn send(&mut self, n: usize) -> Result<(), Self::Error> {
        self.sent.extend_from_slice(&self.tx[..n]);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn start<F: PixelFormat>(&mut self, r: &Request) -> Result<(), Self::Error> {
        let ((bp, bl), (mp, ml)) = self.lent;
        // SAFETY: the memory lent, alive, read as the engine reads it
        let (bitmap, map) = unsafe { (std::slice::from_raw_parts(bp, bl).to_vec(), std::slice::from_raw_parts(mp, ml).to_vec()) };
        let clut: Vec<u8> = r.clut.iter().flatten().flat_map(|c| c.to_le_bytes()).collect();
        self.sent.clear();
        minimal_ui::expand::<Self, F>(self, r)?;
        self.reqs.borrow_mut().push(Req {
            fmt: self.fmt,
            what: self.what.borrow().clone(),
            bitmap,
            map,
            fb_off: r.bitmap.as_ptr() as usize - bp as usize,
            map_off: r.map.as_ptr() as usize - mp as usize,
            nibble: r.nibble,
            w: r.width,
            h: r.height,
            clut,
            soft: std::mem::take(&mut self.sent),
            cols: self.cols,
        });
        Ok(())
    }
    fn start_index<F: PixelFormat, const BPP: u32>(&mut self, r: &IndexRequest<BPP>) -> Result<(), Self::Error> {
        // the strip's rows, read as the engine reads them
        let bitmap = r.bitmap[..r.stride as usize * r.height as usize].to_vec();
        let clut: Vec<u8> = r.clut.iter().flat_map(|c| c.to_le_bytes()).collect();
        self.sent.clear();
        expand_index::<Self, F, BPP>(self, r)?;
        self.reqs.borrow_mut().push(Req {
            fmt: self.fmt,
            what: self.what.borrow().clone(),
            bitmap,
            map: Vec::new(),
            fb_off: 0,
            map_off: 0,
            nibble: 0,
            w: r.width,
            h: r.height,
            clut,
            soft: std::mem::take(&mut self.sent),
            cols: self.cols,
        });
        Ok(())
    }
}

/// The demo's keys
const EVENTS: [Event; 19] = {
    use Event::*;
    [Refresh, Next, Next, Prev, Select, Next, Select, Up, Down, Status, Dark, Next, Prev, Light, Home, Next, Next, Next, Select]
};

fn run<F: PixelFormat + Default>(s: &'static Screen, fmt: u32, buf_rows: u16, reqs: &Rc<RefCell<Vec<Req>>>) {
    let mut bitmap = vec![0u8; buffer_len(s.width_px, buf_rows)];
    let mut map = vec![0u8; map_len(s.width_px, buf_rows)];
    let what = Rc::new(RefCell::new(String::new()));
    let bus = Rec {
        tx: vec![0; tx_len::<F>(s.width_px)],
        cols: s.tile_cols() as usize,
        sent: Vec::new(),
        lent: ((bitmap.as_ptr(), bitmap.len()), (map.as_ptr(), map.len())),
        fmt,
        what: what.clone(),
        reqs: reqs.clone(),
    };
    let display = Display::new(bus, Panel::P240X280, F::default());
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(s, display, mem, &UI_EN);
    for (n, ev) in EVENTS.into_iter().enumerate() {
        if let Event::Status = ev {
            state.status = [1, 2, 0, 1, 1];
        }
        *what.borrow_mut() = format!("{} wide, fmt {fmt:#x} bitmap", s.width_px) + &format!(" {buf_rows} tile rows, update {n} {ev:?}");
        menu.update(ev, &mut state).unwrap();
    }
}

/// The demo at BPP, W pixels wide, in strips of H pixel rows; two strips
/// (ping-pong) or one.
fn run_index<F: PixelFormat + Default, const BPP: u32, const W: usize, const H: usize>(s: &'static Screen, fmt: u32, strips: usize, reqs: &Rc<RefCell<Vec<Req>>>) {
    let what = Rc::new(RefCell::new(String::new()));
    let bus = Rec {
        tx: vec![0; tx_len::<F>(s.width_px)],
        cols: s.tile_cols() as usize,
        sent: Vec::new(),
        lent: ((core::ptr::null(), 0), (core::ptr::null(), 0)),
        fmt,
        what: what.clone(),
        reqs: reqs.clone(),
    };
    let display = Display::new(bus, Panel::P240X280, F::default());
    let mut bitmap = vec![0u8; strips * Menu::<Demo, Rec, F, BPP, W, H>::STRIP];
    let mem = Memory { bitmap: &mut bitmap, map: &mut [] };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM };
    let mut menu: Menu<'_, _, _, _, BPP, W, H> = Menu::new(s, display, mem, &UI_EN);
    for (n, ev) in EVENTS.into_iter().enumerate() {
        if let Event::Status = ev {
            state.status = [1, 2, 0, 1, 1];
        }
        *what.borrow_mut() = format!("{W} wide, fmt {fmt:#x}, {strips} strips of {H} rows, update {n} {ev:?}");
        menu.update(ev, &mut state).unwrap();
    }
}

/// The requests at one depth: 240 wide in RGB444, strips of 8 (two) and
/// 16 (one); in RGB565, 8; 280 wide in RGB444, 8. FORMAT 1 RGB444, 0 RGB565.
fn runs_index<const BPP: u32>(fmt: u32, reqs: &Rc<RefCell<Vec<Req>>>) {
    run_index::<Rgb444, BPP, 240, 8>(&SCREEN, fmt | 1, 2, reqs);
    run_index::<Rgb444, BPP, 240, 16>(&SCREEN, fmt | 1, 1, reqs);
    run_index::<Rgb565, BPP, 240, 8>(&SCREEN, fmt, 2, reqs);
    run_index::<Rgb444, BPP, 280, 8>(&WIDE, fmt | 1, 2, reqs);
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: rtl_requests DIR"));
    let reqs = Rc::new(RefCell::new(Vec::new()));
    for rows in [2, 30, 1, 7] {
        run::<Rgb444>(&SCREEN, 0x11, rows, &reqs);
    }
    for rows in [2, 30] {
        run::<Rgb565>(&SCREEN, 0x10, rows, &reqs);
    }
    for rows in [2, 30] {
        run::<Rgb444>(&WIDE, 0x11, rows, &reqs);
    }
    write(&dir, &reqs.take());
    // NO_MAP 0x08, the depth in 5:4: 4 bpp 0x20, 8 bpp 0x30, as clut-dma's testbench
    for (bpp, name) in [(4, "bpp4"), (8, "bpp8")] {
        let reqs = Rc::new(RefCell::new(Vec::new()));
        if bpp == 4 {
            runs_index::<4>(0x28, &reqs);
        } else {
            runs_index::<8>(0x38, &reqs);
        }
        write(&dir.join(name), &reqs.take());
    }
}

/// The requests in batches of one memory image of 64 KiB: the cluts from 0,
/// then per request a copy of the bitmap and the map lent at its start.
fn write(dir: &std::path::Path, reqs: &[Req]) {
    let mut batch = 0;
    let mut i = 0;
    let mut log = String::new();
    while i < reqs.len() {
        let mut mem = vec![0u8; 0x10000];
        let mut cluts: Vec<Vec<u8>> = Vec::new();
        let mut at = 0x400;
        let (mut tests, mut expected) = (String::new(), String::new());
        let mut t = 0;
        while i < reqs.len() {
            let r = &reqs[i];
            let need = (r.bitmap.len() + 3) / 4 * 4 + r.map.len() + 4;
            if at + need > mem.len() {
                break;
            }
            let c = match cluts.iter().position(|c| *c == r.clut) {
                Some(c) => c,
                None => {
                    cluts.push(r.clut.clone());
                    cluts.len() - 1
                }
            };
            assert!(c < 8 && r.clut.len() <= 128);
            mem[c * 128..c * 128 + r.clut.len()].copy_from_slice(&r.clut);
            let fb = at;
            mem[fb..fb + r.bitmap.len()].copy_from_slice(&r.bitmap);
            let mp = fb + (r.bitmap.len() + 3) / 4 * 4;
            mem[mp..mp + r.map.len()].copy_from_slice(&r.map);
            at = (mp + r.map.len() + 3) / 4 * 4;
            let cols = r.cols;
            let map_at = if r.map.is_empty() { 0 } else { mp + r.map_off };
            writeln!(tests, "{:x} {:x} {:x} {:x} {:x} {:x} {:x} {:x}", r.fmt, cols, r.nibble, r.w, r.h, fb + r.fb_off, map_at, c * 128).unwrap();
            writeln!(expected, "# {} {} {} {} {} {}", t, r.fmt, cols, r.nibble, r.w, r.h).unwrap();
            for b in &r.soft {
                writeln!(expected, "{b:02x}").unwrap();
            }
            writeln!(log, "batch {batch} test {t}: {}, fb +{} map +{} nibble {} {}x{}", r.what, r.fb_off, r.map_off, r.nibble, r.w, r.h).unwrap();
            t += 1;
            i += 1;
        }
        let d = dir.join(format!("batch{batch:02}"));
        std::fs::create_dir_all(&d).unwrap();
        let mut hex = String::new();
        for w in mem.chunks(4) {
            writeln!(hex, "{:02x}{:02x}{:02x}{:02x}", w[3], w[2], w[1], w[0]).unwrap();
        }
        std::fs::write(d.join("mem.hex"), hex).unwrap();
        std::fs::write(d.join("tests.txt"), tests).unwrap();
        std::fs::write(d.join("expected.txt"), expected).unwrap();
        batch += 1;
    }
    std::fs::write(dir.join("requests.txt"), log).unwrap();
    println!("{}: {} requests in {} batches", dir.display(), reqs.len(), batch);
}
