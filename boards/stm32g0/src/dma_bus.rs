// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bus to the ST7789 by DMA, two buffers in ping-pong: the menu fills
//! one, a pixel row at a time, while DMA1 channel 1 sends the other to SPI1.
//! A buffer goes out when it holds CHUNK pixel rows; commands wait for the
//! pixels before them. Polled, no interrupt. embassy-stm32 sets up SPI1 and
//! its pins; the bus writes the registers itself (embassy 0.6 has no DMA
//! transfer that runs on while the caller goes on), commands too: a byte
//! into the FIFO when there is room. CS high for a microsecond before each
//! command, low for the pixels after RAMWR, high after other commands and
//! at the end of an update: the 1.69-inch 240 x 280 panels (P169H002, as
//! the at32f405-app's and py32f030's) stay dark with CS held low. With the
//! feature stream the bytes on the console too.

use crate::stream::show;
use core::sync::atomic::{Ordering, compiler_fence};
use embassy_stm32::gpio::Output;
use embassy_stm32::pac::bdma::vals::{Dir, Size};
use embassy_stm32::pac::spi::vals::Ftlvl;
use embassy_stm32::pac::{DMA1, DMAMUX1, RCC, SPI1};
use minimal_ui::Bus;

/// a pixel row in the board's pixel format, WIDTH pixels
pub const ROW: usize = minimal_ui::tx_len::<crate::Fmt>(crate::WIDTH as u16);
/// DMAMUX request of SPI1_TX (RM0444, table DMAMUX)
const SPI1_TX: u8 = 17;
/// DMA1 channel 1, DMAMUX channel 0
const CH: usize = 0;
/// CS high between transfers: a microsecond, in core clock cycles (64 MHz)
const CS_HIGH_CYCLES: u32 = 64;

pub struct DmaBus<'d> {
    bufs: [&'d mut [u8]; 2],
    /// the buffer being filled; the other may be in flight
    fill: usize,
    flight: bool,
    filled: usize,
    chunk: usize,
    dc: Output<'d>,
    cs: Output<'d>,
    /// after RAMWR: the pixels follow, CS low
    pixels: bool,
}

#[derive(Debug)]
pub struct DmaError;

impl<'d> DmaBus<'d> {
    /// The bus on SPI1 as embassy-stm32 set it up, DC and CS its outputs:
    /// two buffers of at least chunk_rows pixel rows.
    pub fn new(dc: Output<'d>, mut cs: Output<'d>, a: &'d mut [u8], b: &'d mut [u8], chunk_rows: usize) -> Self {
        cs.set_high();
        let chunk = (chunk_rows * ROW).min(a.len()).min(b.len());
        RCC.ahbenr().modify(|w| w.set_dma1en(true));
        DMAMUX1.ccr(CH).write(|w| w.set_dmareq_id(SPI1_TX));
        SPI1.cr2().modify(|w| w.set_txdmaen(true));
        SPI1.cr1().modify(|w| w.set_spe(true));
        DmaBus { bufs: [a, b], fill: 0, flight: false, filled: 0, chunk, dc, cs, pixels: false }
    }

    /// Until the buffer in flight is with the SPI.
    fn wait(&mut self) {
        if self.flight {
            while !DMA1.isr().read().tcif(CH) {}
            DMA1.ifcr().write(|w| w.set_tcif(CH, true));
            DMA1.ch(CH).cr().modify(|w| w.set_en(false));
            compiler_fence(Ordering::SeqCst);
            self.flight = false;
        }
    }

    /// Until the last bit is out: before DC or CS changes.
    fn drain(&mut self) {
        self.wait();
        while SPI1.sr().read().ftlvl() != Ftlvl::EMPTY {}
        while SPI1.sr().read().bsy() {}
    }

    /// The buffer filled goes out; the other is filled next.
    fn start(&mut self) {
        if self.filled == 0 {
            return;
        }
        self.wait();
        let buf = &self.bufs[self.fill][..self.filled];
        if cfg!(feature = "stream") {
            show(true, true, buf);
        }
        compiler_fence(Ordering::SeqCst);
        let ch = DMA1.ch(CH);
        ch.par().write_value(SPI1.dr8().as_ptr() as u32);
        ch.mar().write_value(buf.as_ptr() as u32);
        ch.ndtr().write(|w| w.set_ndt(self.filled as u16));
        ch.cr().write(|w| {
            w.set_dir(Dir::FROM_MEMORY);
            w.set_minc(true);
            w.set_psize(Size::BITS8);
            w.set_msize(Size::BITS8);
            w.set_en(true);
        });
        self.flight = true;
        self.fill ^= 1;
        self.filled = 0;
    }

    /// Bytes by the CPU, a byte into the FIFO when there is room.
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            while !SPI1.sr().read().txe() {}
            SPI1.dr8().write_value(b);
        }
    }
}

impl Bus for DmaBus<'_> {
    type Error = DmaError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), DmaError> {
        // the pixels before end; CS high for a microsecond, then low for
        // the command and its arguments
        self.start();
        self.drain();
        self.cs.set_high();
        cortex_m::asm::delay(CS_HIGH_CYCLES);
        self.cs.set_low();
        self.pixels = cmd == 0x2C;
        if cfg!(feature = "stream") {
            show(false, false, &[cmd]);
        }
        self.dc.set_low();
        self.write(&[cmd]);
        self.drain();
        self.dc.set_high();
        if !args.is_empty() {
            if cfg!(feature = "stream") {
                show(true, false, args);
            }
            self.write(args);
        }
        // after RAMWR CS stays low for the pixels; after others, high
        if !self.pixels {
            self.drain();
            self.cs.set_high();
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        let f = self.filled;
        &mut self.bufs[self.fill][f..]
    }

    fn send(&mut self, n: usize) -> Result<(), DmaError> {
        self.filled += n;
        if self.filled + ROW > self.chunk {
            self.start();
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), DmaError> {
        self.start();
        self.drain();
        self.cs.set_high();
        Ok(())
    }
}
