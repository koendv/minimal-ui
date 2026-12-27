// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-display: the display layer of minimal-ui, the same at every
//! depth.
//!
//! The display: a controller (ST7789, ILI9341, GC9A01) on a bus to it, in
//! a pixel format, a type (PixelFormat): RGB444 by default, 12 bits per
//! pixel, 2 pixels in 3 bytes. The window commands are
//! those of MIPI DCS, the same on the three controllers: CASET 0x2A, RASET
//! 0x2B, RAMWR 0x2C, MADCTL 0x36, COLMOD 0x3A.
//!
//! The start-up: init() sends a sequence of commands, data in flash (Cmd),
//! then COLMOD and MADCTL; clear() sets the whole RAM black; on() turns the
//! display on. The sequences set up the glass (power, VCOM, gamma,
//! inversion, sleep out) and end before display on. The sequences here are
//! the manufacturers' code, as passed on in the drivers named at each one.
//!
//! The bus sends commands and pixels. The pixels come a pixel row at a
//! time: the menu fills the buffer the bus gives (buffer()), then sends it
//! (send()). A bus with DMA and two buffers sends one while the menu fills
//! the other, in ping-pong: the colours of the next row are computed while
//! the SPI sends the row before. SpiBus is the bus on any `embedded-hal`
//! SPI device and DC pin: one buffer, sent at once.
//!
//! A pass of the menu goes to the display as a request (Request), as the
//! registers of clut_dma: the bitmap, the tile map, the clut, the size. The
//! software engine (expand()) reads the request as clut_dma does and sends
//! the colours through the bus a pixel row at a time.

#![no_std]

pub mod clut;

pub use clut::{Clut, PixelFormat, Rgb444, Rgb565};
use embedded_hal::delay::DelayNs;
use embedded_hal::digital::OutputPin;
use embedded_hal::spi::SpiDevice;

/// The bus to the display.
pub trait Bus {
    type Error: core::fmt::Debug;
    /// A command and its arguments; pixels sent before go out first.
    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), Self::Error>;
    /// The buffer for the next pixels, at least a pixel row (tx_len()); not
    /// the buffer being sent.
    fn buffer(&mut self) -> &mut [u8];
    /// The first n bytes of the buffer of buffer() sent as pixels; it may
    /// return before they are out.
    fn send(&mut self, n: usize) -> Result<(), Self::Error>;
    /// Until all pixels are out; with the feature clut-dma also until the
    /// engine reads no more of its request.
    fn flush(&mut self) -> Result<(), Self::Error>;
    /// A request to the engine, the window set (feature clut-dma): by
    /// default the software engine, expand(); a board's bus overrides it
    /// with an engine as clut_dma, which may return before the request is
    /// read. Until flush() returns, the display layer writes nothing of the
    /// request's bitmap, map and clut; command() comes only after flush().
    #[cfg(feature = "clut-dma")]
    fn start<F: PixelFormat>(&mut self, r: &Request) -> Result<(), Self::Error>
    where
        Self: Sized,
    {
        expand::<Self, F>(self, r)
    }
    /// A request at 4 or 8 bpp to the engine, the window set (feature
    /// clut-dma): by default the software engine, expand_index(); as
    /// start(), the same rules.
    #[cfg(feature = "clut-dma")]
    fn start_index<F: PixelFormat, const BPP: u32>(&mut self, r: &IndexRequest<BPP>) -> Result<(), Self::Error>
    where
        Self: Sized,
    {
        expand_index::<Self, F, BPP>(self, r)
    }
}

/// A request to the engine, as the registers of clut_dma (rtl/clut_dma.v):
/// a rectangle of whole tiles, 2 bits a pixel, sent pixel row by pixel row
/// into the window set before.
pub struct Request<'r> {
    /// FB_START: from the first pixel of the rectangle; height pixel rows,
    /// stride bytes apart
    pub bitmap: &'r [u8],
    /// MAP_START: from the byte with the entry of the first tile
    pub map: &'r [u8],
    /// MAP_NIBBLE: the nibble of the first tile, 0 low, 1 high
    pub nibble: u8,
    /// CLUT: the active clut, in the pixel format, read in place
    pub clut: &'static Clut,
    /// LINE_STRIDE: bytes from a pixel row to the next; the map steps
    /// stride / 2 entries a tile row
    pub stride: u16,
    /// SIZE: the width and the height in pixels, multiples of 8
    pub width: u16,
    pub height: u16,
}

