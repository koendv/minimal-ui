// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on an ESP32 (ESP32-WROVER-B) with an ST7789 240x280 panel, a
//! screen of 240x240 on it: the demo menu of mui_2bpp, the forms of
//! minimal-ui-demo/demo/forms.rs, as on the PC. The pins of the clut-dma demo:
//! SCK 18, MOSI 23, CS 19, DC 21, RST 22, backlight 4 (LEDC, 50%); SPI3 at
//! 40 MHz. A bitmap of one tile row (features rows2, full: two tile rows,
//! the whole screen).
//!
//! The bus: by DMA, two buffers in ping-pong (dma_bus.rs), CHUNK_ROWS pixel
//! rows a transfer (the environment at build time, default 1: measured at
//! opt-level "z", 2 rows 28.4-28.6 / 8.6-8.9 ms, 1 row 29.7-29.8 / 9.1-9.4
//! ms for a whole screen / a focus move; the two buffers 720 bytes, against
//! 1,440 with 2 rows; under 50 ms, size first, INTENT.md); with the
//! feature blocking, minimal-ui's SpiBus on embedded-hal, sent at once.
//!
//! The console (UART0, 115200): a character a key, not echoed. n p s u d h
//! r next, prev, select, up, down, home, refresh; 1, 2 the status changes
//! of the demo; t the theme, dark and light in turn; v the screen as
//! braille (feature view), i as a PNM picture (feature image); other
//! characters ignored. After each key "done N K: US us". With the feature stream the bytes to
//! the ST7789 too, for tools/board_check.py: "c HEX", "d HEX", the pixels
//! as "r RUNS" (a run: 2 hex digits of its length, 6 of a 3-byte unit),
//! and "f" after each update.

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
use esp_hal::gpio::{DriveMode, Level as PinLevel, Output, OutputConfig};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::main;
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::{Instant, Rate};
use esp_hal::uart::{Config as UartConfig, Uart};
use esp_println::{print, println};

esp_bootloader_esp_idf::esp_app_desc!();

/// the fonts of the demo's forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    pub use ICON_FONT as ICONS_24;
}

use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::{Action, App, Bus, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};

include!("../../../minimal-ui-demo/demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

/// pixel rows a DMA transfer: CHUNK_ROWS in the environment at build time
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

const ROWS: u16 = if cfg!(feature = "full") {
    30
} else if cfg!(feature = "rows2") {
    2
} else {
    1
};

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
        if cfg!(feature = "nospi") {
            return Ok(());
        }
        self.spi.transaction(ops)
    }
}

unsafe extern "C" {
    /// the stack of core 0: from its top, _stack_start_cpu0, down to
    /// _stack_end_cpu0 (esp-hal's linker script)
    static _stack_start_cpu0: u32;
    static _stack_end_cpu0: u32;
}

/// The stack painted, from its end to below the stack in use: for its
/// high-water mark (feature stack).
#[inline(always)]
fn paint_stack() {
    // the stack in use: below a local of this frame (no inline assembly
    // on Xtensa in this toolchain)
    let here = 0u32;
    let sp = core::hint::black_box(&here) as *const u32 as usize;
    let mut p = &raw const _stack_end_cpu0 as usize;
    while p < sp - 256 {
        unsafe { core::ptr::write_volatile(p as *mut u32, 0xAAAA_AAAA) };
        p += 4;
    }
}

/// The most stack used since the painting, in bytes.
fn stack_used() -> usize {
    let top = &raw const _stack_start_cpu0 as usize;
    let mut p = &raw const _stack_end_cpu0 as usize;
    while p < top && unsafe { core::ptr::read_volatile(p as *const u32) } == 0xAAAA_AAAA {
        p += 4;
    }
    top - p
}

/// The stack pointer in run(), before the menu's first update: the calls of
/// the main loop go below it, the menu's the deepest (feature stack).
static MENU_BASE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// The stack pointer of the caller, nearly: the address of a local of a
/// function never inlined, whose frame lies just below the caller's (no
/// inline assembly on Xtensa in this toolchain).
#[inline(never)]
fn sp_here() -> usize {
    let here = 0u32;
    core::hint::black_box(&here) as *const u32 as usize
}

