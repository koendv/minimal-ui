// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bus to the ST7789 by DMA, one buffer or two in ping-pong. One: the
//! menu fills it with a pixel row while nothing is in flight, then DMA1
//! channel 1 sends it to SPI1 (the least RAM). Two: the menu fills one while
//! the DMA sends the other (the fastest; measured on the PY32F030 a whole
//! screen 82.0 ms against 110.6 ms with one, 360 bytes more; PLAN.md). SYSCFG CFGR3 maps channel 1 to request 1 (SPI1_TX); memory to
//! peripheral, 8 bits, memory incrementing, medium priority. Polled, no
//! interrupt. SPI1 as the HAL set it up (24 MHz, mode 0); commands by the
//! CPU, CS high for a microsecond between transfers, low for the pixels
//! after RAMWR. With the feature stream the bytes on the console.

use crate::stream::show;
use crate::HZ;
use minimal_ui::Bus;

/// a pixel row of RGB444, 240 pixels
pub const ROW: usize = 360;

const RCC_AHBENR: usize = 0x4002_1038;
const RCC_APBENR2: usize = 0x4002_1040;
const SYSCFG_CFGR3: usize = 0x4001_001C;
const DMA_ISR: usize = 0x4002_0000;
const DMA_IFCR: usize = 0x4002_0004;
/// channel 1: CCR, CNDTR, CPAR, CMAR
const CH1: usize = 0x4002_0008;
/// channel 1 flags: global, complete, half, error
const CH1_FLAGS: u32 = 0xF;
const TCIF1: u32 = 1 << 1;
/// memory to peripheral, memory incrementing, 8 bits, medium priority
const CCR: u32 = 1 << 4 | 1 << 7 | 1 << 12;
const EN: u32 = 1;
const SPI1_TX: u32 = 1;

const SPI1: usize = 0x4001_3000;
const SPI_CR2: usize = SPI1 + 0x04;
const SPI_SR: usize = SPI1 + 0x08;
const SPI_DR: usize = SPI1 + 0x0C;
const TXE: u32 = 1 << 1;
const BSY: u32 = 1 << 7;
const FTLVL: u32 = 3 << 11;
const FRLVL: u32 = 3 << 9;

/// GPIOA BSRR: DC PA3, CS PA4
const BSRR: usize = 0x5000_0018;
const DC: u32 = 3;
const CS: u32 = 4;

fn wr(a: usize, v: u32) {
    unsafe { core::ptr::write_volatile(a as *mut u32, v) }
}
fn rd(a: usize) -> u32 {
    unsafe { core::ptr::read_volatile(a as *const u32) }
}
fn pin(n: u32, high: bool) {
    wr(BSRR, if high { 1 << n } else { 1 << (n + 16) });
}

/// Bytes to SPI1 by the CPU, each a byte store.
fn spi_write(b: &[u8]) {
    for &x in b {
        while rd(SPI_SR) & TXE == 0 {}
        unsafe { core::ptr::write_volatile(SPI_DR as *mut u8, x) };
    }
}

/// Until the last bit is out; the received bytes dropped.
fn spi_drain() {
    while rd(SPI_SR) & FTLVL != 0 {}
    while rd(SPI_SR) & BSY != 0 {}
    while rd(SPI_SR) & FRLVL != 0 {
        unsafe { core::ptr::read_volatile(SPI_DR as *const u8) };
    }
    let _ = rd(SPI_SR);
}

pub struct DmaBus<'a> {
    bufs: [&'a mut [u8]; 2],
    /// one buffer: bufs[0], filled only when nothing is in flight
    single: bool,
    /// the buffer being filled; the other may be in flight
    fill: usize,
    flight: bool,
    filled: usize,
    chunk: usize,
    pixels: bool,
}

#[derive(Debug)]
pub struct DmaError;

impl<'a> DmaBus<'a> {
    /// The bus on SPI1 as set up: two buffers of at least chunk_rows pixel
    /// rows, in ping-pong.
    pub fn new(a: &'a mut [u8], b: &'a mut [u8], chunk_rows: usize) -> Self {
        let chunk = (chunk_rows * ROW).min(a.len()).min(b.len());
        Self::setup([a, b], false, chunk)
    }

    /// The bus on SPI1 as set up: one buffer of at least chunk_rows pixel
    /// rows.
    pub fn single(a: &'a mut [u8], chunk_rows: usize) -> Self {
        let chunk = (chunk_rows * ROW).min(a.len());
        Self::setup([a, &mut []], true, chunk)
    }

    fn setup(bufs: [&'a mut [u8]; 2], single: bool, chunk: usize) -> Self {
        wr(RCC_AHBENR, rd(RCC_AHBENR) | 1);
        wr(RCC_APBENR2, rd(RCC_APBENR2) | 1);
        wr(SYSCFG_CFGR3, (rd(SYSCFG_CFGR3) & !0x1F) | SPI1_TX);
        wr(CH1, 0);
        wr(CH1 + 0x08, SPI_DR as u32);
        wr(SPI_CR2, rd(SPI_CR2) | 1 << 1);
        DmaBus { bufs, single, fill: 0, flight: false, filled: 0, chunk, pixels: false }
    }

    /// Until the buffer in flight is with the SPI.
    fn wait(&mut self) {
        if self.flight {
            while rd(DMA_ISR) & TCIF1 == 0 {}
            wr(DMA_IFCR, CH1_FLAGS);
            wr(CH1, 0);
            self.flight = false;
        }
    }

    /// Until the last bit is out: before DC or CS changes.
    fn drain(&mut self) {
        self.wait();
        spi_drain();
    }

    /// The buffer filled goes out; the other is filled next (one buffer:
    /// the same, once it is out).
    fn start(&mut self) {
        if self.filled == 0 {
            return;
        }
        self.wait();
        let buf = &self.bufs[self.fill][..self.filled];
        if cfg!(feature = "stream") {
            show(true, true, buf);
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        wr(CH1 + 0x0C, buf.as_ptr() as u32);
        wr(CH1 + 0x04, self.filled as u32);
        wr(CH1, CCR | EN);
        self.flight = true;
        if !self.single {
            self.fill ^= 1;
        }
        self.filled = 0;
    }
}

impl Bus for DmaBus<'_> {
    type Error = DmaError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), DmaError> {
        // the pixels before end; CS high for a microsecond, then low for
        // the command and its arguments
        self.start();
        self.drain();
        pin(CS, true);
        cortex_m::asm::delay(HZ / 1_000_000);
        pin(CS, false);
        self.pixels = cmd == 0x2C;
        if cfg!(feature = "stream") {
            show(false, false, &[cmd]);
        }
        pin(DC, false);
        spi_write(&[cmd]);
        spi_drain();
        pin(DC, true);
        if !args.is_empty() {
            if cfg!(feature = "stream") {
                show(true, false, args);
            }
            spi_write(args);
        }
        // after RAMWR CS stays low for the pixels; after others, high
        if !self.pixels {
            spi_drain();
            pin(CS, true);
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        // one buffer: not while the DMA still reads it
        if self.single {
            self.wait();
        }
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
        pin(CS, true);
        Ok(())
    }
}
