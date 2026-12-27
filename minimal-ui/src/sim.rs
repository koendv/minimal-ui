// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui on the PC: a model of the display controller as the SPI
//! device and the DC pin of the driver, so the frames on the PC go through
//! the code of the board. The model keeps the RAM (240 x 320 by default) in
//! RGB444, or in RGB565 after COLMOD 0x55 (rgb565), and follows CASET,
//! RASET and RAMWR, and MV of MADCTL: x and y exchanged (MX, MY not
//! modelled); it notes the rows written, for the partial updates.

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{ErrorType as PinErrorType, OutputPin};
use embedded_hal::spi::{ErrorType, Operation, SpiDevice};
use std::cell::RefCell;
use std::convert::Infallible;
use std::rc::Rc;

// the crate is no_std: std's prelude and macros named
use std::prelude::rust_2024::*;
use std::{format, vec};

/// The RAM of the ST7789, the default.
pub const RAM_W: usize = 240;
pub const RAM_H: usize = 320;

pub struct Model {
    /// the pixels: RGB444, or RGB565 with rgb565
    pub ram: Vec<u16>,
    /// COLMOD 0x55: 2 bytes a pixel, else RGB444, 3 bytes for 2 pixels
    pub rgb565: bool,
    ram_w: usize,
    ram_h: usize,
    /// MADCTL MV: x and y exchanged
    mv: bool,
    dc: bool,
    cmd: u8,
    args: Vec<u8>,
    xs: usize,
    xe: usize,
    ys: usize,
    ye: usize,
    x: usize,
    y: usize,
    writing: bool,
    pending: Vec<u8>,
    /// the RAM rows written since the last take_rows(): (first, last)
    rows: Option<(usize, usize)>,
    /// the pixel bytes written, all together
    pub bytes: u64,
}

impl Default for Model {
    fn default() -> Self {
        Model::new(RAM_W, RAM_H)
    }
}

impl Model {
    /// A controller with a RAM of ram_w x ram_h pixels.
    pub fn new(ram_w: usize, ram_h: usize) -> Self {
        Model {
            ram: vec![0; ram_w * ram_h],
            rgb565: false,
            ram_w,
            ram_h,
            mv: false,
            dc: false,
            cmd: 0,
            args: Vec::new(),
            xs: 0,
            xe: ram_w - 1,
            ys: 0,
            ye: ram_h - 1,
            x: 0,
            y: 0,
            writing: false,
            pending: Vec::new(),
            rows: None,
            bytes: 0,
        }
    }

    fn byte(&mut self, b: u8) {
        if !self.dc {
            self.cmd = b;
            self.args.clear();
            self.pending.clear();
            self.writing = b == 0x2C;
            if self.writing {
                self.x = self.xs;
                self.y = self.ys;
            }
            return;
        }
        if self.writing {
            self.bytes += 1;
            self.pending.push(b);
            if self.rgb565 {
                if self.pending.len() == 2 {
                    let c = u16::from_be_bytes([self.pending[0], self.pending[1]]);
                    self.pending.clear();
                    self.pixel(c);
                }
            } else if self.pending.len() == 3 {
                let p = &self.pending;
                let c0 = (p[0] as u16) << 4 | (p[1] >> 4) as u16;
                let c1 = ((p[1] & 0x0F) as u16) << 8 | p[2] as u16;
                self.pending.clear();
                self.pixel(c0);
                self.pixel(c1);
            }
            return;
        }
        self.args.push(b);
        let a = &self.args;
        if a.len() == 1 && self.cmd == 0x36 {
            self.mv = a[0] & 0x20 != 0;
        }
        if a.len() == 1 && self.cmd == 0x3A {
            self.rgb565 = a[0] == 0x55;
        }
        if a.len() == 4 {
            let lo = (a[0] as usize) << 8 | a[1] as usize;
            let hi = (a[2] as usize) << 8 | a[3] as usize;
            match self.cmd {
                0x2A => (self.xs, self.xe) = (lo, hi),
                0x2B => (self.ys, self.ye) = (lo, hi),
                _ => {}
            }
        }
    }

