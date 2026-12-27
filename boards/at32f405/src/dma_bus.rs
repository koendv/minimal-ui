// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bus to the ST7789 by DMA, two buffers in ping-pong: the menu fills
//! one, a pixel row at a time, while DMA1 channel 6 sends the other to
//! SPI3. As at32f405-app sets up its DMA (its registers read over SWD):
//! DMAMUX channel 6 on request 0x0F (SPI3_TX), memory to peripheral, 8
//! bits, memory incrementing, medium priority (CTRL 0x1090). Polled, no
//! interrupt. Commands by the CPU as the blocking bus (spi_write()), with
//! CS high for a microsecond between transfers; CS stays low for the
//! pixels after RAMWR. With the feature stream the bytes on the console.

use crate::stream::show;
use crate::{set, spi3, spi_drain, spi_write, CS, DC, HZ};
use minimal_ui::Bus;

/// a pixel row of RGB444, WIDTH pixels
pub const ROW: usize = minimal_ui::tx_len::<minimal_ui::Rgb444>(crate::WIDTH as u16);

const DMA1: usize = 0x4002_6000;
const STS: usize = DMA1;
const CLR: usize = DMA1 + 0x04;
/// channel 6: CTRL, DTCNT, PADDR, MADDR
const CH6: usize = DMA1 + 0x08 + 5 * 0x14;
const MUXSEL: usize = DMA1 + 0x100;
const MUXC6CTRL: usize = DMA1 + 0x118;
/// channel 6 flags in STS and CLR: global, full transfer, half, error
const CH6_FLAGS: u32 = 0xF << 20;
const FDTF6: u32 = 1 << 21;
/// memory to peripheral, memory incrementing, 8 bits, medium priority
const CTRL: u32 = 1 << 4 | 1 << 7 | 1 << 12;
const CHEN: u32 = 1;
const SPI3_TX: u32 = 0x0F;

fn wr(a: usize, v: u32) {
    unsafe { core::ptr::write_volatile(a as *mut u32, v) }
}
fn rd(a: usize) -> u32 {
    unsafe { core::ptr::read_volatile(a as *const u32) }
}

pub struct DmaBus<'a> {
    bufs: [&'a mut [u8]; 2],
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
    /// The bus on SPI3 as set up: two buffers of at least chunk_rows pixel
    /// rows. DMA1's clock must be on.
    pub fn new(a: &'a mut [u8], b: &'a mut [u8], chunk_rows: usize) -> Self {
        let chunk = (chunk_rows * ROW).min(a.len()).min(b.len());
        wr(MUXSEL, 1);
        wr(MUXC6CTRL, SPI3_TX);
        wr(CH6, 0);
        wr(CH6 + 8, spi3().dt().as_ptr() as u32);
        spi3().ctrl2().modify(|r, w| unsafe { w.bits(r.bits() | 1 << 1) });
        DmaBus { bufs: [a, b], fill: 0, flight: false, filled: 0, chunk, pixels: false }
    }

    /// Until the buffer in flight is with the SPI.
    fn wait(&mut self) {
        if self.flight {
            while rd(STS) & FDTF6 == 0 {}
            wr(CLR, CH6_FLAGS);
            wr(CH6, 0);
            self.flight = false;
        }
    }

    /// Until the last bit is out: before DC or CS changes.
    fn drain(&mut self) {
        self.wait();
        spi_drain();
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
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        wr(CH6 + 0x0C, buf.as_ptr() as u32);
        wr(CH6 + 0x04, self.filled as u32);
        wr(CH6, CTRL | CHEN);
        self.flight = true;
        self.fill ^= 1;
        self.filled = 0;
    }
}

impl Bus for DmaBus<'_> {
    type Error = DmaError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), DmaError> {
        // the pixels before end; CS high for a microsecond, then low for
        // the command and its arguments (as the blocking bus)
        self.start();
        self.drain();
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
        set(CS.0, CS.1, true);
        Ok(())
    }
}
