// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bus to the display by DMA, two buffers in ping-pong: the menu fills
//! one, a pixel row at a time, while the SPI sends the other. A buffer goes
//! out when it holds CHUNK pixel rows; commands wait for the pixels before
//! them. With the feature stream the bytes on the console too.

use crate::stream::show;
use esp_hal::Blocking;
use esp_hal::dma::DmaTxBuf;
use esp_hal::gpio::Output;
use esp_hal::spi::master::{SpiDma, SpiDmaTransfer};
use minimal_ui::Bus;

/// a pixel row in the board's pixel format, 240 pixels
pub const ROW: usize = minimal_ui::tx_len::<crate::Fmt>(240);

pub struct DmaBus<'d> {
    spi: Option<SpiDma<'d, Blocking>>,
    /// the buffer being sent
    flight: Option<SpiDmaTransfer<'d, Blocking, DmaTxBuf>>,
    /// the buffer being filled, and the other when nothing is sent
    fill: Option<DmaTxBuf>,
    spare: Option<DmaTxBuf>,
    /// bytes in the buffer being filled, and per transfer
    filled: usize,
    chunk: usize,
    /// a small buffer for the commands
    cmd: Option<DmaTxBuf>,
    dc: Output<'d>,
    pixels: bool,
}

#[derive(Debug)]
pub struct DmaError;

impl<'d> DmaBus<'d> {
    /// The bus: two buffers of at least chunk_rows pixel rows, one for the
    /// commands.
    pub fn new(spi: SpiDma<'d, Blocking>, dc: Output<'d>, a: DmaTxBuf, b: DmaTxBuf, cmd: DmaTxBuf, chunk_rows: usize) -> Self {
        let chunk = (chunk_rows * ROW).min(a.capacity()).min(b.capacity());
        DmaBus { spi: Some(spi), flight: None, fill: Some(a), spare: Some(b), filled: 0, chunk, cmd: Some(cmd), dc, pixels: false }
    }

    /// Until the buffer in flight is out: it is the spare again.
    fn wait(&mut self) {
        if let Some(t) = self.flight.take() {
            let (spi, buf) = t.wait();
            self.spi = Some(spi);
            self.spare = Some(buf);
        }
    }

    /// The buffer filled goes out; the spare is filled next.
    fn start(&mut self) -> Result<(), DmaError> {
        if self.filled == 0 {
            return Ok(());
        }
        self.wait();
        let mut buf = self.fill.take().ok_or(DmaError)?;
        if cfg!(feature = "stream") {
            show(true, true, &buf.as_slice()[..self.filled]);
        }
        buf.set_length(self.filled);
        let spi = self.spi.take().ok_or(DmaError)?;
        match spi.write_buffer(self.filled, buf) {
            Ok(t) => self.flight = Some(t),
            Err((_, spi, buf)) => {
                self.spi = Some(spi);
                self.fill = Some(buf);
                return Err(DmaError);
            }
        }
        self.fill = self.spare.take();
        self.filled = 0;
        Ok(())
    }

    /// Bytes as they are, by the command buffer, until they are out.
    fn write(&mut self, bytes: &[u8]) -> Result<(), DmaError> {
        let mut buf = self.cmd.take().ok_or(DmaError)?;
        buf.as_mut_slice()[..bytes.len()].copy_from_slice(bytes);
        buf.set_length(bytes.len());
        let spi = self.spi.take().ok_or(DmaError)?;
        let (spi, buf) = match spi.write_buffer(bytes.len(), buf) {
            Ok(t) => t.wait(),
            Err((_, spi, buf)) => {
                self.spi = Some(spi);
                self.cmd = Some(buf);
                return Err(DmaError);
            }
        };
        self.spi = Some(spi);
        self.cmd = Some(buf);
        Ok(())
    }
}

impl Bus for DmaBus<'_> {
    type Error = DmaError;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), DmaError> {
        self.flush()?;
        self.pixels = cmd == 0x2C;
        if cfg!(feature = "stream") {
            show(false, false, &[cmd]);
        }
        self.dc.set_low();
        self.write(&[cmd])?;
        self.dc.set_high();
        if !args.is_empty() {
            if cfg!(feature = "stream") {
                show(true, false, args);
            }
            self.write(args)?;
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        let f = self.filled;
        match self.fill.as_mut() {
            Some(b) => &mut b.as_mut_slice()[f..],
            None => &mut [],
        }
    }

    fn send(&mut self, n: usize) -> Result<(), DmaError> {
        self.filled += n;
        if self.filled + ROW > self.chunk {
            self.start()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), DmaError> {
        self.start()?;
        self.wait();
        Ok(())
    }
}
