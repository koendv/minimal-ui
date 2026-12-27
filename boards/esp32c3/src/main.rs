// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on the Sunton ESP32-2424S012 (ESP32-C3, RISC-V, 160 MHz, 400
//! KB RAM) with its round GC9A01 panel, 240 x 240: the demo menu of
//! mui_2bpp, the forms of minimal-ui-demo/demo/forms.rs, as on the PC. A
//! bitmap of one tile row. The bus: by DMA, two buffers in ping-pong
//! (dma_bus.rs), CHUNK_ROWS pixel rows a transfer (the environment at build
//! time, default 1); with the feature blocking, minimal-ui's SpiBus on
//! embedded-hal, sent at once.
//!
//! The pins (the board's, as the CircuitPython board definition
//! sunton_esp32_2424S012): SPI2 SCK GPIO6, MOSI GPIO7, CS GPIO10, DC GPIO2,
//! backlight GPIO3 (LEDC, 50%). No reset line: the sequences start with a
//! software reset. SPI2 at 40 MHz. The touch: a CST816 on I2C0, SDA GPIO4,
//! SCL GPIO5, 100 kHz; INT GPIO0, RST GPIO1; as navigation (touch-nav), as
//! on the PY32F030: a tap selects, a drag up or down moves the focus, left or
//! right steps the value, a swipe from the left edge goes back.
//!
//! The panel: GC9A01_ADAFRUIT (feature espressif: GC9A01_ESPRESSIF), RGB444
//! (feature rgb565: RGB565); the whole RAM cleared at the start. Feature
//! flip: the panel flipped, the test of the size of the RAM.
//!
//! The console: the C3's USB Serial/JTAG, the board's USB connector
//! (/dev/ttyACM0). A character a key, not echoed: n p s u d h r next,
//! prev, select, up, down, home, refresh; 1, 2 the status changes of the
//! demo; t the theme, dark and light in turn; v the screen as braille
//! (feature view), i as a PNM picture (feature image); other characters
//! ignored. After each key "done N K: US us". With the
//! feature stream the bytes to the display too, for tools/board_check.py
//! (RGB444).
//!
//! With the feature round: the demo menu adapted to the round panel by
//! SKILL.md and STYLE.md (round.rs), the screen the whole glass.
//!
//! With the feature picture: the oscilloscope example (tests/oscilloscope/
//! scope.rs) in place of the demo, in its round layout, at the depth of bpp8
//! or bpp4, else 2 bpp. The keys above, without 1 and 2; g the picture sent
//! again (menu.dirty(), menu.send()). While running, a frame when no key or
//! touch came, the rows of the trace sent; each second "fps N", the frames a
//! second, also shown below the graph when it changed.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

mod dma_bus;
mod stream;

use stream::show;

use core::sync::atomic::{AtomicBool, Ordering};
use embedded_hal::digital::{ErrorType as PinErrorType, OutputPin};
use embedded_hal::spi::{ErrorType, Operation, SpiDevice};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::dma_tx_buffer;
use esp_hal::gpio::{DriveMode, Input, InputConfig, Level as PinLevel, Output, OutputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::main;
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::{Instant, Rate};
use esp_hal::usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagRx};
use esp_println::{print, println};

esp_bootloader_esp_idf::esp_app_desc!();

/// the fonts of the demo's forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    #[cfg(not(feature = "round"))]
    pub use ICON_FONT as ICONS_24;
    // the icons of the oscilloscope's Ui, none shown
    #[cfg(feature = "picture")]
    pub use ICON_FONT as ICONS_20;
}

use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Bus, Cmd, Display, Event, Memory, Menu, Orientation, Panel, PixelFormat, SpiBus};
// round.rs imports these itself
#[cfg(not(feature = "round"))]
use minimal_ui::{Action, App, Edit, Font, Form, Item, Ui, Width};

#[cfg(not(feature = "round"))]
include!("../../../minimal-ui-demo/demo/forms.rs");
#[cfg(all(feature = "round", not(feature = "picture")))]
include!("round.rs");