/// The software engine: the request expanded a pixel row at a time into
/// the buffer of the bus, then sent; with a bus of two buffers the colours
/// of the next row are computed while the row before goes out. On return
/// the memory of the request is read.
pub fn expand<B: Bus, F: PixelFormat>(bus: &mut B, r: &Request) -> Result<(), B::Error> {
    let (stride, row_bytes) = (r.stride as usize, r.width as usize / 4);
    for y in 0..r.height as usize {
        let row = &r.bitmap[y * stride..y * stride + row_bytes];
        let first_tile = r.nibble as usize + y / 8 * (stride / 2);
        let n = F::expand_row(row, r.map, first_tile, r.clut, bus.buffer());
        bus.send(n)?;
    }
    Ok(())
}

/// A request at 4 or 8 bits a pixel, as the registers of clut_dma at 4 and
/// 8 bpp (DEPTH 2 and 3, clut-dma's rtl/README.md): a rectangle of CLUT
/// indices, no tile map, sent pixel row by pixel row into the window set
/// before.
pub struct IndexRequest<'r, const BPP: u32> {
    /// FB_START: from the first pixel of the rectangle, on a whole word;
    /// height pixel rows, stride bytes apart
    pub bitmap: &'r [u8],
    /// CLUT: a colour per index, in the pixel format, read in place
    pub clut: &'r [u16],
    /// LINE_STRIDE: bytes from a pixel row to the next, a multiple of 4
    pub stride: u16,
    /// SIZE: the width in pixels, even, and the height
    pub width: u16,
    pub height: u16,
}

/// The software engine at 4 and 8 bpp: as expand(), a pixel row at a time
/// through the CLUT into the buffer of the bus, then sent.
pub fn expand_index<B: Bus, F: PixelFormat, const BPP: u32>(bus: &mut B, r: &IndexRequest<BPP>) -> Result<(), B::Error> {
    let mut at = 0;
    for _ in 0..r.height {
        let n = F::expand_index_row::<BPP>(&r.bitmap[at..], r.width as usize, r.clut, bus.buffer());
        bus.send(n)?;
        at += r.stride as usize;
    }
    Ok(())
}

#[derive(Debug)]
pub enum Error<S, P> {
    Spi(S),
    Pin(P),
}

/// The bus on an `embedded-hal` SPI device and a DC pin: one buffer, the
/// transmit buffer the application lends (tx_len()), sent at once.
pub struct SpiBus<'a, SPI, DC> {
    spi: SPI,
    dc: DC,
    tx: &'a mut [u8],
}

impl<'a, SPI: SpiDevice, DC: OutputPin> SpiBus<'a, SPI, DC> {
    pub fn new(spi: SPI, dc: DC, tx: &'a mut [u8]) -> Self {
        SpiBus { spi, dc, tx }
    }

    pub fn release(self) -> (SPI, DC) {
        (self.spi, self.dc)
    }
}

impl<SPI: SpiDevice, DC: OutputPin> Bus for SpiBus<'_, SPI, DC> {
    type Error = Error<SPI::Error, DC::Error>;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), Self::Error> {
        self.dc.set_low().map_err(Error::Pin)?;
        self.spi.write(&[cmd]).map_err(Error::Spi)?;
        self.dc.set_high().map_err(Error::Pin)?;
        if !args.is_empty() {
            self.spi.write(args).map_err(Error::Spi)?;
        }
        Ok(())
    }

    fn buffer(&mut self) -> &mut [u8] {
        self.tx
    }

    fn send(&mut self, n: usize) -> Result<(), Self::Error> {
        self.spi.write(&self.tx[..n]).map_err(Error::Spi)
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// A command of an init sequence: the command, its arguments, then a pause
/// of ms milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Cmd {
    pub cmd: u8,
    pub args: &'static [u8],
    pub ms: u16,
}

const fn c(cmd: u8, args: &'static [u8], ms: u16) -> Cmd {
    Cmd { cmd, args, ms }
}

/// The ST7789, after adafruit, as u8x8_d_st7789.c of mui_2bpp: software
/// reset, sleep out, inversion on, normal mode.
pub const ST7789_ADAFRUIT: &[Cmd] = &[
    c(0x01, &[], 150), // software reset
    c(0x11, &[], 10),  // sleep out
    c(0x21, &[], 10),  // display inversion on
    c(0x13, &[], 10),  // normal display mode on
];

