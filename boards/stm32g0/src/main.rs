// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on a Nucleo-G0B1RE (STM32G0B1RE, Cortex-M0+, 64 MHz) with an
//! ST7789 240x280 panel, a screen of 240x240 on it: the demo menu of
//! mui_2bpp, the forms of minimal-ui-demo/demo/forms.rs, as on the PC. A bitmap
//! of one tile row. The bus by DMA, two buffers in ping-pong (dma_bus.rs);
//! with the feature blocking, the SpiBus of minimal-ui on embassy-stm32.
//!
//! The pins, on the Arduino header, the non-SPI ones in the order of the
//! panel: SCL D13 (PA5, SPI1 SCK), SDA D11 (PA7, SPI1 MOSI), RES D4 (PB5),
//! DC D5 (PB4), CS D6 (PB14), BLK D7 (PA8, TIM1 CH1, PWM 50%). SPI1 at 32
//! MHz, half the peripheral clock.
//!
//! The feature rgb565: the ST7789 in RGB565. The feature ili9341: an
//! ILI9341 module, 240 x 320, on the same pins (LED for BLK; MISO, touch
//! and SD card not connected), RGB565, the sequence ILI9341_ADAFRUIT, with
//! the feature espressif ILI9341_ESPRESSIF; the RAM cleared at the start;
//! SPI1 at 8 MHz (the datasheet's write cycle, 100 ns: 10 MHz). SPI_MHZ at
//! build time sets the clock of SPI1 for either panel (16, 32). The module
//! here (2026-11-27): 16 and 32 MHz without a fault seen; at 32 MHz the
//! times of the ST7789 in RGB565, a whole screen 38.7 ms by DMA, 77.8 ms
//! blocking; at 8 MHz 120.7 ms and 142.8 ms. The two sequences much the
//! same, Espressif's a little brighter; Adafruit's kept.
//!
//! The console: the virtual serial port of the ST-LINK (USART2, PA2 PA3,
//! 115200). A character a key, not echoed: n p s u d h r next, prev,
//! select, up, down, home, refresh; 1, 2 the status changes of the demo;
//! t the theme, dark and light in turn; v the screen as braille (feature
//! view), i as a PNM picture (feature image); other characters ignored.
//! After each key "done N K: US us". With the feature stream the bytes to
//! the display too, for tools/board_check.py.
//!
//! The feature picture: the oscilloscope example (tests/oscilloscope/
//! scope.rs) in place of the demo, at 8 or 4 bpp (bpp8, bpp4), the panel in
//! landscape, 280 x 240 (the ST7789; not with ili9341). The keys as
//! above, without 1 and 2; g the picture sent again (menu.dirty(), menu.send()). While
//! running the console is read without waiting: a pass a frame, and each
//! second "fps N", the frames a second, also shown beside the graph.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, Ordering};
use cortex_m_rt::entry;
use embassy_stm32::gpio::{Level as PinLevel, Output, OutputType, Speed};
use embassy_stm32::mode::Blocking;
use embassy_stm32::rcc::{Pll, PllMul, PllPreDiv, PllRDiv, PllSource, Sysclk};
use embassy_stm32::spi::{self, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::usart::{self, Uart};
use embassy_time::{Delay, Instant};
use embedded_hal::digital::{ErrorType as PinErrorType, OutputPin};
use embedded_hal::spi::{ErrorType, Operation, SpiDevice};
use panic_halt as _;

mod dma_bus;

/// pixel rows per DMA transfer: 1 (measured at opt-level "z": 2 rows
/// 42.5-42.7 / 13.6-14.2 ms, 1 row 41.7-42.0 / 13.6-14.2 ms for a whole
/// screen / a focus move; the two buffers 720 bytes, against 1,440 with
/// 2 rows)
const CHUNK_ROWS: usize = 1;
/// the pixel format to the display: RGB444; RGB565 with the features
/// rgb565 or ili9341
#[cfg(not(any(feature = "rgb565", feature = "ili9341")))]
type Fmt = minimal_ui::Rgb444;
#[cfg(any(feature = "rgb565", feature = "ili9341"))]
type Fmt = minimal_ui::Rgb565;

/// the panel and its sequence: the ST7789 240 x 280, or with the feature
/// ili9341 the ILI9341 240 x 320
#[cfg(not(any(feature = "ili9341", feature = "picture")))]
const PANEL: Panel = Panel::P240X280_FLIP;
/// the oscilloscope: the panel in landscape, 280 x 240
#[cfg(all(feature = "picture", not(feature = "ili9341")))]
const PANEL: Panel = Panel::new(&minimal_ui::display::ST7789, 240, 280, 0, 20, minimal_ui::Orientation::Rot90);

/// the width of the screen: 240, the oscilloscope's 280
pub const WIDTH: usize = if cfg!(feature = "picture") { 280 } else { 240 };
#[cfg(not(feature = "ili9341"))]
const INIT: &[Cmd] = minimal_ui::display::ST7789_ADAFRUIT;
#[cfg(feature = "ili9341")]
const PANEL: Panel = Panel::new(&minimal_ui::display::ILI9341, 240, 320, 0, 0, minimal_ui::Orientation::Normal);
#[cfg(all(feature = "ili9341", not(feature = "espressif")))]
const INIT: &[Cmd] = minimal_ui::display::ILI9341_ADAFRUIT;
#[cfg(all(feature = "ili9341", feature = "espressif"))]
const INIT: &[Cmd] = minimal_ui::display::ILI9341_ESPRESSIF;

/// SPI1 in MHz: SPI_MHZ at build time, else 8 for the ILI9341, 32 for the
/// ST7789
const SPI_MHZ: u32 = match option_env!("SPI_MHZ") {
    Some(v) => parse(v),
    None if cfg!(feature = "ili9341") => 8,
    None => 32,
};

/// a decimal number, at build time
const fn parse(s: &str) -> u32 {
    let b = s.as_bytes();
    assert!(!b.is_empty(), "SPI_MHZ, STRIP: a decimal number");
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        assert!(b[i].is_ascii_digit(), "SPI_MHZ, STRIP: a decimal number");
        n = n * 10 + (b[i] - b'0') as u32;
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
    Some(v) => parse(v) as usize,
    None => 8,
};

/// the fonts of the demo's forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    #[cfg(not(feature = "picture"))]
    pub use ICON_FONT as ICONS_24;
    // the icons of the oscilloscope's Ui, none shown
    #[cfg(feature = "picture")]
    pub use ICON_FONT as ICONS_20;
}