// the oscilloscope example in its round layout, 240 x 240 (its SCREEN)
#[cfg(feature = "picture")]
use minimal_draw::line::Line;
#[cfg(feature = "picture")]
use minimal_ui::{App, Dirty, Edit, Field, Font, Form, Frame, Item, Screen, Ui, ink};
#[cfg(feature = "picture")]
include!("../../../tests/oscilloscope/scope.rs");
#[cfg(feature = "picture")]
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

#[cfg(not(feature = "round"))]
/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
#[cfg(not(feature = "round"))]
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
#[cfg(not(feature = "round"))]
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

/// the round layout of SKILL.md: the whole glass; the status zone 32 pixels,
/// its upper 8 empty; the title 32; four content rows; the back zone 40,
/// Back's text 16 rows above the glass's edge
#[cfg(all(feature = "round", not(feature = "picture")))]
static SCREEN: minimal_ui::Screen = minimal_ui::Screen { width_px: 240, height_px: 240, status_tile_rows: 4, title_tile_rows: 4, back_tile_rows: 5 };
#[cfg(all(feature = "round", not(feature = "picture")))]
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
#[cfg(all(feature = "round", not(feature = "picture")))]
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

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
    Some(s) => parse(s),
    None => 8,
};

/// the bitmap: at 2 bpp one tile row; at 4 and 8 bpp a strip, 240 x STRIP
/// pixels (Menu::STRIP)
const BITMAP: usize = if BPP == 2 { buffer_len(240, 1) } else { 240 * BPP as usize / 8 * STRIP };

/// the application: the demo, or the oscilloscope
#[cfg(not(feature = "picture"))]
type State = Demo;
#[cfg(feature = "picture")]
type State = Scope;

/// the menu at the depth of the build
type M<'a, B> = Menu<'a, State, B, Fmt, BPP, 240, STRIP>;

/// The demo: a new language, when the option is no longer edited: the menu
/// starts again in the other language, as menu.c.
#[cfg(not(feature = "picture"))]
fn follow<B: Bus>(menu: &mut M<'_, B>, state: &mut Demo, shown: &mut u8) {
    if !menu.editing() && state.language != *shown {
        *shown = state.language;
        menu.set_ui(if *shown == 0 { &UI_EN } else { &UI_ZH });
        menu.update(Event::Refresh, state).unwrap();
    }
}
/// The oscilloscope: one language; the picture sent again after a change,
/// by a key or a touch.
#[cfg(feature = "picture")]
fn follow<B: Bus>(menu: &mut M<'_, B>, state: &mut Scope, _shown: &mut u8) {
    if state.stale {
        state.stale = false;
        let (lo, hi) = state.rows();
        menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), state);
        menu.send(state).unwrap();
    }
}

/// `1`, `2`: the demo's status changes.
#[cfg(not(feature = "picture"))]
fn set_status(state: &mut Demo, first: bool) {
    state.status = if first { [1, 2, 0, 1, 1] } else { [8, 2, 0, 1, 0] };
}

/// the pixel format to the display: RGB444, a quarter fewer bytes; RGB565
/// with the feature rgb565
#[cfg(not(feature = "rgb565"))]
type Fmt = minimal_ui::Rgb444;
#[cfg(feature = "rgb565")]
type Fmt = minimal_ui::Rgb565;

/// the panel: the GC9A01, 240 x 240, at 0, 0; flipped with the feature flip
const PANEL: Panel = Panel::new(
    &minimal_ui::display::GC9A01,
    240,
    240,
    0,
    0,
    if cfg!(feature = "flip") { Orientation::Flip } else { Orientation::Normal },
);
/// the sequence: adafruit's; espressif's with the feature espressif (on
/// this board's panel black since 2026-12-06, the backlight on, a power
/// cycle no help; adafruit's shows it)
const INIT: &[Cmd] = if cfg!(feature = "espressif") { minimal_ui::display::GC9A01_ESPRESSIF } else { minimal_ui::display::GC9A01_ADAFRUIT };
/// SPI2 in MHz
const SPI_MHZ: u32 = 40;