/// The ILI9341, after adafruit (Adafruit_ILI9341; the same values in
/// u8g2's u8x8_d_ili9341.c, branch clut, https://github.com/koendv/u8g2/tree/clut). The one to use: on a module
/// compared with ILI9341_ESPRESSIF (2026-11-27), much the same.
pub const ILI9341_ADAFRUIT: &[Cmd] = &[
    c(0x01, &[], 150), // software reset
    c(0xEF, &[0x03, 0x80, 0x02], 0),
    c(0xCF, &[0x00, 0xC1, 0x30], 0),             // power control B
    c(0xED, &[0x64, 0x03, 0x12, 0x81], 0),       // power on sequence control
    c(0xE8, &[0x85, 0x00, 0x78], 0),             // driver timing control A
    c(0xCB, &[0x39, 0x2C, 0x00, 0x34, 0x02], 0), // power control A
    c(0xF7, &[0x20], 0),                         // pump ratio control
    c(0xEA, &[0x00, 0x00], 0),                   // driver timing control B
    c(0xC0, &[0x23], 0),                         // power control 1
    c(0xC1, &[0x10], 0),                         // power control 2
    c(0xC5, &[0x3E, 0x28], 0),                   // VCOM control 1
    c(0xC7, &[0x86], 0),                         // VCOM control 2
    c(0x37, &[0x00], 0),                         // vertical scroll start address
    c(0xB1, &[0x00, 0x18], 0),                   // frame rate control
    c(0xB6, &[0x08, 0x82, 0x27], 0),             // display function control
    c(0xF2, &[0x00], 0),                         // 3 gamma function disable
    c(0x26, &[0x01], 0),                         // gamma curve 1
    // positive and negative gamma correction
    c(0xE0, &[0x0F, 0x31, 0x2B, 0x0C, 0x0E, 0x08, 0x4E, 0xF1, 0x37, 0x07, 0x10, 0x03, 0x0E, 0x09, 0x00], 0),
    c(0xE1, &[0x00, 0x0E, 0x14, 0x03, 0x11, 0x07, 0x31, 0xC1, 0x48, 0x08, 0x0F, 0x0C, 0x31, 0x36, 0x0F], 0),
    c(0x11, &[], 150), // sleep out
];

/// The ILI9341, after espressif (esp_lcd_ili9341: the reset, the sleep out
/// of its init, and vendor_specific_init_default[]). Compared with
/// ILI9341_ADAFRUIT on a module (2026-11-27): much the same, a little
/// brighter (other VCOM voltages and gamma curves, 70 Hz frames for 79 Hz);
/// kept for a glass that suits it better.
pub const ILI9341_ESPRESSIF: &[Cmd] = &[
    c(0x01, &[], 20),                            // software reset
    c(0x11, &[], 100),                           // sleep out
    c(0xCF, &[0x00, 0xAA, 0xE0], 0),             // power control B
    c(0xED, &[0x67, 0x03, 0x12, 0x81], 0),       // power on sequence control
    c(0xE8, &[0x8A, 0x01, 0x78], 0),             // driver timing control A
    c(0xCB, &[0x39, 0x2C, 0x00, 0x34, 0x02], 0), // power control A
    c(0xF7, &[0x20], 0),                         // pump ratio control
    c(0xEA, &[0x00, 0x00], 0),                   // driver timing control B
    c(0xC0, &[0x23], 0),                         // power control 1
    c(0xC1, &[0x11], 0),                         // power control 2
    c(0xC5, &[0x43, 0x4C], 0),                   // VCOM control 1
    c(0xC7, &[0xA0], 0),                         // VCOM control 2
    c(0xB1, &[0x00, 0x1B], 0),                   // frame rate control
    c(0xF2, &[0x00], 0),                         // 3 gamma function disable
    c(0x26, &[0x01], 0),                         // gamma curve 1
    // positive and negative gamma correction
    c(0xE0, &[0x1F, 0x36, 0x36, 0x3A, 0x0C, 0x05, 0x4F, 0x87, 0x3C, 0x08, 0x11, 0x35, 0x19, 0x13, 0x00], 0),
    c(0xE1, &[0x00, 0x09, 0x09, 0x05, 0x13, 0x0A, 0x30, 0x78, 0x43, 0x07, 0x0E, 0x0A, 0x26, 0x2C, 0x1F], 0),
    c(0xB7, &[0x07], 0),             // entry mode set
    c(0xB6, &[0x08, 0x82, 0x27], 0), // display function control
];