    fn pixel(&mut self, c: u16) {
        let (x, y) = if self.mv { (self.y, self.x) } else { (self.x, self.y) };
        if x < self.ram_w && y < self.ram_h {
            self.ram[y * self.ram_w + x] = c;
            self.rows = Some(match self.rows {
                None => (y, y),
                Some((a, b)) => (a.min(y), b.max(y)),
            });
        }
        self.x += 1;
        if self.x > self.xe {
            self.x = self.xs;
            self.y += 1;
            if self.y > self.ye {
                self.y = self.ys;
            }
        }
    }

    /// The RAM rows written since the last call.
    pub fn take_rows(&mut self) -> Option<(usize, usize)> {
        self.rows.take()
    }

    /// The window of the screen: width x height from (x0, y0) of the RAM,
    /// in RGB444, 2 pixels in 3 bytes, as the stream to the panel. For a
    /// RAM in RGB444.
    pub fn screen(&self, x0: usize, y0: usize, width: usize, height: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(width * height * 3 / 2);
        for y in y0..y0 + height {
            for x in (x0..x0 + width).step_by(2) {
                let (c0, c1) = (self.ram[y * self.ram_w + x], self.ram[y * self.ram_w + x + 1]);
                out.push((c0 >> 4) as u8);
                out.push(((c0 & 0x0F) << 4 | c1 >> 8) as u8);
                out.push(c1 as u8);
            }
        }
        out
    }

    /// The pixels of width x height from (x0, y0) of the RAM, row by row:
    /// RGB444, or RGB565 with rgb565.
    pub fn pixels(&self, x0: usize, y0: usize, width: usize, height: usize) -> Vec<u16> {
        let mut out = Vec::with_capacity(width * height);
        for y in y0..y0 + height {
            out.extend_from_slice(&self.ram[y * self.ram_w + x0..y * self.ram_w + x0 + width]);
        }
        out
    }
}

/// The SPI device of the driver: the bytes go to the model.
#[derive(Clone)]
pub struct Spi(pub Rc<RefCell<Model>>);
/// The DC pin of the driver.
#[derive(Clone)]
pub struct Dc(pub Rc<RefCell<Model>>);

/// The model of the ST7789's RAM, its SPI device and DC pin.
pub fn model() -> (Rc<RefCell<Model>>, Spi, Dc) {
    model_of(Model::default())
}

/// The model m, its SPI device and DC pin.
pub fn model_of(m: Model) -> (Rc<RefCell<Model>>, Spi, Dc) {
    let m = Rc::new(RefCell::new(m));
    (m.clone(), Spi(m.clone()), Dc(m))
}

impl ErrorType for Spi {
    type Error = Infallible;
}

impl SpiDevice for Spi {
    fn transaction(&mut self, ops: &mut [Operation<'_, u8>]) -> Result<(), Infallible> {
        let mut m = self.0.borrow_mut();
        for op in ops {
            match op {
                Operation::Write(b) => b.iter().for_each(|&x| m.byte(x)),
                Operation::Transfer(_, w) => w.iter().for_each(|&x| m.byte(x)),
                _ => {}
            }
        }
        Ok(())
    }
}

impl PinErrorType for Dc {
    type Error = Infallible;
}

impl OutputPin for Dc {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.0.borrow_mut().dc = false;
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Infallible> {
        self.0.borrow_mut().dc = true;
        Ok(())
    }
}

/// No delay on the PC.
pub struct NoDelay;

impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _ns: u32) {}
}

/// A frame as a PNM picture (P6), for a look at a frame that differs.
pub fn pnm(stream: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
    for t in stream.chunks(3) {
        let c0 = (t[0] as u16) << 4 | (t[1] >> 4) as u16;
        let c1 = ((t[1] & 0x0F) as u16) << 8 | t[2] as u16;
        for c in [c0, c1] {
            out.extend_from_slice(&[((c >> 8) & 15) as u8 * 17, ((c >> 4) & 15) as u8 * 17, (c & 15) as u8 * 17]);
        }
    }
    out
}

