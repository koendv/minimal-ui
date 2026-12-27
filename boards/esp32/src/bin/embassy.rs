// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The demo menu of main.rs in Embassy, the UI on the second core: an
//! executor of its own on core 1 runs the ui task; the application's tasks
//! run on core 0. The crate stays synchronous: update() blocks the ui task
//! while the DMA sends; core 0 runs on meanwhile. esp-rtos runs the
//! executors (its main thread on core 0, a thread on core 1).
//!
//! - ticker, core 0: every millisecond, the application's task that cannot
//!   wait; its worst lateness after each key. With the feature same-core
//!   the UI runs on core 0 too, for comparison.
//! - console, core 0: reads the console, a character a key, sends the keys
//!   to the ui task by a channel.
//! - ui, core 1: the only task that touches the menu; the keys as in
//!   main.rs: n p s u d h r, 1 2 the status, t the theme, v and i with the
//!   features view and image.
//!
//! The board, the pins and the console as main.rs; the bus by DMA. The
//! board check runs on it as on main.rs.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

use core::sync::atomic::{AtomicU32, Ordering};
use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::dma_tx_buffer;
use esp_hal::gpio::{DriveMode, Level as PinLevel, Output, OutputConfig};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::system::Stack;
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::uart::{Config as UartConfig, Uart, UartRx};
use esp_println::{print, println};
use static_cell::{ConstStaticCell, StaticCell};

esp_bootloader_esp_idf::esp_app_desc!();

#[path = "../dma_bus.rs"]
mod dma_bus;
#[path = "../stream.rs"]
mod stream;

/// the fonts of the demo's forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    pub use ICON_FONT as ICONS_24;
}

use minimal_ui::screen::{buffer_len, map_len};
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::{Action, App, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, Ui, Width};

