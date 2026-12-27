// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on the at32f405-app debugger board (AT32F405RCT7, Cortex-M4F,
//! 216 MHz, 96 KB RAM) with its ST7789 240x280 panel, a screen of 240x240
//! on it: the demo menu of mui_2bpp, the forms of minimal-ui-demo/demo/forms.rs,
//! as on the PC. A bitmap of one tile row; with the feature bpp8 or bpp4 the
//! menu at 8 or 4 bpp, a strip of STRIP pixel rows (in the environment at
//! build time, default 8). No HAL exists for the AT32F405:
//! the clocks, the pins, SPI3 and TMR1 by their registers (at32f4xx-pac).
//!
//! The board (at32f405-app, applications/pinout.h): SPI3 SCK PB12, MOSI
//! PB2 (mux 6), CS PD2, DC PC12, RST PF5, TOUCH_RST PF4 (held high),
//! backlight PA8 (TMR1 CH1, mux 1, PWM 50%). SPI3 at 27 MHz (APB1 108 MHz
//! / 4), as at32f405-app. The clocks as its board.c: the 12 MHz crystal,
//! PLL 72 / 1 / 4 = 216 MHz, APB1 / 2.
//!
//! As at32f405-app does it, found by measuring: CS high for a microsecond
//! between transfers (with CS held low, or pulsed for some 10 ns, the panel
//! stays dark); each byte a byte store, read back once received; the panel
//! started as LVGL's ST7789 driver does, with its panel settings.
//!
//! The console: USART1, PA9 TX, PA10 RX, 115200 (the console of
//! at32f405-app). A character a key, not echoed: n p s u d h r next,
//! prev, select, up, down, home, refresh; 1, 2 the status changes of the
//! demo; t the theme, dark and light in turn; v the screen as braille
//! (feature view), i as a PNM picture (feature image); other characters
//! ignored. After each key "done N K: US us". With the feature stream the
//! bytes to the ST7789 too, for tools/board_check.py.
//!
//! With the feature template: the template's user interface
//! (template/src/forms.rs) on its screen, the whole panel, 240 x 280, with a
//! status row of 24 pixels and 24-pixel icons, as the preview on the PC; 1,
//! 2 the battery low, full. At 2 bpp only.
//!
//! The feature picture: the oscilloscope example (tests/oscilloscope/
//! scope.rs) in place of the demo, at 8 or 4 bpp (bpp8, bpp4), the panel in
//! landscape, 280 x 240. The keys as above, without 1 and 2; g the picture
//! sent again (menu.dirty(), menu.send()). While running, a pass a frame when no key
//! came, and each second "fps N", the frames a second, also shown beside
//! the graph. The touch as for the demo, in the panel's portrait axes.

#![no_std]
#![no_main]
#![allow(dead_code)] // the demo has two user interfaces and more texts than the board shows

use at32f4xx_pac::at32f405 as pac;
use core::fmt::Write as _;
use cortex_m_rt::entry;
use panic_halt as _;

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

#[cfg(all(feature = "template", any(feature = "bpp4", feature = "bpp8", feature = "picture")))]
compile_error!("the template at 2 bpp only, without the picture");

/// the width of the screen: 240, the oscilloscope's 280 (landscape)
pub const WIDTH: usize = if cfg!(feature = "picture") { 280 } else { 240 };

/// the panel: the whole 240 x 280, or with the feature picture turned to
/// landscape, 280 x 240
#[cfg(not(feature = "picture"))]
const PANEL: Panel = Panel::P240X280_FLIP;
#[cfg(feature = "picture")]
const PANEL: Panel = Panel::new(&minimal_ui::display::ST7789, 240, 280, 0, 20, minimal_ui::Orientation::Rot90);

/// the menu of the board, at its depth
type BoardMenu<'a, A, B> = Menu<'a, A, B, Rgb444, BPP, WIDTH, STRIP>;

