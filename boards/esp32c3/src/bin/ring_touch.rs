// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The touch on the round panel, measured for the ring as a rotary
//! encoder: the raw samples of the CST816D on the console, the analysis by
//! tools/ring_touch.py. Not the menu: a test firmware.
//!
//! The screen, RGB565, drawn once: the band r = 64..120 dark grey, its
//! circles at 64, 80, 100 and ticks every 15° (the notch of Samsung's
//! bezel); the tap disc r < 60 dark blue. Each sample a 3 × 3 mark: green
//! while down, red at the lift. Console key `c`: the screen drawn again.
//!
//! The pins as main.rs: SPI2 SCK GPIO6, MOSI GPIO7, CS GPIO10, DC GPIO2,
//! backlight GPIO3; the CST816D on I2C0, SDA GPIO4, SCL GPIO5, INT GPIO0,
//! RST GPIO1. The touch reports every 10 ms (scan_period 1), read on INT and
//! every 10 ms while down.
//!
//! The console, a line a sample: `s MS DOWN X Y`, the milliseconds since
//! the start, 1 down or 0 the lift, the position in display pixels.
//!
//! Build: `cargo build --release --bin ring_touch`; flash:
//! `espflash flash --chip esp32c3 --port /dev/ttyACM0
//! target/riscv32imc-unknown-none-elf/release/ring_touch`.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Input, InputConfig, Level as PinLevel, Output, OutputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::main;
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::{Instant, Rate};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_println::println;

use minimal_ui::{Bus, Display, Orientation, Panel, Rgb565, SpiBus, tx_len};

esp_bootloader_esp_idf::esp_app_desc!();

const PANEL: Panel = Panel::new(&minimal_ui::display::GC9A01, 240, 240, 0, 0, Orientation::Normal);
const SPI_MHZ: u32 = 40;

/// RGB565 colours
const BLACK: u16 = 0x0000;
const BAND: u16 = 0x2104; // dark grey
const CIRCLE: u16 = 0x7BEF; // mid grey
const TICK: u16 = 0xC618; // light grey
const DISC: u16 = 0x0008; // dark blue
const DOWN: u16 = 0x07E0; // green
const LIFT: u16 = 0xF800; // red

/// The radii, pixels: the band, its circles, the tap disc.
const BAND_IN: i32 = 64;
const BAND_OUT: i32 = 120;
const CIRCLES: [i32; 3] = [64, 80, 100];
const DISC_R: i32 = 60;

/// cos of 0, 15, .. 90°, times 1024: the ticks by symmetry.
const COS15: [i32; 7] = [1024, 989, 887, 724, 512, 265, 0];