include!("../../../../minimal-ui-demo/demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

/// pixel rows per DMA transfer: 1, as main.rs (measured at opt-level "z",
/// the UI on core 1: 2 rows 29.6-29.7 / 8.9-9.1 ms, 1 row 30.6-30.7 /
/// 9.3-9.6 ms for a whole screen / a focus move, the ticker at most 172 us
/// late with either; the two buffers 720 bytes, against 1,440 with 2 rows)
const CHUNK_ROWS: usize = 1;

/// the keys of the console, a character each, to the ui task (from core 0
/// to core 1)
static KEYS: Channel<CriticalSectionRawMutex, u8, 16> = Channel::new();
/// the worst lateness of the ticker, microseconds
static LATE: AtomicU32 = AtomicU32::new(0);

/// The application's task that cannot wait: every millisecond.
#[embassy_executor::task]
async fn ticker() {
    let mut next = Instant::now();
    loop {
        next += Duration::from_millis(1);
        Timer::at(next).await;
        let late = Instant::now().saturating_duration_since(next).as_micros() as u32;
        LATE.fetch_max(late, Ordering::Relaxed);
    }
}

/// The console, a character a key, to the ui task.
#[embassy_executor::task]
async fn console(mut rx: UartRx<'static, esp_hal::Async>) {
    loop {
        let mut b = [0u8; 16];
        let Ok(n) = rx.read_async(&mut b).await else { continue };
        for &c in &b[..n] {
            KEYS.send(c).await;
        }
    }
}

type Display = minimal_ui::Display<dma_bus::DmaBus<'static>>;

/// The menu: the only task that touches it.
#[embassy_executor::task]
async fn ui(mut display: Display, bitmap: &'static mut [u8], map: &'static mut [u8]) {
    display.init(ST7789_ADAFRUIT, &mut Delay::new()).unwrap();
    display.on(&mut Delay::new()).unwrap();
    let vram = (size_of_val(bitmap) + size_of_val(map) + 2 * CHUNK_ROWS * dma_bus::ROW) as u32;
    let mem = Memory { bitmap, map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    let mut shown = 0;
    let mut n = 0u32;
    let mut dark = false;
    let t = Instant::now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", t.elapsed().as_micros() as u32);
    loop {
        let c = KEYS.receive().await;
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
            if !menu.editing() && state.language != shown {
                shown = state.language;
                menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                menu.update(Event::Refresh, &mut state).unwrap();
            }
        }
        n += 1;
        done(n, core::str::from_utf8(&[c]).unwrap_or("?"), t.elapsed().as_micros() as u32);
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

fn done(n: u32, name: &str, us: u32) {
    if cfg!(feature = "stream") {
        println!("f");
    }
    println!("done {n} {name}: {us} us; ticker late at most {} us", LATE.load(Ordering::Relaxed));
}

static STACK1: ConstStaticCell<Stack<16384>> = ConstStaticCell::new(Stack::new());
static EXECUTOR1: StaticCell<esp_rtos::embassy::Executor> = StaticCell::new();
static BITMAP: StaticCell<[u8; buffer_len(240, 1)]> = StaticCell::new();
static MAP: StaticCell<[u8; map_len(240, 1)]> = StaticCell::new();

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    // the backlight: LEDC, 50%
    let mut ledc = Ledc::new(p.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let lstimer = STATIC_TIMER.init(ledc.timer::<LowSpeed>(timer::Number::Timer0));
    lstimer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty10Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_khz(20),
        })
        .unwrap();
    let mut backlight = ledc.channel(channel::Number::Channel0, p.GPIO4); // stays on when dropped
    backlight.configure(channel::config::Config { timer: lstimer, duty_pct: 50, drive_mode: DriveMode::PushPull }).unwrap();

    // reset the panel
    let delay = Delay::new();
    let mut rst = Output::new(p.GPIO22, PinLevel::High, OutputConfig::default());
    rst.set_low();
    delay.delay_millis(10);
    rst.set_high();
    delay.delay_millis(120);

    let uart = Uart::new(p.UART0, UartConfig::default().with_baudrate(115200)).unwrap().with_rx(p.GPIO3).with_tx(p.GPIO1);
    let (rx, _tx) = uart.into_async().split();
    let spi = Spi::new(p.SPI3, SpiConfig::default().with_frequency(Rate::from_mhz(40)).with_mode(Mode::_0))
        .unwrap()
        .with_sck(p.GPIO18)
        .with_mosi(p.GPIO23);
    // CS held low: the only device on the bus
    let _cs = Output::new(p.GPIO19, PinLevel::Low, OutputConfig::default());
    let dc = Output::new(p.GPIO21, PinLevel::Low, OutputConfig::default());
    let a = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
    let b = dma_tx_buffer!(8 * dma_bus::ROW).unwrap();
    let cmd = dma_tx_buffer!(32).unwrap();
    let bus = dma_bus::DmaBus::new(spi.with_dma(p.DMA_SPI3), dc, a, b, cmd, CHUNK_ROWS);
    let display = Display::new(bus, Panel::P240X280_FLIP, Rgb444);
    let bitmap = BITMAP.init([0; buffer_len(240, 1)]);
    let map = MAP.init([0; map_len(240, 1)]);

    if cfg!(feature = "same-core") {
        println!("minimal-ui: Embassy, the UI on core 0 beside the ticker; DMA bus, {CHUNK_ROWS} pixel rows per transfer");
        spawner.spawn(ui(display, bitmap, map).unwrap());
    } else {
        println!("minimal-ui: Embassy, the UI on core 1; DMA bus, {CHUNK_ROWS} pixel rows per transfer");
        esp_rtos::start_second_core(p.CPU_CTRL, p.FROM_CPU_INTR1, STACK1.take(), move || {
            let executor = EXECUTOR1.init(esp_rtos::embassy::Executor::new());
            executor.run(|s| s.spawn(ui(display, bitmap, map).unwrap()));
        });
    }
    spawner.spawn(ticker().unwrap());
    spawner.spawn(console(rx).unwrap());
}

static STATIC_TIMER: StaticCell<esp_hal::ledc::timer::Timer<'static, LowSpeed>> = StaticCell::new();