/// the fonts of the forms, by build.rs
mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    #[cfg(not(any(feature = "template", feature = "picture")))]
    pub use ICON_FONT as ICONS_24;
    // the icons of the oscilloscope's Ui, none shown
    #[cfg(feature = "picture")]
    pub use ICON_FONT as ICONS_20;
}

use minimal_ui::screen::{buffer_len, map_len};
#[cfg(feature = "blocking")]
use minimal_ui::screen::tx_len;
use minimal_ui::{Bus, Display, Event, Memory, Menu, Panel, Rgb444};
// the template's forms import these themselves
#[cfg(not(any(feature = "template", feature = "picture")))]
use minimal_ui::{Action, App, Edit, Font, Form, Item, Ui, Width};
#[cfg(feature = "picture")]
use minimal_draw::line::Line;
#[cfg(feature = "picture")]
use minimal_ui::{App, Dirty, Edit, Field, Font, Form, Frame, Item, Screen, Ui, ink};

#[cfg(not(any(feature = "template", feature = "picture")))]
include!("../../../minimal-ui-demo/demo/forms.rs");
// the oscilloscope example, 280 x 240 (its SCREEN)
#[cfg(feature = "picture")]
include!("../../../tests/oscilloscope/scope.rs");
#[cfg(feature = "picture")]
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));
#[cfg(feature = "template")]
include!("../../../template/src/forms.rs");

/// the whole panel, 240 x 280: the demo's screen (demo/forms.rs), Back at
/// the bottom
#[cfg(not(any(feature = "template", feature = "picture")))]
const DEMO_HEIGHT: u16 = 280;
#[cfg(not(any(feature = "template", feature = "picture")))]
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
#[cfg(not(any(feature = "template", feature = "picture")))]
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

/// the template's screen, as its preview: the whole panel, 240 x 280, the
/// status row and the back zone 24 pixels, the title 32, six content rows
#[cfg(feature = "template")]
static SCREEN: minimal_ui::Screen = minimal_ui::Screen { width_px: 240, height_px: 280, status_tile_rows: 3, title_tile_rows: 4, back_tile_rows: 3 };
#[cfg(feature = "template")]
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// The demo: a new language, when the option is no longer edited: the menu
/// starts again in the other language, as menu.c.
#[cfg(not(any(feature = "template", feature = "picture")))]
fn follow<B: Bus>(menu: &mut BoardMenu<'_, Demo, B>, state: &mut Demo, shown: &mut u8) {
    if !menu.editing() && state.language != *shown {
        *shown = state.language;
        menu.set_ui(if *shown == 0 { &UI_EN } else { &UI_ZH });
        menu.update(Event::Refresh, state).unwrap();
    }
}
/// The template: one language.
#[cfg(feature = "template")]
fn follow<B: Bus>(_menu: &mut BoardMenu<'_, State, B>, _state: &mut State, _shown: &mut u8) {}

/// The oscilloscope: one language; the picture sent again after a change,
/// by a key or a touch.
#[cfg(feature = "picture")]
fn follow<B: Bus>(menu: &mut BoardMenu<'_, Scope, B>, state: &mut Scope, _shown: &mut u8) {
    if state.stale {
        state.stale = false;
        let (lo, hi) = state.rows();
        menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), state);
        menu.send(state).unwrap();
    }
}

/// `status 1`, `status 2`: the demo's status changes.
#[cfg(not(any(feature = "template", feature = "picture")))]
fn set_status(state: &mut Demo, first: bool) {
    state.status = if first { [1, 2, 0, 1, 1] } else { [8, 2, 0, 1, 0] };
}
/// `status 1`, `status 2`: the battery low, full.
#[cfg(feature = "template")]
fn set_status(state: &mut State, first: bool) {
    state.battery = if first { 1 } else { 7 };
}

/// the core clock
const HZ: u32 = 216_000_000;

/// The console: USART1, PA9 TX, PA10 RX, 115200, polled.
fn usart1() -> &'static pac::usart1::RegisterBlock {
    unsafe { &*pac::USART1::ptr() }
}

struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let u = usart1();
        for &b in s.as_bytes() {
            while u.sts().read().tdbe().bit_is_clear() {}
            u.dt().write(|w| unsafe { w.bits(b as _) });
        }
        Ok(())
    }
}

/// A byte from the console, if one came.
fn console_read() -> Option<u8> {
    let u = usart1();
    let st = u.sts().read();
    if st.roerr().bit_is_set() {
        let _ = u.dt().read();
    }
    if st.rdbf().bit_is_set() { Some(u.dt().read().bits() as u8) } else { None }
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
mod touch;

/// the panel for touch-nav: the P169H002-CTP, 240 x 280, the margins a
/// finger cannot reach measured twice on it (x reached 6..16 and 228..233,
/// y 1..6 and 272..278); the back swipe from x < 28, 96 px to the right. Tuned on
/// the board, calmer than touch_nav.c's defaults (1.3-inch panel): dead
/// zone 25 px (15). Position mode: a step per notch crossed, no repeat, no
/// time: vertically a notch every 32 px (a menu row), horizontally 24, 16,
/// 16, 12 px (short travel from the middle); hysteresis 4 px. With the
/// feature picture the panel in landscape, 280 x 240, the margins swapped.
const NAV: touch_nav::Config = touch_nav::Config {
    width: WIDTH as i16,
    height: if cfg!(feature = "picture") { 240 } else { 280 },
    margin_x: if cfg!(feature = "picture") { 6 } else { 14 },
    margin_y: if cfg!(feature = "picture") { 14 } else { 6 },
    // the first notch at the edge of the dead zone: steps every 24 pixels
    // from touch-down
    dead_zone: 24,
    repeat: false,
    notches_x: [24; 6],
    // the same for the focus (vertical) and the values (horizontal); the
    // speed of the values is the board's
    notches_y: [24; 6],
    hysteresis: 4,
    ..touch_nav::Config::DEFAULT
};
mod dma_bus;

/// pixel rows per DMA transfer: 1 (measured: 2 rows 32.9 / 7.8 ms, 1 row
/// 33.5 / 8.1 ms for a whole screen / a focus move; the two buffers 720
/// bytes, against 1,440 with 2 rows)
const CHUNK_ROWS: usize = 1;

/// 216 MHz from the 12 MHz crystal, as board.c of at32f405-app.
fn clocks(dp: &pac::Peripherals) {
    let crm = &dp.CRM;
    // flash wait cycles for 216 MHz
    // 6 wait cycles and the prefetch, as at32f405-app (PSR 0x1F6)
    dp.FLASH.psr().write(|w| unsafe { w.bits(0x1F6) });
    // the LDO at 1.3 V (code 3)
    crm.apb1en().modify(|_, w| w.pwc().set_bit());
    dp.PWC.ldoov().modify(|r, w| unsafe { w.bits((r.bits() & !3) | 3) });
    // the crystal
    crm.ctrl().modify(|_, w| w.hexten().set_bit());
    while crm.ctrl().read().hextstbl().bit_is_clear() {}
    // PLL: source HEXT, ms 1, ns 72, fp 4 (code 2): 12 MHz * 72 / 4
    crm.pllcfg().modify(|r, w| unsafe {
        w.bits((r.bits() & !(0xF | 0x1FF << 6 | 0xF << 16 | 1 << 30)) | 1 | 72 << 6 | 2 << 16 | 1 << 30)
    });
    crm.ctrl().modify(|_, w| w.pllen().set_bit());
    while crm.ctrl().read().pllstbl().bit_is_clear() {}
    // AHB / 1, APB2 / 1, APB1 / 2 (code 4)
    crm.cfg().modify(|r, w| unsafe { w.bits((r.bits() & !(0xF << 4 | 7 << 10 | 7 << 13)) | 4 << 10) });
    // to the PLL, by auto step
    crm.misc2().modify(|r, w| unsafe { w.bits(r.bits() | 3 << 4) });
    crm.cfg().modify(|r, w| unsafe { w.bits((r.bits() & !3) | 2) });
    while (crm.cfg().read().bits() >> 2) & 3 != 2 {}
    crm.misc2().modify(|r, w| unsafe { w.bits(r.bits() & !(3 << 4)) });
}

/// A pin of a GPIO port: output push-pull, or a mux function; strong drive.
pub(crate) fn pin(port: *const pac::gpioa::RegisterBlock, n: u32, mux: Option<u32>) {
    let g = unsafe { &*port };
    let mode = if mux.is_some() { 2 } else { 1 };
    g.cfgr().modify(|r, w| unsafe { w.bits((r.bits() & !(3 << (2 * n))) | mode << (2 * n)) });
    g.omode().modify(|r, w| unsafe { w.bits(r.bits() & !(1 << n)) });
    g.odrvr().modify(|r, w| unsafe { w.bits((r.bits() & !(3 << (2 * n))) | 1 << (2 * n)) });
    if let Some(m) = mux {
        if n < 8 {
            g.muxl().modify(|r, w| unsafe { w.bits((r.bits() & !(0xF << (4 * n))) | m << (4 * n)) });
        } else {
            let k = n - 8;
            g.muxh().modify(|r, w| unsafe { w.bits((r.bits() & !(0xF << (4 * k))) | m << (4 * k)) });
        }
    }
}

pub(crate) fn set(port: *const pac::gpioa::RegisterBlock, n: u32, high: bool) {
    let g = unsafe { &*port };
    if high {
        g.scr().write(|w| unsafe { w.bits(1 << n) });
    } else {
        g.clr().write(|w| unsafe { w.bits(1 << n) });
    }
}

const GPIOA: *const pac::gpioa::RegisterBlock = pac::GPIOA::ptr();
pub(crate) const GPIOB: *const pac::gpioa::RegisterBlock = pac::GPIOB::ptr() as _;
pub(crate) const GPIOC: *const pac::gpioa::RegisterBlock = pac::GPIOC::ptr() as _;
const GPIOD: *const pac::gpioa::RegisterBlock = pac::GPIOD::ptr() as _;
pub(crate) const GPIOF: *const pac::gpioa::RegisterBlock = pac::GPIOF::ptr() as _;

/// the DC pin, PC12; CS, PD2
const DC: (*const pac::gpioa::RegisterBlock, u32) = (GPIOC, 12);
const CS: (*const pac::gpioa::RegisterBlock, u32) = (GPIOD, 2);

/// The blocking bus on SPI3: a byte into the transmit buffer when it is
/// empty; before DC changes, until the last bit is out.
struct SpiBus<'a> {
    tx: &'a mut [u8],
    pixels: bool,
}

