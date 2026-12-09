// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The touch panel's hardware on the board: the CST816T of the
//! P169H002-CTP on I2C1 (PB6 SCL, PB7 SDA, mux 4, open drain, the timing of
//! at32f405-app), address 0x15; TOUCH_RST PF4, TOUCH_INT PC13. I2C1 as an
//! embedded-hal `I2c`, for the cst816t crate; TOUCH_RST as an `OutputPin`.
//! TOUCH_INT is latched by EXINT line 13 (falling edge, its interrupt not
//! enabled in the NVIC) and polled: in coordinate mode the chip pulses it on
//! every report while touched (measured: every 30 ms, and at the lift), so
//! the board reads the chip on each pulse, at the chip's own rhythm.

use crate::pac;
use crate::{pin, set, GPIOB, GPIOC, GPIOF};
use embedded_hal::i2c::{ErrorKind, ErrorType, NoAcknowledgeSource, Operation};

#[derive(Debug)]
pub enum I2cError {
    Nack,
    Timeout,
}

impl embedded_hal::i2c::Error for I2cError {
    fn kind(&self) -> ErrorKind {
        match self {
            I2cError::Nack => ErrorKind::NoAcknowledge(NoAcknowledgeSource::Unknown),
            I2cError::Timeout => ErrorKind::Other,
        }
    }
}

fn i2c1() -> &'static pac::i2c1::RegisterBlock {
    unsafe { &*pac::I2C1::ptr() }
}

const TDIS: u32 = 1 << 1;
const RDBF: u32 = 1 << 2;
const ACKFAIL: u32 = 1 << 4;
const STOPF: u32 = 1 << 5;
const TDC: u32 = 1 << 6;

/// Until a status bit is set, or an acknowledge failure; a bound on the
/// wait.
fn wait(bit: u32) -> Result<(), I2cError> {
    let i = i2c1();
    for _ in 0..1_000_000 {
        let st = i.sts().read().bits();
        if st & ACKFAIL != 0 {
            // the stop follows by itself; clear both
            i.clr().write(|w| unsafe { w.bits(ACKFAIL | STOPF) });
            return Err(I2cError::Nack);
        }
        if st & bit != 0 {
            return Ok(());
        }
    }
    Err(I2cError::Timeout)
}

/// I2C1 as an embedded-hal bus: each operation of a transaction its own
/// start (a repeated start between them), a stop after the last.
pub struct I2c1;

impl ErrorType for I2c1 {
    type Error = I2cError;
}

impl embedded_hal::i2c::I2c for I2c1 {
    fn transaction(&mut self, address: u8, ops: &mut [Operation<'_>]) -> Result<(), I2cError> {
        let i = i2c1();
        let n = ops.len();
        for (k, op) in ops.iter_mut().enumerate() {
            let last = k + 1 == n;
            let (len, read) = match op {
                Operation::Write(b) => (b.len(), false),
                Operation::Read(b) => (b.len(), true),
            };
            // CTRL2: the address, the count, read or write, start; the stop
            // by itself after the last operation
            let mut v = (address as u32) << 1 | (len as u32) << 16 | 1 << 13;
            if read {
                v |= 1 << 10;
            }
            if last {
                v |= 1 << 25;
            }
            i.ctrl2().write(|w| unsafe { w.bits(v) });
            match op {
                Operation::Write(b) => {
                    for &x in b.iter() {
                        wait(TDIS)?;
                        i.txdt().write(|w| unsafe { w.bits(x as _) });
                    }
                }
                Operation::Read(b) => {
                    for x in b.iter_mut() {
                        wait(RDBF)?;
                        *x = i.rxdt().read().bits() as u8;
                    }
                }
            }
            if !last {
                wait(TDC)?;
            }
        }
        wait(STOPF)?;
        i.clr().write(|w| unsafe { w.bits(STOPF) });
        Ok(())
    }
}

/// TOUCH_RST, PF4, for cst816t::reset().
pub struct TouchRst;

impl embedded_hal::digital::ErrorType for TouchRst {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::OutputPin for TouchRst {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        set(GPIOF, 4, false);
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        set(GPIOF, 4, true);
        Ok(())
    }
}

fn exint() -> &'static pac::exint::RegisterBlock {
    unsafe { &*pac::EXINT::ptr() }
}

/// I2C1, the EXINT13 latch on TOUCH_INT, TOUCH_RST as an output (high).
pub fn init(dp: &pac::Peripherals) -> (I2c1, TouchRst) {
    dp.CRM.apb1en().modify(|_, w| w.i2c1().set_bit());
    dp.CRM.apb2en().modify(|_, w| w.scfg().set_bit());
    // TOUCH_INT PC13: input, pulled up; EXINT13 on port C, falling edge
    let c = unsafe { &*GPIOC };
    c.cfgr().modify(|r, w| unsafe { w.bits(r.bits() & !(3 << 26)) });
    c.pull().modify(|r, w| unsafe { w.bits((r.bits() & !(3 << 26)) | 1 << 26) });
    dp.SCFG.exintc4().modify(|r, w| unsafe { w.bits((r.bits() & !(0xF << 4)) | 2 << 4) });
    exint().polcfg2().modify(|r, w| unsafe { w.bits(r.bits() | 1 << 13) });
    exint().inten().modify(|r, w| unsafe { w.bits(r.bits() | 1 << 13) });
    // I2C1: PB6, PB7 open drain, mux 4; the timing of at32f405-app
    for n in [6, 7] {
        pin(GPIOB, n, Some(4));
        unsafe { &*GPIOB }.omode().modify(|r, w| unsafe { w.bits(r.bits() | 1 << n) });
    }
    let i = i2c1();
    i.ctrl1().write(|w| unsafe { w.bits(0) });
    i.clkctrl().write(|w| unsafe { w.bits(0x90F0_2F2F) });
    i.ctrl1().write(|w| unsafe { w.bits(0xF << 8 | 1) });
    set(GPIOF, 4, true);
    pin(GPIOF, 4, None);
    (I2c1, TouchRst)
}

/// The edge on TOUCH_INT since the last call (cleared).
pub fn int_pending() -> bool {
    let p = exint().intsts().read().bits() & 1 << 13 != 0;
    if p {
        exint().intsts().write(|w| unsafe { w.bits(1 << 13) });
    }
    p
}