/// The touch panel as navigation (touch-nav), as on the PY32F030 and the
/// AT32F405, on 240 x 240: margins 14 and 6 px; the back swipe from x < 28;
/// a step every 24 px from touch-down, vertically and horizontally;
/// hysteresis 4 px.
const NAV: touch_nav::Config = touch_nav::Config {
    width: 240,
    height: 240,
    margin_x: 14,
    margin_y: 6,
    dead_zone: 24,
    repeat: false,
    notches_x: [24; 6],
    notches_y: [24; 6],
    hysteresis: 4,
    ..touch_nav::Config::DEFAULT
};

/// The step of a value by the speed of the drag (the time since the step
/// before): a flick 5, medium 2, slow 1; the first step of a drag 1. As the
/// PY32F030.
fn speed(dt: u16, first: bool) -> u8 {
    match dt {
        _ if first => 1,
        0..35 => 5,
        35..70 => 2,
        _ => 1,
    }
}

unsafe extern "C" {
    /// the stack: from its top, _stack_start_cpu0, down to _stack_end_cpu0;
    /// esp-hal's guard word near the end, watched by a watchpoint
    static _stack_start_cpu0: u32;
    static _stack_end_cpu0: u32;
    static __stack_chk_guard: u32;
}

/// The lowest address painted and looked at: above esp-hal's guard word,
/// which is not to be written.
fn stack_floor() -> usize {
    (&raw const __stack_chk_guard as usize + 4).max(&raw const _stack_end_cpu0 as usize)
}

/// The stack painted, from above the guard word to below the stack in use:
/// for its high-water mark (feature stack).
#[inline(always)]
fn paint_stack() {
    let here = 0u32;
    let sp = core::hint::black_box(&here) as *const u32 as usize;
    let mut p = stack_floor();
    while p < sp - 256 {
        unsafe { core::ptr::write_volatile(p as *mut u32, 0xAAAA_AAAA) };
        p += 4;
    }
}

/// The most stack used since the painting, in bytes.
fn stack_used() -> usize {
    let top = &raw const _stack_start_cpu0 as usize;
    let mut p = stack_floor();
    while p < top && unsafe { core::ptr::read_volatile(p as *const u32) } == 0xAAAA_AAAA {
        p += 4;
    }
    top - p
}

/// The stack pointer in run(), before the menu's first update: the calls of
/// the main loop go below it, the menu's the deepest (feature stack).
static MENU_BASE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// The stack pointer of the caller, nearly: the address of a local of a
/// function never inlined, whose frame lies just below the caller's.
#[inline(never)]
fn sp_here() -> usize {
    let here = 0u32;
    core::hint::black_box(&here) as *const u32 as usize
}

/// The most stack used below MENU_BASE: what the menu needs of the stack
/// (update, console and its printing), at most a little more.
fn menu_stack_used() -> usize {
    let top = &raw const _stack_start_cpu0 as usize;
    stack_used().saturating_sub(top - MENU_BASE.load(Ordering::Relaxed))
}

/// milliseconds since the start
fn now_ms() -> u32 {
    Instant::now().duration_since_epoch().as_millis() as u32
}

/// pixel rows a DMA transfer: CHUNK_ROWS in the environment at build time,
/// default 1 (measured at opt-level "z", RGB565: 2 rows 33.8-34.1 /
/// 10.1-10.8 ms, 1 row 35.6-36.0 / 11.0-11.5 ms for a whole screen / a
/// focus move; the two buffers 960 bytes, against 1,920 with 2 rows; under
/// 50 ms, size first, INTENT.md)
const CHUNK_ROWS: usize = match option_env!("CHUNK_ROWS") {
    Some(s) => parse(s),
    None => 1,
};

const fn parse(s: &str) -> usize {
    let b = s.as_bytes();
    let (mut i, mut v) = (0, 0);
    while i < b.len() {
        v = v * 10 + (b[i] - b'0') as usize;
        i += 1;
    }
    v
}