#[derive(Debug)]
struct BusError;

fn spi3() -> &'static pac::spi1::RegisterBlock {
    unsafe { &*pac::SPI3::ptr() }
}

/// Bytes out, as at32f405-app (RT-Thread's driver): each byte written,
/// then read back once received. Writing without reading stops this SPI
/// after its first bytes (receive overrun): measured, the pins stay still.
fn spi_write(b: &[u8]) {
    let s = spi3();
    // the receive register as DMA's transfers left it: emptied
    unsafe { core::ptr::read_volatile(s.dt().as_ptr()) };
    let _ = s.sts().read();
    for &x in b {
        while s.sts().read().tdbe().bit_is_clear() {}
        // an 8-bit store, as the DMA of at32f405-app writes it (peripheral
        // width 8 bits)
        unsafe { core::ptr::write_volatile(s.dt().as_ptr() as *mut u8, x) };
        while s.sts().read().rdbf().bit_is_clear() {}
        unsafe { core::ptr::read_volatile(s.dt().as_ptr()) };
    }
}

/// Until the last byte is out, before DC or CS changes. A byte written
/// to an idle SPI moves to the shift register at once: the transmit buffer
/// is empty at once, and busy may not be set yet when read. So after
/// "empty", a byte time (8 SPI clocks, 4 AHB cycles each at / 4: 32 cycles;
/// 128 to spare), then until not busy.
fn spi_drain() {
    let s = spi3();
    while s.sts().read().tdbe().bit_is_clear() {}
    cortex_m::asm::delay(128);
    while s.sts().read().bf().bit_is_set() {}
}