/// The GC9A01, after espressif (esp_lcd_gc9a01: the software reset, the
/// sleep out of its init, vendor_specific_init_default[], then inversion
/// on; as u8g2's u8x8_d_gc9a01.c, branch clut, https://github.com/koendv/u8g2/tree/clut).
pub const GC9A01_ESPRESSIF: &[Cmd] = &[
    c(0x01, &[], 20),  // software reset
    c(0x11, &[], 100), // sleep out
    c(0xFE, &[], 0),   // inter register enable 1
    c(0xEF, &[], 0),   // inter register enable 2
    c(0xEB, &[0x14], 0),
    c(0x84, &[0x60], 0),
    c(0x85, &[0xFF], 0),
    c(0x86, &[0xFF], 0),
    c(0x87, &[0xFF], 0),
    c(0x8E, &[0xFF], 0),
    c(0x8F, &[0xFF], 0),
    c(0x88, &[0x0A], 0),
    c(0x89, &[0x23], 0),
    c(0x8A, &[0x00], 0),
    c(0x8B, &[0x80], 0),
    c(0x8C, &[0x01], 0),
    c(0x8D, &[0x03], 0),
    c(0x90, &[0x08, 0x08, 0x08, 0x08], 0),
    c(0xFF, &[0x60, 0x01, 0x04], 0),
    c(0xC3, &[0x13], 0), // power control 2
    c(0xC4, &[0x13], 0), // power control 3
    c(0xC9, &[0x30], 0), // power control 4
    c(0xBE, &[0x11], 0),
    c(0xE1, &[0x10, 0x0E], 0),
    c(0xDF, &[0x21, 0x0C, 0x02], 0),
    c(0xF0, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A], 0), // gamma 1
    c(0xF1, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F], 0), // gamma 2
    c(0xF2, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A], 0), // gamma 3
    c(0xF3, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F], 0), // gamma 4
    c(0xED, &[0x1B, 0x0B], 0),
    c(0xAE, &[0x77], 0),
    c(0xCD, &[0x63], 0),
    c(0x70, &[0x07, 0x07, 0x04, 0x0E, 0x0F, 0x09, 0x07, 0x08, 0x03], 0),
    c(0xE8, &[0x34], 0), // frame rate
    c(0x60, &[0x38, 0x0B, 0x6D, 0x6D, 0x39, 0xF0, 0x6D, 0x6D], 0),
    c(0x61, &[0x38, 0xF4, 0x6D, 0x6D, 0x38, 0xF7, 0x6D, 0x6D], 0),
    c(0x62, &[0x38, 0x0D, 0x71, 0xED, 0x70, 0x70, 0x38, 0x0F, 0x71, 0xEF, 0x70, 0x70], 0),
    c(0x63, &[0x38, 0x11, 0x71, 0xF1, 0x70, 0x70, 0x38, 0x13, 0x71, 0xF3, 0x70, 0x70], 0),
    c(0x64, &[0x28, 0x29, 0xF1, 0x01, 0xF1, 0x00, 0x07], 0),
    c(0x66, &[0x3C, 0x00, 0xCD, 0x67, 0x45, 0x45, 0x10, 0x00, 0x00, 0x00], 0),
    c(0x67, &[0x00, 0x3C, 0x00, 0x00, 0x00, 0x01, 0x54, 0x10, 0x32, 0x98], 0),
    c(0x74, &[0x10, 0x45, 0x80, 0x00, 0x00, 0x4E, 0x00], 0),
    c(0x98, &[0x3E, 0x07], 0),
    c(0x99, &[0x3E, 0x07], 0),
    c(0x21, &[], 0), // display inversion on
];