/// the level of DC, for the stream of the blocking bus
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

/// The SPI device of the blocking bus; with the feature stream, each write
/// on the console too.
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
        self.spi.transaction(ops)
    }
}

#[main]
fn main() -> ! {
    if cfg!(feature = "stack") {
        paint_stack();
    }
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz));

    // the backlight: LEDC, 50%
    let mut ledc = Ledc::new(p.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut lstimer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty10Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_khz(20),
        })
        .unwrap();
    let mut backlight = ledc.channel(channel::Number::Channel0, p.GPIO3);
    backlight.configure(channel::config::Config { timer: &lstimer, duty_pct: 50, drive_mode: DriveMode::PushPull }).unwrap();

    let (rx, _tx) = UsbSerialJtag::new(p.USB_DEVICE).split();

    // the touch: the CST816 reset, its I2C, its INT
    let mut rst = Output::new(p.GPIO1, PinLevel::High, OutputConfig::default());
    cst816t::reset(&mut rst, &mut Delay::new()).unwrap();
    let i2c = I2c::new(p.I2C0, I2cConfig::default().with_frequency(Rate::from_khz(100))).unwrap().with_sda(p.GPIO4).with_scl(p.GPIO5);
    let int = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));
    let touch = Touch { i2c, int, _rst: rst };
    let spi = Spi::new(p.SPI2, SpiConfig::default().with_frequency(Rate::from_mhz(SPI_MHZ)).with_mode(Mode::_0))
        .unwrap()
        .with_sck(p.GPIO6)
        .with_mosi(p.GPIO7);

    let mut bitmap = [0u8; BITMAP];
    let mut map = [0u8; if BPP == 2 { map_len(240, 1) } else { 0 }];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };

    if cfg!(feature = "blocking") {
        let cs = Output::new(p.GPIO10, PinLevel::High, OutputConfig::default());
        let dev = embedded_hal_bus::spi::ExclusiveDevice::new(spi, cs, Delay::new()).unwrap();
        let dc = Dc(Output::new(p.GPIO2, PinLevel::Low, OutputConfig::default()));
        let mut tx = [0u8; tx_len::<Fmt>(240)];
        println!(
            "minimal-ui: blocking bus; bitmap {} + tile map {} + transmit {} = {} bytes",
            mem.bitmap.len(),
            mem.map.len(),
            tx.len(),
            mem.bitmap.len() + mem.map.len() + tx.len()
        );
        let vram = (size_of_val(mem.bitmap) + size_of_val(mem.map) + size_of_val(&tx)) as u32;
        let bus = SpiBus::new(Stream { spi: dev, pixels: false }, dc, &mut tx);
        run(bus, mem, rx, touch, vram)
    } else {
        // CS by the SPI, low for each transfer: the panel finds the bytes'
        // boundary again at every one. Held low for good, a clock edge
        // slipped once froze the panel until a reset (the oscilloscope
        // running, 2,000 windows a second)
        let dc = Output::new(p.GPIO2, PinLevel::Low, OutputConfig::default());
        let a = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
        let b = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
        let cmd = dma_tx_buffer!(32).unwrap();
        println!(
            "minimal-ui: DMA bus, {CHUNK_ROWS} pixel rows a transfer; bitmap {} + tile map {} + transmit 2 x {} = {} bytes",
            mem.bitmap.len(),
            mem.map.len(),
            CHUNK_ROWS * dma_bus::ROW,
            mem.bitmap.len() + mem.map.len() + 2 * CHUNK_ROWS * dma_bus::ROW
        );
        let vram = (size_of_val(mem.bitmap) + size_of_val(mem.map) + 2 * CHUNK_ROWS * dma_bus::ROW) as u32;
        let bus = dma_bus::DmaBus::new(spi.with_cs(p.GPIO10).with_dma(p.DMA_CH0), dc, a, b, cmd, CHUNK_ROWS);
        run(bus, mem, rx, touch, vram)
    }
}

