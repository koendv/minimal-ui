// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The oscilloscope example on the PC, on the model of the ST7789:
//! `cargo run --example oscilloscope -- n n s f f f v`: the keys of a
//! board's console, a character each, f a frame while running; then the
//! screen as braille. `--4bpp`, `--2bpp`: at 4 or 2 bpp, else 8. `i` a PNM picture, to a file in the directory
//! MINIMAL_UI_PNM if set (`--help`: the keys).

mod fonts {
    include!("../../../minimal-ui-demo/tests/fonts/noto_sc_24.rs");
    include!("../../../minimal-ui-demo/tests/fonts/icons_20.rs");
}

use minimal_draw::line::Line;
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::sim::{Dc, NoDelay, Spi, model};
use minimal_ui::display::ST7789;
use minimal_ui::{App, Dirty, Display, Edit, Event, Field, Font, Form, Frame, Item, Memory, Menu, Orientation, Panel, Print, Rgb444, Screen, SpiBus, Ui, ink};

include!("../scope.rs");

const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// the screen's width
const W: usize = SCREEN.width_px as usize;
/// the panel: the ST7789's 240 x 280 in landscape; with the feature round
/// 240 x 240, the GC9A01's glass, on the same model
#[cfg(not(feature = "round"))]
const PANEL: Panel = Panel::new(&ST7789, 240, 280, 0, 20, Orientation::Rot90);
#[cfg(feature = "round")]
const PANEL: Panel = Panel::new(&ST7789, 240, 240, 0, 0, Orientation::Normal);

/// the keys, for --help
const HELP: &str = "usage: cargo run --example oscilloscope -- [--4bpp | --2bpp] KEYS
The keys of the board's console, a character each; spaces and other
characters ignored (`n n s f v` is `nnsfv`):
  n p   next, prev
  s     select
  u d   up, down
  h     home
  r     refresh
  t     the theme: dark, then light again
  f     a frame while running: the phase a step on, the trace sent again
  v     the screen as braille
  i     the screen as a PNM picture; with MINIMAL_UI_PNM=DIR a file
        DIR/scope-NN.pnm, the directory made if missing
--4bpp, --2bpp: at 4 or 2 bpp, else 8.
Example: cargo run --example oscilloscope -- n n s f f f v
";

/// The keys at D bits a pixel, in strips of 8 pixel rows (2 bpp: a bitmap
/// of one tile row and its tile map): the pictures.
fn run<const D: u32>(keys: &str, dir: Option<&std::path::Path>) -> String {
    let (_m, spi, dc) = model();
    let mut tx = vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)];
    let mut display = Display::new(SpiBus::new(spi, dc, &mut tx), PANEL, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let (mut bitmap, mut map) = if D == 2 {
        (vec![0u8; buffer_len(W as u16, 1)], vec![0u8; map_len(W as u16, 1)])
    } else {
        (vec![0u8; Menu::<Scope, SpiBus<Spi, Dc>, Rgb444, D, W, 8>::STRIP], Vec::new())
    };
    let mut menu: Menu<'_, Scope, SpiBus<Spi, Dc>, Rgb444, D, W, 8> = Menu::new(&SCREEN, display, Memory { bitmap: &mut bitmap, map: &mut map }, &UI);
    let mut state = Scope::new();
    // no clock on the PC: a fixed text
    state.fps = 25;
    menu.update(Event::Refresh, &mut state).unwrap();
    let (mut out, mut dark, mut n) = (String::new(), false, 0);
    for c in keys.chars() {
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
            // a frame changes no field: the picture alone
            'f' => {
                if state.frame() {
                    let (lo, hi) = state.rows();
                    menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
                    menu.send(&mut state).unwrap();
                }
                continue;
            }
            'v' => {
                menu.print(Print::Braille, &mut state, &mut out).unwrap();
                continue;
            }
            'i' => {
                let mut pnm = String::new();
                menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
                match dir {
                    Some(d) => {
                        // the picture alone, between its lines, as sim::preview()
                        let (begin, end) = ("-- screen pnm --\n", "-- end --\n");
                        let i = pnm.find(begin).map_or(0, |i| i + begin.len());
                        let j = pnm.find(end).unwrap_or(pnm.len());
                        let f = d.join(format!("scope-{n:02}.pnm"));
                        std::fs::write(&f, &pnm[i..j]).unwrap();
                        out += &format!("{}\n", f.display());
                        n += 1;
                    }
                    None => out += &pnm,
                }
                continue;
            }
            _ => continue,
        };
        menu.update(ev, &mut state).unwrap();
        // the main loop: the picture sent again after a change
        if state.stale {
            state.stale = false;
            let (lo, hi) = state.rows();
            menu.dirty(Dirty::Picture(Pic::Trace, lo, hi), &mut state);
            menu.send(&mut state).unwrap();
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let bpp4 = args.iter().any(|a| a == "--4bpp");
    let keys: String = args.iter().filter(|a| !a.starts_with("--")).cloned().collect::<Vec<_>>().join(" ");
    let dir = std::env::var("MINIMAL_UI_PNM").ok().map(std::path::PathBuf::from);
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let bpp2 = args.iter().any(|a| a == "--2bpp");
    let out = if bpp4 {
        run::<4>(&keys, dir.as_deref())
    } else if bpp2 {
        run::<2>(&keys, dir.as_deref())
    } else {
        run::<8>(&keys, dir.as_deref())
    };
    print!("{out}");
}