/// The GC9A01, after adafruit (Adafruit_GC9A01A, "from some early code
/// provided by the manufacturer"; as u8g2's u8x8_d_gc9a01.c, branch clut,
/// https://github.com/koendv/u8g2/tree/clut).
pub const GC9A01_ADAFRUIT: &[Cmd] = &[
    c(0x01, &[], 150), // software reset
    c(0xEF, &[], 0),   // inter register enable 2
    c(0xEB, &[0x14], 0),
    c(0xFE, &[], 0), // inter register enable 1
    c(0xEF, &[], 0), // inter register enable 2
    c(0xEB, &[0x14], 0),
    c(0x84, &[0x40], 0),
    c(0x85, &[0xFF], 0),
    c(0x86, &[0xFF], 0),
    c(0x87, &[0xFF], 0),
    c(0x88, &[0x0A], 0),
    c(0x89, &[0x21], 0),
    c(0x8A, &[0x00], 0),
    c(0x8B, &[0x80], 0),
    c(0x8C, &[0x01], 0),
    c(0x8D, &[0x01], 0),
    c(0x8E, &[0xFF], 0),
    c(0x8F, &[0xFF], 0),
    c(0xB6, &[0x00, 0x00], 0), // display function control
    c(0x90, &[0x08, 0x08, 0x08, 0x08], 0),
    c(0xBD, &[0x06], 0),
    c(0xBC, &[0x00], 0),
    c(0xFF, &[0x60, 0x01, 0x04], 0),
    c(0xC3, &[0x13], 0), // power control 2
    c(0xC4, &[0x13], 0), // power control 3
    c(0xC9, &[0x22], 0), // power control 4
    c(0xBE, &[0x11], 0),
    c(0xE1, &[0x10, 0x0E], 0),
    c(0xDF, &[0x21, 0x0C, 0x02], 0),
    c(0xF0, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A], 0), // gamma 1
    c(0xF1, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F], 0), // gamma 2
    c(0xF2, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A], 0), // gamma 3
    c(0xF3, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F], 0), // gamma 4
    c(0xED, &[0x1B, 0x0B], 0),
    c(0xAE, &[0x77], 0),
    c(0xCD, &[0x63], 0),
    c(0xE8, &[0x34], 0), // frame rate
    c(0x62, &[0x18, 0x0D, 0x71, 0xED, 0x70, 0x70, 0x18, 0x0F, 0x71, 0xEF, 0x70, 0x70], 0),
    c(0x63, &[0x18, 0x11, 0x71, 0xF1, 0x70, 0x70, 0x18, 0x13, 0x71, 0xF3, 0x70, 0x70], 0),
    c(0x64, &[0x28, 0x29, 0xF1, 0x01, 0xF1, 0x00, 0x07], 0),
    c(0x66, &[0x3C, 0x00, 0xCD, 0x67, 0x45, 0x45, 0x10, 0x00, 0x00, 0x00], 0),
    c(0x67, &[0x00, 0x3C, 0x00, 0x00, 0x00, 0x01, 0x54, 0x10, 0x32, 0x98], 0),
    c(0x74, &[0x10, 0x85, 0x80, 0x00, 0x00, 0x4E, 0x00], 0),
    c(0x98, &[0x3E, 0x07], 0),
    c(0x35, &[], 0),   // tearing effect line on
    c(0x21, &[], 0),   // display inversion on
    c(0x11, &[], 150), // sleep out
];

// MADCTL
const MY: u8 = 0x80;
const MX: u8 = 0x40;
const MV: u8 = 0x20;
const BGR: u8 = 0x08;

/// A display controller: the size of its RAM, MADCTL per orientation
/// (without BGR), its colour order, and whether it takes RGB444.
#[derive(Debug)]
pub struct Controller {
    pub ram_w: u16,
    pub ram_h: u16,
    /// MADCTL for Normal, Flip, Rot90, Rot270
    pub madctl: [u8; 4],
    /// the colour order of the glass: BGR set in MADCTL
    pub bgr: bool,
    pub rgb444: bool,
}

/// The ST7789: RAM 240 x 320, RGB, RGB444 and RGB565.
pub const ST7789: Controller = Controller { ram_w: 240, ram_h: 320, madctl: [MY | MX, 0, MY | MV, MX | MV], bgr: false, rgb444: true };

/// The ILI9341: RAM 240 x 320, BGR, RGB565 only (COLMOD: 16 and 18 bits).
pub const ILI9341: Controller = Controller { ram_w: 240, ram_h: 320, madctl: [MX, MY, MV, MX | MY | MV], bgr: true, rgb444: false };

