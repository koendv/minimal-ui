// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! I2C by GPIO: the board's touch controller is on PA0 (SCL) and PA1 (SDA),
//! pins without I2C. Open drain, the board's 2.2 k pull-ups, about 100 kHz,
//! clock stretching honoured. embedded-hal 1.0: repeated start between
//! operations of a different direction, a stop after the last.

use embedded_hal::digital::{InputPin, OutputPin};
use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, NoAcknowledgeSource, Operation, SevenBitAddress};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// no acknowledge: of the address, or of a data byte
    Nack(NoAcknowledgeSource),
    /// SCL held low by a device for over a millisecond
    Stretch,
}

impl embedded_hal::i2c::Error for Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Error::Nack(s) => ErrorKind::NoAcknowledge(*s),
            Error::Stretch => ErrorKind::Other,
        }
    }
}

pub struct BitBangI2c<SCL, SDA> {
    scl: SCL,
    sda: SDA,
    /// core cycles of a quarter bit
    quarter: u32,
}

impl<SCL: OutputPin + InputPin, SDA: OutputPin + InputPin> BitBangI2c<SCL, SDA> {
    /// `hz` the core clock; the bus at about 100 kHz.
    pub fn new(mut scl: SCL, mut sda: SDA, hz: u32) -> Self {
        let _ = scl.set_high();
        let _ = sda.set_high();
        BitBangI2c { scl, sda, quarter: hz / 400_000 }
    }

    fn wait(&self) {
        cortex_m::asm::delay(self.quarter);
    }

    /// SCL released, and waited for while a device stretches the clock.
    fn scl_high(&mut self) -> Result<(), Error> {
        let _ = self.scl.set_high();
        let mut n = 0u32;
        while self.scl.is_low().unwrap_or(false) {
            n += 1;
            if n > 100_000 {
                return Err(Error::Stretch);
            }
        }
        self.wait();
        Ok(())
    }

    fn start(&mut self) -> Result<(), Error> {
        let _ = self.sda.set_high();
        self.wait();
        self.scl_high()?;
        let _ = self.sda.set_low();
        self.wait();
        let _ = self.scl.set_low();
        self.wait();
        Ok(())
    }

    fn stop(&mut self) -> Result<(), Error> {
        let _ = self.sda.set_low();
        self.wait();
        self.scl_high()?;
        let _ = self.sda.set_high();
        self.wait();
        Ok(())
    }

    fn bit_out(&mut self, high: bool) -> Result<(), Error> {
        let _ = if high { self.sda.set_high() } else { self.sda.set_low() };
        self.wait();
        self.scl_high()?;
        self.wait();
        let _ = self.scl.set_low();
        Ok(())
    }

    fn bit_in(&mut self) -> Result<bool, Error> {
        let _ = self.sda.set_high();
        self.wait();
        self.scl_high()?;
        let b = self.sda.is_high().unwrap_or(true);
        self.wait();
        let _ = self.scl.set_low();
        Ok(b)
    }

    /// A byte out; true if acknowledged.
    fn byte_out(&mut self, b: u8) -> Result<bool, Error> {
        for i in (0..8).rev() {
            self.bit_out(b >> i & 1 != 0)?;
        }
        Ok(!self.bit_in()?)
    }

    fn byte_in(&mut self, ack: bool) -> Result<u8, Error> {
        let mut b = 0;
        for _ in 0..8 {
            b = b << 1 | self.bit_in()? as u8;
        }
        self.bit_out(!ack)?;
        let _ = self.sda.set_high();
        Ok(b)
    }

    fn run(&mut self, address: u8, ops: &mut [Operation<'_>]) -> Result<(), Error> {
        let mut last_read: Option<bool> = None;
        let n = ops.len();
        for k in 0..n {
            let read = matches!(ops[k], Operation::Read(_));
            if last_read != Some(read) {
                self.start()?;
                if !self.byte_out(address << 1 | read as u8)? {
                    return Err(Error::Nack(NoAcknowledgeSource::Address));
                }
                last_read = Some(read);
            }
            let next_read = k + 1 < n && matches!(ops[k + 1], Operation::Read(_));
            match &mut ops[k] {
                Operation::Write(w) => {
                    for &b in w.iter() {
                        if !self.byte_out(b)? {
                            return Err(Error::Nack(NoAcknowledgeSource::Data));
                        }
                    }
                }
                Operation::Read(r) => {
                    let len = r.len();
                    for (j, b) in r.iter_mut().enumerate() {
                        // the last byte of a run of reads: not acknowledged
                        *b = self.byte_in(!(j + 1 == len && !next_read))?;
                    }
                }
            }
        }
        Ok(())
    }
}

impl<SCL: OutputPin + InputPin, SDA: OutputPin + InputPin> ErrorType for BitBangI2c<SCL, SDA> {
    type Error = Error;
}

impl<SCL: OutputPin + InputPin, SDA: OutputPin + InputPin> I2c<SevenBitAddress> for BitBangI2c<SCL, SDA> {
    fn transaction(&mut self, address: u8, ops: &mut [Operation<'_>]) -> Result<(), Error> {
        let r = self.run(address, ops);
        let s = self.stop();
        r.and(s)
    }
}
