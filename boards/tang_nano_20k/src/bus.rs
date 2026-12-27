// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bus to the ST7789: spi_lcd of clut-dma (fpga/rtl/spi_lcd.v). In
//! software the CPU writes each byte to the data register, waiting while it
//! is full (16 cycles a byte at 27 MHz). With the feature clut-dma a
//! request goes to clut_dma (Bus::start()): the stream of spi_lcd from the
//! engine, the engine reading the bitmap, the tile map and the clut of the
//! request where they are; at 4 and 8 bpp a strip of CLUT indices and its
//! CLUT, no tile map (Bus::start_index()); flush() waits for DONE.
//!
//! Chip select low for a transfer, high between them, as the C firmware:
//! the display stays black with chip select low all the time. DC and CS_N
//! change only when the SPI is idle.

use crate::hw::*;
use minimal_ui::Bus;
#[cfg(feature = "clut-dma")]
use minimal_ui::{PixelFormat, Request, display::IndexRequest};

// SPI_CTRL
const DC: u32 = 1;
const CS_N: u32 = 2;
const RST_N: u32 = 4;
const BL: u32 = 8;
/// the bytes of the SPI from clut_dma
#[cfg(feature = "clut-dma")]
const STREAM: u32 = 16;
/// the backlight at 128/256, as the C firmware
const ON: u32 = RST_N | BL | 128 << 8;

// DMA_CTRL, DMA_STATUS
#[cfg(feature = "clut-dma")]
const START: u32 = 1;
/// CTRL NO_MAP: no tile map, at 4 and 8 bpp
#[cfg(feature = "clut-dma")]
const NO_MAP: u32 = 0x20;
/// CTRL DEPTH, bits 7:6: 0 1 bpp, 1 2 bpp, 2 4 bpp, 3 8 bpp
#[cfg(feature = "clut-dma")]
const DEPTH: u32 = 6;
#[cfg(feature = "clut-dma")]
const DONE: u32 = 2;
#[cfg(feature = "clut-dma")]
const ERR: u32 = 4;

/// A memory read of clut_dma failed (STATUS ERR).
#[cfg(feature = "clut-dma")]
#[derive(Debug)]
pub struct BusError;

pub struct FpgaBus {
    /// a pixel row: the software engine, and clear()
    tx: &'static mut [u8],
    /// a request of clut_dma not yet waited for
    #[cfg(feature = "clut-dma")]
    streaming: bool,
    /// the requests started, for the console
    #[cfg(feature = "clut-dma")]
    pub requests: u32,
}

fn spi_wait() {
    while rd(SPI_STATUS) & 1 != 0 {}
}

/// The panel reset and the SPI at half the core clock (27 MHz on the
/// Cortex-M1, 12 MHz on the GoRV32), chip select high.
pub fn lcd_reset(delay: &mut impl embedded_hal::delay::DelayNs) {
    wr(SPI_DIV, 1);
    wr(SPI_CTRL, BL | CS_N);
    delay.delay_ms(10);
    wr(SPI_CTRL, ON | CS_N);
    delay.delay_ms(120);
}

impl FpgaBus {
    pub fn new(tx: &'static mut [u8]) -> Self {
        FpgaBus {
            tx,
            #[cfg(feature = "clut-dma")]
            streaming: false,
            #[cfg(feature = "clut-dma")]
            requests: 0,
        }
    }

    /// Until the request of clut_dma is done: DONE or ERR, cleared; the
    /// SPI idle, the stream off. The fence: no read of the memory moved
    /// before DONE.
    #[cfg(feature = "clut-dma")]
    fn drain(&mut self) -> Result<(), BusError> {
        if core::mem::take(&mut self.streaming) {
            let s = loop {
                let s = rd(DMA_STATUS);
                if s & (DONE | ERR) != 0 {
                    break s;
                }
            };
            wr(DMA_STATUS, DONE | ERR);
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
            spi_wait();
            wr(SPI_CTRL, ON | DC);
            if s & ERR != 0 {
                return Err(BusError);
            }
        }
        Ok(())
    }
}

impl Bus for FpgaBus {
    #[cfg(not(feature = "clut-dma"))]
    type Error = core::convert::Infallible;
    #[cfg(feature = "clut-dma")]
    type Error = BusError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), Self::Error> {
        #[cfg(feature = "clut-dma")]
        self.drain()?;
        spi_wait();
        wr(SPI_CTRL, ON | CS_N);
        wr(SPI_CTRL, ON); // chip select low, DC low
        wr(SPI_DATA, cmd as u32);
        spi_wait();
        wr(SPI_CTRL, ON | DC);
        for &a in args {
            wr(SPI_DATA, a as u32);
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        self.tx
    }

    fn send(&mut self, n: usize) -> Result<(), Self::Error> {
        for &b in &self.tx[..n] {
            wr(SPI_DATA, b as u32);
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        #[cfg(feature = "clut-dma")]
        self.drain()?;
        spi_wait();
        wr(SPI_CTRL, ON | DC | CS_N);
        Ok(())
    }

    /// The request to clut_dma, 2 bits a pixel, the window set: the
    /// registers from the request, then START; the return at once. The
    /// fence: the stores of the drawing before START.
    #[cfg(feature = "clut-dma")]
    fn start<F: PixelFormat>(&mut self, r: &Request) -> Result<(), BusError> {
        // FORMAT: 0 RGB565, 1 RGB444
        let format = if F::COLMOD == 0x03 { 1 } else { 0 };
        spi_wait();
        wr(SPI_CTRL, ON | DC | STREAM);
        wr(DMA_FB_START, r.bitmap.as_ptr() as u32);
        wr(DMA_MAP_START, r.map.as_ptr() as u32);
        wr(DMA_MAP_NIBBLE, r.nibble as u32); // after MAP_START: its bit 0
        wr(DMA_CLUT, r.clut.as_ptr() as u32);
        wr(DMA_LINE_STRIDE, r.stride as u32);
        wr(DMA_SIZE, (r.height as u32) << 16 | r.width as u32);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        wr(DMA_CTRL, format << 1 | 1 << DEPTH | START);
        self.streaming = true;
        self.requests += 1;
        Ok(())
    }

    /// The request to clut_dma at 4 or 8 bits a pixel, the window set: as
    /// start(), no tile map (NO_MAP, MAP_START and MAP_NIBBLE not written),
    /// DEPTH 2 at 4 bpp, 3 at 8 bpp.
    #[cfg(feature = "clut-dma")]
    fn start_index<F: PixelFormat, const BPP: u32>(&mut self, r: &IndexRequest<BPP>) -> Result<(), BusError> {
        // FORMAT: 0 RGB565, 1 RGB444
        let format = if F::COLMOD == 0x03 { 1 } else { 0 };
        let depth = if BPP == 8 { 3 } else { 2 };
        spi_wait();
        wr(SPI_CTRL, ON | DC | STREAM);
        wr(DMA_FB_START, r.bitmap.as_ptr() as u32);
        wr(DMA_CLUT, r.clut.as_ptr() as u32);
        wr(DMA_LINE_STRIDE, r.stride as u32);
        wr(DMA_SIZE, (r.height as u32) << 16 | r.width as u32);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        wr(DMA_CTRL, format << 1 | NO_MAP | depth << DEPTH | START);
        self.streaming = true;
        self.requests += 1;
        Ok(())
    }
}