/// The most stack used below MENU_BASE: what the menu needs of the stack
/// (update, console and its printing), at most a little more.
fn menu_stack_used() -> usize {
    let top = &raw const _stack_start_cpu0 as usize;
    stack_used().saturating_sub(top - MENU_BASE.load(core::sync::atomic::Ordering::Relaxed))
}

#[main]
fn main() -> ! {
    if cfg!(feature = "stack") {
        paint_stack();
    }
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz));
    let delay = Delay::new();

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
    let mut backlight = ledc.channel(channel::Number::Channel0, p.GPIO4);
    backlight.configure(channel::config::Config { timer: &lstimer, duty_pct: 50, drive_mode: DriveMode::PushPull }).unwrap();

    // reset the panel
    let mut rst = Output::new(p.GPIO22, PinLevel::High, OutputConfig::default());
    rst.set_low();
    delay.delay_millis(10);
    rst.set_high();
    delay.delay_millis(120);

    let uart = Uart::new(p.UART0, UartConfig::default().with_baudrate(115200)).unwrap().with_rx(p.GPIO3).with_tx(p.GPIO1);
    let spi = Spi::new(p.SPI3, SpiConfig::default().with_frequency(Rate::from_mhz(40)).with_mode(Mode::_0))
        .unwrap()
        .with_sck(p.GPIO18)
        .with_mosi(p.GPIO23);

    if cfg!(feature = "bench") {
        bench();
    }
    let mut bitmap = [0u8; buffer_len(240, ROWS)];
    let mut map = [0u8; map_len(240, ROWS)];
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };

    if cfg!(feature = "blocking") {
        let cs = Output::new(p.GPIO19, PinLevel::High, OutputConfig::default());
        let dev = embedded_hal_bus::spi::ExclusiveDevice::new(spi, cs, Delay::new()).unwrap();
        let dc = Dc(Output::new(p.GPIO21, PinLevel::Low, OutputConfig::default()));
        let mut tx = [0u8; tx_len::<Rgb444>(240)];
        println!(
            "minimal-ui: blocking bus; bitmap {} + tile map {} + transmit {} = {} bytes",
            mem.bitmap.len(),
            mem.map.len(),
            tx.len(),
            mem.bitmap.len() + mem.map.len() + tx.len()
        );
        let vram = (size_of_val(mem.bitmap) + size_of_val(mem.map) + size_of_val(&tx)) as u32;
        let bus = SpiBus::new(Stream { spi: dev, pixels: false }, dc, &mut tx);
        run(bus, mem, uart, vram)
    } else {
        // CS held low: the only device on the bus
        let _cs = Output::new(p.GPIO19, PinLevel::Low, OutputConfig::default());
        let dc = Output::new(p.GPIO21, PinLevel::Low, OutputConfig::default());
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
        let bus = dma_bus::DmaBus::new(spi.with_dma(p.DMA_SPI3), dc, a, b, cmd, CHUNK_ROWS);
        run(bus, mem, uart, vram)
    }
}

/// The demo on the bus: the keys of the console, an update each.
fn run<B: Bus>(bus: B, mem: Memory, mut uart: Uart<'_, esp_hal::Blocking>, vram: u32) -> ! {
    let mut display = Display::new(bus, Panel::P240X280_FLIP, Rgb444);
    let mut d = Delay::new();
    display.init(ST7789_ADAFRUIT, &mut d).unwrap();
    display.on(&mut d).unwrap();
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    if cfg!(feature = "stack") {
        MENU_BASE.store(sp_here(), core::sync::atomic::Ordering::Relaxed);
        println!("menu: Menu {} bytes", core::mem::size_of_val(&menu));
    }
    let mut shown = 0;
    let mut n = 0u32;

    // after an update or a line: a new language, when the option is no
    // longer edited: the menu starts again in the other language, as menu.c
    // of mui_2bpp
    let mut react = |menu: &mut Menu<Demo, B>, state: &mut Demo| {
        if !menu.editing() && state.language != shown {
            shown = state.language;
            menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
            menu.update(Event::Refresh, state).unwrap();
        }
    };

    let t = Instant::now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", t.elapsed().as_micros() as u32);
    let mut dark = false;
    loop {
        let mut b = [0u8; 1];
        if !uart.read_ready() || uart.read(&mut b).unwrap_or(0) == 0 {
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
            react(&mut menu, &mut state);
        }
        n += 1;
        done(n, core::str::from_utf8(&b).unwrap_or("?"), t.elapsed().as_micros() as u32);
    }
}

