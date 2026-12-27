// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on a PY32F030F28P6TU board (Cortex-M0+, 48 MHz, 64 KB flash,
//! 8 KB RAM) with a P169H002-CTP panel (ST7789V 240x280, CST816T touch):
//! the demo menu of mui_2bpp, the forms of minimal-ui-demo/demo/forms.rs, on the
//! whole panel. A bitmap of one tile row. py32f0xx-hal.
//!
//! The board (its schematic): SPI1 SCK PA5 (via 33 ohm), MOSI PA7, CS PA4,
//! DC PA3, RST PA12; backlight PA2 (through Q1, high is on). Touch: I2C on
//! PA0 SCL, PA1 SDA (not I2C pins: bit-banged), its INT on PB5 (a wire;
//! PB6 until 2026-11-22). R9, PA2 to Q1's base, 1 kOhm (100 Ohm before).
//! The console: USART1, TX PB6, RX PB7 (AF0), 115200 baud, 8N1, e.g. to a
//! USB serial adapter. Until 2026-11-22 RTT over SWD: 1.2 KB of buffers,
//! openocd, and long output such as `mui v` lost at its poll; dropped.
//!
//! The clocks: HSI 24 MHz, PLL x2 = 48 MHz, one flash wait state; SPI1 at 24
//! MHz (/2). SysTick: a 1 ms tick, the clock of the timings.
//!
//! The console, a character a key, not echoed: n p s u d h r next, prev,
//! select, up, down, home, refresh; 1, 2 the status changes of the demo; t
//! the theme, dark and light in turn; v the screen as braille (feature
//! view), i as a PNM picture (feature image); other characters ignored.
//! After each key "done N K: US us". With the
//! feature stream the bytes to the ST7789 too, for tools/board_check.py.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{entry, exception};
use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{ErrorType as PinErrorType, OutputPin};
use embedded_hal::spi::{ErrorType, Operation, SpiDevice};
use panic_halt as _;
use py32f0xx_hal as hal;
#[cfg(not(feature = "bitbang"))]
use hal::gpio::{Alternate, AF0};
use hal::pac;
use hal::prelude::*;
use hal::rcc::HSIFreq;
#[cfg(not(feature = "bitbang"))]
use hal::spi::{Mode, Phase, Polarity};

/// the fonts of the demo's forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    pub use ICON_FONT as ICONS_24;
}

use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Action, App, Bus, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};

include!("../../../minimal-ui-demo/demo/forms.rs");

/// the whole panel, 240 x 280: the demo's screen (demo/forms.rs), Back at
/// the bottom
const DEMO_HEIGHT: u16 = 280;
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

/// the core clock
const HZ: u32 = 48_000_000;

/// The touch INT on PB5: high, low pulses while touched (checked
/// 2026-11-27; from 2026-11-22 low for good after the rework, then
/// disregarded). false: the touch chip not read, the menu and the console
/// run on.
const TOUCH_INT: bool = true;

/// The console: USART1, both ways.
static mut TX: Option<hal::serial::Tx<pac::USART1>> = None;
static mut RX: Option<hal::serial::Rx<pac::USART1>> = None;

struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // the only user of the console: the main loop, one thread
        #[allow(static_mut_refs)]
        if let Some(t) = unsafe { TX.as_mut() } {
            // blocking, a byte at a time: at 115200 baud 87 us a byte
            let _ = t.write_str(s);
        }
        Ok(())
    }
}

fn console_read() -> Option<u8> {
    #[allow(static_mut_refs)]
    unsafe { RX.as_mut() }?.read().ok()
}

macro_rules! println {
    ($($t:tt)*) => {{ let _ = writeln!(crate::Console, $($t)*); }};
}
macro_rules! print {
    ($($t:tt)*) => {{ let _ = write!(crate::Console, $($t)*); }};
}

#[macro_use]
mod say;
use say::Say;

mod stream;
use stream::show;
mod i2c;
mod dma_bus;

/// pixel rows per DMA transfer
const CHUNK_ROWS: usize = 1;

