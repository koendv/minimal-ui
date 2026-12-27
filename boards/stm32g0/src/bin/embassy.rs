// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The demo menu of main.rs in Embassy, the UI at low priority: the ui task
//! in the thread-mode executor; a task that cannot wait in an interrupt
//! executor at a higher priority, which preempts the UI. For single-core
//! parts. The crate stays synchronous: update() blocks the ui task while the
//! DMA sends, and the task at high priority runs meanwhile.
//!
//! - ticker, high priority (CEC interrupt, unused here): every millisecond,
//!   the application's task that cannot wait; its worst lateness after each
//!   key. With the feature ticker-low it runs in thread mode, beside the
//!   UI, for comparison.
//! - console, thread mode: reads the console, a character a key, sends the
//!   keys to the ui task by a channel.
//! - ui, thread mode: the only task that touches the menu; the keys as in
//!   main.rs: n p s u d h r, 1 2 the status, t the theme, v and i with the
//!   features view and image.
//!
//! The board, the pins and the console as main.rs; the bus by DMA. The
//! board check runs on it as on main.rs:
//! `cargo run --release --bin embassy --features stream`, then
//! tools/board_check.py.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

use core::fmt::Write as _;
use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::entry;
use embassy_executor::{Executor, InterruptExecutor};
use embassy_stm32::gpio::{Level as PinLevel, Output, OutputType, Speed};
use embassy_stm32::interrupt::{self, InterruptExt, Priority};
use embassy_stm32::rcc::{Pll, PllMul, PllPreDiv, PllRDiv, PllSource, Sysclk};
use embassy_stm32::spi::{self, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::usart::{self, BufferedUart, BufferedUartRx, BufferedUartTx};
use embassy_stm32::{bind_interrupts, peripherals};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Delay, Duration, Instant, Timer};
use panic_halt as _;
use static_cell::StaticCell;

#[path = "../dma_bus.rs"]
mod dma_bus;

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

/// pixel rows per DMA transfer: 1, as main.rs (measured at opt-level "z":
/// 2 rows 43.5-43.8 / 13.9-14.7 ms, 1 row 42.8-43.0 / 13.9-14.5 ms for a
/// whole screen / a focus move, the ticker at most 15 and 13 us late; the
/// two buffers 720 bytes, against 1,440 with 2 rows)
const CHUNK_ROWS: usize = 1;
/// the pixel format to the display
type Fmt = Rgb444;
/// the width of the screen (dma_bus.rs): the demo's, 240
pub const WIDTH: usize = 240;

bind_interrupts!(struct Irqs {
    USART2_LPUART2 => usart::BufferedInterruptHandler<peripherals::USART2>;
});

/// The console output: written by the thread-mode tasks only, which do not
/// preempt each other; not in a critical section, where the UART interrupt
/// could not empty its buffer.
static mut CONSOLE: Option<BufferedUartTx<'static>> = None;

struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        #[allow(static_mut_refs)]
        if let Some(tx) = unsafe { CONSOLE.as_mut() } {
            let _ = embedded_io::Write::write_all(tx, s.as_bytes());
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
#[path = "../say.rs"]
mod say;

#[path = "../stream.rs"]
mod stream;

/// the lines of the console, to the ui task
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
        // one writer: no compare-and-swap, which the M0+ lacks
        if late > LATE.load(Ordering::Relaxed) {
            LATE.store(late, Ordering::Relaxed);
        }
    }
}

/// The console, a character a key, to the ui task.
#[embassy_executor::task]
async fn console(mut rx: BufferedUartRx<'static>) {
    loop {
        let mut b = [0u8; 16];
        let Ok(n) = embedded_io_async::Read::read(&mut rx, &mut b).await else { continue };
        for &c in &b[..n] {
            KEYS.send(c).await;
        }
    }
}

type Display = minimal_ui::Display<dma_bus::DmaBus<'static>, Fmt>;