use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{App, Cmd, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, PixelFormat, SpiBus, Ui};
#[cfg(not(feature = "picture"))]
use minimal_ui::{Action, Width};
#[cfg(feature = "picture")]
use minimal_ui::{Dirty, Field, Frame, Screen, ink};
#[cfg(feature = "picture")]
use minimal_draw::line::Line;

#[cfg(not(feature = "picture"))]
include!("../../../minimal-ui-demo/demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
#[cfg(not(feature = "picture"))]
const DEMO_HEIGHT: u16 = 240;
#[cfg(not(feature = "picture"))]
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
#[cfg(not(feature = "picture"))]
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

// the oscilloscope example, 240 x 240 (its SCREEN)
#[cfg(feature = "picture")]
include!("../../../tests/oscilloscope/scope.rs");
#[cfg(feature = "picture")]
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// The feature empty: key e, a form of one small button, the least a form
/// holds (check(): a field the cursor can take), no status row: the cost of
/// a menu that draws almost nothing.
#[cfg(feature = "empty")]
const UI_EMPTY: Ui<Demo> = Ui {
    forms: &[Form { id: Page::Main, items: &[Item::Button { x: 120, y: 200, text: "OK", action: Action::Goto(Page::Main), width: Width::Min }] }],
    font: TEXT,
    icons: ICONS,
    status: &[],
    line_tile_rows: 4,
};
#[cfg(feature = "empty")]
const _: () = assert!(minimal_ui::check(&UI_EMPTY, &SCREEN));

/// The console: USART2, the virtual serial port of the ST-LINK.
static mut CONSOLE: Option<Uart<'static, Blocking>> = None;

struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // the only user of the console: the main loop, one thread
        #[allow(static_mut_refs)]
        if let Some(u) = unsafe { CONSOLE.as_mut() } {
            let _ = u.blocking_write(s.as_bytes());
        }
        Ok(())
    }
}

macro_rules! println {
    ($($t:tt)*) => {{ let _ = writeln!(crate::Console, $($t)*); }};
}
macro_rules! print {
    ($($t:tt)*) => {{ let _ = write!(crate::Console, $($t)*); }};
}

#[macro_use]
mod say;
#[cfg(feature = "draw")]
mod draw;

mod stream;
use stream::show;

/// the level of DC, for the stream
static DC_HIGH: AtomicBool = AtomicBool::new(false);

/// The DC pin, its level noted.
struct Dc<'a>(Output<'a>);

impl PinErrorType for Dc<'_> {
    type Error = core::convert::Infallible;
}

