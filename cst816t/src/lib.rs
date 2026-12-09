// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The Hynitron CST816S, CST816T and CST816D touch controllers (and, with
//! less, the CST716) in coordinate mode, on embedded-hal 1.0: a port of
//! `cst816.c` (~/src/touch_nav, TOUCH_NAV.md section 6: the register facts
//! and their sources). The CST816S and CST816T have the same register map;
//! the name avoids confusion with the `cst816s` crate.
//!
//! The strategy: the INT pin wakes the application on a touch; while
//! touched it calls [`Cst816t::task`] every report interval (30 ms by
//! default) until the finger lifts, then waits for INT again. The chip is
//! never read while idle: in its low-power mode its I2C does not answer.
//! The INT edge is the application's (an EXTI flag): `task()` is told
//! whether it fired.
//!
//! - Coordinate mode (IrqCtl 0x60): a pulse every report while touched and
//!   on each change. The chip's gestures are off, and the gesture byte is
//!   ignored: in this mode it is often not cleared.
//! - The status in XposH bits 7:6: 0 the first sample of a press, 2 still
//!   pressed, 1 the lift (measured on a CST816T: the lift sample also has
//!   the finger count 0 and a valid position).
//! - Both self-resets off (AutoReset 0xFB, LongPressTime 0xFC; defaults 5 s
//!   and 10 s): a long drag would otherwise reset the chip.
//! - Registers written only on the CST816S/T/D; the CST716 is left alone.
//!   IOCtl (0xFD) is never written.
//! - An I2C error is a skipped sample, never a release.

#![no_std]

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::OutputPin;
use embedded_hal::i2c::I2c;

/// The 7-bit I2C address.
pub const ADDRESS: u8 = 0x15;

pub mod reg {
    /// 0x01..0x06: gesture, fingers, XH, XL, YH, YL
    pub const GESTURE: u8 = 0x01;
    pub const CHIP_ID: u8 = 0xA7;
    pub const FW_VERSION: u8 = 0xA9;
    /// 0x03 = deep sleep, woken only by RST; not written
    pub const SLEEP_MODE: u8 = 0xE5;
    /// MotionMask: b2 continuous left/right, b1 continuous up/down, b0 double click
    pub const MOTION: u8 = 0xEC;
    /// NorScanPer: the report interval, 10 ms units, 1..30
    pub const SCAN_PERIOD: u8 = 0xEE;
    pub const IRQ_CTL: u8 = 0xFA;
    /// reset after x s of touch without a valid gesture; 0 = off
    pub const AUTO_RESET: u8 = 0xFB;
    /// reset after x s of long press; 0 = off
    pub const LONG_RESET: u8 = 0xFC;
    /// IOCtl: I2C pull-up and 1.8 V level; never written
    pub const IO_CTL: u8 = 0xFD;
    /// non-zero: no automatic low-power mode
    pub const NO_SLEEP: u8 = 0xFE;
}

/// IrqCtl: a pulse every report while touched, and on a change.
pub const IRQ_REPORT_MODE: u8 = 0x60;

/// The chip, by its ID (0xA7). Pin-compatible; the S and T wake from
/// standby by touch, the D and the CST716 do not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chip {
    Cst716,
    Cst816S,
    Cst816T,
    Cst816D,
    Other(u8),
}

impl Chip {
    pub fn from_id(id: u8) -> Chip {
        match id {
            0x20 => Chip::Cst716,
            0xB4 => Chip::Cst816S,
            0xB5 => Chip::Cst816T,
            0xB6 => Chip::Cst816D,
            other => Chip::Other(other),
        }
    }
    fn is_cst816(self) -> bool {
        matches!(self, Chip::Cst816S | Chip::Cst816T | Chip::Cst816D)
    }
}

/// The setup and the orientation.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// the report interval in 10 ms units, 1..30: 3 = 30 ms, enough for a
    /// finger; call task() at the same interval
    pub scan_period: u8,
    /// no automatic low-power mode: needed on the CST816D and CST716
    /// (~1.7 mA); false on the S and T: standby at ~8 µA after 2 s, woken
    /// by the next touch
    pub keep_awake: bool,
    /// panel coordinates to display coordinates
    pub swap_xy: bool,
    pub mirror_x: bool,
    pub mirror_y: bool,
    /// the display size after the swap, for the mirroring
    pub width: i16,
    pub height: i16,
}