/// The GC9A01: RAM 240 x 240, BGR, RGB444 by the datasheet (COLMOD 0x03,
/// 4-line serial). Tested on the Sunton ESP32-2424S012 (2026-11-27), with
/// GC9A01_ESPRESSIF: the RAM 240 x 240 (Flip in place; the datasheet gives
/// also 320 x 240), the colours right in RGB565 and in RGB444. On the same
/// board (2026-12-06) the panel black with GC9A01_ESPRESSIF, a power cycle
/// no help; GC9A01_ADAFRUIT shows it, the board's default since.
pub const GC9A01: Controller = Controller { ram_w: 240, ram_h: 240, madctl: [MX, MY, MV, MX | MY | MV], bgr: true, rgb444: true };

/// The orientation of the screen on the panel: Flip turned 180 degrees,
/// Rot90 and Rot270 turned by MV, columns and rows exchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Normal = 0,
    Flip = 1,
    Rot90 = 2,
    Rot270 = 3,
}

/// The window of the panel in the RAM of the controller, and the
/// orientation (MADCTL). MX and MY mirror the RAM, and the window moves to
/// the other side: x ram_w - width - x, y ram_h - height - y.
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    pub controller: &'static Controller,
    pub x_offset: u16,
    pub y_offset: u16,
    pub madctl: u8,
}

impl Panel {
    /// A panel of width x height pixels at (x, y) of the RAM, both in the
    /// normal orientation, shown in orientation o. With MV, the screen is
    /// height x width; MY mirrors its x, MX its y.
    pub const fn new(controller: &'static Controller, width: u16, height: u16, x: u16, y: u16, o: Orientation) -> Panel {
        let c = controller;
        // the panel in the RAM with MX and MY clear, and mirrored
        let px = if c.madctl[0] & MX != 0 { c.ram_w - width - x } else { x };
        let py = if c.madctl[0] & MY != 0 { c.ram_h - height - y } else { y };
        let (fx, fy) = (c.ram_w - width - px, c.ram_h - height - py);
        let m = c.madctl[o as usize];
        let x = if m & MX != 0 { fx } else { px };
        let y = if m & MY != 0 { fy } else { py };
        let (x_offset, y_offset) = if m & MV != 0 { (y, x) } else { (x, y) };
        let madctl = if c.bgr { m | BGR } else { m };
        Panel { controller, x_offset, y_offset, madctl }
    }

    /// The colour order of the glass, if not the controller's: BGR on or off.
    pub const fn bgr(self, on: bool) -> Panel {
        let madctl = if on { self.madctl | BGR } else { self.madctl & !BGR };
        Panel { madctl, ..self }
    }

    pub const P240X240: Panel = Panel::new(&ST7789, 240, 240, 0, 80, Orientation::Normal);
    pub const P240X240_FLIP: Panel = Panel::new(&ST7789, 240, 240, 0, 80, Orientation::Flip);
    pub const P240X280: Panel = Panel::new(&ST7789, 240, 280, 0, 20, Orientation::Normal);
    pub const P240X280_FLIP: Panel = Panel::new(&ST7789, 240, 280, 0, 20, Orientation::Flip);
    pub const P240X320: Panel = Panel::new(&ST7789, 240, 320, 0, 0, Orientation::Normal);
    pub const P240X320_FLIP: Panel = Panel::new(&ST7789, 240, 320, 0, 0, Orientation::Flip);
}

/// The display: the bus and the panel.
pub struct Display<B, F: PixelFormat = Rgb444> {
    pub bus: B,
    pub panel: Panel,
    _format: F,
}

impl<B: Bus, F: PixelFormat> Display<B, F> {
    /// The display in the format F; panics on RGB444 to a controller
    /// without it (the ILI9341).
    pub fn new(bus: B, panel: Panel, format: F) -> Self {
        assert!(F::COLMOD != Rgb444::COLMOD || panel.controller.rgb444, "display: the controller takes no RGB444");
        Display { bus, panel, _format: format }
    }

    pub fn release(self) -> B {
        self.bus
    }