/// The menu: the only task that touches it.
#[embassy_executor::task]
async fn ui(mut display: Display, bitmap: &'static mut [u8], map: &'static mut [u8]) {
    display.init(ST7789_ADAFRUIT, &mut Delay).unwrap();
    display.on(&mut Delay).unwrap();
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

fn done(n: u32, name: &str, us: u32) {
    if cfg!(feature = "stream") {
        println!("f");
    }
    say!("done ", n, " ", name, ": ", us, " us; ticker late at most ", LATE.load(Ordering::Relaxed), " us\n");
}

static EXECUTOR_HIGH: InterruptExecutor = InterruptExecutor::new();
static EXECUTOR_LOW: StaticCell<Executor> = StaticCell::new();

/// The interrupt of the executor at high priority: CEC, unused here (the
/// vector table of cortex-m-rt takes the function by its name).
#[unsafe(no_mangle)]
extern "C" fn CEC() {
    unsafe { EXECUTOR_HIGH.on_interrupt() }
}

static BITMAP: StaticCell<[u8; buffer_len(240, 1)]> = StaticCell::new();
static MAP: StaticCell<[u8; map_len(240, 1)]> = StaticCell::new();
static BUF_A: StaticCell<[u8; CHUNK_ROWS * dma_bus::ROW]> = StaticCell::new();
static BUF_B: StaticCell<[u8; CHUNK_ROWS * dma_bus::ROW]> = StaticCell::new();
static TX: StaticCell<[u8; 256]> = StaticCell::new();
static RX: StaticCell<[u8; 64]> = StaticCell::new();

#[entry]
fn main() -> ! {
    // 64 MHz: HSI16, PLL x8 /2; the flash prefetch on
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
    embassy_stm32::pac::FLASH.acr().modify(|w| w.set_prften(true));

    let mut uc = usart::Config::default();
    uc.baudrate = 115200;
    let uart = BufferedUart::new(p.USART2, p.PA3, p.PA2, TX.init([0; 256]), RX.init([0; 64]), Irqs, uc).unwrap();
    let (tx, rx) = uart.split();
    unsafe { CONSOLE = Some(tx) };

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
    {
        let mut bl = pwm.ch1();
        bl.set_duty_cycle_percent(50);
        bl.enable();
    }
    core::mem::forget(pwm);

    // reset the panel
    let mut rst = Output::new(p.PB5, PinLevel::High, Speed::Low);
    rst.set_low();
    cortex_m::asm::delay(64_000 * 10);
    rst.set_high();
    cortex_m::asm::delay(64_000 * 120);
    core::mem::forget(rst);

    let mut sc = spi::Config::default();
    sc.frequency = Hertz::mhz(32);
    let spi = Spi::new_blocking_txonly(p.SPI1, p.PA5, p.PA7, sc);
    core::mem::forget(spi); // set up by embassy, driven by the bus
    // CS the bus's: high between transfers, as the panel needs
    let cs = Output::new(p.PB14, PinLevel::High, Speed::VeryHigh);
    let dc = Output::new(p.PB4, PinLevel::Low, Speed::VeryHigh);
    let bus = dma_bus::DmaBus::new(dc, cs, BUF_A.init([0; CHUNK_ROWS * dma_bus::ROW]), BUF_B.init([0; CHUNK_ROWS * dma_bus::ROW]), CHUNK_ROWS);
    let display = Display::new(bus, Panel::P240X280_FLIP, Fmt::default());
    say!("minimal-ui: Embassy, the UI at low priority; DMA bus, ", CHUNK_ROWS, " pixel rows per transfer\n");

    if !cfg!(feature = "ticker-low") {
        interrupt::CEC.set_priority(Priority::P1);
        EXECUTOR_HIGH.start(interrupt::CEC).spawn(ticker().unwrap());
    }
    let executor = EXECUTOR_LOW.init(Executor::new());
    executor.run(|s| {
        if cfg!(feature = "ticker-low") {
            s.spawn(ticker().unwrap());
        }
        s.spawn(console(rx).unwrap());
        s.spawn(ui(display, BITMAP.init([0; buffer_len(240, 1)]), MAP.init([0; map_len(240, 1)])).unwrap());
    })
}