/// The unit vector of tick k (k · 15°, clockwise from 3 o'clock, y down),
/// times 1024.
fn tick(k: usize) -> (i32, i32) {
    let q = k / 6; // quadrant
    let i = k % 6;
    let (c, s) = (COS15[i], COS15[6 - i]);
    match q {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// The colour of pixel (x, y), in doubled coordinates from the centre
/// (119.5, 119.5): X = 2x - 239, so a radius r is 2r.
fn pixel(x: i32, y: i32) -> u16 {
    let (dx, dy) = (2 * x - 239, 2 * y - 239);
    let d2 = dx * dx + dy * dy;
    let within = |r: i32| d2 < 4 * r * r;
    // a circle of radius r one pixel wide: |2d - 2r| <= 1
    let on = |r: i32| (2 * r - 1) * (2 * r - 1) <= d2 && d2 <= (2 * r + 1) * (2 * r + 1);
    if CIRCLES.iter().any(|&r| on(r)) {
        return CIRCLE;
    }
    if within(DISC_R) {
        return DISC;
    }
    if within(BAND_IN) || !within(BAND_OUT) {
        return BLACK;
    }
    // a tick: in front of the centre, within 0.6 px of its ray (in doubled
    // coordinates 1.2, times 1024)
    for k in 0..24 {
        let (c, s) = tick(k);
        if dx * c + dy * s > 0 && (dx * s - dy * c).abs() <= 1229 {
            return TICK;
        }
    }
    BAND
}

/// The screen drawn: a pixel row at a time.
fn draw<B: Bus>(d: &mut Display<B, Rgb565>) {
    d.window(0, 239, 0, 239).unwrap();
    for y in 0..240 {
        let buf = d.bus.buffer();
        for x in 0..240 {
            let [hi, lo] = pixel(x, y).to_be_bytes();
            buf[2 * x as usize] = hi;
            buf[2 * x as usize + 1] = lo;
        }
        d.bus.send(480).unwrap();
    }
    d.bus.flush().unwrap();
}

/// A mark of 3 × 3 pixels at (x, y), clipped to the screen.
fn mark<B: Bus>(d: &mut Display<B, Rgb565>, x: i16, y: i16, c: u16) {
    let (x0, x1) = ((x - 1).clamp(0, 239) as u16, (x + 1).clamp(0, 239) as u16);
    let (y0, y1) = ((y - 1).clamp(0, 239) as u16, (y + 1).clamp(0, 239) as u16);
    let n = ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
    d.window(x0, x1, y0, y1).unwrap();
    let buf = d.bus.buffer();
    let [hi, lo] = c.to_be_bytes();
    for i in 0..n {
        buf[2 * i] = hi;
        buf[2 * i + 1] = lo;
    }
    d.bus.send(2 * n).unwrap();
    d.bus.flush().unwrap();
}

fn now_ms() -> u32 {
    Instant::now().duration_since_epoch().as_millis() as u32
}

#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz));

    // the backlight: LEDC, 50 %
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

    let (mut rx, _tx) = UsbSerialJtag::new(p.USB_DEVICE).split();

    // the touch
    let mut rst = Output::new(p.GPIO1, PinLevel::High, OutputConfig::default());
    cst816t::reset(&mut rst, &mut Delay::new()).unwrap();
    let i2c = I2c::new(p.I2C0, I2cConfig::default().with_frequency(Rate::from_khz(100))).unwrap().with_sda(p.GPIO4).with_scl(p.GPIO5);
    let int = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));

    // the display: minimal-ui's blocking bus
    let spi = Spi::new(p.SPI2, SpiConfig::default().with_frequency(Rate::from_mhz(SPI_MHZ)).with_mode(Mode::_0))
        .unwrap()
        .with_sck(p.GPIO6)
        .with_mosi(p.GPIO7);
    let cs = Output::new(p.GPIO10, PinLevel::High, OutputConfig::default());
    let dev = embedded_hal_bus::spi::ExclusiveDevice::new(spi, cs, Delay::new()).unwrap();
    let dc = Output::new(p.GPIO2, PinLevel::Low, OutputConfig::default());
    let mut tx = [0u8; tx_len::<Rgb565>(240)];
    let mut d = Display::new(SpiBus::new(dev, dc, &mut tx), PANEL, Rgb565);
    let mut delay = Delay::new();
    d.init(minimal_ui::display::GC9A01_ADAFRUIT, &mut delay).unwrap();
    draw(&mut d);
    d.on(&mut delay).unwrap();

    let mut panel = cst816t::Cst816t::new(i2c, cst816t::Config { width: 240, height: 240, scan_period: 1, ..cst816t::Config::DEFAULT });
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
    println!(
        "ring_touch: band {BAND_IN}..{BAND_OUT}, circles {CIRCLES:?}, ticks 15 deg, disc {DISC_R}; a line a sample: s MS DOWN X Y"
    );

    let mut down = false;
    let mut last_read = 0u32;
    loop {
        let pulse = int.is_low();
        if pulse && !ready {
            ready = panel.init().is_ok();
        }
        if pulse || (down && now_ms().wrapping_sub(last_read) >= 10) {
            last_read = now_ms();
            if let Some(s) = panel.task(true) {
                println!("s {} {} {} {}", last_read, s.down as u8, s.x, s.y);
                down = s.down;
                mark(&mut d, s.x, s.y, if s.down { DOWN } else { LIFT });
            }
            if pulse {
                while int.is_low() {}
            }
            continue;
        }
        if let Ok(b'c') = rx.read_byte() {
            draw(&mut d);
            println!("cleared");
        }
    }
}