impl Bus for SpiBus<'_> {
    type Error = BusError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), BusError> {
        // CS high between transfers, as RT-Thread's driver on at32f405-app:
        // the pixels before end, CS high for a microsecond (a pulse of two
        // GPIO writes, some 10 ns, the panel does not see), then low for
        // the command and its arguments, then high again
        spi_drain();
        set(CS.0, CS.1, true);
        cortex_m::asm::delay(HZ / 1_000_000);
        set(CS.0, CS.1, false);
        self.pixels = cmd == 0x2C;
        if cfg!(feature = "stream") {
            show(false, false, &[cmd]);
        }
        set(DC.0, DC.1, false);
        spi_write(&[cmd]);
        spi_drain();
        set(DC.0, DC.1, true);
        if !args.is_empty() {
            if cfg!(feature = "stream") {
                show(true, false, args);
            }
            spi_write(args);
        }
        // after RAMWR CS stays low for the pixels; after others, high
        if !self.pixels {
            spi_drain();
            set(CS.0, CS.1, true);
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        self.tx
    }

    fn send(&mut self, n: usize) -> Result<(), BusError> {
        if cfg!(feature = "stream") {
            show(true, self.pixels, &self.tx[..n]);
        }
        spi_write(&self.tx[..n]);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), BusError> {
        spi_drain();
        set(CS.0, CS.1, true);
        Ok(())
    }
}

struct Delay;

/// By TMR2, in microseconds: cortex_m::asm::delay() takes some three
/// times its cycles here (the flash wait states).
impl embedded_hal::delay::DelayNs for Delay {
    fn delay_ns(&mut self, ns: u32) {
        let t = now();
        let us = ns.div_ceil(1000);
        while us_since(t) < us {}
    }
}

/// Microseconds, by TMR2 counting at 1 MHz, 32 bits. Not the cycle
/// counter: a debug probe clears DEMCR when it detaches, and stops it.
fn now() -> u32 {
    unsafe { &*pac::TMR2::ptr() }.cval().read().bits()
}