/// The touch panel as navigation (touch-nav), as on the AT32F405, the same
/// panel: 240 x 280, margins 14 and 6 px; the back swipe from x < 28, 96
/// px to the right; dead zone 25 px. Position mode: a step per notch
/// crossed, no repeat, no time: vertically every 32 px (a menu row),
/// horizontally 24, 16, 16, 12 px; hysteresis 4 px.
const NAV: touch_nav::Config = touch_nav::Config {
    width: 240,
    height: 280,
    margin_x: 14,
    margin_y: 6,
    // the first notch at the edge of the dead zone: steps every 24 pixels
    // from touch-down, the same for the focus (vertical) and the values
    // (horizontal); the speed of the values is the board's
    dead_zone: 24,
    repeat: false,
    notches_x: [24; 6],
    notches_y: [24; 6],
    hysteresis: 4,
    ..touch_nav::Config::DEFAULT
};

/// The chip of the touch panel on the console, without core::fmt.
impl Say for cst816t::Chip {
    fn say(self) {
        use cst816t::Chip;
        match self {
            Chip::Cst716 => "Cst716".say(),
            Chip::Cst816S => "Cst816S".say(),
            Chip::Cst816T => "Cst816T".say(),
            Chip::Cst816D => "Cst816D".say(),
            Chip::Other(id) => say!("chip id ", id),
        }
    }
}

/// The name of a navigation, without core::fmt.
fn nav_name(nv: touch_nav::Nav) -> &'static str {
    use touch_nav::Nav;
    match nv {
        Nav::Select => "Select",
        Nav::Back => "Back",
        Nav::Next => "Next",
        Nav::Prev => "Prev",
        Nav::Inc => "Inc",
        Nav::Dec => "Dec",
    }
}

/// The step of a value by the speed of the drag (the time since the step
/// before, the panel reporting every 13.7 ms): a flick (1 or 2 reports) 5,
/// medium 2, slow 1; the first step of a drag (timed from the touch-down) 1.
fn speed(dt: u16, first: bool) -> u8 {
    match dt {
        _ if first => 1,
        0..35 => 5,
        35..70 => 2,
        _ => 1,
    }
}

/// milliseconds since the start, by SysTick
static MS: AtomicU32 = AtomicU32::new(0);

#[exception]
fn SysTick() {
    MS.store(MS.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
}

/// Microseconds since the start (wraps after 71 minutes).
fn now() -> u32 {
    loop {
        let ms = MS.load(Ordering::Relaxed);
        let cvr = cortex_m::peripheral::SYST::get_current();
        if MS.load(Ordering::Relaxed) == ms {
            return ms.wrapping_mul(1000) + (HZ / 1000 - 1 - cvr) / (HZ / 1_000_000);
        }
    }
}

fn us_since(t: u32) -> u32 {
    now().wrapping_sub(t)
}

/// Delays by SysTick's microseconds.
struct Delay;

impl DelayNs for Delay {
    fn delay_ns(&mut self, ns: u32) {
        let t = now();
        let us = ns.div_ceil(1000) + 1;
        while us_since(t) < us {}
    }
}

/// the level of DC, for the stream
static DC_HIGH: AtomicBool = AtomicBool::new(false);

/// The DC pin, its level noted.
struct Dc<P>(P);

impl<P: OutputPin> PinErrorType for Dc<P> {
    type Error = P::Error;
}

impl<P: OutputPin> OutputPin for Dc<P> {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        DC_HIGH.store(false, Ordering::Relaxed);
        self.0.set_low()
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        DC_HIGH.store(true, Ordering::Relaxed);
        self.0.set_high()
    }
}

/// The CS pin, high for at least a microsecond: the ST7789V needs 40 ns
/// (TCHW), and a shorter pulse kept the AT32F405's panel dark.
struct Cs<P>(P);

impl<P: OutputPin> PinErrorType for Cs<P> {
    type Error = P::Error;
}

impl<P: OutputPin> OutputPin for Cs<P> {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        cortex_m::asm::delay(HZ / 1_000_000);
        self.0.set_low()
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        self.0.set_high()
    }
}

/// The display lines toggled one at a time, high and low a second each, for
/// a meter at the FPC: DC PA3 (7), CS PA4 (8), SCK PA5 (9, through R7),
/// MOSI PA7 (10), RST PA12 (11). Forever (feature toggle).
fn toggle() -> ! {
    const A: usize = 0x5000_0000;
    let reg = |o: usize| (A + o) as *mut u32;
    let rd = |o: usize| unsafe { core::ptr::read_volatile(reg(o)) };
    let wr = |o: usize, v: u32| unsafe { core::ptr::write_volatile(reg(o), v) };
    let pin = |n: u32, high: bool| wr(0x18, if high { 1 << n } else { 1 << (n + 16) });
    let mode = |n: u32, m: u32| wr(0x00, (rd(0x00) & !(3 << (2 * n))) | m << (2 * n));
    let lines = [(3u32, "DC PA3", 7), (4, "CS PA4", 8), (5, "SCK PA5", 9), (7, "MOSI PA7", 10), (12, "RST PA12", 11)];
    for &(n, _, _) in &lines {
        mode(n, 1);
        pin(n, false);
    }
    let mut d = Delay;
    loop {
        for &(n, name, fpc) in &lines {
            say!("toggle: ", name, ", FPC pin ", fpc as u32, ": 3 x high, low\n");
            for _ in 0..3 {
                pin(n, true);
                d.delay_ms(1000);
                pin(n, false);
                d.delay_ms(1000);
            }
        }
    }
}