/// The preview: a user interface on the model of the ST7789, driven by the
/// keys of a board's console, a character a key: n p s u d h r next, prev,
/// select, up, down, home, refresh; t the theme, dark and light in turn; v
/// the screen as braille, for looking; i as a PNM picture, for a manual:
/// with pnm_dir to a file there (image-NN.pnm), its name in the output,
/// else the PNM text in the output. Spaces and other characters ignored:
/// `n n s v` is `nnsv`. The output: the pictures; an exit button ends the
/// keys with "-- exit --". The menu at BPP bits a pixel, on a screen W
/// pixels wide (`preview::<_, 2, 240>`): at 2 bpp a bitmap of the whole
/// screen, at 4 and 8 bpp strips of 8 pixel rows, as the boards'; a screen
/// wider than 240 on the panel turned by 90 degrees.
pub fn preview<A: crate::App, const BPP: u32, const W: usize>(
    screen: &'static crate::Screen,
    ui: &'static crate::Ui<A>,
    state: &mut A,
    line: &str,
    pnm_dir: Option<&std::path::Path>,
) -> String {
    use crate::display::{ST7789, ST7789_ADAFRUIT};
    use crate::{Display, Event, Memory, Menu, Orientation, Panel, Print, Rgb444, SpiBus, buffer_len, map_len, tx_len};
    type M<'m, A, const BPP: u32, const W: usize> = Menu<'m, A, SpiBus<'static, Spi, Dc>, Rgb444, BPP, W, 8>;
    let (_m, spi, dc) = model();
    let w = screen.width_px;
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(w)].into_boxed_slice());
    // a landscape screen on the ST7789's RAM of 240 x 320, turned, centred
    let panel = if w > 240 { Panel::new(&ST7789, 240, w, 0, (320 - w) / 2, Orientation::Rot90) } else { Panel::P240X320 };
    let mut display = Display::new(SpiBus::new(spi, dc, tx), panel, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let (bitmap, map) = if BPP == 2 {
        (vec![0u8; buffer_len(w, screen.tile_rows())], vec![0u8; map_len(w, screen.tile_rows())])
    } else {
        (vec![0u8; M::<A, BPP, W>::STRIP], Vec::new())
    };
    let mem = Memory { bitmap: Box::leak(bitmap.into_boxed_slice()), map: Box::leak(map.into_boxed_slice()) };
    let mut menu: M<'_, A, BPP, W> = Menu::new(screen, display, mem, ui);
    menu.update(Event::Refresh, state).unwrap();
    let mut out = String::new();
    let mut dark = false;
    for c in line.chars() {
        let ev = match c {
            'n' => Event::Next,
            'p' => Event::Prev,
            's' => Event::Select,
            'u' => Event::Up,
            'd' => Event::Down,
            'h' => Event::Home,
            'r' => Event::Refresh,
            't' => {
                dark = !dark;
                if dark { Event::Dark } else { Event::Light }
            }
            'v' | 'i' => {
                menu.print(if c == 'v' { Print::Braille } else { Print::Pnm }, state, &mut out).unwrap();
                continue;
            }
            _ => continue,
        };
        if menu.update(ev, state).unwrap().is_some() {
            out.push_str("-- exit --\n");
            break;
        }
    }
    let Some(dir) = pnm_dir else { return out };
    // each PNM to a file, its name in its place
    let (begin, end) = ("-- screen pnm --\n", "-- end --\n");
    let mut rest = out.as_str();
    let mut text = String::new();
    let mut n = 1;
    while let Some(i) = rest.find(begin) {
        let Some(j) = rest[i..].find(end).map(|j| i + j) else { break };
        let path = dir.join(format!("image-{n:02}.pnm"));
        std::fs::write(&path, &rest[i + begin.len()..j]).unwrap();
        text.push_str(&rest[..i]);
        text.push_str(&format!("-- image: {} --\n", path.display()));
        rest = &rest[j + end.len()..];
        n += 1;
    }
    text.push_str(rest);
    text
}