    /// The sequence, each command with its pause, then COLMOD (the pixel
    /// format) and MADCTL (the panel's orientation and colour order).
    pub fn init(&mut self, seq: &[Cmd], delay: &mut impl DelayNs) -> Result<(), B::Error> {
        for c in seq {
            self.bus.command(c.cmd, c.args)?;
            if c.ms > 0 {
                delay.delay_ms(c.ms as u32);
            }
        }
        self.bus.command(0x3A, &[F::COLMOD])?; // COLMOD
        delay.delay_ms(10);
        self.bus.command(0x36, &[self.panel.madctl]) // MADCTL
    }

    /// The whole RAM of the controller black, outside the panel too: the
    /// RAM after reset holds noise. In buffers of the bus, rounded down to
    /// 12 bytes (8 pixels in RGB444, 6 in RGB565); a pixel row is at least
    /// that.
    pub fn clear(&mut self) -> Result<(), B::Error> {
        let c = self.panel.controller;
        let (w, h) = if self.panel.madctl & MV != 0 { (c.ram_h, c.ram_w) } else { (c.ram_w, c.ram_h) };
        let (x1, y1) = (w - 1, h - 1);
        self.bus.command(0x2A, &[0, 0, (x1 >> 8) as u8, x1 as u8])?;
        self.bus.command(0x2B, &[0, 0, (y1 >> 8) as u8, y1 as u8])?;
        self.bus.command(0x2C, &[])?;
        let mut left = w as usize * h as usize * F::PAIR_BYTES / 2;
        while left > 0 {
            let buf = self.bus.buffer();
            let n = (buf.len() / 12 * 12).min(left);
            buf[..n].fill(0);
            self.bus.send(n)?;
            left -= n;
        }
        self.bus.flush()
    }

    /// Display on, and 10 ms.
    pub fn on(&mut self, delay: &mut impl DelayNs) -> Result<(), B::Error> {
        self.bus.command(0x29, &[])?; // display on
        delay.delay_ms(10);
        Ok(())
    }

    /// The window of pixels x0..=x1, y0..=y1 of the screen, then RAMWR: the
    /// pixels sent after fill it row by row.
    pub fn window(&mut self, x0: u16, x1: u16, y0: u16, y1: u16) -> Result<(), B::Error> {
        let (x0, x1) = (x0 + self.panel.x_offset, x1 + self.panel.x_offset);
        let (y0, y1) = (y0 + self.panel.y_offset, y1 + self.panel.y_offset);
        self.bus.command(0x2A, &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8])?;
        self.bus.command(0x2B, &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8])?;
        self.bus.command(0x2C, &[])
    }

    /// A pass to the display: the window of the request at pixel row y of
    /// the screen, then the request. Without the feature clut-dma by the
    /// software engine, which has read the request when it returns. With
    /// the feature by Bus::start(): with ping-pong the request before is
    /// waited for first, and this one goes on while the menu draws the next
    /// pass in the other half; else waited for at once, as the next pass
    /// draws in the same memory.
    pub fn send_pass(&mut self, r: &Request, y: u16, ping_pong: bool) -> Result<(), B::Error> {
        #[cfg(feature = "clut-dma")]
        if ping_pong {
            self.bus.flush()?;
        }
        self.window(0, r.width - 1, y, y + r.height - 1)?;
        #[cfg(not(feature = "clut-dma"))]
        {
            let _ = ping_pong;
            expand::<B, F>(&mut self.bus, r)
        }
        #[cfg(feature = "clut-dma")]
        {
            self.bus.start::<F>(r)?;
            if !ping_pong {
                self.bus.flush()?;
            }
            Ok(())
        }
    }

    /// A strip at 4 or 8 bpp to the display, as send_pass(): the window of
    /// the request at pixel row y of the screen, then the request, by the
    /// software engine, or with the feature clut-dma by Bus::start_index().
    pub fn send_strip<const BPP: u32>(&mut self, r: &IndexRequest<BPP>, y: u16, ping_pong: bool) -> Result<(), B::Error> {
        #[cfg(feature = "clut-dma")]
        if ping_pong {
            self.bus.flush()?;
        }
        self.window(0, r.width - 1, y, y + r.height - 1)?;
        #[cfg(not(feature = "clut-dma"))]
        {
            let _ = ping_pong;
            expand_index::<B, F, BPP>(&mut self.bus, r)
        }
        #[cfg(feature = "clut-dma")]
        {
            self.bus.start_index::<F, BPP>(r)?;
            if !ping_pong {
                self.bus.flush()?;
            }
            Ok(())
        }
    }
}