/// The demo on the bus: the panel started, then the keys of the console, an
/// update each.
/// The touch chip's pins: its I2C, its INT, its RST held high.
struct Touch<'d> {
    i2c: I2c<'d, esp_hal::Blocking>,
    int: Input<'d>,
    _rst: Output<'d>,
}

fn run<B: Bus>(bus: B, mem: Memory, mut rx: UsbSerialJtagRx<'_, esp_hal::Blocking>, touch: Touch<'_>, vram: u32) -> ! {
    let mut display = Display::new(bus, PANEL, Fmt::default());
    let mut d = Delay::new();
    display.init(INIT, &mut d).unwrap();
    // the RAM black, not noise, outside the menu too
    display.clear().unwrap();
    display.on(&mut d).unwrap();
    println!(
        "minimal-ui: SPI2 {SPI_MHZ} MHz, GC9A01 {}, {}{}, {BPP} bpp",
        if cfg!(feature = "espressif") { "espressif" } else { "adafruit" },
        if Fmt::PAIR_BYTES == 4 { "RGB565" } else { "RGB444" },
        if cfg!(feature = "flip") { ", flipped" } else { "" }
    );
    if BPP != 2 {
        println!("minimal-ui: strips of {STRIP} pixel rows");
    }
    if cfg!(feature = "bench") {
        // the SPI alone: a whole screen, 240 pixel rows
        let row = tx_len::<Fmt>(240);
        let t = Instant::now();
        display.window(0, 239, 0, 239).unwrap();
        for _ in 0..240 {
            display.bus.buffer()[..row].fill(0);
            display.bus.send(row).unwrap();
        }
        display.bus.flush().unwrap();
        println!("bench: SPI, a whole screen: {} us", t.elapsed().as_micros());
    }
    #[cfg(not(feature = "picture"))]
    let (mut state, ui) = (Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram }, &UI_EN);
    #[cfg(feature = "picture")]
    let (mut state, ui, _) = (Scope::new(), &UI, vram);
    let mut menu: M<'_, _> = Menu::new(&SCREEN, display, mem, ui);
    if cfg!(feature = "stack") {
        MENU_BASE.store(sp_here(), Ordering::Relaxed);
        println!("menu: Menu {} bytes", core::mem::size_of_val(&menu));
    }
    let mut shown = 0;
    let mut n = 0u32;
    let mut dark = false;
    // the frames while running, counted over a second
    #[cfg(feature = "picture")]
    let (mut frames, mut since) = (0u32, Instant::now());

    let t = Instant::now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", t.elapsed().as_micros() as u32);
    // the touch panel
    let Touch { i2c, int, _rst } = touch;
    let mut panel = cst816t::Cst816t::new(i2c, cst816t::Config { width: 240, height: 240, ..cst816t::Config::DEFAULT });
    let mut ready = match panel.init() {
        Ok(chip) => {
            println!("touch: {chip:?}, firmware {}", panel.firmware().unwrap_or(0));
            true
        }
        Err(e) => {
            println!("touch: {e:?}; again on the first touch");
            false
        }
    };
    let mut nav = touch_nav::TouchNav::new(NAV);
    let mut touched = false;
    // the time of the touch-down, then of the last vertical step: the speed
    // of the drag, for the step of a value
    let mut last_step: Option<u16> = None;
    let mut first_step = false;
    let mut last_read = 0u32;

    loop {
        // a report: on INT low, or every 60 ms while touched
        let pulse = int.is_low();
        if pulse && !ready {
            ready = match panel.init() {
                Ok(chip) => {
                    println!("touch: {chip:?}, firmware {}", panel.firmware().unwrap_or(0));
                    true
                }
                Err(e) => {
                    println!("touch: {e:?}");
                    false
                }
            };
        }
        if pulse || (touched && now_ms().wrapping_sub(last_read) >= 60) {
            last_read = now_ms();
            if let Some(s) = panel.task(true) {
                let ms = now_ms() as u16;
                if s.down && !touched {
                    last_step = Some(ms);
                    first_step = true;
                }
                touched = s.down;
                if let Some((nv, size)) = nav.update(s.down, s.x, s.y, ms) {
                    use touch_nav::Nav;
                    // a tap selects (Edit::Select: a value steps up); a drag
                    // up or down moves the focus, left or right steps the
                    // value, both held at the ends, the value faster by the
                    // speed of the drag; the back swipe from the left edge
                    let value = matches!(nv, Nav::Inc | Nav::Dec);
                    let mut vsize = size;
                    if nv != Nav::Select && nv != Nav::Back {
                        let dt = last_step.map_or(0, |t| ms.wrapping_sub(t));
                        last_step = Some(ms);
                        let k = if value { speed(dt, first_step) } else { 1 };
                        first_step = false;
                        vsize = size.saturating_mul(k);
                    }
                    let ev = match nv {
                        Nav::Select => Event::Select,
                        Nav::Back => Event::Back,
                        // the notches crossed in one sample: as many fields
                        // or steps, held at the ends
                        Nav::Next => Event::Move { down: true, n: size },
                        Nav::Prev => Event::Move { down: false, n: size },
                        Nav::Inc => Event::Step { up: true, size: vsize },
                        Nav::Dec => Event::Step { up: false, size: vsize },
                    };
                    n += 1;
                    let t0 = Instant::now();
                    menu.update(ev, &mut state).unwrap();
                    follow(&mut menu, &mut state, &mut shown);
                    println!("done {n} touch {nv:?} x{size}: {} us", t0.elapsed().as_micros());
                }
            }
            if pulse {
                // the pulse over before the next look
                while int.is_low() {}
            }
            continue;
        }
        let Ok(c) = rx.read_byte() else {
            // the oscilloscope running: a frame when no key came
            #[cfg(feature = "picture")]
            if state.run {
                if state.frame() {
                    let (lo, hi) = state.rows();
                    menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
                    menu.send(&mut state).unwrap();
                }
                frames += 1;
                let us = since.elapsed().as_micros() as u32;
                if us >= 1_000_000 {
                    // the fps shown, averaged: its rows sent when it changed
                    if state.measured(frames, us) {
                        menu.dirty(Dirty::Txt(Txt::Fps), &mut state);
                        menu.send(&mut state).unwrap();
                    }
                    println!("fps {}", state.fps);
                    (frames, since) = (0, Instant::now());
                }
            } else {
                // stopped: the count of frames from the start of the run
                (frames, since) = (0, Instant::now());
            }
            continue;
        };
        let t = Instant::now();
        let ev = match c {
            b'n' => Some(Event::Next),
            b'p' => Some(Event::Prev),
            b's' => Some(Event::Select),
            b'u' => Some(Event::Up),
            b'd' => Some(Event::Down),
            b'h' => Some(Event::Home),
            b'r' => Some(Event::Refresh),
            #[cfg(not(feature = "picture"))]
            b'1' | b'2' => {
                set_status(&mut state, c == b'1');
                Some(Event::Status)
            }
            // the whole picture sent again
            #[cfg(feature = "picture")]
            b'g' => {
                menu.dirty(Dirty::Picture(Pic::Trace, GRAPH_Y as u16, (GRAPH_Y + GRAPH_H) as u16 - 1), &mut state);
                menu.send(&mut state).unwrap();
                None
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
            follow(&mut menu, &mut state, &mut shown);
        }
        n += 1;
        done(n, core::str::from_utf8(&[c]).unwrap_or("?"), t.elapsed().as_micros() as u32);
    }
}

/// The answers of the console.
struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        print!("{s}");
        Ok(())
    }
}

fn done(n: u32, name: &str, us: u32) {
    if cfg!(feature = "stream") {
        println!("f");
    }
    if cfg!(feature = "stack") {
        println!("stack used: {} bytes", stack_used());
        println!("menu stack: {} bytes", menu_stack_used());
    }
    println!("done {n} {name}: {us} us");
}
