// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The bytes the panel receives for each key of the demo menu, as the Tang
//! Nano 20K sends them (boards/tang_nano_20k): its panel (240 x 280,
//! flipped, the screen at RAM row 20), RGB444, English, the same keys of
//! the console. Each command and its data a line, in the lines of
//! clut-dma's sigrok/decode.sh (its st7789 decoder): a capture of the board
//! and this dump compare by diff. The start-up and the clear of the RAM
//! left out: the first file is the menu's first update.
//!
//! cargo run -p minimal-ui-demo --example wire -- [--4bpp | --8bpp] [--strip 4 | 8 | 16] [--vram N] DIR KEYS
//!
//! DIR/00-start.txt, then a file a key, DIR/01-n.txt and so on. The keys as
//! the board's: n p s u d h r next, prev, select, up, down, home, refresh;
//! 1, 2 the status changes; t the theme, dark and light in turn. --vram: the
//! bytes the About form shows, the board's banner (bitmap + map + transmit
//! row); by default the demo's. At 2 bpp a bitmap of two tile rows, as the
//! board: with the feature clut-dma (the board's default) two halves in
//! ping-pong, a window a tile row; without it a window a pass. At 4 and 8
//! bpp a strip of 4, 8 or 16 pixel rows, a window a strip.

#![allow(dead_code)] // the demo has two user interfaces; the keys of one

mod fonts {
    include!("../tests/fonts/noto_sc_24.rs");
    include!("../tests/fonts/icons_24.rs");
}

use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::{Action, App, Bus, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, Ui, Width};
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;

/// A command and its data bytes, the decoder's names
struct Wire {
    tx: Vec<u8>,
    cur: Option<(u8, Vec<u8>)>,
    lines: Rc<RefCell<Vec<String>>>,
}

/// The name of a command, as the st7789 decoder of sigrok/ (pd.py)
fn name(cmd: u8) -> String {
    let n = match cmd {
        0x01 => "SWRESET",
        0x11 => "SLPOUT",
        0x13 => "NORON",
        0x21 => "INVON",
        0x29 => "DISPON",
        0x2A => "CASET",
        0x2B => "RASET",
        0x2C => "RAMWR",
        0x36 => "MADCTL",
        0x3A => "COLMOD",
        _ => "Unknown",
    };
    format!("{n}({cmd:02X})")
}

impl Wire {
    /// the command before, a line
    fn close(&mut self) {
        if let Some((cmd, data)) = self.cur.take() {
            let mut l = format!("st7789-1: {}", name(cmd));
            if !data.is_empty() {
                l += ": ";
                for b in data {
                    write!(l, " {b:02X}").unwrap();
                }
            }
            self.lines.borrow_mut().push(l);
        }
    }
}

impl Bus for Wire {
    type Error = core::convert::Infallible;
    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), Self::Error> {
        self.close();
        self.cur = Some((cmd, args.to_vec()));
        Ok(())
    }
    fn buffer(&mut self) -> &mut [u8] {
        &mut self.tx
    }
    fn send(&mut self, n: usize) -> Result<(), Self::Error> {
        self.cur.as_mut().expect("data before a command").1.extend_from_slice(&self.tx[..n]);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// The menu through the keys, a file a key.
fn run<const BPP: u32, const H: usize>(dir: &std::path::Path, keys: &str, vram: u32) {
    let lines = Rc::new(RefCell::new(Vec::new()));
    let bus = Wire { tx: vec![0; tx_len::<Rgb444>(240)], cur: None, lines: lines.clone() };
    let display = Display::new(bus, Panel::P240X280_FLIP, Rgb444);
    let (mut bitmap, mut map) = if BPP == 2 {
        (vec![0u8; buffer_len(240, 2)], vec![0u8; map_len(240, 2)])
    } else {
        (vec![0u8; Menu::<Demo, Wire, Rgb444, BPP, 240, H>::STRIP], Vec::new())
    };
    let mem = Memory { bitmap: &mut bitmap, map: &mut map };
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram };
    let mut menu: Menu<'_, _, _, _, BPP, 240, H> = Menu::new(&SCREEN, display, mem, &UI_EN);
    std::fs::create_dir_all(dir).unwrap();
    let save = |menu: &mut Menu<'_, Demo, Wire, Rgb444, BPP, 240, H>, file: String| {
        menu.display().bus.close();
        let text: String = lines.take().into_iter().map(|l| l + "\n").collect();
        std::fs::write(dir.join(file), text).unwrap();
    };
    menu.update(Event::Refresh, &mut state).unwrap();
    save(&mut menu, "00-start.txt".into());
    let mut dark = false;
    for (n, c) in keys.chars().enumerate() {
        let ev = match c {
            'n' => Event::Next,
            'p' => Event::Prev,
            's' => Event::Select,
            'u' => Event::Up,
            'd' => Event::Down,
            'h' => Event::Home,
            'r' => Event::Refresh,
            '1' | '2' => {
                state.status = if c == '1' { [1, 2, 0, 1, 1] } else { [8, 2, 0, 1, 0] };
                Event::Status
            }
            't' => {
                dark = !dark;
                if dark { Event::Dark } else { Event::Light }
            }
            _ => panic!("key {c:?}: n p s u d h r 1 2 t"),
        };
        menu.update(ev, &mut state).unwrap();
        save(&mut menu, format!("{:02}-{c}.txt", n + 1));
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.remove(i));
    let bpp = if take("--8bpp").is_some() {
        8
    } else if take("--4bpp").is_some() {
        4
    } else {
        2
    };
    let mut value = |flag: &str| args.iter().position(|a| a == flag).map(|i| {
        args.remove(i);
        args.remove(i).parse::<u32>().unwrap_or_else(|_| panic!("{flag}: a number"))
    });
    let strip = value("--strip").unwrap_or(8);
    let vram = value("--vram").unwrap_or(MUI_2BPP_VRAM);
    let [dir, keys] = <[String; 2]>::try_from(args).expect("usage: wire [--4bpp | --8bpp] [--strip 4 | 8 | 16] [--vram N] DIR KEYS");
    let dir = std::path::Path::new(&dir);
    match (bpp, strip) {
        (2, _) => run::<2, 8>(dir, &keys, vram),
        (4, 4) => run::<4, 4>(dir, &keys, vram),
        (4, 8) => run::<4, 8>(dir, &keys, vram),
        (4, 16) => run::<4, 16>(dir, &keys, vram),
        (8, 4) => run::<8, 4>(dir, &keys, vram),
        (8, 8) => run::<8, 8>(dir, &keys, vram),
        (8, 16) => run::<8, 16>(dir, &keys, vram),
        _ => panic!("--strip: 4, 8 or 16"),
    }
}