fn us_since(t: u32) -> u32 {
    now().wrapping_sub(t)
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
    clocks(&dp);

    let crm = &dp.CRM;
    crm.ahben1().modify(|_, w| w.gpioa().set_bit().gpiob().set_bit().gpioc().set_bit().gpiod().set_bit().gpiof().set_bit().dma1().set_bit());
    crm.apb1en().modify(|_, w| w.spi3().set_bit().tmr2().set_bit());
    // TMR2: 1 MHz from its 216 MHz (APB1 108 MHz, timers twice that),
    // 32 bits (plus mode)
    let t2 = unsafe { &*pac::TMR2::ptr() };
    // plus mode first: the period register takes 32 bits only then
    t2.ctrl1().write(|w| unsafe { w.bits(1 << 10) });
    t2.div().write(|w| unsafe { w.bits((HZ / 1_000_000 - 1) as u16) });
    t2.pr().write(|w| unsafe { w.bits(u32::MAX) });
    t2.swevt().write(|w| unsafe { w.bits(1) });
    t2.ctrl1().write(|w| unsafe { w.bits(1 << 10 | 1) });
    crm.apb2en().modify(|_, w| w.tmr1().set_bit().usart1().set_bit());

    // the console: USART1 on PA9 (TX) and PA10 (RX), mux 7, 115200 from
    // APB2 (216 MHz); PA10 pulled up
    pin(GPIOA, 9, Some(7));
    pin(GPIOA, 10, Some(7));
    unsafe { &*GPIOA }.pull().modify(|r, w| unsafe { w.bits((r.bits() & !(3 << 20)) | 1 << 20) });
    let u = usart1();
    u.baudr().write(|w| unsafe { w.bits((HZ / 115_200) as u16) });
    u.ctrl1().write(|w| w.uen().set_bit().ten().set_bit().ren().set_bit());

    // the backlight: TMR1 CH1 on PA8, 20 kHz, 50%
    pin(GPIOA, 8, Some(1));
    let t = &dp.TMR1;
    let pr = (HZ / 20_000 - 1) as u16;
    t.pr().write(|w| unsafe { w.bits(pr) });
    t.c1dt().write(|w| unsafe { w.bits(pr / 2) });
    t.cm1_output().modify(|r, w| unsafe { w.bits((r.bits() & !0xFF) | 6 << 4 | 1 << 3) });
    t.cctrl().modify(|r, w| unsafe { w.bits(r.bits() | 1) });
    t.brk().modify(|r, w| unsafe { w.bits(r.bits() | 1 << 15) });
    t.ctrl1().modify(|r, w| unsafe { w.bits(r.bits() | 1) });

    // the panel: CS high until the first command, reset
    pin(CS.0, CS.1, None);
    set(CS.0, CS.1, true);
    pin(DC.0, DC.1, None);
    set(DC.0, DC.1, true);
    // the touch controller out of reset, as at32f405-app (TOUCH_RST PF4)
    pin(GPIOF, 4, None);
    set(GPIOF, 4, true);
    // the panel reset, as at32f405-app: high, low, high, 10 ms each
    let mut d = Delay;
    set(GPIOF, 5, true);
    pin(GPIOF, 5, None);
    embedded_hal::delay::DelayNs::delay_ms(&mut d, 10);
    set(GPIOF, 5, false);
    embedded_hal::delay::DelayNs::delay_ms(&mut d, 10);
    set(GPIOF, 5, true);
    embedded_hal::delay::DelayNs::delay_ms(&mut d, 10);

    // SPI3: master, mode 0, 8 bits, MSB first, software CS, 108 MHz / 4 =
    // 27 MHz: the clock of at32f405-app (RT-Thread's driver takes / 4 for
    // its 36 MHz); SCK and MOSI at its moderate drive strength
    pin(GPIOB, 12, Some(6));
    pin(GPIOB, 2, Some(6));
    for n in [12, 2] {
        let g = unsafe { &*GPIOB };
        g.odrvr().modify(|r, w| unsafe { w.bits((r.bits() & !(3 << (2 * n))) | 2 << (2 * n)) });
    }
    let s = spi3();
    s.ctrl2().modify(|r, w| unsafe { w.bits(r.bits() & !(3 << 8)) });
    // 27 MHz; a test at 54 MHz (/ 2) worked too (whole screen 20.3 ms,
    // focus 5.0 ms): 27 MHz leaves ample safety margin
    s.ctrl1().write(|w| unsafe { w.bits(1 << 2 | 1 << 3 | 1 << 8 | 1 << 9) });
    s.ctrl1().modify(|r, w| unsafe { w.bits(r.bits() | 1 << 6) });
    unsafe { core::ptr::read_volatile(s.dt().as_ptr()) };
    let _ = s.sts().read();

    // at 4 and 8 bpp a strip, WIDTH x STRIP pixels, no tile map
    let mut bitmap = [0u8; if BPP == 2 { buffer_len(WIDTH as u16, 1) } else { WIDTH * BPP as usize / 8 * STRIP }];
    let mut map = [0u8; if BPP == 2 { map_len(WIDTH as u16, 1) } else { 0 }];
    #[cfg(feature = "blocking")]
    let mut tx = [0u8; tx_len::<Rgb444>(WIDTH as u16)];
    #[cfg(feature = "blocking")]
    let (bus, kind, buffers) = (SpiBus { tx: &mut tx, pixels: false }, "blocking bus", tx_len::<Rgb444>(WIDTH as u16));
    #[cfg(not(feature = "blocking"))]
    let (mut a, mut b) = ([0u8; CHUNK_ROWS * dma_bus::ROW], [0u8; CHUNK_ROWS * dma_bus::ROW]);
    #[cfg(not(feature = "blocking"))]
    let (bus, kind, buffers) = (dma_bus::DmaBus::new(&mut a, &mut b, CHUNK_ROWS), "DMA bus", 2 * CHUNK_ROWS * dma_bus::ROW);
    say!(
        "minimal-ui: AT32F405, ",
        kind,
        "; bitmap ",
        bitmap.len(),
        " + tile map ",
        map.len(),
        " + buffers ",
        buffers,
        " = ",
        bitmap.len() + map.len() + buffers,
        " bytes\n"
    );
    if BPP != 2 {
        say!("minimal-ui: ", BPP, " bpp, strips of ", STRIP, " pixel rows\n");
    }
    let mut display = Display::new(bus, PANEL, Rgb444);
    // the start-up of at32f405-app (LVGL's generic MIPI driver), in place of
    // display.init(): sleep in, software reset, sleep out, normal mode,
    // MADCTL, COLMOD (here RGB444, there RGB565), display on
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
        embedded_hal::delay::DelayNs::delay_ms(&mut d, ms);
    }
    // the settings of this panel, as LVGL's ST7789 driver sends them on
    // at32f405-app ("panel dependent"): gate control, VCOM, VRH, power
    // control 1, gamma; then inversion on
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
    // all 240 x 320 of the panel memory black, then display on: no noise
    // before the first frame, nor below the 240 x 240 of the menu
    // (in landscape, MV, the columns 320 and the rows 240)
    if cfg!(feature = "picture") {
        display.bus.command(0x2A, &[0, 0, 0x01, 0x3F]).unwrap();
        display.bus.command(0x2B, &[0, 0, 0, 239]).unwrap();
    } else {
        display.bus.command(0x2A, &[0, 0, 0, 239]).unwrap();
        display.bus.command(0x2B, &[0, 0, 0x01, 0x3F]).unwrap();
    }
    display.bus.command(0x2C, &[]).unwrap();
    for _ in 0..320 {
        display.bus.buffer()[..360].fill(0);
        display.bus.send(360).unwrap();
    }
    display.bus.flush().unwrap();
    display.bus.command(0x29, &[]).unwrap();
    let vram = (size_of_val(&bitmap) + size_of_val(&map) + buffers) as u32;
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    #[cfg(not(any(feature = "template", feature = "picture")))]
    let (mut state, ui) = (Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram }, &UI_EN);
    #[cfg(feature = "template")]
    let (mut state, ui, _) = (State::new(), &UI, vram);
    #[cfg(feature = "picture")]
    let (mut state, ui, _) = (Scope::new(), &UI, vram);
    let mut menu: BoardMenu<'_, _, _> = Menu::new(&SCREEN, display, mem, ui);
    if cfg!(feature = "bench") {
        MENU_BASE.store(cortex_m::register::msp::read() as usize, core::sync::atomic::Ordering::Relaxed);
        println!("menu: Menu {} bytes", core::mem::size_of_val(&menu));
    }
    let mut shown = 0u8;
    let mut n = 0u32;
    // the frames while running, counted over a second
    #[cfg(feature = "picture")]
    let (mut frames, mut since) = (0u32, now());

    let t0 = now();
    menu.update(Event::Refresh, &mut state).unwrap();
    done(n, "start", us_since(t0));
    // the touch panel: the CST816T in coordinate mode (cst816t), its
    // samples as navigation (touch-nav): tap select, drag up/down the focus,
    // left/right the value, a swipe from the left edge to the right back
    let (i2c, mut rst) = touch::init(&dp);
    let _ = cst816t::reset(&mut rst, &mut d);
    // the samples in the screen's axes: with the feature picture turned to
    // landscape as the display (Rot90), x the panel's y mirrored, y its x
    #[cfg(not(feature = "picture"))]
    let tc = cst816t::Config { width: 240, height: 280, ..cst816t::Config::DEFAULT };
    #[cfg(feature = "picture")]
    let tc = cst816t::Config { swap_xy: true, mirror_x: true, width: 280, height: 240, ..cst816t::Config::DEFAULT };
    let mut panel = cst816t::Cst816t::new(i2c, tc);
    match panel.init() {
        Ok(chip) => say!("touch: ", chip, ", firmware ", panel.firmware().unwrap_or(0), "\n"),
        Err(_) => println!("touch: no answer on I2C1"),
    }
    let _ = touch::int_pending();
    let mut nav = touch_nav::TouchNav::new(NAV);
    let mut dark = false;
    // touched: read at least every 60 ms even without a pulse
    let mut touched = false;
    // the time of the touch-down, then of the last vertical step: the speed
    // of the drag, logged on the console (`step DT ms ...`)
    let mut last_step: Option<u16> = None;
    let mut first_step = false;
    let mut last_read = 0u16;
    loop {
        let ms = (now() / 1000) as u16;
        let int = touch::int_pending();
        if int || (touched && ms.wrapping_sub(last_read) >= 60) {
            last_read = ms;
            if let Some(s) = panel.task(true) {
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
                        say!("step ", dt, " ms ", if value { "value" } else { "focus" }, " x", size, " *", k, "\n");
                    }
                    let (ev, times) = match nv {
                        Nav::Select => (Event::Select, 1),
                        Nav::Back => (Event::Back, 1),
                        // the notches crossed in one sample: as many fields
                        // or steps, held at the ends
                        Nav::Next => (Event::Move { down: true, n: size }, 1),
                        Nav::Prev => (Event::Move { down: false, n: size }, 1),
                        Nav::Inc => (Event::Step { up: true, size: vsize }, 1),
                        Nav::Dec => (Event::Step { up: false, size: vsize }, 1),
                    };
                    n += 1;
                    let t0 = now();
                    for _ in 0..times {
                        menu.update(ev, &mut state).unwrap();
                    }
                    follow(&mut menu, &mut state, &mut shown);
                    let mut name = [0u8; 40];
                    let mut w = Buf(&mut name, 0);
                    let _ = w.write_str("touch ");
                    let _ = w.write_str(nav_name(nv));
                    let _ = w.write_str(" x");
                    let _ = w.write_str(minimal_ui::number(size as u32, minimal_ui::Base::Dec, 1, &mut [0; 10]));
                    let k = w.1;
                    done(n, core::str::from_utf8(&name[..k]).unwrap_or("touch"), us_since(t0));
                }
            }
            continue;
        }
        let Some(c) = console_read() else {
            // the oscilloscope running: a frame when no key came
            #[cfg(feature = "picture")]
            if state.run {
                if state.frame() {
                    let (lo, hi) = state.rows();
                    menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
                    menu.send(&mut state).unwrap();
                }
                frames += 1;
                let us = us_since(since);
                if us >= 1_000_000 {
                    // the fps shown, averaged: its rows sent when it changed
                    if state.measured(frames, us) {
                        menu.dirty(Dirty::Txt(Txt::Fps), &mut state);
                        menu.send(&mut state).unwrap();
                    }
                    say!("fps ", state.fps as u32, "\n");
                    (frames, since) = (0, now());
                }
            } else {
                // stopped: the count of frames from the start of the run
                (frames, since) = (0, now());
            }
            continue;
        };
        let t0 = now();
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
                set_status(&mut state, c == b'1');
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
            follow(&mut menu, &mut state, &mut shown);
        }
        n += 1;
        done(n, core::str::from_utf8(&[c]).unwrap_or("?"), us_since(t0));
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

/// A small text buffer for the console lines.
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

struct Buf<'a>(&'a mut [u8], usize);

impl core::fmt::Write for Buf<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        let n = b.len().min(self.0.len() - self.1);
        self.0[self.1..self.1 + n].copy_from_slice(&b[..n]);
        self.1 += n;
        Ok(())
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