/// The answers of the console, on UART0.
struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        print!("{s}");
        Ok(())
    }
}

/// The colour expansion of a whole screen alone: 240 pixel rows of a
/// bitmap with all four codes, the tile map of the zones, the light theme;
/// the inputs hidden from the compiler (black_box), as in the menu. The
/// expansion of the crate (the table of a palette computed when it changes)
/// against a table of all palettes in flash, made here for the comparison.
fn bench() {
    use core::hint::black_box;
    use minimal_ui::clut::{color, expand_row_444, Clut};
    use minimal_ui::screen::get_nibble;
    let mut bitmap = [0u8; buffer_len(240, 30)];
    for (i, b) in bitmap.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(37);
    }
    let mut map = [0u8; map_len(240, 30)];
    {
        // the zones over all tile rows; the bitmap untouched
        let c = minimal_ui::canvas::Canvas::new(&mut bitmap, &SCREEN, 0, 0, 30);
        minimal_ui::roles::reset_map(&mut map, &c);
    }
    let mut tx = [0u8; tx_len::<Rgb444>(240)];
    let stride = SCREEN.stride_bytes();

    const fn flash_table(clut: &Clut) -> [[u8; 24]; 16] {
        let mut t = [[0u8; 24]; 16];
        let mut p = 0;
        while p < 16 {
            let mut c = 0;
            while c < 4 {
                let v = color(&clut[p], c as u8) & 0x0FFF;
                t[p][c] = (v >> 4) as u8;
                t[p][20 + c] = v as u8;
                let mut d = 0;
                while d < 4 {
                    let w = color(&clut[p], d as u8) & 0x0FFF;
                    t[p][4 + (c << 2 | d)] = ((v & 0x0F) << 4 | w >> 8) as u8;
                    d += 1;
                }
                c += 1;
            }
            p += 1;
        }
        t
    }
    static FLASH: [[u8; 24]; 16] = flash_table(&minimal_ui::default_theme::LIGHT_444);
    #[inline(never)]
    fn expand_flash(row: &[u8], map: &[u8], table: &[[u8; 24]; 16], tr: u16, out: &mut [u8]) -> usize {
        let mut pos = 0;
        for t in 0..30usize {
            let p = &table[get_nibble(map, tr as usize * 30 + t) as usize];
            for &b in &row[2 * t..2 * t + 2] {
                for n in [b >> 4, b & 0x0F] {
                    let n = n as usize;
                    out[pos] = p[n >> 2];
                    out[pos + 1] = p[4 + n];
                    out[pos + 2] = p[20 + (n & 3)];
                    pos += 3;
                }
            }
        }
        pos
    }

    for round in 0..2 {
        let clut = black_box(&minimal_ui::default_theme::LIGHT_444);
        let t = Instant::now();
        for tr in 0..30u16 {
            for r in 0..8 {
                let start = (tr as usize * 8 + r) * stride;
                let n = expand_row_444(black_box(&bitmap[start..start + stride]), black_box(&map), tr as usize * SCREEN.tile_cols() as usize, clut, &mut tx);
                black_box(&tx[..n]);
            }
        }
        println!("bench {round}: the colours of a whole screen, the table of a palette: {} us", t.elapsed().as_micros());
        let table = black_box(&FLASH);
        let t = Instant::now();
        for tr in 0..30u16 {
            for r in 0..8 {
                let start = (tr as usize * 8 + r) * stride;
                let n = expand_flash(black_box(&bitmap[start..start + stride]), black_box(&map), table, tr, &mut tx);
                black_box(&tx[..n]);
            }
        }
        println!("bench {round}: the colours of a whole screen, a table in flash: {} us", t.elapsed().as_micros());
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