impl OutputPin for Dc<'_> {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        DC_HIGH.store(false, Ordering::Relaxed);
        self.0.set_low();
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        DC_HIGH.store(true, Ordering::Relaxed);
        self.0.set_high();
        Ok(())
    }
}

/// The SPI device; with the feature stream, each write on the console too.
struct Stream<S> {
    spi: S,
    pixels: bool,
}

impl<S: SpiDevice> ErrorType for Stream<S> {
    type Error = S::Error;
}

impl<S: SpiDevice> SpiDevice for Stream<S> {
    fn transaction(&mut self, ops: &mut [Operation<'_, u8>]) -> Result<(), S::Error> {
        for op in ops.iter() {
            if let Operation::Write(b) = op {
                let dc = DC_HIGH.load(Ordering::Relaxed);
                if !dc {
                    self.pixels = b.last() == Some(&0x2C);
                }
                if cfg!(feature = "stream") {
                    show(dc, self.pixels, b);
                }
            }
        }
        if cfg!(feature = "nospi") {
            return Ok(());
        }
        self.spi.transaction(ops)
    }
}

unsafe extern "C" {
    static mut __sheap: u32;
    static _stack_start: u32;
}

/// The stack painted, from the end of the static RAM to below the stack in
/// use: for its high-water mark (feature bench).
fn paint_stack() {
    let sp = cortex_m::register::msp::read() as usize - 64;
    let mut p = &raw mut __sheap as usize;
    while p < sp {
        unsafe { core::ptr::write_volatile(p as *mut u32, 0xAAAA_AAAA) };
        p += 4;
    }
}

/// The most stack used since the painting, in bytes.
fn stack_used() -> usize {
    let top = &raw const _stack_start as usize;
    let mut p = &raw mut __sheap as usize;
    while p < top && unsafe { core::ptr::read_volatile(p as *const u32) } == 0xAAAA_AAAA {
        p += 4;
    }
    top - p
}

/// The stack pointer in run(), before the menu's first update: the calls of
/// the main loop go below it, the menu's the deepest (feature bench).
static MENU_BASE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// The most stack used below MENU_BASE: what the menu needs of the stack
/// (update, console and its printing), at most a little more.
fn menu_stack_used() -> usize {
    let top = &raw const _stack_start as usize;
    stack_used().saturating_sub(top - MENU_BASE.load(core::sync::atomic::Ordering::Relaxed))
}

#[entry]
fn main() -> ! {
    if cfg!(feature = "bench") {
        paint_stack();
    }
    // 64 MHz: HSI16, PLL x8 /2
    let mut config = embassy_stm32::Config::default();
    config.rcc.pll = Some(Pll {
        source: PllSource::HSI,
        prediv: PllPreDiv::DIV1,
        mul: PllMul::MUL8,
        divp: None,
        divq: None,
        divr: Some(PllRDiv::DIV2),
    });
    config.rcc.sys = Sysclk::PLL1_R;
    let p = embassy_stm32::init(config);
    // the flash prefetch: off after reset, and embassy-stm32 leaves it off;
    // a quarter of the computation (2 wait states at 64 MHz)
    embassy_stm32::pac::FLASH.acr().modify(|w| w.set_prften(true));

    let mut uc = usart::Config::default();
    uc.baudrate = 115200;
    let uart = Uart::new_blocking(p.USART2, p.PA3, p.PA2, uc).unwrap();
    unsafe { CONSOLE = Some(uart) };

    // the backlight: TIM1 CH1, 50%
    let mut pwm = SimplePwm::new(
        p.TIM1,
        Some(PwmPin::new(p.PA8, OutputType::PushPull)),
        None,
        None,
        None,
        Hertz::khz(20),
        CountingMode::EdgeAlignedUp,
    );
    let mut bl = pwm.ch1();
    bl.set_duty_cycle_percent(50);
    bl.enable();

    // reset the panel
    let mut rst = Output::new(p.PB5, PinLevel::High, Speed::Low);
    let mut d = Delay;
    rst.set_low();
    embedded_hal::delay::DelayNs::delay_ms(&mut d, 10);
    rst.set_high();
    embedded_hal::delay::DelayNs::delay_ms(&mut d, 120);

    let mut sc = spi::Config::default();
    sc.frequency = Hertz::mhz(SPI_MHZ);
    let spi = Spi::new_blocking_txonly(p.SPI1, p.PA5, p.PA7, sc);
    const ROWS: u16 = if cfg!(feature = "full") { 30 } else { 1 };
    // at 4 and 8 bpp a strip, WIDTH x STRIP pixels (Menu::STRIP), no tile map
    let mut bitmap = [0u8; if BPP == 2 { buffer_len(WIDTH as u16, ROWS) } else { WIDTH * BPP as usize / 8 * STRIP }];
    let mut map = [0u8; if BPP == 2 { map_len(WIDTH as u16, ROWS) } else { 0 }];
    if cfg!(feature = "blocking") {
        let cs = Output::new(p.PB14, PinLevel::High, Speed::VeryHigh);
        let dev = embedded_hal_bus::spi::ExclusiveDevice::new(spi, cs, Delay).unwrap();
        let dc = Dc(Output::new(p.PB4, PinLevel::Low, Speed::VeryHigh));
        let mut tx = [0u8; tx_len::<Fmt>(WIDTH as u16)];
        say!(
            "minimal-ui: blocking bus; bitmap ",
            bitmap.len(),
            " + tile map ",
            map.len(),
            " + transmit ",
            tx.len(),
            " = ",
            bitmap.len() + map.len() + tx.len(),
            " bytes\n"
        );
        let vram = (size_of_val(&bitmap) + size_of_val(&map) + size_of_val(&tx)) as u32;
        let bus = SpiBus::new(Stream { spi: dev, pixels: false }, dc, &mut tx);
        run(Display::new(bus, PANEL, Fmt::default()), &mut bitmap, &mut map, vram)
    } else {
        // CS the bus's: high between transfers, as the panel needs
        let cs = Output::new(p.PB14, PinLevel::High, Speed::VeryHigh);
        let dc = Output::new(p.PB4, PinLevel::Low, Speed::VeryHigh);
        let mut a = [0u8; CHUNK_ROWS * dma_bus::ROW];
        let mut b = [0u8; CHUNK_ROWS * dma_bus::ROW];
        say!(
            "minimal-ui: DMA bus, ",
            CHUNK_ROWS,
            " pixel rows per transfer; bitmap ",
            bitmap.len(),
            " + tile map ",
            map.len(),
            " + 2 buffers ",
            a.len() + b.len(),
            " = ",
            bitmap.len() + map.len() + a.len() + b.len(),
            " bytes\n"
        );
        let vram = (size_of_val(&bitmap) + size_of_val(&map) + size_of_val(&a) + size_of_val(&b)) as u32;
        let _spi = spi; // set up by embassy, driven by the bus
        let bus = dma_bus::DmaBus::new(dc, cs, &mut a, &mut b, CHUNK_ROWS);
        run(Display::new(bus, PANEL, Fmt::default()), &mut bitmap, &mut map, vram)
    }
}

/// The menu on a bus: the console loop.
fn run<B: minimal_ui::Bus>(mut display: Display<B, Fmt>, bitmap: &mut [u8], map: &mut [u8], vram: u32) -> ! {
    let mut d = Delay;
    display.init(INIT, &mut d).unwrap();
    if cfg!(feature = "ili9341") {
        // the RAM below the 240 x 240 of the menu: black, not noise
        display.clear().unwrap();
    }
    display.on(&mut d).unwrap();
    say!(
        "minimal-ui: SPI1 ",
        SPI_MHZ,
        " MHz, ",
        if cfg!(feature = "ili9341") { "ILI9341" } else { "ST7789" },
        ", ",
        if Fmt::PAIR_BYTES == 4 { "RGB565" } else { "RGB444" },
        ", ",
        BPP,
        " bpp\n"
    );
    if BPP != 2 {
        say!("minimal-ui: strips of ", STRIP, " pixel rows\n");
    }
    if cfg!(feature = "bench") {
        // the SPI alone: a whole screen, 240 pixel rows of WIDTH
        let row = tx_len::<Fmt>(WIDTH as u16);
        let t = Instant::now();
        display.window(0, WIDTH as u16 - 1, 0, 239).unwrap();
        for _ in 0..240 {
            display.bus.buffer()[..row].fill(0);
            display.bus.send(row).unwrap();
        }
        display.bus.flush().unwrap();
        println!("bench: SPI, a whole screen: {} us", t.elapsed().as_micros());
    }
    let mem = Memory { bitmap, map };
    #[cfg(not(feature = "picture"))]
    let (mut state, ui) = (Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram }, &UI_EN);
    #[cfg(feature = "picture")]
    let (mut state, ui, _) = (Scope::new(), &UI, vram);
    let mut menu: Menu<'_, _, _, _, BPP, WIDTH, STRIP> = Menu::new(&SCREEN, display, mem, ui);
    if cfg!(feature = "bench") {
        MENU_BASE.store(cortex_m::register::msp::read() as usize, core::sync::atomic::Ordering::Relaxed);
        println!("menu: Menu {} bytes", core::mem::size_of_val(&menu));
    }
    #[cfg(not(feature = "picture"))]
    let mut shown = 0;
    let mut n = 0u32;
    let mut dark = false;
    // the frames while running, counted over a second
    #[cfg(feature = "picture")]
    let (mut frames, mut since) = (0u32, Instant::now());

