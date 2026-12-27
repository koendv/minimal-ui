// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on the Tang Nano 20K builds of clut-dma, with the WeAct
//! ST7789 240x280 of their demos, a screen of 240x240 on it: the demo menu
//! of mui_2bpp, the forms of minimal-ui-demo/demo/forms.rs, as on the PC,
//! RGB444. The colours expanded by clut_dma, the feature clut-dma, the
//! default; or with --no-default-features by the CPU and written to the SPI
//! (bus.rs).
//!
//! The memory: the bitmap and the tile map of the whole screen (feature
//! full), or of two tile rows (with clut-dma two halves in ping-pong); in
//! the memory clut_dma reads (.fbmem), the cluts too (.clut), in software
//! as with clut_dma. With the feature bpp4 or bpp8 the menu at 4 or 8 bits
//! a pixel: strips of STRIP pixel rows (in the environment at build time,
//! default 8), in .fbmem, word aligned, no tile map; with clut-dma two in
//! ping-pong, clut_dma at DEPTH 2 or 3, in software one.
//!
//! One translation a build: English, or with the feature zh Chinese (the
//! font of that translation alone); the option Language switches nothing.
//!
//! The console: 115200 baud on the board's USB serial (/dev/ttyUSB1). A
//! character a key, not echoed: n p s u d h r next, prev, select, up,
//! down, home, refresh; 1, 2 the status changes of the demo; t the theme,
//! dark and light in turn; v the screen as braille (feature view), i as a
//! PNM picture (feature image); other characters ignored. After each key
//! "done N K: US us"; with the feature clut-dma the requests to clut_dma
//! before it, with the feature bench the stack's high-water mark.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces, one of them built, and more texts than the board shows

#[cfg(target_arch = "arm")]
#[path = "m1.rs"]
mod hw;
#[cfg(target_arch = "riscv32")]
#[path = "rv.rs"]
mod hw;
mod bus;
#[macro_use]
mod say;

use panic_halt as _;

/// the fonts of the forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    pub use ICON_FONT as ICONS_24;
}

use bus::FpgaBus;
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, Ui, Width};

include!("../../../minimal-ui-demo/demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
/// the user interface of this build
#[cfg(not(feature = "zh"))]
const UI: &Ui<Demo> = &UI_EN;
#[cfg(feature = "zh")]
const UI: &Ui<Demo> = &UI_ZH;
const _: () = assert!(minimal_ui::check(UI, &SCREEN));

/// a decimal number, at build time
const fn parse(s: &str) -> usize {
    let b = s.as_bytes();
    assert!(!b.is_empty(), "STRIP: a decimal number");
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        assert!(b[i].is_ascii_digit(), "STRIP: a decimal number");
        n = n * 10 + (b[i] - b'0') as usize;
        i += 1;
    }
    n
}

/// the depth: 8 or 4 bpp with the feature bpp8 or bpp4, else 2
const BPP: u32 = if cfg!(feature = "bpp8") {
    8
} else if cfg!(feature = "bpp4") {
    4
} else {
    2
};

/// the strip at 4 and 8 bpp: STRIP pixel rows in the environment at build
/// time, default 8
const STRIP: usize = match option_env!("STRIP") {
    Some(v) => parse(v),
    None => 8,
};

#[cfg(all(feature = "full", any(feature = "bpp4", feature = "bpp8")))]
compile_error!("full: at 2 bpp only; at 4 and 8 bpp a strip of STRIP pixel rows");

/// the menu of the board, at its depth
type BoardMenu<'a> = Menu<'a, Demo, FpgaBus, Rgb444, BPP, 240, STRIP>;

/// who expands the colours
const ENGINE: &str = if cfg!(feature = "clut-dma") { "clut_dma" } else { "software" };

/// The requests to clut_dma since the last call; 0 in software.
fn requests(menu: &mut BoardMenu<'static>) -> u32 {
    #[cfg(feature = "clut-dma")]
    return core::mem::take(&mut menu.display().bus.requests);
    #[cfg(not(feature = "clut-dma"))]
    {
        let _ = menu;
        0
    }
}

/// the tile rows of the bitmap: the whole screen, or two
const ROWS: u16 = if cfg!(feature = "full") { 30 } else { 2 };

/// the strips at 4 and 8 bpp: two in ping-pong with clut-dma, else one
const STRIPS: usize = if cfg!(feature = "clut-dma") { 2 } else { 1 };
/// the bitmap: at 2 bpp ROWS tile rows, at 4 and 8 bpp STRIPS strips
const BITMAP_LEN: usize = if BPP == 2 { buffer_len(240, ROWS) } else { 240 * BPP as usize / 8 * STRIP * STRIPS };
/// the tile map, at 2 bpp only
const MAP_LEN: usize = if BPP == 2 { map_len(240, ROWS) } else { 0 };

/// Word aligned: clut_dma reads FB_START on a whole word at 4 and 8 bpp.
#[repr(C, align(4))]
struct Aligned<const N: usize>([u8; N]);

#[unsafe(link_section = ".fbmem")]
static mut BITMAP: Aligned<BITMAP_LEN> = Aligned([0; BITMAP_LEN]);
#[unsafe(link_section = ".fbmem")]
static mut MAP: [u8; MAP_LEN] = [0; MAP_LEN];
/// a pixel row
static mut TX: [u8; tx_len::<Rgb444>(240)] = [0; tx_len::<Rgb444>(240)];

struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &b in s.as_bytes() {
            if b == b'\n' {
                hw::uart_write(b'\r');
            }
            hw::uart_write(b);
        }
        Ok(())
    }
}

/// microseconds since t, a count of cycles
fn us_since(t: u32) -> u32 {
    hw::cycles().wrapping_sub(t) / (hw::HZ / 1_000_000)
}

struct Delay;

/// In whole microseconds, 32 bits: the longest delay_ns, 4.29 s, is 2.3e8
/// cycles at 54 MHz.
impl embedded_hal::delay::DelayNs for Delay {
    fn delay_ns(&mut self, ns: u32) {
        let t = hw::cycles();
        let n = ns.div_ceil(1000) * (hw::HZ / 1_000_000);
        while hw::cycles().wrapping_sub(t) < n {}
    }
}

/// The stack painted, from the end of the static RAM to below the stack in
/// use: for its high-water mark (feature bench).
fn paint_stack() {
    let sp = hw::sp() - 64;
    let mut p = hw::ram_free();
    while p < sp {
        unsafe { core::ptr::write_volatile(p as *mut u32, 0xAAAA_AAAA) };
        p += 4;
    }
}

/// The most stack used since the painting, in bytes.
fn stack_used() -> usize {
    let top = hw::stack_top();
    let mut p = hw::ram_free();
    while p < top && unsafe { core::ptr::read_volatile(p as *const u32) } == 0xAAAA_AAAA {
        p += 4;
    }
    top - p
}

/// The stack pointer before the menu's first update: the calls of the main
/// loop go below it, the menu's the deepest (feature bench).
static MENU_BASE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// The most stack used below MENU_BASE: what the menu needs of the stack.
fn menu_stack_used() -> usize {
    stack_used().saturating_sub(hw::stack_top() - MENU_BASE.load(core::sync::atomic::Ordering::Relaxed))
}

fn done(n: u32, name: &str, us: u32, _requests: u32) {
    #[cfg(feature = "clut-dma")]
    say!("requests: ", _requests, "\n");
    if cfg!(feature = "bench") {
        say!("stack used: ", stack_used(), " bytes\nmenu stack: ", menu_stack_used(), " bytes\n");
    }
    say!("done ", n, " ", name, ": ", us, " us\n");
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    if cfg!(feature = "bench") {
        paint_stack();
    }
    hw::uart_init();
    hw::timer_init();
    let (bitmap, map, tx) = unsafe { (&mut (*(&raw mut BITMAP)).0, &mut *(&raw mut MAP), &mut *(&raw mut TX)) };
    let vram = bitmap.len() + map.len() + tx.len();
    say!("\nminimal-ui: Tang Nano 20K, ", hw::NAME, ", ", ENGINE, "; bitmap ", bitmap.len(), " + tile map ", map.len(), " + transmit row ", tx.len(), " = ", vram, " bytes\n");
    if BPP != 2 {
        say!("minimal-ui: ", BPP, " bpp, strips of ", STRIP, " pixel rows\n");
    }

    let mut d = Delay;
    bus::lcd_reset(&mut d);
    let mut display = Display::new(FpgaBus::new(tx), Panel::P240X280_FLIP, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut d).unwrap();
    display.clear().unwrap();
    display.on(&mut d).unwrap();
    let mem = Memory { bitmap, map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: vram as u32 };
    let mut menu: BoardMenu<'_> = Menu::new(&SCREEN, display, mem, UI);
    if cfg!(feature = "bench") {
        MENU_BASE.store(hw::sp(), core::sync::atomic::Ordering::Relaxed);
        say!("menu: Menu ", core::mem::size_of_val(&menu), " bytes\n");
    }
    let mut n = 0u32;
    let mut dark = false;
    let t0 = hw::cycles();
    menu.update(Event::Refresh, &mut state).unwrap();
    let us = us_since(t0);
    done(n, "start", us, requests(&mut menu));

    loop {
        let Some(c) = hw::uart_read() else { continue };
        let t0 = hw::cycles();
        let ev = match c {
            b'n' => Some(Event::Next),
            b'p' => Some(Event::Prev),
            b's' => Some(Event::Select),
            b'u' => Some(Event::Up),
            b'd' => Some(Event::Down),
            b'h' => Some(Event::Home),
            b'r' => Some(Event::Refresh),
            b'1' | b'2' => {
                state.status = if c == b'1' { [1, 2, 0, 1, 1] } else { [8, 2, 0, 1, 0] };
                Some(Event::Status)
            }
            b't' => {
                dark = !dark;
                Some(if dark { Event::Dark } else { Event::Light })
            }
            #[cfg(feature = "view")]
            b'v' => {
                menu.print(minimal_ui::Print::Braille, &mut state, &mut Console).unwrap();
                None
            }
            #[cfg(feature = "image")]
            b'i' => {
                menu.print(minimal_ui::Print::Pnm, &mut state, &mut Console).unwrap();
                None
            }
            _ => continue,
        };
        if let Some(ev) = ev {
            menu.update(ev, &mut state).unwrap();
        }
        n += 1;
        let key = [c];
        let us = us_since(t0);
        done(n, core::str::from_utf8(&key).unwrap_or("?"), us, requests(&mut menu));
    }
}