impl Config {
    pub const DEFAULT: Config =
        Config { scan_period: 3, keep_awake: true, swap_xy: false, mirror_x: false, mirror_y: false, width: 240, height: 280 };
}

/// A sample: touched or not, the position in display pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sample {
    pub down: bool,
    pub x: i16,
    pub y: i16,
}

#[derive(Debug)]
pub enum Error<E> {
    I2c(E),
    /// no answer, or a chip ID of 0: no chip, or a blank chip (they ship
    /// with a bootloader only, no firmware, no I2C address)
    NoChip,
}

pub struct Cst816t<I2C> {
    i2c: I2C,
    cfg: Config,
    /// touched: read every call until the lift
    active: bool,
}

/// The reset pulse: RST low 10 ms, then 100 ms before the chip answers.
pub fn reset<P: OutputPin, D: DelayNs>(rst: &mut P, delay: &mut D) -> Result<(), P::Error> {
    rst.set_low()?;
    delay.delay_ms(10);
    rst.set_high()?;
    delay.delay_ms(100);
    Ok(())
}

impl<I2C: I2c> Cst816t<I2C> {
    pub fn new(i2c: I2C, cfg: Config) -> Self {
        Cst816t { i2c, cfg, active: false }
    }

    pub fn release(self) -> I2C {
        self.i2c
    }

    fn read(&mut self, reg: u8, buf: &mut [u8]) -> Result<(), I2C::Error> {
        self.i2c.write_read(ADDRESS, &[reg], buf)
    }

    fn write(&mut self, reg: u8, val: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDRESS, &[reg, val])
    }

    /// The chip set up for coordinate reports, right after a reset (it
    /// takes writes only while awake: within 2 s of a reset or a touch).
    pub fn init(&mut self) -> Result<Chip, Error<I2C::Error>> {
        let mut id = [0u8];
        self.read(reg::CHIP_ID, &mut id).map_err(|_| Error::NoChip)?;
        if id[0] == 0 {
            return Err(Error::NoChip);
        }
        let chip = Chip::from_id(id[0]);
        self.write(reg::IRQ_CTL, IRQ_REPORT_MODE).map_err(Error::I2c)?;
        self.write(reg::MOTION, 0).map_err(Error::I2c)?; // no chip gestures
        if chip.is_cst816() {
            self.write(reg::AUTO_RESET, 0).map_err(Error::I2c)?;
            self.write(reg::LONG_RESET, 0).map_err(Error::I2c)?;
            self.write(reg::SCAN_PERIOD, self.cfg.scan_period.clamp(1, 30)).map_err(Error::I2c)?;
            if self.cfg.keep_awake {
                self.write(reg::NO_SLEEP, 1).map_err(Error::I2c)?;
            }
        }
        self.active = false;
        Ok(chip)
    }

    /// The firmware version (0xA9).
    pub fn firmware(&mut self) -> Result<u8, I2C::Error> {
        let mut v = [0u8];
        self.read(reg::FW_VERSION, &mut v)?;
        Ok(v[0])
    }

    /// Call every report interval: irq_pending, whether INT fired since the
    /// last call (and its flag cleared). A sample while touched and one at
    /// the lift; None while idle (no I2C traffic) and on an I2C error.
    pub fn task(&mut self, irq_pending: bool) -> Option<Sample> {
        if !irq_pending && !self.active {
            return None;
        }
        let mut b = [0u8; 6];
        self.read(reg::GESTURE, &mut b).ok()?;
        let status = b[2] >> 6;
        let mut x = (((b[2] & 0x0F) as i16) << 8) | b[3] as i16;
        let mut y = (((b[4] & 0x0F) as i16) << 8) | b[5] as i16;
        let c = self.cfg;
        if c.swap_xy {
            core::mem::swap(&mut x, &mut y);
        }
        if c.mirror_x {
            x = c.width - 1 - x;
        }
        if c.mirror_y {
            y = c.height - 1 - y;
        }
        // touched: a finger is reported, and this sample is not the lift
        self.active = b[1] != 0 && status != 1;
        Some(Sample { down: self.active, x, y })
    }
}