/// SPI by GPIO, mode 0, MSB first: MOSI set while SCK is low, the panel
/// samples on the rising edge (feature bitbang).
struct BitBang<C, D> {
    sck: C,
    mosi: D,
}

impl<C: OutputPin, D: OutputPin> embedded_hal::spi::ErrorType for BitBang<C, D> {
    type Error = core::convert::Infallible;
}

impl<C: OutputPin, D: OutputPin> embedded_hal::spi::SpiBus for BitBang<C, D> {
    fn read(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        for &w in words {
            for bit in (0..8).rev() {
                let _ = if w >> bit & 1 != 0 { self.mosi.set_high() } else { self.mosi.set_low() };
                cortex_m::asm::delay(8);
                let _ = self.sck.set_high();
                cortex_m::asm::delay(8);
                let _ = self.sck.set_low();
            }
        }
        Ok(())
    }
    fn transfer(&mut self, _: &mut [u8], w: &[u8]) -> Result<(), Self::Error> {
        self.write(w)
    }
    fn transfer_in_place(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// No CS: the pin held low elsewhere (feature cs-low).
struct NoCs;

impl PinErrorType for NoCs {
    type Error = core::convert::Infallible;
}

impl OutputPin for NoCs {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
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
    let dp = pac::Peripherals::take().unwrap();
    let mut cp = cortex_m::Peripherals::take().unwrap();
    let mut flash = dp.FLASH;
    // 48 MHz: HSI 24 MHz, PLL x2; one flash wait state (by the HAL)
    let mut rcc = dp.RCC.configure().hsi(HSIFreq::Freq24mhz).sysclk(48.MHz()).freeze(&mut flash);

    cp.SYST.set_clock_source(SystClkSource::Core);
    cp.SYST.set_reload(HZ / 1000 - 1);
    cp.SYST.clear_current();
    cp.SYST.enable_interrupt();
    cp.SYST.enable_counter();

    let gpioa = dp.GPIOA.split(&mut rcc);
    let gpiob = dp.GPIOB.split(&mut rcc);
    // the console
    {
        let pins = (gpiob.pb6.into_alternate_af0(), gpiob.pb7.into_alternate_af0());
        let (tx, rx) = dp.USART1.serial(pins, hal::time::Bps(115_200), &mut rcc).split();
        unsafe {
            TX = Some(tx);
            RX = Some(rx);
        }
    }
    println!();
    say!("minimal-ui: PY32F030, ", rcc.clocks.sysclk().raw() / 1_000_000, " MHz\n");

    // the backlight: 50%, TIM3 CH1 on PA2 (AF13), 20 kHz, through Q1
    let mut pwm = dp.TIM3.pwm_hz(gpioa.pa2.into_alternate_af13(), 20.kHz(), &mut rcc);
    let bl = pwm.channels();
    let half = bl.get_max_duty() / 2;
    bl.set_duty(half);
    bl.enable();

    // reset the panel
    let mut d = Delay;
    let mut rst = gpioa.pa12.into_push_pull_output();
    rst.set_high();
    d.delay_ms(1);
    rst.set_low();
    d.delay_ms(10);
    rst.set_high();
    d.delay_ms(120);
    if cfg!(feature = "toggle") {
        toggle();
    }

    #[cfg(not(feature = "bitbang"))]
    let spi = dp.SPI1.spi(
        (Some(gpioa.pa5.into_alternate_af0()), None::<hal::gpio::gpioa::PA6<Alternate<AF0>>>, Some(gpioa.pa7.into_alternate_af0())),
        Mode { polarity: Polarity::IdleLow, phase: Phase::CaptureOnFirstTransition },
        24.MHz(),
        &mut rcc,
    );
    #[cfg(feature = "bitbang")]
    let spi = BitBang { sck: gpioa.pa5.into_push_pull_output(), mosi: gpioa.pa7.into_push_pull_output() };
    #[cfg(feature = "bitbang")]
    println!("minimal-ui: SPI by GPIO");
    let mut cs = gpioa.pa4.into_push_pull_output();
    cs.set_high();
    #[cfg(not(feature = "cs-low"))]
    let dev = embedded_hal_bus::spi::ExclusiveDevice::new_no_delay(spi, Cs(cs)).unwrap();
    #[cfg(feature = "cs-low")]
    let dev = {
        cs.set_low();
        println!("minimal-ui: CS low for good");
        embedded_hal_bus::spi::ExclusiveDevice::new_no_delay(spi, NoCs).unwrap()
    };
    let dc = Dc(gpioa.pa3.into_push_pull_output());

    // I2C on PA0 SCL, PA1 SDA, by GPIO: these pins have no I2C. In a next
    // revision: move SCL/SDA to PF1/PF0 for the hardware I2C.
    let i2c = i2c::BitBangI2c::new(gpioa.pa0.into_open_drain_output(), gpioa.pa1.into_open_drain_output(), HZ);
    let int = gpiob.pb5.into_floating_input();
    let mut bitmap = [0u8; buffer_len(240, 1)];
    let mut map = [0u8; map_len(240, 1)];
    if cfg!(feature = "blocking") || cfg!(feature = "bitbang") {
        let mut tx = [0u8; tx_len::<Rgb444>(240)];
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
        run(bus, &mut bitmap, &mut map, i2c, int, vram)
    } else {
        // SPI1 as the HAL set it up, driven by the bus; CS and DC by their
        // registers
        let (_dev, _dc) = (dev, dc);
        // two in ping-pong (feature pingpong, the default): faster, 360
        // bytes more; one buffer (--no-default-features): the least RAM
        let mut a = [0u8; CHUNK_ROWS * dma_bus::ROW];
        let mut b = [0u8; if cfg!(feature = "pingpong") { CHUNK_ROWS * dma_bus::ROW } else { 0 }];
        say!(
            "minimal-ui: DMA bus, ",
            if b.is_empty() { 1u32 } else { 2 },
            " buffer(s) of ",
            CHUNK_ROWS,
            " pixel row; bitmap ",
            bitmap.len(),
            " + tile map ",
            map.len(),
            " + buffers ",
            a.len() + b.len(),
            " = ",
            bitmap.len() + map.len() + a.len() + b.len(),
            " bytes\n"
        );
        let vram = (size_of_val(&bitmap) + size_of_val(&map) + size_of_val(&a) + size_of_val(&b)) as u32;
        let bus = if b.is_empty() { dma_bus::DmaBus::single(&mut a, CHUNK_ROWS) } else { dma_bus::DmaBus::new(&mut a, &mut b, CHUNK_ROWS) };
        run(bus, &mut bitmap, &mut map, i2c, int, vram)
    }
}

/// The menu on a bus: the panel started, then the console and touch loop.
fn run<B: Bus>(bus: B, bitmap: &mut [u8], map: &mut [u8], mut i2c: impl embedded_hal::i2c::I2c, mut int: impl embedded_hal::digital::InputPin, vram: u32) -> !
where
    B::Error: core::fmt::Debug,
{
    let mut d = Delay;
    let mut display = Display::new(bus, Panel::P240X280_FLIP, Rgb444);
    // the start-up of the AT32F405 board (at32f405-app, LVGL's drivers), the
    // same panel: sleep in, software reset, sleep out, normal mode, MADCTL,
    // COLMOD RGB444; the panel settings; inversion on
    let madctl = display.panel.madctl;
    for (cmd, args, ms) in [
        (0x10u8, &[][..], 10u32),
        (0x01, &[], 200),
        (0x11, &[], 300),
        (0x13, &[], 0),
        (0x36, &[madctl][..], 0),
        (0x3A, &[0x03], 0),
    ] {
        display.bus.command(cmd, args).unwrap();
        d.delay_ms(ms);
    }
    for (cmd, args) in [
        (0xB7u8, &[0x44u8][..]),
        (0xBB, &[0x24]),
        (0xC3, &[0x13]),
        (0xD0, &[0xA4, 0xA1]),
        (0xE0, &[0xD0, 0x00, 0x02, 0x07, 0x0A, 0x28, 0x32, 0x44, 0x42, 0x06, 0x0E, 0x12, 0x14, 0x17]),
        (0xE1, &[0xD0, 0x00, 0x02, 0x07, 0x0A, 0x28, 0x31, 0x54, 0x47, 0x0E, 0x1C, 0x17, 0x1B, 0x1E]),
        (0x26, &[0x01]),
        (0x21, &[]),
    ] {
        display.bus.command(cmd, args).unwrap();
    }
    // all 240 x 320 of the panel memory black, then display on
    display.bus.command(0x2A, &[0, 0, 0, 239]).unwrap();
    display.bus.command(0x2B, &[0, 0, 0x01, 0x3F]).unwrap();
    display.bus.command(0x2C, &[]).unwrap();
    for _ in 0..320 {
        display.bus.buffer()[..360].fill(0);
        display.bus.send(360).unwrap();
    }
    display.bus.flush().unwrap();
    display.bus.command(0x29, &[]).unwrap();
    if cfg!(feature = "bench") {
        // the SPI alone: a whole screen, 280 pixel rows of 360 bytes
        let t = now();
        display.window(0, 239, 0, 279).unwrap();
        for _ in 0..280 {
            display.bus.buffer()[..360].fill(0);
            display.bus.send(360).unwrap();
        }
        display.bus.flush().unwrap();
        println!("bench: SPI, a whole screen: {} us", us_since(t));
    }
    let mem = Memory { bitmap, map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    if cfg!(feature = "bench") {
        MENU_BASE.store(cortex_m::register::msp::read() as usize, core::sync::atomic::Ordering::Relaxed);
        println!("menu: Menu {} bytes", core::mem::size_of_val(&menu));
    }
    let mut shown = 0;
    let mut n = 0u32;

    let t0 = now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", us_since(t0));

    // the touch panel: the CST816T on PA0 SCL / PA1 SDA by GPIO, its INT on
    // PB5 (a wire; R2 pulls it up)
    // (no reset line: the chip answers only while awake, within 2 s of a
    // touch; set up on the first INT pulse if not at once)
    let mut id = [0u8];
    let probe = embedded_hal::i2c::I2c::write_read(&mut i2c, 0x15, &[0xA7], &mut id);
    match probe {
        Ok(()) => say!("touch: chip id read ", id[0], "\n"),
        Err(_) => say!("touch: chip id not read\n"),
    }
    let mut panel = cst816t::Cst816t::new(i2c, cst816t::Config { width: 240, height: 280, ..cst816t::Config::DEFAULT });
    let mut ready = match panel.init() {
        Ok(chip) => {
            say!("touch: ", chip, ", firmware ", panel.firmware().unwrap_or(0), "\n");
            true
        }
        Err(_) => {
            say!("touch: no answer; again on the first touch\n");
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
    let mut dark = false;
    loop {
        // a report: on INT low, or every 60 ms while touched
        let pulse = TOUCH_INT && embedded_hal::digital::InputPin::is_low(&mut int).unwrap_or(false);
        if pulse && !ready {
            ready = match panel.init() {
                Ok(chip) => {
                    say!("touch: ", chip, ", firmware ", panel.firmware().unwrap_or(0), "\n");
                    true
                }
                Err(_) => {
                    say!("touch: no answer\n");
                    false
                }
            };
        }
        if pulse || (touched && us_since(last_read) >= 60_000) {
            last_read = now();
            if let Some(s) = panel.task(true) {
                let ms = (now() / 1000) as u16;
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
                    let t0 = now();
                    menu.update(ev, &mut state).unwrap();
                    if !menu.editing() && state.language != shown {
                        shown = state.language;
                        menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                        menu.update(Event::Refresh, &mut state).unwrap();
                    }
                    say!("done ", n, " touch ", nav_name(nv), " x", size, ": ", us_since(t0), " us\n");
                }
            }
            if pulse {
                // the pulse over before the next look
                while embedded_hal::digital::InputPin::is_low(&mut int).unwrap_or(false) {}
            }
            continue;
        }
        let Some(c) = console_read() else { continue };
        let t0 = now();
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
            // a new language, when the option is no longer edited: the
            // menu starts again in the other language, as menu.c
            if !menu.editing() && state.language != shown {
                shown = state.language;
                menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                menu.update(Event::Refresh, &mut state).unwrap();
            }
        }
        n += 1;
        done(n, core::str::from_utf8(&[c]).unwrap_or("?"), us_since(t0));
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