    let t = Instant::now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", t.elapsed().as_micros() as u32);
    loop {
        let mut b = [0u8; 1];
        // while the oscilloscope runs: a key if one came, else a frame
        #[cfg(feature = "picture")]
        if state.run {
            #[allow(static_mut_refs)]
            match unsafe { CONSOLE.as_mut() }.map(|u| embedded_hal_nb::serial::Read::read(u)) {
                Some(Ok(c)) => b[0] = c,
                _ => {
                    if state.frame() {
                        let (lo, hi) = state.rows();
                        menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
                        menu.send(&mut state).unwrap();
                    }
                    frames += 1;
                    let us = since.elapsed().as_micros();
                    if us >= 1_000_000 {
                        // the fps shown, averaged: its rows sent when it changed
                        if state.measured(frames, us as u32) {
                            menu.dirty(Dirty::Txt(Txt::Fps), &mut state);
                            menu.send(&mut state).unwrap();
                        }
                        say!("fps ", state.fps as u32, "\n");
                        (frames, since) = (0, Instant::now());
                    }
                    continue;
                }
            }
        }
        #[cfg(feature = "picture")]
        let wait = !state.run;
        #[cfg(not(feature = "picture"))]
        let wait = true;
        #[allow(static_mut_refs)]
        let got = !wait || unsafe { CONSOLE.as_mut() }.map(|u| u.blocking_read(&mut b).is_ok()).unwrap_or(false);
        if !got {
            continue;
        }
        let c = b[0];
        let t = Instant::now();
        let ev = match c {
            b'n' => Some(Event::Next),
            b'p' => Some(Event::Prev),
            b's' => Some(Event::Select),
            b'u' => Some(Event::Up),
            b'd' => Some(Event::Down),
            b'h' => Some(Event::Home),
            b'r' => Some(Event::Refresh),
            #[cfg(feature = "picture")]
            b'g' => {
                menu.dirty(Dirty::Picture(Pic::Trace, 0, GRAPH_H as u16 - 1), &mut state);
                menu.send(&mut state).unwrap();
                None
            }
            #[cfg(not(feature = "picture"))]
            b'1' | b'2' => {
                state.status = if c == b'1' { [1, 2, 0, 1, 1] } else { [8, 2, 0, 1, 0] };
                Some(Event::Status)
            }
            b't' => {
                dark = !dark;
                Some(if dark { Event::Dark } else { Event::Light })
            }
            #[cfg(feature = "draw")]
            b'b' => {
                draw::show_boxes(menu.display());
                None
            }
            #[cfg(feature = "draw")]
            b'l' => {
                draw::show_lines(menu.display());
                None
            }
            #[cfg(feature = "draw")]
            b'k' => {
                draw::show_slabs(menu.display());
                None
            }
            #[cfg(feature = "draw")]
            b'g' => {
                draw::show_rings(menu.display());
                None
            }
            #[cfg(feature = "draw")]
            b'a' => {
                draw::show_arc3(menu.display());
                None
            }
            #[cfg(feature = "empty")]
            b'e' => {
                menu.set_ui(&UI_EMPTY);
                Some(Event::Refresh)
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
            // the oscilloscope: the picture sent again after a change; on
            // running, the count of frames from now
            #[cfg(feature = "picture")]
            if state.stale {
                state.stale = false;
                let (lo, hi) = state.rows();
                menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
                menu.send(&mut state).unwrap();
                (frames, since) = (0, Instant::now());
            }
            // a new language, when the option is no longer edited: the
            // menu starts again in the other language, as menu.c
            #[cfg(not(feature = "picture"))]
            if !menu.editing() && state.language != shown {
                shown = state.language;
                menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                menu.update(Event::Refresh, &mut state).unwrap();
            }
        }
        n += 1;
        done(n, core::str::from_utf8(&b).unwrap_or("?"), t.elapsed().as_micros() as u32);
    }
}

fn done(n: u32, name: &str, us: u32) {
    if cfg!(feature = "stream") {
        println!("f");
    }
    if cfg!(feature = "bench") {
        println!("stack used: {} bytes", stack_used());
        println!("menu stack: {} bytes", menu_stack_used());
    }
    say!("done ", n, " ", name, ": ", us, " us\n");
}
